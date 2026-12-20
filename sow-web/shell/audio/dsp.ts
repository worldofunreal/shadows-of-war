import { clamp, type SeededRng, type AudioResourceBank } from "./synth_bank.ts";
export { AudioResourceBank, clamp, createRng } from "./synth_bank.ts";

/** Returns `base * (1 + uniform[-spread, +spread])` using `rng`. */
export function vary(rng: SeededRng, base: number, spread: number): number {
    return base * (1 + (rng() * 2 - 1) * spread);
}

/** D Pentatonic scale (D4 → F6) — ascending table for cascades & tactical steps. */
export const PENTATONIC_D: readonly number[] = [
    293.66, // D4
    349.23, // F4
    392.0, // G4
    440.0, // A4
    523.25, // C5
    587.33, // D5
    698.46, // F5
    783.99, // G5
    880.0, // A5
    1046.5, // C6
    1174.66, // D6
    1396.91, // F6
];

/** D Dorian frequencies (D4 → D6) for diplomatic, heroic, and modal cues. */
export const DORIAN_D: readonly number[] = [
    293.66, // D4
    329.63, // E4
    349.23, // F4
    392.0, // G4
    440.0, // A4
    493.88, // B4
    523.25, // C5
    587.33, // D5
    659.25, // E5
    698.46, // F5
    783.99, // G5
    880.0, // A5
    987.77, // B5
    1046.5, // C6
    1174.66, // D6
];

/**
 * Acoustic perspective parameters derived from spatial `pan` and `gain`.
 * Distant events automatically roll off air frequencies and soften their attack.
 */
export interface AcousticPerspective {
    /** Clamped stereo pan in [-0.9, 0.9]. */
    readonly pan: number;
    /** Dry voice loudness scalar in [0.04, 1.0]. */
    readonly dryGain: number;
    /** Air-absorption low-pass cutoff in Hz (2400 Hz far → 16000 Hz close). */
    readonly airCutoffHz: number;
    /** Extra attack softening in seconds (0 close → 0.007 s far). */
    readonly attackSoften: number;
    /** Distance coefficient for diffuse sound (0.08 close → 0.34 far). */
    readonly reverbSend: number;
}

export function computePerspective(pan: number, gain: number, spatial: boolean): AcousticPerspective {
    if (!spatial) {
        return {
            pan: clamp(pan, -0.9, 0.9),
            dryGain: clamp(gain, 0.05, 1.0),
            airCutoffHz: 18500,
            attackSoften: 0,
            reverbSend: 0.1,
        };
    }
    const g = clamp(gain, 0.04, 1.0);
    const proximity = Math.pow(g, 0.72);
    return {
        pan: clamp(pan, -0.88, 0.88),
        dryGain: g,
        airCutoffHz: 2400 + proximity * 13600,
        attackSoften: (1 - proximity) * 0.007,
        reverbSend: 0.08 + (1 - proximity) * 0.26,
    };
}

export interface VoiceRenderCtx {
    readonly ctx: AudioContext;
    readonly now: number;
    readonly bank: AudioResourceBank;
    readonly rng: SeededRng;
    readonly out: AudioNode;
    readonly perspective: AcousticPerspective;
    createPanNode(panOffset: number): AudioNode;
    registerDuration(seconds: number): void;
}

export type Sound = keyof AudioResourceBank["sounds"];

interface Layer {
    /** Time after the trigger, in seconds. */
    at?: number;
    rate?: number;
    pan?: number;
    /** Optional shorter articulation, with a tapered release. */
    length?: number;
    spread?: number;
}

/** Natural source envelopes are already baked. Only taper shortened notes
 * and soften the onset with distance. Track the actual end of the last layer. */
export function play(v: VoiceRenderCtx, sound: Sound, gain: number, layer: Layer = {}): void {
    const { at = 0, pan = 0, spread = 0.022 } = layer;
    const buffer = v.bank.sounds[sound];
    const rate = clamp(vary(v.rng, layer.rate ?? 1, spread), 0.5, 2.3);
    const duration = buffer.duration / rate;
    const length = Math.min(duration, layer.length ?? duration);
    const start = v.now + at;
    const src = v.ctx.createBufferSource();
    src.buffer = buffer;
    src.playbackRate.setValueAtTime(rate, start);
    const env = v.ctx.createGain();
    const attack = v.perspective.attackSoften;
    env.gain.setValueAtTime(attack ? 0 : gain, start);
    if (attack) env.gain.linearRampToValueAtTime(gain, start + attack);
    if (length < duration) {
        env.gain.setValueAtTime(gain, start + length - Math.min(length * 0.38, 0.16));
        env.gain.linearRampToValueAtTime(0, start + length);
    }
    src.connect(env);
    env.connect(Math.abs(pan) > 0.01 ? v.createPanNode(pan) : v.out);
    src.start(start);
    if (length < duration) src.stop(start + length);
    v.registerDuration(at + length);
}
