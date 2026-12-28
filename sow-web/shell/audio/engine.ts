/**
 * Micelio uses dry, self-contained layers. Position and distance are applied
 * to the whole gesture, before the existing SFX/UI EQ and master limiter.
 */
import {
    AudioResourceBank,
    clamp,
    computePerspective,
    createRng,
    type VoiceRenderCtx,
} from "./dsp.ts";
import { playHaptic, playHapticBatch, setHapticsEnabled } from "./haptics.ts";
import { setPrewarmPaused, startAudioPrewarm } from "./prewarm.ts";
import {
    CATEGORY_VOICE_BUDGET,
    CUE_REGISTRY,
    MAX_TOTAL_VOICES,
    MAX_VOICE_LOAD,
    type CueDefinition,
} from "./registry.ts";
import {
    AUDIO_EVENT_STRIDE,
    AudioCue,
    type AudioCategory,
    type AudioCueId,
    type AudioPriority,
    type AudioSettingsSnapshot,
    type CueTrigger,
    type SowAudioPublicApi,
} from "./types.ts";

interface ActiveVoiceEntry {
    category: AudioCategory;
    expiresAtMs: number;
    weight: number;
    priorityRank: number;
    startedAtMs: number;
    steal?: () => void;
}

const PRIORITY_RANK: Record<AudioPriority, number> = {
    background: 0,
    normal: 1,
    foreground: 2,
    critical: 3,
};

const PLAYBACK_ORDER = ["critical", "foreground", "normal", "background"] as const;

function detectMobileAudioProfile(): { isAndroid: boolean; isIOS: boolean; isMobile: boolean } {
    if (typeof navigator === "undefined" || typeof window === "undefined") {
        return { isAndroid: false, isIOS: false, isMobile: false };
    }
    const ua = navigator.userAgent || "";
    const isAndroid = /Android/i.test(ua);
    // Catch iPhone, iPad, iPod, and iPadOS Safari reporting as Macintosh with touch points.
    const isIOS = /iPhone|iPad|iPod/i.test(ua) || (/Macintosh/i.test(ua) && (navigator.maxTouchPoints ?? 0) > 1);
    const isMobile =
        isAndroid || isIOS || Boolean(window.matchMedia?.("(hover: none) and (pointer: coarse)")?.matches);
    return { isAndroid, isIOS, isMobile };
}

/** Pure voice-budget & cooldown gate extracted so unit tests can exercise it without DOM AudioContext. */
export class VoiceBudgetGate {
    private readonly lastPlayedMs = new Map<number, number>();
    private readonly active: ActiveVoiceEntry[] = [];
    private quietUntilMs = 0;

    prune(nowMs: number): void {
        let write = 0;
        for (let i = 0; i < this.active.length; i++) {
            if (this.active[i].expiresAtMs > nowMs) {
                this.active[write++] = this.active[i];
            }
        }
        this.active.length = write;
    }

