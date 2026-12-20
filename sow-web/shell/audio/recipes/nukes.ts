import { play, type VoiceRenderCtx } from "../dsp.ts";
import { pod } from "../instruments.ts";
import { NukeAudioLevel, type CueTrigger } from "../types.ts";

function rate(t: CueTrigger): number {
    switch (t.subtype) {
        case NukeAudioLevel.Hydrogen:
            return 0.74;
        case NukeAudioLevel.MirvCarrier:
            return 0.88;
        case NukeAudioLevel.MirvWarhead:
            return 1.37;
        default:
            return 1;
    }
}
export function synthNukeArmed(v: VoiceRenderCtx, t: CueTrigger): void {
    const pitch = rate(t);
    play(v, "inward", 0.48);
    play(v, "croak", 0.56, { at: 0.077, rate: pitch });
    play(v, "cicada", 0.21, { at: 0.119, rate: pitch });
    if (t.subtype === NukeAudioLevel.MirvCarrier) play(v, "fall", 0.27, { at: 0.156, pan: 0.31 });
}
export function synthNukeLaunch(v: VoiceRenderCtx, t: CueTrigger): void {
    const pitch = rate(t);
    play(v, "rupture", 0.57, { rate: pitch });
    play(v, "root", 0.73, { at: 0.026, rate: pitch });
    play(v, "surf", 0.48, { at: 0.081, rate: pitch * 0.84 });
    play(v, "rise", 0.44, { at: 0.119, rate: pitch });
    play(v, "bloom", 0.31, { at: 0.279, rate: pitch });
}
export function synthMirvSplit(v: VoiceRenderCtx): void {
    play(v, "rupture", 0.47, { rate: 1.42, length: 0.245 });
    play(v, "spray", 0.36, { at: 0.038, pan: -0.73 });
    play(v, "bloom", 0.34, { at: 0.057, pan: 0.71 });
    play(v, "pollen", 0.26, { at: 0.097 });
}
export function synthSamIntercept(v: VoiceRenderCtx): void {
    play(v, "call", 0.41, { rate: 1.54, pan: -0.16 });
    play(v, "rupture", 0.57, { at: 0.067, rate: 1.52, length: 0.266 });
    play(v, "fall", 0.41, { at: 0.076, pan: 0.29 });
    pod(v, 184, 0.48, 0.075);
}
export function synthNukeImpact(v: VoiceRenderCtx, t: CueTrigger): void {
    const pitch = rate(t);
    const gain = 0.76 + 0.24 * t.intensity;
    const split = t.subtype === NukeAudioLevel.MirvWarhead;
    play(v, "inward", 0.33, { rate: 1.6 });
    play(v, "rupture", 0.87 * gain, { at: 0.045, rate: pitch * 0.82 });
    play(v, "sink", 0.91 * gain, { at: 0.05, rate: pitch });
    play(v, "soil", 0.45 * gain, { at: 0.113, pan: 0.28, rate: pitch });
    if (!split) {
        play(v, "surf", 0.39, { at: 0.124, rate: 0.6, pan: -0.26 });
        play(v, "canopy", 0.24, { at: 0.138, rate: pitch * 0.81 });
        play(v, "cicada", 0.18, { at: 0.48, rate: 0.71 });
    }
}
