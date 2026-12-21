import { clamp, play, DORIAN_D, type VoiceRenderCtx } from "../dsp.ts";
import { fold, pod, sprout, trill } from "../instruments.ts";
import {
    UiBattleLaunchSubtype,
    UiHeroBrowseSubtype,
    UiHoverSubtype,
    UiInfoTabSubtype,
    UiPressSubtype,
    UiPurchaseActionSubtype,
    type CueTrigger,
} from "../types.ts";

export function synthUiHover(v: VoiceRenderCtx, t: CueTrigger): void {
    const card = t.subtype === UiHoverSubtype.Card;
    play(v, "pollen", card ? 0.13 : 0.1, {
        rate: card ? 0.94 + 0.38 * t.intensity : t.subtype === UiHoverSubtype.Primary ? 0.86 : 1.04,
        pan: card ? (t.intensity - 0.5) * 0.42 : 0,
        length: 0.075,
    });
}

export function synthUiPress(v: VoiceRenderCtx, t: CueTrigger): void {
    const primary = t.subtype === UiPressSubtype.Primary;
    const soft = t.subtype === UiPressSubtype.Soft;
    pod(v, primary ? 236 : soft ? 192 : 244, primary ? 0.3 : soft ? 0.18 : 0.24, 0, 0.05, 0.058);
}

export function synthUiClick(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === 2) {
        play(v, "inward", 0.22, { rate: 1.35, length: 0.085 });
        pod(v, 198, 0.2, 0.032);
        return;
    }
    const primary = t.subtype === 1;
    const high = v.rng() > 0.5;
    const f = primary ? 408 : high ? 472 : 386;
    const p = high ? -0.1 : 0.1;
    pod(v, f, primary ? 0.36 : 0.3, 0, p, 0.072);
    if (primary) play(v, "spray", 0.11, { at: 0.012, pan: p, length: 0.095 });
}

export function synthUiTabSwitch(v: VoiceRenderCtx, t: CueTrigger): void {
    const back = t.subtype === 2;
    play(v, back ? "fall" : "spray", 0.15, { rate: 1.36, length: 0.11, pan: back ? -0.2 : 0.2 });
    pod(v, back ? 252 : 348, 0.26, 0.018, back ? 0.12 : -0.12, 0.078);
}

export function synthUiModalOpen(v: VoiceRenderCtx): void {
    // Calm, uncluttered two-layer open (no canopy/trill/cicada pile-up).
    pod(v, 286, 0.28, 0, -0.12, 0.095);
    play(v, "spray", 0.14, { at: 0.014, rate: 1.24, length: 0.14, pan: 0.14 });
}

export function synthUiModalClose(v: VoiceRenderCtx): void {
    play(v, "inward", 0.2, { rate: 1.26, length: 0.105, pan: 0.14 });
    play(v, "fall", 0.13, { at: 0.01, rate: 1.44, length: 0.14 });
}

export function synthUiRadialOpen(v: VoiceRenderCtx): void {
    play(v, "spray", 0.17, { pan: -0.14, length: 0.11 });
    pod(v, 316, 0.26, 0.014);
}

export function synthUiRadialClose(v: VoiceRenderCtx): void {
    play(v, "fall", 0.13, { rate: 1.65, length: 0.095 });
    play(v, "inward", 0.19, { rate: 1.28, pan: -0.1, length: 0.09 });
}

export function synthUiSliderTick(v: VoiceRenderCtx, t: CueTrigger): void {
    pod(v, 240 + 240 * t.intensity, 0.22, 0, (t.intensity - 0.5) * 0.34, 0.038);
}

export function synthUiToast(v: VoiceRenderCtx, t: CueTrigger): void {
    const tier = clamp(Math.round(t.subtype), 1, 4);
    pod(v, 268 + tier * 46, 0.25);
    play(v, "pollen", 0.09 + tier * 0.02, { at: 0.02, length: 0.09 });
    if (tier >= 4) trill(v, 1480, 0.09, 0.11);
}

export function synthUiMatchFound(v: VoiceRenderCtx): void {
    play(v, "call", 0.32, { pan: -0.28 });
    play(v, "answer", 0.26, { at: 0.15, pan: 0.28 });
    play(v, "thump", 0.32, { at: 0.26 });
}