    admit(cue: AudioCueId, def: CueDefinition, nowMs: number, scale = 1): boolean {
        const prev = this.lastPlayedMs.get(cue);
        if (prev != null && nowMs - prev < def.cooldownMs) {
            return false;
        }
        if (nowMs < this.quietUntilMs && (def.priority === "background" || cue === AudioCue.CascadeStep)) {
            return false;
        }
        this.prune(nowMs);

        const critical = def.priority === "critical";
        const foreground = def.priority === "foreground";
        const incomingRank = PRIORITY_RANK[def.priority];
        const maxVoices = scale < 1 ? Math.max(8, Math.round(MAX_TOTAL_VOICES * scale)) : MAX_TOTAL_VOICES;
        const totalLimit = maxVoices + (critical ? 2 : foreground ? 0 : -2);
        const cueWeight = Math.max(1, def.voiceWeight ?? 1);
        const maxLoad = scale < 1 ? Math.max(14, Math.round(MAX_VOICE_LOAD * scale)) : MAX_VOICE_LOAD;
        const loadLimit = maxLoad + (critical ? 6 : foreground ? 2 : 0);
        const reserved = def.priority === "background" ? 2 : foreground ? 0 : 1;
        const catCap =
            scale < 1
                ? Math.max(1, Math.ceil(CATEGORY_VOICE_BUDGET[def.category] * scale))
                : CATEGORY_VOICE_BUDGET[def.category];
        const catLimit = Math.max(1, catCap - reserved);

        let steals = 0;
        while (true) {
            const total = this.active.length;
            let totalLoad = 0;
            let catCount = 0;
            for (let i = 0; i < total; i++) {
                totalLoad += this.active[i].weight;
                if (this.active[i].category === def.category) catCount++;
            }
            const overHard = total >= totalLimit || totalLoad + cueWeight > loadLimit;
            const overCat = !critical && catCount >= catLimit;
            if (!overHard && !overCat) break;
            if (steals >= 3) return false;

            const allowEqual = critical && overHard;
            let victimIdx = -1;
            for (let i = 0; i < total; i++) {
                const entry = this.active[i];
                const eligible = allowEqual
                    ? entry.priorityRank <= incomingRank
                    : entry.priorityRank < incomingRank;
                if (!eligible) continue;
                if (!overHard && overCat && entry.category !== def.category) continue;
                if (
                    victimIdx < 0 ||
                    entry.priorityRank < this.active[victimIdx].priorityRank ||
                    (entry.priorityRank === this.active[victimIdx].priorityRank &&
                        entry.startedAtMs < this.active[victimIdx].startedAtMs)
                ) {
                    victimIdx = i;
                }
            }
            if (victimIdx < 0) return false;
            const [victim] = this.active.splice(victimIdx, 1);
            victim.steal?.();
            steals++;
        }

        this.lastPlayedMs.set(cue, nowMs);
        if ((critical && def.category !== "ui") || cue === AudioCue.NavalSink || cue === AudioCue.TradeCaptured) {
            this.quietUntilMs = nowMs + 340;
        }
        return true;
    }

    record(
        category: AudioCategory,
        expiresAtMs: number,
        weight = 1,
        priority: AudioPriority = "background",
        steal?: () => void,
        startedAtMs = 0,
    ): void {
        this.active.push({
            category,
            expiresAtMs,
            weight: Math.max(1, weight),
            priorityRank: PRIORITY_RANK[priority],
            startedAtMs,
            steal,
        });
    }

    count(nowMs: number): number {
        this.prune(nowMs);
        return this.active.length;
    }

    reset(): void {
        this.lastPlayedMs.clear();
        this.active.length = 0;
        this.quietUntilMs = 0;
    }
}

export class AudioEngine implements SowAudioPublicApi {
    readonly version = 2;

    private ctx: AudioContext | null = null;
    private bank: AudioResourceBank | null = null;
    private masterGain: GainNode | null = null;
    private sfxBus: GainNode | null = null;
    private criticalBus: GainNode | null = null;
    private uiBus: GainNode | null = null;
    private musicBus: GainNode | null = null;
    private arenaConvolver: ConvolverNode | null = null;
    private arenaReturn: GainNode | null = null;
    private casinoConvolver: ConvolverNode | null = null;
    private casinoReturn: GainNode | null = null;
    private muteAll = false;
    private sfxVolume = 0.6;
    private musicVolume = 0.4;
    private tabHidden = false;
    private isAndroid = false;
    private isIOS = false;
    private isMobile = false;
    private uiSeedCounter = 0x13572468;
    private readonly gate = new VoiceBudgetGate();
    private readonly monitorNodes = new WeakSet<AudioNode>();
    private readonly pendingCleanups: { atMs: number; nodes: AudioNode[] }[] = [];
    private cleanupTimer: ReturnType<typeof setTimeout> | null = null;
    private battlePrewarmRequested = false;
    private listenersInstalled = false;

    constructor() {
        this.installLifecycleListeners();
    }

