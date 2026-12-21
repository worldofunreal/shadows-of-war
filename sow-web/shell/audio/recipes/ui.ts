import { type VoiceRenderCtx } from "../dsp.ts";
import { type CueTrigger } from "../types.ts";
import {
    playUiBattleLaunch,
    playUiCampaignStep,
    playUiCelebrationFanfare,
    playUiCelebrationFly,
    playUiCelebrationImpact,
    playUiClick,
    playUiHeroBrowse,
    playUiHeroEquip,
    playUiHover,
    playUiInfoTab,
    playUiMatchFound,
    playUiModalClose,
    playUiModalOpen,
    playUiPress,
    playUiPurchaseAction,
    playUiPurchaseSuccess,
    playUiRadialClose,
    playUiRadialOpen,
    playUiSliderTick,
    playUiTabSwitch,
    playUiToast,
} from "../ui_fx.ts";

export function synthUiHover(v: VoiceRenderCtx, t: CueTrigger): void {
    playUiHover(v, t.subtype, t.intensity);
}
export function synthUiPress(v: VoiceRenderCtx, t: CueTrigger): void {
    playUiPress(v, t.subtype);
}
export function synthUiClick(v: VoiceRenderCtx, t: CueTrigger): void {
    playUiClick(v, t.subtype);
}
export function synthUiTabSwitch(v: VoiceRenderCtx, t: CueTrigger): void {
    playUiTabSwitch(v, t.subtype);
}
export function synthUiModalOpen(v: VoiceRenderCtx): void {
    playUiModalOpen(v);
}
export function synthUiModalClose(v: VoiceRenderCtx): void {
    playUiModalClose(v);
}
export function synthUiRadialOpen(v: VoiceRenderCtx): void {
    playUiRadialOpen(v);
}
export function synthUiRadialClose(v: VoiceRenderCtx): void {
    playUiRadialClose(v);
}
export function synthUiSliderTick(v: VoiceRenderCtx, t: CueTrigger): void {
    playUiSliderTick(v, t.intensity);
}
export function synthUiToast(v: VoiceRenderCtx, t: CueTrigger): void {
    playUiToast(v, t.subtype);
}
export function synthUiMatchFound(v: VoiceRenderCtx): void {
    playUiMatchFound(v);
}
export function synthUiPurchaseSuccess(v: VoiceRenderCtx): void {
    playUiPurchaseSuccess(v);
}
export function synthUiHeroEquip(v: VoiceRenderCtx): void {
    playUiHeroEquip(v);
}
export function synthUiCampaignStep(v: VoiceRenderCtx): void {
    playUiCampaignStep(v);
}
export function synthUiCelebrationFanfare(v: VoiceRenderCtx): void {
    playUiCelebrationFanfare(v);
}
export function synthUiCelebrationFly(v: VoiceRenderCtx): void {
    playUiCelebrationFly(v);
}
export function synthUiCelebrationImpact(v: VoiceRenderCtx): void {
    playUiCelebrationImpact(v);
}
export function synthUiHeroBrowse(v: VoiceRenderCtx, t: CueTrigger): void {
    playUiHeroBrowse(v, t.subtype, t.intensity);
}
export function synthUiInfoTab(v: VoiceRenderCtx, t: CueTrigger): void {
    playUiInfoTab(v, t.subtype, t.intensity);
}
export function synthUiPurchaseAction(v: VoiceRenderCtx, t: CueTrigger): void {
    playUiPurchaseAction(v, t.subtype);
}
export function synthUiBattleLaunch(v: VoiceRenderCtx, t: CueTrigger): void {
    playUiBattleLaunch(v, t.subtype);
}
