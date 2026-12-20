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
    play(v, "pollen", card ? 0.24 : 0.19, {
        rate: card ? 0.91 + 0.44 * t.intensity : t.subtype === UiHoverSubtype.Primary ? 0.82 : 1,
        pan: card ? (t.intensity - 0.5) * 0.5 : 0,
    });
}

export function synthUiPress(v: VoiceRenderCtx, t: CueTrigger): void {
    const primary = t.subtype === UiPressSubtype.Primary;
    const soft = t.subtype === UiPressSubtype.Soft;
    pod(v, primary ? 232 : soft ? 187 : 238, primary ? 0.54 : soft ? 0.28 : 0.39, 0, 0.09, 0.07);
    if (!primary) play(v, "fall", soft ? 0.08 : 0.14, { at: 0.01, rate: 1.42, length: 0.064 });
}

export function synthUiClick(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === 2) {
        play(v, "inward", 0.37, { rate: 1.3 });
        pod(v, 192, 0.34, 0.063);
        return;
    }
    const primary = t.subtype === 1;
    const high = v.rng() > 0.5;
    const f = primary ? 405 : high ? 485 : 383;
    const p = high ? -0.14 : 0.14;
    pod(v, f, 0.63, 0, p);
    pod(v, f * 1.91, 0.22, 0.037, -p, 0.076);
    play(v, "spray", 0.24, { at: 0.015, pan: p });
    if (primary) trill(v, 1800, 0.095, 0.14, -0.43);
}

export function synthUiTabSwitch(v: VoiceRenderCtx, t: CueTrigger): void {
    const back = t.subtype === 2;
    play(v, back ? "fall" : "spray", 0.29, { rate: 1.32, length: 0.16, pan: back ? -0.24 : 0.24 });
    pod(v, back ? 245 : 352, 0.47, 0.022, back ? 0.15 : -0.15);
}

export function synthUiModalOpen(v: VoiceRenderCtx): void {
    pod(v, 284, 0.59, 0, -0.25);
    play(v, "bloom", 0.37, { at: 0.003 });
    play(v, "canopy", 0.23, { at: 0.021, rate: 1.48, length: 0.81 });
    trill(v, 1660, 0.15, 0.184, 0.57);
    play(v, "cicada", 0.093, { at: 0.339, length: 0.2, pan: -0.48 });
}

export function synthUiModalClose(v: VoiceRenderCtx): void {
    play(v, "fall", 0.34, { rate: 1.39, length: 0.244 });
    play(v, "inward", 0.37, { at: 0.01, pan: 0.41 });
    play(v, "croak", 0.49, { at: 0.11, rate: 1.31, pan: -0.12 });
}

export function synthUiRadialOpen(v: VoiceRenderCtx): void {
    play(v, "spray", 0.33, { pan: -0.22 });
    pod(v, 313, 0.46);
    play(v, "call", 0.28, { at: 0.034, rate: 1.4, pan: 0.28 });
}

export function synthUiRadialClose(v: VoiceRenderCtx): void {
    play(v, "fall", 0.22, { rate: 1.68, length: 0.12 });
    play(v, "inward", 0.37, { rate: 1.24, pan: -0.18 });
}

export function synthUiSliderTick(v: VoiceRenderCtx, t: CueTrigger): void {
    pod(v, 228 + 262 * t.intensity, 0.39, 0, (t.intensity - 0.5) * 0.4, 0.042);
}

export function synthUiToast(v: VoiceRenderCtx, t: CueTrigger): void {
    const tier = clamp(Math.round(t.subtype), 1, 4);
    pod(v, 267 + tier * 49, 0.38);
    play(v, "pollen", 0.13 + tier * 0.035, { at: 0.024 });
    if (tier >= 3) play(v, "call", 0.21, { at: 0.057, rate: 1 + tier * 0.12 });
    if (tier === 4) trill(v, 1520, 0.17, 0.15);
}

export function synthUiMatchFound(v: VoiceRenderCtx): void {
    play(v, "call", 0.52, { pan: -0.42 });
    play(v, "answer", 0.43, { at: 0.176, pan: 0.42 });
    play(v, "thump", 0.48, { at: 0.31 });
    play(v, "bloom", 0.33, { at: 0.32 });
    trill(v, 1770, 0.22, 0.43);
}

export function synthUiPurchaseSuccess(v: VoiceRenderCtx): void {
    play(v, "soil", 0.26, { rate: 1.38 });
    sprout(v, 285, 0.35, 0.01, 0.187, 4);
    play(v, "chirp", 0.28, { at: 0.161 });
    trill(v, 2010, 0.14, 0.336, 0.23);
}