    private installLifecycleListeners(): void {
        if (this.listenersInstalled || typeof window === "undefined" || typeof document === "undefined") {
            return;
        }
        this.listenersInstalled = true;

        const onGesture = () => {
            this.unlock();
        };
        window.addEventListener("pointerdown", onGesture, { capture: true, passive: true });
        window.addEventListener("keydown", onGesture, { capture: true, passive: true });
        window.addEventListener("touchstart", onGesture, { capture: true, passive: true });

        document.addEventListener("visibilitychange", () => {
            this.setTabHidden(document.visibilityState === "hidden");
        });
    }

    private isPortalMuted(): boolean {
        if (typeof window === "undefined") return false;
        return Boolean(window.SOW_adPlaying || window.SOW_PORTAL_MUTE_AUDIO);
    }

    private effectiveMasterGain(): number {
        if (this.muteAll || this.tabHidden || this.isPortalMuted()) return 0;
        return 1;
    }

    getContext(): AudioContext | null {
        return this.ctx;
    }

    getMusicBus(): GainNode | null {
        this.ensureContext();
        return this.musicBus;
    }

    getActiveVoiceCount(): number {
        return this.gate.count(typeof performance !== "undefined" ? performance.now() : Date.now());
    }

    /** Builds a series biquad tone-shaping strip (`head -> ... -> dest`). */
    private buildEqStrip(
        ctx: AudioContext,
        stages: readonly { type: BiquadFilterType; freq: number; q?: number; gain?: number }[],
        dest: AudioNode,
    ): AudioNode {
        let head: AudioNode | null = null;
        let prev: AudioNode | null = null;
        for (const s of stages) {
            const f = ctx.createBiquadFilter();
            f.type = s.type;
            f.frequency.value = s.freq;
            if (s.q != null) f.Q.value = s.q;
            if (s.gain != null) f.gain.value = s.gain;
            if (!head) head = f;
            if (prev) prev.connect(f);
            prev = f;
        }
        if (prev) prev.connect(dest);
        return head ?? dest;
    }

