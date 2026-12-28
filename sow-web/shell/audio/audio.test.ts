import { describe, expect, it } from "bun:test";
import {
    AudioResourceBank,
    computePerspective,
    createRng,
    DORIAN_D,
    PENTATONIC_D,
    vary,
} from "./dsp.ts";
import { VoiceBudgetGate } from "./engine.ts";
import { CATEGORY_VOICE_BUDGET, CUE_REGISTRY, MAX_TOTAL_VOICES, MAX_VOICE_LOAD } from "./registry.ts";
import {
    createStereoPair,
    renderCalibratedNoiseBand,
    renderGaborAtom,
    RESYNTH_SR,
} from "./resynth_kit.ts";
import { AUDIO_EVENT_STRIDE, AudioCue, type AudioCueId } from "./types.ts";

describe("Procedural Audio Registry & Protocol", () => {
    it("leaves HeroAbility throttling to the per-owner Rust gate", () => {
        expect(AudioCue.HeroAbility).toBe(36);
        const gate = new VoiceBudgetGate();
        const definition = CUE_REGISTRY[AudioCue.HeroAbility];
        expect(definition.cooldownMs).toBe(0);
        expect(gate.admit(AudioCue.HeroAbility, definition, 1000)).toBe(true);
        gate.record(definition.category, 1000);
        expect(gate.admit(AudioCue.HeroAbility, definition, 1050)).toBe(true);
    });

    it("registers every numeric AudioCue ID contiguously from 0..N-1", () => {
        const ids = Object.values(AudioCue).sort((a, b) => a - b);
        expect(ids.length).toBeGreaterThanOrEqual(45);
        for (let i = 0; i < ids.length; i++) {
            expect(ids[i]).toBe(i);
            const def = CUE_REGISTRY[ids[i] as AudioCueId];
            expect(def).toBeDefined();
            expect(typeof def.synth).toBe("function");
            expect(def.gain).toBeGreaterThan(0);
            expect(def.gain).toBeLessThanOrEqual(1);
            expect(def.cooldownMs).toBeGreaterThanOrEqual(0);
        }
        expect(AUDIO_EVENT_STRIDE).toBe(6);
    });

    it("keeps D-Pentatonic and D-Dorian tuning tables strictly ascending", () => {
        for (let i = 1; i < PENTATONIC_D.length; i++) {
            expect(PENTATONIC_D[i]).toBeGreaterThan(PENTATONIC_D[i - 1]);
        }
        for (let i = 1; i < DORIAN_D.length; i++) {
            expect(DORIAN_D[i]).toBeGreaterThan(DORIAN_D[i - 1]);
        }
    });
});

describe("Deterministic RNG & Acoustic Perspective", () => {
    it("produces deterministic variation within bounded spread", () => {
        const a = createRng(123456);
        const b = createRng(123456);
        for (let i = 0; i < 20; i++) {
            const va = vary(a, 440, 0.08);
            const vb = vary(b, 440, 0.08);
            expect(va).toBe(vb);
            expect(va).toBeGreaterThanOrEqual(440 * 0.92);
            expect(va).toBeLessThanOrEqual(440 * 1.08);
        }
    });

    it("rolls off high frequencies and increases reverb send with distance", () => {
        const close = computePerspective(0.3, 1.0, true);
        const far = computePerspective(-0.95, 0.15, true);
        expect(close.airCutoffHz).toBeGreaterThan(far.airCutoffHz);
        expect(far.reverbSend).toBeGreaterThan(close.reverbSend);
        expect(far.attackSoften).toBeGreaterThan(close.attackSoften);
        expect(far.pan).toBeGreaterThanOrEqual(-0.88);
        expect(close.pan).toBeLessThanOrEqual(0.88);
    });
});

describe("VoiceBudgetGate", () => {
    it("enforces per-cue cooldowns and lets critical cues bypass soft background limits", () => {
        const gate = new VoiceBudgetGate();
        const expand = CUE_REGISTRY[AudioCue.LandExpand];
        const nuke = CUE_REGISTRY[AudioCue.NukeImpact];

        // First expand passes, immediate repeat within cooldown is rejected
        expect(gate.admit(AudioCue.LandExpand, expand, 1000)).toBe(true);
        gate.record(expand.category, 1400);
        expect(gate.admit(AudioCue.LandExpand, expand, 1050)).toBe(false);
        expect(gate.admit(AudioCue.LandExpand, expand, 1350)).toBe(true);

        // Fill up global voice cap with background voices
        for (let i = 0; i < MAX_TOTAL_VOICES; i++) {
            gate.record("combat", 5000);
        }
        expect(gate.admit(AudioCue.LandCombat, CUE_REGISTRY[AudioCue.LandCombat], 2000)).toBe(false);
        // Critical nuke still breaks through
        expect(gate.admit(AudioCue.NukeImpact, nuke, 2000)).toBe(true);
        // After voices expire, budget recovers cleanly
        expect(gate.count(6000)).toBe(0);
        expect(CATEGORY_VOICE_BUDGET.combat).toBeGreaterThan(0);
    });

    it("steals the oldest lowest-priority voice and enforces hard caps on critical storms", () => {
        const gate = new VoiceBudgetGate();
        const nuke = CUE_REGISTRY[AudioCue.NukeImpact];
        const stolen: string[] = [];

        // Fill cap with mixed background and normal voices; oldest background must be stolen first.
        gate.record("combat", 5000, 1, "normal", () => stolen.push("normal-old"), 100);
        gate.record("combat", 5000, 1, "background", () => stolen.push("bg-new"), 300);
        gate.record("combat", 5000, 1, "background", () => stolen.push("bg-old"), 200);
        while (gate.count(1000) < MAX_TOTAL_VOICES + 2) {
            gate.record("combat", 5000, 1, "foreground", () => stolen.push("fg"), 400);
        }

        // Critical nuke hits hard totalLimit (MAX_TOTAL_VOICES + 2) and steals oldest lowest-priority voice.
        expect(gate.admit(AudioCue.NukeImpact, nuke, 1000)).toBe(true);
        expect(stolen).toEqual(["bg-old"]);
        gate.record("nuke", 5000, nuke.voiceWeight ?? 1, "critical", () => stolen.push("nuke-1"), 1000);
        expect(gate.count(1000)).toBe(MAX_TOTAL_VOICES + 2);

        // Critical storm with extreme voice weight cannot exceed hard loadLimit after 3 steals.
        gate.reset();
        const heavyLimit = MAX_VOICE_LOAD + 6;
        for (let i = 0; i < 4; i++) {
            gate.record("nuke", 5000, Math.ceil(heavyLimit / 4) + 2, "critical", () => stolen.push(`heavy-${i}`), 100 + i);
        }
        expect(gate.admit(AudioCue.NukeImpact, nuke, 2000)).toBe(true);
        expect(gate.count(2000)).toBeLessThanOrEqual(4);
    });
});