export function synthUiHeroEquip(v: VoiceRenderCtx): void {
    play(v, "thump", 0.59);
    play(v, "cicada", 0.19, { rate: 0.87 });
    play(v, "rise", 0.32, { at: 0.045, rate: 1.28 });
    play(v, "spray", 0.34, { at: 0.173 });
}

export function synthUiCampaignStep(v: VoiceRenderCtx): void {
    play(v, "soil", 0.23, { rate: 1.6, length: 0.196 });
    pod(v, 302, 0.45, 0.038);
    trill(v, 1390, 0.13, 0.089);
}

export function synthUiCelebrationFanfare(v: VoiceRenderCtx): void {
    play(v, "root", 0.54);
    play(v, "canopy", 0.31, { rate: 1.12 });
    sprout(v, 243, 0.37, 0.012, 0.36, 5);
    play(v, "bloom", 0.34, { at: 0.245, pan: -0.24 });
    play(v, "chirp", 0.31, { at: 0.37, pan: 0.24 });
    trill(v, 2040, 0.2, 0.51);
}

export function synthUiCelebrationFly(v: VoiceRenderCtx): void {
    play(v, "inward", 0.27, { rate: 1.36 });
    play(v, "spray", 0.27, { at: 0.049, pan: 0.3 });
}

export function synthUiCelebrationImpact(v: VoiceRenderCtx): void {
    pod(v, 514, 0.45);
    play(v, "pollen", 0.26, { at: 0.013 });
    pod(v, 813, 0.18, 0.046, 0.17);
}

export function synthUiHeroBrowse(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === UiHeroBrowseSubtype.Locked) return fold(v, 0.35, 1.4);
    if (t.subtype === UiHeroBrowseSubtype.Random) {
        play(v, "spray", 0.32, { pan: -0.28 });
        trill(v, 1850, 0.22, 0.019, 0.29);
        return;
    }
    const slot = clamp(t.intensity, 0, 1);
    pod(v, DORIAN_D[Math.round(6 * slot)], 0.42, 0, (slot - 0.5) * 0.6);
    play(v, "pollen", 0.2, { at: 0.023, rate: 0.94 + 0.28 * slot });
}

export function synthUiInfoTab(v: VoiceRenderCtx, t: CueTrigger): void {
    const level = clamp(t.intensity, 0, 1);
    if (t.subtype === UiInfoTabSubtype.Switch) {
        play(v, level >= 0.5 ? "call" : "answer", 0.35, { rate: 1.82 });
        pod(v, level >= 0.5 ? 412 : 277, 0.35);
    } else if (t.subtype === UiInfoTabSubtype.Chip) {
        pod(v, 346 + 125 * level, 0.41, 0, 0, 0.066);
        play(v, "pollen", 0.15, { rate: 1.42 });
    } else {
        play(v, "spray", 0.26, { pan: (level - 0.5) * 0.64, rate: 1.38 });
        pod(v, 276 + 86 * level, 0.42, 0.032);
    }
}

export function synthUiPurchaseAction(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === UiPurchaseActionSubtype.Denied) return fold(v, 0.46, 0.91);
    if (t.subtype === UiPurchaseActionSubtype.Confirm) {
        pod(v, 344, 0.5);
        play(v, "fall", 0.31, { at: 0.016, rate: 1.32 });
        pod(v, 693, 0.29, 0.075, 0.17);
    } else {
        play(v, "spray", 0.31);
        play(v, "call", 0.35, { at: 0.02, rate: 1.24 });
    }
}

export function synthUiBattleLaunch(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === UiBattleLaunchSubtype.TactileStep) {
        pod(v, 392, 0.44);
        play(v, "pollen", 0.21, { at: 0.017 });
    } else if (t.subtype === UiBattleLaunchSubtype.Submenu) {
        play(v, "soil", 0.28, { length: 0.27 });
        play(v, "call", 0.46, { at: 0.03 });
        trill(v, 1540, 0.14, 0.144);
    } else {
        play(v, "rise", 0.76);
        play(v, "root", 0.91, { at: 0.01 });
        play(v, "bloom", 0.32, { at: 0.043, rate: 0.72 });
        play(v, "canopy", 0.36, { at: 0.03 });
        trill(v, 1060, 0.17, 0.269, 0.43);
        play(v, "cicada", 0.12, { at: 0.472, rate: 0.88, pan: 0.52 });
        play(v, "thump", 0.31, { at: 0.62, rate: 1.46, length: 0.23 });
    }
}
