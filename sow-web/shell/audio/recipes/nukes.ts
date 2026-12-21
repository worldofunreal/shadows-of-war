import { type VoiceRenderCtx } from "../dsp.ts";
import { type CueTrigger } from "../types.ts";
import {
    playMirvSplit,
    playNukeArmed,
    playNukeImpact,
    playNukeLaunch,
    playSamIntercept,
    playSamLaunch,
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
export function synthSamIntercept(v: VoiceRenderCtx, t: CueTrigger): void {
    playSamIntercept(v, Math.round(t.subtype));
}
export function synthSamLaunch(v: VoiceRenderCtx, t: CueTrigger): void {
    playSamLaunch(v, Math.round(t.subtype));
}
export function synthNukeImpact(v: VoiceRenderCtx, t: CueTrigger): void {
    playNukeImpact(v, Math.round(t.subtype), t.intensity);
}