describe("Optimized Resynthesis Primitives", () => {
    it("matches Math.cos Hann window within 1e-4 up to 15,000 samples", () => {
        const len = 15000;
        const pair = createStereoPair(len);
        const hz = 440;
        renderGaborAtom(pair, [0, len, hz, 100000, 50000, 0, 0]);
        const tau = Math.PI * 2;
        const w = (tau * hz) / RESYNTH_SR;
        const step = tau / (len - 1);
        let maxErrL = 0;
        let maxErrR = 0;
        for (let i = 0; i < len; i++) {
            const env = 0.5 * (1 - Math.cos(step * i));
            const refL = env * Math.cos(w * i);
            const refR = env * 0.5 * Math.cos(w * i);
            maxErrL = Math.max(maxErrL, Math.abs(pair.left[i] - refL));
            maxErrR = Math.max(maxErrR, Math.abs(pair.right[i] - refR));
        }
        expect(maxErrL).toBeLessThan(1e-4);
        expect(maxErrR).toBeLessThan(1e-4);
    });

    it("renders finite non-silent stereo output for calibrated noise bands", () => {
        const hop = 192;
        const qL = [40, 120, 220, 180, 90, 20];
        const qR = [35, 110, 210, 175, 80, 15];
        const len = qL.length * hop;
        const smooth = createStereoPair(len);
        const raw = createStereoPair(len);
        renderCalibratedNoiseBand(smooth, len, hop, [800, 300, 12000, 100, 40, 0, qL, qR], 42, 0.04);
        renderCalibratedNoiseBand(raw, len, hop, [800, 300, 12000, 100, 40, 0, qL, qR], 42, 1);
        for (const pair of [smooth, raw]) {
            let energy = 0;
            for (let i = 0; i < len; i++) {
                expect(Number.isFinite(pair.left[i])).toBe(true);
                expect(Number.isFinite(pair.right[i])).toBe(true);
                energy += pair.left[i] * pair.left[i] + pair.right[i] * pair.right[i];
            }
            expect(energy).toBeGreaterThan(0);
        }
    });
});

describe("AudioResourceBank Seamless Loops & Transient Starts", () => {
    it("keeps filtered looping textures seamless and timpani/anvil starting cleanly at zero", () => {
        const mockCtx = {
            sampleRate: 48000,
            createBuffer(ch: number, len: number, sr: number) {
                const data = Array.from({ length: ch }, () => new Float32Array(len));
                return {
                    numberOfChannels: ch,
                    length: len,
                    sampleRate: sr,
                    duration: len / sr,
                    getChannelData(c: number) {
                        return data[c];
                    },
                };
            },
            createPeriodicWave() {
                return {};
            },
        } as unknown as AudioContext;

        const bank = new AudioResourceBank(mockCtx, { reverbs: false });
        for (const buf of [
            bank.pinkNoise,
            bank.brownNoise,
            bank.explosionCrackle,
            bank.waterSplash,
            bank.parchmentWhoosh,
        ]) {
            for (let c = 0; c < buf.numberOfChannels; c++) {
                const ch = buf.getChannelData(c);
                const wrap = Math.abs(ch[0] - ch[ch.length - 1]);
                let sumAdj = 0;
                for (let i = 1; i < ch.length; i++) {
                    sumAdj += Math.abs(ch[i] - ch[i - 1]);
                }
                const meanAdj = sumAdj / (ch.length - 1);
                // Seamless fold connects consecutive original samples: wrap delta stays near normal sample-to-sample delta.
                expect(wrap).toBeLessThan(meanAdj * 2.0);
                expect(wrap).toBeLessThan(0.2);
            }
        }
        for (const buf of [...bank.timpaniHit, bank.anvilStrike]) {
            expect(Math.abs(buf.getChannelData(0)[0])).toBeLessThan(0.01);
        }
    });
});