export function synthUiPurchaseSuccess(v: VoiceRenderCtx): void {
    sprout(v, 290, 0.26, 0.008, 0.14, 3);
    play(v, "chirp", 0.18, { at: 0.14 });
}

export function synthUiHeroEquip(v: VoiceRenderCtx): void {
    // Clean grounded hero select/equip (no cicada buzz or loud rising reed).
    play(v, "thump", 0.3, { length: 0.24 });
    play(v, "spray", 0.14, { at: 0.022, rate: 1.18, length: 0.13 });
}

export function synthUiCampaignStep(v: VoiceRenderCtx): void {
    // Subtle tutorial cue: soft tactile tap + whisper pollen.
    pod(v, 308, 0.24, 0, 0, 0.072);
    play(v, "pollen", 0.09, { at: 0.022, rate: 1.15, length: 0.08 });
}

export function synthUiCelebrationFanfare(v: VoiceRenderCtx): void {
    play(v, "root", 0.34, { length: 0.56 });
    sprout(v, 250, 0.24, 0.014, 0.28, 4);
    play(v, "chirp", 0.19, { at: 0.28, pan: 0.18 });
}

export function synthUiCelebrationFly(v: VoiceRenderCtx): void {
    play(v, "inward", 0.17, { rate: 1.38, length: 0.09 });
    play(v, "spray", 0.14, { at: 0.038, pan: 0.2, length: 0.1 });
}

export function synthUiCelebrationImpact(v: VoiceRenderCtx): void {
    pod(v, 504, 0.28, 0, 0, 0.07);
    play(v, "pollen", 0.14, { at: 0.01, length: 0.08 });
}

export function synthUiHeroBrowse(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === UiHeroBrowseSubtype.Locked) return fold(v, 0.22, 1.32);
    if (t.subtype === UiHeroBrowseSubtype.Random) {
        play(v, "spray", 0.18, { pan: -0.16, length: 0.13 });
        pod(v, 415, 0.22, 0.035, 0.12, 0.068);
        return;
    }
    const slot = clamp(t.intensity, 0, 1);
    pod(v, DORIAN_D[Math.round(6 * slot)], 0.25, 0, (slot - 0.5) * 0.42, 0.078);
}

export function synthUiInfoTab(v: VoiceRenderCtx, t: CueTrigger): void {
    const level = clamp(t.intensity, 0, 1);
    if (t.subtype === UiInfoTabSubtype.Switch) {
        pod(v, level >= 0.5 ? 412 : 284, 0.24, 0, 0, 0.062);
    } else if (t.subtype === UiInfoTabSubtype.Chip) {
        pod(v, 352 + 115 * level, 0.23, 0, 0, 0.056);
    } else {
        play(v, "spray", 0.14, { pan: (level - 0.5) * 0.46, rate: 1.4, length: 0.095 });
        pod(v, 282 + 80 * level, 0.24, 0.024, 0, 0.07);
    }
}

export function synthUiPurchaseAction(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === UiPurchaseActionSubtype.Denied) return fold(v, 0.28, 0.94);
    if (t.subtype === UiPurchaseActionSubtype.Confirm) {
        pod(v, 352, 0.3, 0, 0, 0.075);
        pod(v, 528, 0.22, 0.06, 0.14, 0.085);
    } else {
        play(v, "spray", 0.17, { length: 0.12 });
        pod(v, 330, 0.24, 0.018);
    }
}

export function synthUiBattleLaunch(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === UiBattleLaunchSubtype.TactileStep) {
        pod(v, 392, 0.24, 0, 0, 0.062);
    } else if (t.subtype === UiBattleLaunchSubtype.Submenu) {
        play(v, "spray", 0.15, { length: 0.13 });
        pod(v, 332, 0.26, 0.025);
    } else {
        // Confident launch without the 7-layer wall of sound.
        play(v, "root", 0.52, { length: 0.62 });
        play(v, "rise", 0.38, { at: 0.01, length: 0.42 });
        play(v, "thump", 0.28, { at: 0.42, rate: 1.28, length: 0.2 });
    }
}
