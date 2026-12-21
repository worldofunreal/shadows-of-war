import { type VoiceRenderCtx } from "../dsp.ts";
import {
    playArsenalQueued,
    playBuildingComplete,
    playBuildingDemolished,
    playBuildingModeEnter,
    playBuildingPlace,
    playBuildingSelect,
    playBuildingUpgrade,
    playBuildingUpgradeProgress,
    playGoldFlow,
} from "../building_fx.ts";
import { type CueTrigger } from "../types.ts";

export function synthBuildingPlace(v: VoiceRenderCtx, t: CueTrigger): void {
    playBuildingPlace(v, Math.round(t.subtype));
}
export function synthBuildingUpgrade(v: VoiceRenderCtx, t: CueTrigger): void {
    playBuildingUpgrade(v, Math.round(t.subtype));
}
export function synthBuildingUpgradeProgress(v: VoiceRenderCtx, t: CueTrigger): void {
    playBuildingUpgradeProgress(v, Math.round(t.subtype));
}
export function synthBuildingComplete(v: VoiceRenderCtx, t: CueTrigger): void {
    playBuildingComplete(v, Math.round(t.subtype));
}
export function synthBuildingSelect(v: VoiceRenderCtx, t: CueTrigger): void {
    playBuildingSelect(v, Math.round(t.subtype));
}
export function synthBuildingModeEnter(v: VoiceRenderCtx, t: CueTrigger): void {
    playBuildingModeEnter(v, Math.round(t.subtype));
}
export function synthArsenalQueued(v: VoiceRenderCtx, t: CueTrigger): void {
    playArsenalQueued(v, Math.round(t.subtype));
}
export function synthBuildingDemolished(v: VoiceRenderCtx, t: CueTrigger): void {
    playBuildingDemolished(v, Math.round(t.subtype), t.intensity);
}
export function synthGoldFlow(v: VoiceRenderCtx, t: CueTrigger): void {
    playGoldFlow(v, Math.round(t.subtype), t.intensity);
}