    /** Lazily creates the shared `AudioContext`, mastering chain and procedural instrument bank. */
    ensureContext(): AudioContext | null {
        if (this.ctx) return this.ctx;
        if (typeof window === "undefined" || typeof window.AudioContext !== "function") {
            return null;
        }
        const profile = detectMobileAudioProfile();
        this.isAndroid = profile.isAndroid;
        this.isIOS = profile.isIOS;
        this.isMobile = profile.isMobile;
        let ctx: AudioContext;
        try {
            ctx = new window.AudioContext({
                // Avoid aggressive interactive buffers on mobile (prevents underrun crackling on Android & iOS).
                latencyHint: this.isMobile ? "playback" : "interactive",
            });
        } catch {
            try {
                ctx = new window.AudioContext();
            } catch {
                return null;
            }
        }

        const bank = new AudioResourceBank(ctx, { reverbs: !this.isMobile });

        // Master protective glue compressor. On mobile, use one gentle stage with >= 8 ms attack
        // (WebKit/Android crackle with stacked sub-5 ms compressors under concurrent SFX load).
        const compressor = ctx.createDynamicsCompressor();
        compressor.threshold.value = this.isMobile ? -10 : -8;
        compressor.knee.value = this.isMobile ? 16 : 12;
        compressor.ratio.value = this.isMobile ? 3.0 : 2.5;
        compressor.attack.value = this.isMobile ? 0.008 : 0.004;
        compressor.release.value = this.isMobile ? 0.18 : 0.16;

        // Protective warm soft-ceiling limiter (prevents harsh digital clip on stacked climaxes)
        const softLimiter = ctx.createWaveShaper();
        softLimiter.curve = bank.softLimiterCurve;
        softLimiter.oversample = this.isMobile ? "none" : "2x";

        const masterGain = ctx.createGain();
        masterGain.gain.value = this.effectiveMasterGain();

        // Dedicated SFX bus leveler on desktop only (mobile goes straight to the single compressor
        // to avoid dual-compressor intermodulation/crackling on weaker audio threads).
        let sfxDest: AudioNode = compressor;
        if (!this.isMobile) {
            const sfxLeveler = ctx.createDynamicsCompressor();
            sfxLeveler.threshold.value = -14;
            sfxLeveler.knee.value = 12;
            sfxLeveler.ratio.value = 4.5;
            sfxLeveler.attack.value = 0.0025;
            sfxLeveler.release.value = 0.14;
            sfxLeveler.connect(compressor);
            sfxDest = sfxLeveler;
        }

        // Bus 1: Gameplay SFX -> gentle 3.6 kHz ear-fatigue dip -> SFX leveler -> Master compressor
        const sfxBus = ctx.createGain();
        sfxBus.gain.value = this.sfxVolume;
        const sfxEqStages = this.isMobile
            ? [
                  { type: "highpass" as const, freq: 42, q: 0.7 },
                  { type: "peaking" as const, freq: 3600, q: 0.8, gain: -2.4 },
              ]
            : [
                  { type: "highpass" as const, freq: 36, q: 0.7 },
                  { type: "peaking" as const, freq: 3600, q: 0.8, gain: -2.5 },
                  { type: "highshelf" as const, freq: 10000, gain: -0.6 },
              ];
        const sfxEqIn = this.buildEqStrip(ctx, sfxEqStages, sfxDest);
        sfxBus.connect(sfxEqIn);
        const criticalBus = ctx.createGain();
        criticalBus.gain.value = this.sfxVolume;
        criticalBus.connect(sfxEqIn);

        // Bus 2: UI / UX -> clean open EQ -> Compressor
        const uiBus = ctx.createGain();
        uiBus.gain.value = this.sfxVolume;
        const uiEqStages = this.isMobile
            ? [{ type: "highpass" as const, freq: 65, q: 0.7 }]
            : [
                  { type: "highpass" as const, freq: 65, q: 0.7 },
                  { type: "peaking" as const, freq: 4500, q: 0.7, gain: 0.4 },
              ];
        const uiEqIn = this.buildEqStrip(ctx, uiEqStages, compressor);
        uiBus.connect(uiEqIn);

        // Bus 3: Menu Music (passes transparently into master glue)
        const musicBus = ctx.createGain();
        musicBus.gain.value = this.musicVolume;
        musicBus.connect(compressor);

        // Shared legacy spaces are only used by recipes that send to `wet` or `shimmer`.
        let arenaConvolver: ConvolverNode | null = null;
        let arenaReturn: GainNode | null = null;
        let casinoConvolver: ConvolverNode | null = null;
        let casinoReturn: GainNode | null = null;
        if (!this.isMobile) {
            try {
                arenaConvolver = ctx.createConvolver();
                arenaConvolver.buffer = bank.arenaImpulse;
                arenaReturn = ctx.createGain();
                arenaReturn.gain.value = this.sfxVolume * 0.3;
                const arenaEq = this.buildEqStrip(
                    ctx,
                    [
                        { type: "highpass", freq: 160, q: 0.7 },
                        { type: "lowpass", freq: 4200, q: 0.7 },
                    ],
                    arenaReturn,
                );
                arenaConvolver.connect(arenaEq);
                arenaReturn.connect(compressor);

                casinoConvolver = ctx.createConvolver();
                casinoConvolver.buffer = bank.casinoHallImpulse;
                casinoReturn = ctx.createGain();
                casinoReturn.gain.value = this.sfxVolume * 0.28;
                const casinoEq = this.buildEqStrip(
                    ctx,
                    [
                        { type: "highpass", freq: 220, q: 0.7 },
                        { type: "lowpass", freq: 3400, q: 0.7 },
                    ],
                    casinoReturn,
                );
                casinoConvolver.connect(casinoEq);
                casinoReturn.connect(compressor);
            } catch {
                arenaConvolver = null;
                arenaReturn = null;
                casinoConvolver = null;
                casinoReturn = null;
            }
        }

        compressor.connect(softLimiter);
        softLimiter.connect(masterGain);
        masterGain.connect(ctx.destination);

        this.ctx = ctx;
        this.bank = bank;
        this.masterGain = masterGain;
        this.sfxBus = sfxBus;
        this.criticalBus = criticalBus;
        this.uiBus = uiBus;
        this.musicBus = musicBus;
        this.arenaConvolver = arenaConvolver;
        this.arenaReturn = arenaReturn;
        this.casinoConvolver = casinoConvolver;
        this.casinoReturn = casinoReturn;
        return ctx;
    }

