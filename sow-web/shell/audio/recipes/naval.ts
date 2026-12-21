import { type VoiceRenderCtx } from "../dsp.ts";
import { type CueTrigger } from "../types.ts";
import {
    playFleetOrder,
    playFleetRecallOrScuttle,
    playNavalImpact,
    playNavalShot,
    playNavalSink,
    playTradeCaptured,
    playTradeDelivered,
    playTransportLanded,
    playTransportLaunch,
    playWarshipSpawned,
} from "../world_fx.ts";

export function synthTransportLaunch(v: VoiceRenderCtx): void {
    playTransportLaunch(v);
}
export function synthTransportLanded(v: VoiceRenderCtx): void {
    playTransportLanded(v);
}
export function synthFleetOrder(v: VoiceRenderCtx, t: CueTrigger): void {
    playFleetOrder(v, Math.round(t.subtype));
}
export function synthFleetRecallOrScuttle(v: VoiceRenderCtx, t: CueTrigger): void {
    playFleetRecallOrScuttle(v, Math.round(t.subtype));
}
export function synthWarshipSpawned(v: VoiceRenderCtx): void {
    playWarshipSpawned(v);
}
export function synthNavalShot(v: VoiceRenderCtx): void {
    playNavalShot(v);
}
export function synthNavalImpact(v: VoiceRenderCtx): void {
    playNavalImpact(v);
}
export function synthNavalSink(v: VoiceRenderCtx): void {
    playNavalSink(v);
}
export function synthTradeDelivered(v: VoiceRenderCtx, t: CueTrigger): void {
    playTradeDelivered(v, Math.round(t.subtype), t.intensity);
}
export function synthTradeCaptured(v: VoiceRenderCtx, t: CueTrigger): void {
    playTradeCaptured(v, Math.round(t.subtype));
}
