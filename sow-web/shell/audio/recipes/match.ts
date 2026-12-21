import { type VoiceRenderCtx } from "../dsp.ts";
import { playDefeat, playVictory } from "../death.ts";
import { type CueTrigger } from "../types.ts";
import { playActionError, playMatchPhaseStart } from "../world_fx.ts";

export function synthMatchPhaseStart(v: VoiceRenderCtx, t: CueTrigger): void {
    playMatchPhaseStart(v, Math.round(t.subtype));
}
export function synthActionError(v: VoiceRenderCtx): void {
    playActionError(v);
}
export function synthVictory(v: VoiceRenderCtx, t: CueTrigger): void {
    const style = t.subtype >= 1 && t.subtype <= 3 ? t.subtype : 1 + Math.floor(v.rng() * 3);
    playVictory(v, style, 0.92);
}
export function synthDefeat(v: VoiceRenderCtx, t: CueTrigger): void {
    playDefeat(v, Math.round(t.subtype), 0.92);
}