    unlock(): void {
        const ctx = this.ensureContext();
        if (!ctx) return;
        if (ctx.state === "suspended") {
            void ctx.resume().catch(() => {});
        }
        this.applyBusGains();
        if (this.battlePrewarmRequested) {
            startAudioPrewarm(ctx, this.isMobile);
        }
    }

    /** Defers heavy battlefield DSP prewarming until entering gameplay (keeps Main Menu clean). */
    primeBattleAudio(): void {
        this.battlePrewarmRequested = true;
        if (this.ctx) {
            startAudioPrewarm(this.ctx, this.isMobile);
        }
    }

    /** True when the master bus is muted (user setting, hidden tab, or portal mute). */
    isMuted(): boolean {
        return this.effectiveMasterGain() <= 0.001;
    }

    /** Shared audio context and SFX bus for lazy-loaded hero voice clips. */
    getVoiceBus(): { ctx: AudioContext; destination: AudioNode } | null {
        const ctx = this.ensureContext();
        if (!ctx || !this.sfxBus) return null;
        return { ctx, destination: this.sfxBus };
    }

    syncSettings(settings: AudioSettingsSnapshot | null | undefined): void {
        if (!settings) return;
        if (typeof settings.haptics === "boolean") {
            setHapticsEnabled(settings.haptics);
        }
        if (typeof settings.mute_all === "boolean") {
            this.muteAll = settings.mute_all;
        }
        if (settings.sfx_volume != null && Number.isFinite(Number(settings.sfx_volume))) {
            this.sfxVolume = clamp(Number(settings.sfx_volume), 0, 1);
        }
        if (settings.music_volume != null && Number.isFinite(Number(settings.music_volume))) {
            this.musicVolume = clamp(Number(settings.music_volume), 0, 1);
        }
        this.applyBusGains();
    }

    syncPortalMute(): void {
        this.applyBusGains();
    }

    setTabHidden(hidden: boolean): void {
        this.tabHidden = hidden;
        setPrewarmPaused(hidden);
        if (hidden) {
            this.gate.reset();
            if (this.cleanupTimer != null) {
                clearTimeout(this.cleanupTimer);
                this.cleanupTimer = null;
            }
            this.sweepCleanups(true);
        }
        this.applyBusGains();
    }

    private enqueueCleanup(atMs: number, nodes: AudioNode[]): void {
        this.pendingCleanups.push({ atMs, nodes });
        this.scheduleCleanupSweep();
    }

    private scheduleCleanupSweep(): void {
        if (this.cleanupTimer != null || this.pendingCleanups.length === 0) return;
        this.cleanupTimer = setTimeout(() => {
            this.cleanupTimer = null;
            this.sweepCleanups(false);
        }, 250);
    }

    private sweepCleanups(forceAll: boolean): void {
        const nowMs = typeof performance !== "undefined" ? performance.now() : Date.now();
        let write = 0;
        for (let i = 0; i < this.pendingCleanups.length; i++) {
            const item = this.pendingCleanups[i];
            if (forceAll || item.atMs <= nowMs) {
                for (let j = 0; j < item.nodes.length; j++) {
                    try {
                        item.nodes[j].disconnect();
                    } catch {
                        /* already disconnected */
                    }
                }
            } else {
                this.pendingCleanups[write++] = item;
            }
        }
        this.pendingCleanups.length = write;
        if (this.pendingCleanups.length > 0) {
            this.scheduleCleanupSweep();
        }
    }

