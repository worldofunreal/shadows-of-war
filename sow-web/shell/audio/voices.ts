/**
 * Lazy-Loaded Hero Voice Barks Player (ElevenLabs Opus clips).
 *
 * Design guarantees (see `docs/hero-voices.md`):
 *   - 0 KB fetched at boot / Jest startup (`manifest.json` loads on first hero interaction).
 *   - 0 bytes fetched while audio is muted.
 *   - Hero Select plays `select.opus` first (~8 KB), then quietly preloads that hero's 16 clips.
 *   - In-match voice playback uses strict audience gating + polyphony 1 (60 ms fade-out preemption)
 *     + bounded LRU AudioBuffer cache (max 14 heroes in RAM).
 *   - Always returns `false` on miss/error so callers fall back immediately to procedural `playEmote`.
 */

import { audioEngine } from "./engine.ts";

export type HeroVoiceEmote = "greet" | "threat" | "celebrate" | "help" | "annoyed" | "death" | "select";

export interface HeroVoiceManifest {
    version: number;
    codec: string;
    archetypes: Record<string, { clips: Record<string, string> }>;
    heroes: Record<string, { lang?: string; fallback?: string | null; clips: Record<string, string> }>;
}

export interface PlayVoiceOptions {
    /** Emote variant index (`0..2`). Ignored for `select` and `death`. */
    variant?: number;
    /** Local player's own hero (highest priority). */
    isLocalPlayer?: boolean;
    /** Emote is aimed directly at the local player (`directed_to === my_player_id`). */
    directedToMe?: boolean;
    /** Player explicitly clicked/opened radial/campaign beat with this speaker. */
    isDirectInteraction?: boolean;
    /** Optional per-speaker cooldown override in milliseconds. */
    cooldownMs?: number;
}

const DEFAULT_BASE_URL = "/assets/audio/voices/";
const MAX_CACHED_HEROES = 14;
const PREEMPT_FADE_SECS = 0.06;
const RIVAL_COOLDOWN_MS = 9_000;
const LOCAL_COOLDOWN_MS = 850;

class HeroVoiceManager {
    private baseUrl = DEFAULT_BASE_URL;
    private manifest: HeroVoiceManifest | null = null;
    private manifestPromise: Promise<HeroVoiceManifest | null> | null = null;
    private readonly bufferCache = new Map<string, AudioBuffer>();
    private readonly heroOrder: string[] = [];
    private readonly inFlight = new Map<string, Promise<AudioBuffer | null>>();
    private readonly lastSpokenMs = new Map<string, number>();

    private activeSource: AudioBufferSourceNode | null = null;
    private activeGain: GainNode | null = null;
    private activePriority = 0;
    private activeEndsAtMs = 0;

    setBaseUrl(url: string): void {
        this.baseUrl = url.endsWith("/") ? url : `${url}/`;
    }

    private isMuted(): boolean {
        return audioEngine.isMuted();
    }

    private async ensureManifest(): Promise<HeroVoiceManifest | null> {
        if (this.isMuted()) return null;
        if (this.manifest) return this.manifest;
        if (this.manifestPromise) return this.manifestPromise;
        if (typeof fetch !== "function") return null;

        this.manifestPromise = fetch(`${this.baseUrl}manifest.json`, { cache: "no-cache" })
            .then((res) => (res.ok ? (res.json() as Promise<HeroVoiceManifest>) : null))
            .then((data) => {
                if (data && data.version === 1) {
                    this.manifest = data;
                    return data;
                }
                return null;
            })
            .catch(() => null)
            .finally(() => {
                if (!this.manifest) this.manifestPromise = null;
            });
        return this.manifestPromise;
    }

    private resolveClip(heroId: string, clipKey: string): { cacheHero: string; relPath: string } | null {
        const m = this.manifest;
        if (!m) return null;
        const hero = m.heroes[heroId];
        if (hero?.clips[clipKey]) {
            return { cacheHero: heroId, relPath: hero.clips[clipKey] };
        }
        const fallbackId = hero?.fallback;
        if (fallbackId && m.archetypes[fallbackId]?.clips[clipKey]) {
            return { cacheHero: `_arch:${fallbackId}`, relPath: m.archetypes[fallbackId].clips[clipKey] };
        }
        return null;
    }

    private touchHeroLru(cacheHero: string): void {
        const idx = this.heroOrder.indexOf(cacheHero);
        if (idx >= 0) this.heroOrder.splice(idx, 1);
        this.heroOrder.push(cacheHero);
        while (this.heroOrder.length > MAX_CACHED_HEROES) {
            const evicted = this.heroOrder.shift();
            if (!evicted) break;
            const prefix = `${evicted}::`;
            for (const key of Array.from(this.bufferCache.keys())) {
                if (key.startsWith(prefix)) this.bufferCache.delete(key);
            }
        }
    }

    private async fetchBuffer(cacheHero: string, clipKey: string, relPath: string): Promise<AudioBuffer | null> {
        if (this.isMuted()) return null;
        const cacheKey = `${cacheHero}::${clipKey}`;
        const cached = this.bufferCache.get(cacheKey);
        if (cached) {
            this.touchHeroLru(cacheHero);
            return cached;
        }
        const existing = this.inFlight.get(cacheKey);
        if (existing) return existing;

        const bus = audioEngine.getVoiceBus();
        if (!bus || typeof fetch !== "function") return null;

        const promise = fetch(`${this.baseUrl}${relPath}`, { cache: "force-cache" })
            .then((res) => (res.ok ? res.arrayBuffer() : null))
            .then((raw) => (raw ? bus.ctx.decodeAudioData(raw.slice(0)) : null))
            .then((decoded) => {
                if (decoded) {
                    this.bufferCache.set(cacheKey, decoded);
                    this.touchHeroLru(cacheHero);
                }
                return decoded;
            })
            .catch(() => null)
            .finally(() => {
                this.inFlight.delete(cacheKey);
            });
        this.inFlight.set(cacheKey, promise);
        return promise;
    }

