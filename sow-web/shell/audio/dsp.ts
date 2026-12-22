import { clamp, type SeededRng, type AudioResourceBank } from "./synth_bank.ts";
export { AudioResourceBank, clamp, createRng } from "./synth_bank.ts";

/** Returns `base * (1 + uniform[-spread, +spread])` using `rng`. */
export function vary(rng: SeededRng, base: number, spread: number): number {
    return base * (1 + (rng() * 2 - 1) * spread);
}

/** D Pentatonic scale (D4 → F6) — ascending table for cascades & tactical steps. */
export const PENTATONIC_D: readonly number[] = [
    293.66, 349.23, 392.0, 440.0, 523.25, 587.33, 698.46, 783.99, 880.0, 1046.5, 1174.66, 1396.91,
];

/** D Dorian frequencies (D4 → D6) for diplomatic, heroic, and modal cues. */
export const DORIAN_D: readonly number[] = [
    293.66, 329.63, 349.23, 392.0, 440.0, 493.88, 523.25, 587.33, 659.25, 698.46, 783.99, 880.0, 987.77, 1046.5,
    1174.66,
];

/**
 * Acoustic perspective parameters derived from spatial `pan` and `gain`.
 * Distant events automatically roll off air frequencies and soften their attack.
 */
export interface AcousticPerspective {
    readonly pan: number;
    readonly dryGain: number;
    readonly airCutoffHz: number;
    readonly attackSoften: number;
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
