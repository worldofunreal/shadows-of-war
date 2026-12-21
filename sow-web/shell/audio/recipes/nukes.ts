import { type VoiceRenderCtx } from "../dsp.ts";
import { type CueTrigger } from "../types.ts";
import {
    playMirvSplit,
    playNukeArmed,
    playNukeImpact,
    playNukeLaunch,
    playSamIntercept,
} from "../world_fx.ts";

export function synthNukeArmed(v: VoiceRenderCtx, t: CueTrigger): void {
    playNukeArmed(v, Math.round(t.subtype));
}
export function synthNukeLaunch(v: VoiceRenderCtx, t: CueTrigger): void {
    playNukeLaunch(v, Math.round(t.subtype));
}
export function synthMirvSplit(v: VoiceRenderCtx): void {
    playMirvSplit(v);
}
export function synthSamIntercept(v: VoiceRenderCtx): void {
    playSamIntercept(v);
}
export function synthNukeImpact(v: VoiceRenderCtx, t: CueTrigger): void {
    playNukeImpact(v, Math.round(t.subtype), t.intensity);
}