    private playBuffer(buffer: AudioBuffer, priority: number): boolean {
        if (this.isMuted()) return false;
        const bus = audioEngine.getVoiceBus();
        if (!bus) return false;
        const nowMs = performance.now();
        if (this.activeSource && nowMs < this.activeEndsAtMs && priority < this.activePriority) {
            return false;
        }
        // Preempt active voice with a quick 60 ms fade-out (polyphony = 1).
        if (this.activeSource && this.activeGain) {
            const t = bus.ctx.currentTime;
            try {
                this.activeGain.gain.cancelScheduledValues(t);
                this.activeGain.gain.setValueAtTime(this.activeGain.gain.value, t);
                this.activeGain.gain.linearRampToValueAtTime(0, t + PREEMPT_FADE_SECS);
                this.activeSource.stop(t + PREEMPT_FADE_SECS + 0.01);
            } catch {
                // Ignore already-stopped nodes.
            }
        }
        const src = bus.ctx.createBufferSource();
        src.buffer = buffer;
        const gain = bus.ctx.createGain();
        gain.gain.value = 1.0;
        src.connect(gain);
        gain.connect(bus.destination);

        this.activeSource = src;
        this.activeGain = gain;
        this.activePriority = priority;
        this.activeEndsAtMs = nowMs + buffer.duration * 1000;
        src.onended = () => {
            if (this.activeSource === src) {
                this.activeSource = null;
                this.activeGain = null;
                this.activePriority = 0;
                this.activeEndsAtMs = 0;
            }
        };
        src.start();
        return true;
    }

    /**
     * Plays a hero's `select` line in Main Menu Hero Selection or campaign mulligan.
     * Fetches `select.opus` first (~8 KB), then quietly preloads the hero's remaining clips.
     */
    async playSelect(heroId: string, preloadRest = true): Promise<boolean> {
        if (!heroId || this.isMuted()) return false;
        const manifest = await this.ensureManifest();
        if (!manifest) return false;
        const resolved = this.resolveClip(heroId, "select");
        if (!resolved) return false;
        const buf = await this.fetchBuffer(resolved.cacheHero, "select", resolved.relPath);
        if (!buf) return false;
        const played = this.playBuffer(buf, 3);
        if (preloadRest) {
            void this.preloadHero(heroId);
        }
        return played;
    }

    /** Preloads all available clips for the player's confirmed hero in the background. */
    async preloadHero(heroId: string): Promise<void> {
        if (!heroId || this.isMuted()) return;
        const manifest = await this.ensureManifest();
        if (!manifest) return;
        const hero = manifest.heroes[heroId];
        const fallbackId = hero?.fallback;
        const clipMap = new Map<string, { cacheHero: string; relPath: string }>();
        if (fallbackId && manifest.archetypes[fallbackId]) {
            for (const [key, rel] of Object.entries(manifest.archetypes[fallbackId].clips)) {
                clipMap.set(key, { cacheHero: `_arch:${fallbackId}`, relPath: rel });
            }
        }
        if (hero) {
            for (const [key, rel] of Object.entries(hero.clips)) {
                clipMap.set(key, { cacheHero: heroId, relPath: rel });
            }
        }
        for (const [clipKey, info] of clipMap) {
            if (this.isMuted()) break;
            void this.fetchBuffer(info.cacheHero, clipKey, info.relPath);
        }
    }

    /**
     * Plays an in-match hero emote voice if cached and allowed by the audience gate.
     * Returns `true` if a real voice clip started; `false` triggers lazy fetch and tells
     * the caller to fall back immediately to procedural `playEmote`.
     */
    playEmote(heroId: string, emote: HeroVoiceEmote, opts: PlayVoiceOptions = {}): boolean {
        if (!heroId || this.isMuted()) return false;
        const isLocal = Boolean(opts.isLocalPlayer);
        const directed = Boolean(opts.directedToMe);
        const direct = Boolean(opts.isDirectInteraction);
        // Audience gate: visual bubbles stay public, background third-party chatter stays silent.
        if (!isLocal && !directed && !direct) return false;

        const nowMs = performance.now();
        const cooldown = opts.cooldownMs ?? (isLocal ? LOCAL_COOLDOWN_MS : RIVAL_COOLDOWN_MS);
        const last = this.lastSpokenMs.get(heroId) ?? 0;
        if (nowMs - last < cooldown) return false;

        if (!this.manifest) {
            void this.ensureManifest();
            return false;
        }
        const clipKey =
            emote === "select" || emote === "death"
                ? emote
                : `${emote}_${Math.max(0, Math.min(2, Math.floor(opts.variant ?? 0)))}`;
        const resolved = this.resolveClip(heroId, clipKey);
        if (!resolved) return false;

        const cacheKey = `${resolved.cacheHero}::${clipKey}`;
        const cached = this.bufferCache.get(cacheKey);
        if (!cached) {
            // Lazy fetch for next interaction; caller plays procedural SFX right now.
            void this.fetchBuffer(resolved.cacheHero, clipKey, resolved.relPath);
            return false;
        }
        const priority = isLocal ? 3 : directed ? 2 : 1;
        const ok = this.playBuffer(cached, priority);
        if (ok) this.lastSpokenMs.set(heroId, nowMs);
        return ok;
    }
}

export const heroVoices = new HeroVoiceManager();
