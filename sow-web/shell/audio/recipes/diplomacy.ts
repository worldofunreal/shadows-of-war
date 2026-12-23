import { type VoiceRenderCtx } from "../dsp.ts";
import { playAlliance } from "../era_fx.ts";
import { type CueTrigger } from "../types.ts";
import {
    playBetrayal,
    playEmote,
    playHeroAbility,
    playResourceTransfer,
} from "../world_fx.ts";

/** `AllianceRequest` — two knocks and an open chord waiting for the answer. */
export function synthAllianceRequest(v: VoiceRenderCtx, _t: CueTrigger): void {
    playAlliance(v, "request");
}

/** `AllianceFormed` — two hands clasping over the same chord, now warm. */
export function synthAllianceFormed(v: VoiceRenderCtx, _t: CueTrigger): void {
    playAlliance(v, "formed");
}

/** `AllianceEnded` — rejected, expired or over: the grip lets go and the chord goes dark. */
export function synthAllianceEnded(v: VoiceRenderCtx, _t: CueTrigger): void {
    playAlliance(v, "ended");
}

/**
 * `Betrayal` — Clean, razor-sharp cinema betrayal cue in a dark D-Phrygian / tritone palette.
 * Avoids muddy stacked brass/choir buzz; uses crisp steel + tight sub-drop + organ/string tension.
 * `subtype`: `0` = `Inflicted` (cold, surgical betrayal by you), `1` = `Victim` (sudden backstab + urgent sting).
 */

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
