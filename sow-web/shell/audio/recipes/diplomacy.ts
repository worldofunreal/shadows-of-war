import { type VoiceRenderCtx } from "../dsp.ts";
import { type CueTrigger } from "../types.ts";
import {
    playAllianceEnded,
    playAllianceFormed,
    playAllianceRequest,
    playBetrayal,
    playEmote,
    playHeroAbility,
    playResourceTransfer,
} from "../world_fx.ts";

export function synthAllianceRequest(v: VoiceRenderCtx): void {
    playAllianceRequest(v);
}
export function synthAllianceFormed(v: VoiceRenderCtx): void {
    playAllianceFormed(v);
}
export function synthAllianceEnded(v: VoiceRenderCtx): void {
    playAllianceEnded(v);
}
export function synthBetrayal(v: VoiceRenderCtx, t: CueTrigger): void {
    playBetrayal(v, Math.round(t.subtype));
}
export function synthResourceTransfer(v: VoiceRenderCtx, t: CueTrigger): void {
    playResourceTransfer(v, Math.round(t.subtype));
}
export function synthHeroAbility(v: VoiceRenderCtx, t: CueTrigger): void {
    playHeroAbility(v, Math.round(t.subtype));
}
export function synthEmote(v: VoiceRenderCtx, t: CueTrigger): void {
    playEmote(v, Math.round(t.subtype));
}
