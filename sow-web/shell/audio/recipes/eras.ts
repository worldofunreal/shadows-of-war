import type { VoiceRenderCtx } from "../dsp.ts";
import { playEraAdvance, playEraPerk } from "../era_fx.ts";
import type { CueTrigger } from "../types.ts";

/** `UiEraAdvance` (`subtype` = era `0..7`). */
export function synthUiEraAdvance(v: VoiceRenderCtx, t: CueTrigger): void {
    playEraAdvance(v, t.subtype);
}

/** `UiEraPerk` (`subtype` = `0..24`): the card pick is soft, the landing on the HUD is the seal. */
export function synthUiEraPerk(v: VoiceRenderCtx, t: CueTrigger): void {
    playEraPerk(v, t.subtype, t.intensity >= 0.75);
}