    private applyBusGains(): void {
        if (!this.ctx || !this.masterGain) return;
        const now = this.ctx.currentTime;
        const ramp = 0.025;
        this.masterGain.gain.setTargetAtTime(this.effectiveMasterGain(), now, ramp);
        if (this.sfxBus) {
            this.sfxBus.gain.setTargetAtTime(this.sfxVolume, now, ramp);
        }
        if (this.criticalBus) {
            this.criticalBus.gain.setTargetAtTime(this.sfxVolume, now, ramp);
        }
        if (this.uiBus) {
            this.uiBus.gain.setTargetAtTime(this.sfxVolume, now, ramp);
        }
        if (this.musicBus) {
            this.musicBus.gain.setTargetAtTime(this.musicVolume, now, ramp);
        }
        if (this.arenaReturn) {
            this.arenaReturn.gain.setTargetAtTime(this.sfxVolume * 0.3, now, ramp);
        }
        if (this.casinoReturn) {
            this.casinoReturn.gain.setTargetAtTime(this.sfxVolume * 0.28, now, ramp);
        }
    }

    /**
     * Subtle temporary ducking of `sfxBus` on critical battlefield moments (nukes, betrayal,
     * victory/defeat) so high-drama cues cut cleanly through active combat without muting them.
     */
    private triggerCriticalDuck(now: number): void {
        if (!this.sfxBus || this.sfxVolume <= 0.001) return;
        const target = this.sfxVolume;
        const g = this.sfxBus.gain;
        // Avoid abrupt step pops from cancelScheduledValues + setValueAtTime when two critical cues overlap.
        if (typeof g.cancelAndHoldAtTime === "function") {
            g.cancelAndHoldAtTime(now);
        } else {
            g.cancelScheduledValues(now);
        }
        g.setTargetAtTime(target * 0.68, now, 0.018);
        g.setTargetAtTime(target, now + 0.09, 0.14);
    }

    /**
     * Zero-copy batch consumer called once per frame by Rust WASM (`SOW_sfxFlush`).
     * Reads `AUDIO_EVENT_STRIDE = 6` floats per cue: `[cueId, subtype, pan, gain, intensity, seed]`.
     */
    flushWasmBatch(batch: Float32Array): void {
        playHapticBatch(batch);
        if (this.tabHidden || this.muteAll || this.sfxVolume <= 0.001 || this.isPortalMuted()) {
            return;
        }
        const len = batch.length;
        if (len < AUDIO_EVENT_STRIDE) return;

        const ctx = this.ensureContext();
        if (!ctx || ctx.state !== "running") return;
        if (!this.battlePrewarmRequested) this.primeBattleAudio();

        const nowMs = typeof performance !== "undefined" ? performance.now() : Date.now();
        for (const priority of PLAYBACK_ORDER) {
            for (let i = 0; i + AUDIO_EVENT_STRIDE <= len; i += AUDIO_EVENT_STRIDE) {
                const cueId = Math.round(batch[i]) as AudioCueId;
                const def = CUE_REGISTRY[cueId];
                if (!def || (len > AUDIO_EVENT_STRIDE && def.priority !== priority)) continue;

                this.renderTrigger(
                    def,
                    {
                        cue: cueId,
                        subtype: batch[i + 1],
                        pan: batch[i + 2],
                        gain: batch[i + 3],
                        intensity: batch[i + 4],
                        seed: batch[i + 5] >>> 0,
                    },
                    nowMs,
                );
            }
            if (len === AUDIO_EVENT_STRIDE) break;
        }
    }

    /** Direct entry point for GUI/HUD/Menu micro-interactions in TypeScript. */
    playUi(cue: AudioCueId, subtype = 0, intensity = 0.5, pan = 0): void {
        playHaptic(cue, subtype, intensity);
        if (this.tabHidden || this.muteAll || this.sfxVolume <= 0.001 || this.isPortalMuted()) {
            return;
        }
        const def = CUE_REGISTRY[cue];
        if (!def) return;

        const ctx = this.ensureContext();
        if (!ctx) return;
        if (ctx.state === "suspended") {
            void ctx.resume().catch(() => {});
        }

        this.uiSeedCounter = (this.uiSeedCounter + 0x9e3779b9) >>> 0;
        const nowMs = typeof performance !== "undefined" ? performance.now() : Date.now();
        this.renderTrigger(
            def,
            {
                cue,
                subtype,
                pan,
                gain: 1.0,
                intensity,
                seed: this.uiSeedCounter,
            },
            nowMs,
        );
    }

