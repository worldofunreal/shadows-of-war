import { type VoiceRenderCtx } from "../dsp.ts";
import { addFoleyTap, createPcmPlayer, createStereo, finalizePcm } from "../modal_kit.ts";
import { ERA_PERK_KEYS, type CueTrigger } from "../types.ts";
import { getEraAdvanceBuffer, playStereoBuffer } from "../umbral.ts";

/**
 * Era transitions anchored on Umbral with smooth 45 ms fade-in and gentle headroom.
 * Policies use a calm dry stone/wood seal tap (zero loud ringing tones).
 */
export function synthUiEraAdvance(v: VoiceRenderCtx, t: CueTrigger): void {
    const buffer = getEraAdvanceBuffer(v.ctx, Math.round(t.subtype));
    playStereoBuffer(v, buffer, 0.46);
}

const playPerkSeal = createPcmPlayer((k) => {
    const [slot, imp] = k.split(":").map(Number);
    const impact = imp === 1;
    const { left, right, length } = createStereo(impact ? 0.16 : 0.1);
    const hz = 165 + (slot % 5) * 14;
    addFoleyTap(left, right, length, hz, impact ? 0.4 : 0.28, impact ? 0.36 : 0.28, 0, 0, 8801 + slot);
    if (impact) {
        addFoleyTap(left, right, length, hz * 1.32, 0.48, 0.22, 0.06, 0.048, 8831 + slot);
    }
    return finalizePcm(left, right, impact ? 0.28 : 0.2, 0.03);
});

export function synthUiEraPerk(v: VoiceRenderCtx, t: CueTrigger): void {
    const slot = Math.max(0, Math.min(ERA_PERK_KEYS.length - 1, Math.round(t.subtype)));
    const impact = t.intensity >= 0.75;
    playPerkSeal(v, `${slot}:${impact ? 1 : 0}`, impact ? 0.65 : 0.56);
}
