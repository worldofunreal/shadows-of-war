import { play, type VoiceRenderCtx } from "./dsp.ts";

/** The lower cavity travels with the attack, the upper one opens on release. */
export function pod(v: VoiceRenderCtx, hz: number, gain: number, at = 0, pan = 0, length?: number): void {
    const low = hz < 330;
    play(v, low ? "pod" : "drop", gain, { at, pan, length, rate: hz / (low ? 238 : 485) });
}

export function trill(v: VoiceRenderCtx, hz: number, gain: number, at = 0, pan = 0): void {
    play(v, "trill", gain, { at, pan, rate: hz / 1730, spread: 0.043 });
}

/** A growing shoot, with the smallest contacts bunched at the base. */
export function sprout(
    v: VoiceRenderCtx,
    hz: number,
    gain: number,
    at: number,
    span: number,
    count: number,
): void {
    for (let i = 0; i < count; i++) {
        const u = i / (count - 1);
        pod(v, hz * 3.15 ** u, gain * (1 - 0.24 * u), at + span * u ** 1.82, 0.47 * Math.sin(i * 2.4), 0.115);
    }
}

/** A low, dry inward gesture shared by cancellations and refusals. */
export function fold(v: VoiceRenderCtx, gain: number, rate = 1): void {
    play(v, "inward", gain, { rate });
    play(v, "croak", gain * 0.83, { at: 0.08, rate: 1.24 * rate, length: 0.15 });
}