    /**
     * Studio audition hook used by local tools (`./sow m` Sound Studio).
     * Triggers any cue with full control over subtype, spatial pan, distance gain,
     * intensity, seed, and optional cooldown bypass. Returns estimated duration (sec),
     * or `0` when suppressed (e.g. muted or blocked by cooldown gate).
     */
    audition(trigger: CueTrigger, options?: { bypassCooldown?: boolean }): number {
        if (this.tabHidden || this.muteAll || this.sfxVolume <= 0.001 || this.isPortalMuted()) {
            return 0;
        }
        const def = CUE_REGISTRY[trigger.cue];
        if (!def) return 0;

        const ctx = this.ensureContext();
        if (!ctx) return 0;
        if (ctx.state === "suspended") {
            void ctx.resume().catch(() => {});
        }

        const nowMs = typeof performance !== "undefined" ? performance.now() : Date.now();
        return this.renderTrigger(def, trigger, nowMs, Boolean(options?.bypassCooldown ?? true));
    }

    /**
     * Taps the post-EQ, post-limiter `masterGain` into an external
     * read-only monitor node (such as an `AnalyserNode` in Sound Studio).
     */
    connectMonitor(node: AudioNode): boolean {
        const ctx = this.ensureContext();
        if (!ctx || !this.masterGain) return false;
        if (!this.monitorNodes.has(node)) {
            this.masterGain.connect(node);
            this.monitorNodes.add(node);
        }
        return true;
    }

    private renderTrigger(
        def: CueDefinition,
        trigger: CueTrigger,
        nowMs: number,
        bypassGate = false,
    ): number {
        if (!this.ctx || !this.bank || !this.sfxBus || !this.criticalBus || !this.uiBus) return 0;
        if (!bypassGate && !this.gate.admit(trigger.cue, def, nowMs, this.isMobile ? 0.5 : 1)) return 0;

        const ctx = this.ctx;
        const bank = this.bank;
        // Never pile up voices while interrupted or suspended (they burst simultaneously on resume).
        const ctxState = ctx.state as string;
        if (ctxState !== "running") return 0;
        const lookahead = this.isAndroid ? 0.036 : this.isIOS ? 0.022 : this.isMobile ? 0.02 : 0.012;
        const now = ctx.currentTime + lookahead;
        const perspective = computePerspective(trigger.pan, trigger.gain, def.spatial);
        const arenaConvolver = this.arenaConvolver;
        const casinoConvolver = this.casinoConvolver;
        const targetBus = def.category === "ui" ? this.uiBus
            : def.priority === "critical" ? this.criticalBus : this.sfxBus;

        // Per-voice output chain: [voiceGain] -> (optional airLPF -> StereoPanner) -> targetBus
        const cleanupNodes: AudioNode[] = [];
        const voiceGain = ctx.createGain();
        voiceGain.gain.setValueAtTime(clamp(def.gain * perspective.dryGain, 0.001, 1.3), now);
        cleanupNodes.push(voiceGain);

        let tail: AudioNode = voiceGain;
        if (def.spatial) {
            if (perspective.airCutoffHz < 15000) {
                const airFilter = ctx.createBiquadFilter();
                airFilter.type = "lowpass";
                airFilter.frequency.setValueAtTime(perspective.airCutoffHz, now);
                airFilter.Q.setValueAtTime(0.65, now);
                tail.connect(airFilter);
                tail = airFilter;
                cleanupNodes.push(airFilter);
            }
            if (typeof ctx.createStereoPanner === "function") {
                const panner = ctx.createStereoPanner();
                panner.pan.setValueAtTime(perspective.pan, now);
                tail.connect(panner);
                tail = panner;
                cleanupNodes.push(panner);
            }
        }
        tail.connect(targetBus);

        if (def.priority === "critical" && def.category !== "ui") {
            this.triggerCriticalDuck(now);
        }

        let maxDurationSec = 0.08;
        const spatialWidthScale = def.spatial ? 0.55 : 1.0;
        let wetGain: GainNode | null = null;
        let shimmerGain: GainNode | null = null;

        const renderCtx: VoiceRenderCtx = {
            ctx,
            now,
            bank,
            rng: createRng(trigger.seed || 1),
            out: voiceGain,
            get wet(): GainNode | null {
                if (!arenaConvolver) return null;
                if (!wetGain) {
                    wetGain = ctx.createGain();
                    const arenaSend = def.spatial
                        ? 0.38 + (1 - perspective.dryGain) * 0.44
                        : 0.48;
                    wetGain.gain.setValueAtTime(clamp(def.gain * arenaSend, 0.05, 0.9), now);
                    wetGain.connect(arenaConvolver);
                    cleanupNodes.push(wetGain);
                }
                return wetGain;
            },
            get shimmer(): GainNode | null {
                if (!casinoConvolver) return null;
                if (!shimmerGain) {
                    shimmerGain = ctx.createGain();
                    const hallSend = def.spatial ? 0.58 * perspective.dryGain : 0.72;
                    shimmerGain.gain.setValueAtTime(clamp(def.gain * hallSend, 0.05, 0.85), now);
                    shimmerGain.connect(casinoConvolver);
                    cleanupNodes.push(shimmerGain);
                }
                return shimmerGain;
            },
            perspective,
            createWarmDrive: () => {
                const shaper = ctx.createWaveShaper();
                shaper.curve = bank.warmCurve;
                shaper.oversample = this.isMobile ? "none" : "2x";
                cleanupNodes.push(shaper);
                return shaper;
            },
            createPanNode: (panOffset: number, dest?: AudioNode) => {
                const target = dest ?? voiceGain;
                if (typeof ctx.createStereoPanner !== "function") return target;
                const p = ctx.createStereoPanner();
                p.pan.setValueAtTime(clamp(panOffset * spatialWidthScale, -0.92, 0.92), now);
                p.connect(target);
                cleanupNodes.push(p);
                return p;
            },
            registerDuration: (seconds: number) => {
                if (seconds > maxDurationSec) maxDurationSec = seconds;
            },
        };

        try {
            def.synth(renderCtx, trigger);
            let stolen = false;
            const steal = () => {
                if (stolen) return;
                stolen = true;
                try {
                    const t = ctx.currentTime;
                    const g = voiceGain.gain;
                    if (typeof g.cancelAndHoldAtTime === "function") {
                        g.cancelAndHoldAtTime(t);
                    } else {
                        g.cancelScheduledValues(t);
                    }
                    g.setTargetAtTime(0.0001, t, 0.004);
                } catch {
                    /* ignore */
                }
                const atMs = (typeof performance !== "undefined" ? performance.now() : Date.now()) + 35;
                this.enqueueCleanup(atMs, cleanupNodes);
            };
            this.gate.record(
                def.category,
                nowMs + Math.ceil(maxDurationSec * 1000),
                def.voiceWeight ?? 1,
                def.priority,
                steal,
                nowMs,
            );
            // Queue per-voice node disconnect on the coalesced 250 ms sweeper so mobile
            // WebKit/Chromium don't keep dead filters/panners spinning on the audio thread.
            const disconnectMs = Math.max(180, Math.ceil((maxDurationSec + lookahead + 0.14) * 1000));
            this.enqueueCleanup(nowMs + disconnectMs, cleanupNodes);
            return maxDurationSec;
        } catch {
            for (let i = 0; i < cleanupNodes.length; i++) {
                try {
                    cleanupNodes[i].disconnect();
                } catch {
                    /* ignore */
                }
            }
            // Never allow an audio error to disturb gameplay or UI loops.
            return 0;
        }
    }
}

export const audioEngine = new AudioEngine();
