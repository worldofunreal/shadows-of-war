import { clamp, type VoiceRenderCtx } from "./dsp.ts";
import { addFoleyTap, addNoise, addPartial, createPcmPlayer, createStereo, finalizePcm, type StereoPcm } from "./modal_kit.ts";
import { UiBattleLaunchSubtype, UiHeroBrowseSubtype, UiHoverSubtype, UiInfoTabSubtype, UiPressSubtype, UiPurchaseActionSubtype } from "./types.ts";

/**
 * Civilization-style restrained UI foley:
 * ZERO musical tunes, ZERO chimes/harps/marimba, ZERO "FFFF" noise sweeps.
 * Subtle felt, paper, wood, and stone micro-taps — silence is the default.
 */

function renderUiHover(subtype: number, intensity: number): StereoPcm {
    // Only subtle brushed-paper whisper on cards; keep routine button hover nearly silent.
    const card = subtype === UiHoverSubtype.Card;
    if (!card) {
        const { left, right } = createStereo(0.03);
        return finalizePcm(left, right, 0.0, 0.01);
    }
    const { left, right, length } = createStereo(0.045);
    const pan = (clamp(intensity, 0, 1) - 0.5) * 0.28;
    addNoise(left, right, length, 1050 + intensity * 260, 420, 130, 0.14, pan, 2101, 0, 0.004);
    return finalizePcm(left, right, 0.12, 0.015);
}

function renderUiPress(subtype: number): StereoPcm {
    const { left, right, length } = createStereo(0.055);
    const primary = subtype === UiPressSubtype.Primary;
    addFoleyTap(left, right, length, primary ? 185 : 220, primary ? 0.34 : 0.24, 0.36, 0, 0, 2111 + subtype);
    return finalizePcm(left, right, primary ? 0.22 : 0.16, 0.015);
}

function renderUiClick(subtype: number): StereoPcm {
    const { left, right, length } = createStereo(0.075);
    if (subtype === 2) {
        addFoleyTap(left, right, length, 165, 0.18, 0.36, -0.04, 0, 2203);
    } else if (subtype === 1) {
        addFoleyTap(left, right, length, 240, 0.44, 0.42, 0, 0, 2207);
    } else {
        addFoleyTap(left, right, length, 210, 0.32, 0.34, 0, 0, 2213);
    }
    return finalizePcm(left, right, subtype === 1 ? 0.26 : 0.2, 0.02);
}

function renderUiTabSwitch(subtype: number): StereoPcm {
    const back = subtype === 2;
    const { left, right, length } = createStereo(0.065);
    addFoleyTap(left, right, length, back ? 195 : 245, 0.24, 0.3, back ? -0.08 : 0.08, 0, 2309);
    return finalizePcm(left, right, 0.18, 0.018);
}

function renderUiModal(open: boolean): StereoPcm {
    // Soft parchment / wood lid settle — zero musical notes, zero FFFF sweep.
    const { left, right, length } = createStereo(0.11);
    addFoleyTap(left, right, length, open ? 168 : 138, 0.16, 0.34, 0, 0, open ? 2401 : 2411);
    if (open) addFoleyTap(left, right, length, 260, 0.22, 0.16, 0.06, 0.026, 2417);
    return finalizePcm(left, right, 0.2, 0.028);
}

function renderUiSliderTick(intensity: number): StereoPcm {
    const { left, right, length } = createStereo(0.036);
    const pan = (clamp(intensity, 0, 1) - 0.5) * 0.24;
    addFoleyTap(left, right, length, 260 + intensity * 90, 0.42, 0.26, pan, 0, 2503);
    return finalizePcm(left, right, 0.14, 0.012);
}

function renderUiToast(tierRaw: number): StereoPcm {
    const tier = clamp(Math.round(tierRaw), 1, 4);
    const { left, right, length } = createStereo(tier >= 3 ? 0.16 : 0.1);
    addFoleyTap(left, right, length, 190 + tier * 22, 0.32, 0.32, 0, 0, 2531 + tier);
    if (tier >= 4) addFoleyTap(left, right, length, 290, 0.42, 0.24, 0.06, 0.055, 2543);
    return finalizePcm(left, right, 0.22, 0.03);
}

function renderUiMatchFound(): StereoPcm {
    // Dignified low double strike (match found deserves presence, still zero candy tunes).
    const { left, right, length } = createStereo(0.54);
    addPartial(left, right, length, 73.42, 2.8, 0.32, 0, 0.0, 0.014);
    addPartial(left, right, length, 146.83, 3.6, 0.22, -0.1, 0.01, 0.014);
    addFoleyTap(left, right, length, 165, 0.42, 0.36, 0, 0.0, 2579);
    addFoleyTap(left, right, length, 220, 0.48, 0.28, 0.1, 0.13, 2591);
    return finalizePcm(left, right, 0.48, 0.065);
}

function renderUiPurchaseSuccess(): StereoPcm {
    const { left, right, length } = createStereo(0.2);
    addFoleyTap(left, right, length, 240, 0.45, 0.36, -0.06, 0, 2609);
    addFoleyTap(left, right, length, 340, 0.56, 0.3, 0.08, 0.055, 2617);
    return finalizePcm(left, right, 0.28, 0.035);
}

function renderUiHeroEquip(): StereoPcm {
    // Grounded leather/wood latch — calm, refined, zero tune.
    const { left, right, length } = createStereo(0.14);
    addFoleyTap(left, right, length, 152, 0.34, 0.42, 0, 0, 2633);
    addFoleyTap(left, right, length, 268, 0.48, 0.22, 0.06, 0.036, 2647);
    return finalizePcm(left, right, 0.28, 0.03);
}

function renderUiCampaignStep(): StereoPcm {
    const { left, right, length } = createStereo(0.075);
    addFoleyTap(left, right, length, 215, 0.24, 0.26, 0, 0, 2663);
    return finalizePcm(left, right, 0.16, 0.02);
}

function renderUiCelebrationFanfare(): StereoPcm {
    const { left, right, length } = createStereo(0.46);
    addPartial(left, right, length, 110.0, 3.4, 0.26, 0, 0.0, 0.016);
    addFoleyTap(left, right, length, 190, 0.4, 0.32, -0.1, 0, 2687);
    addFoleyTap(left, right, length, 275, 0.5, 0.26, 0.1, 0.09, 2693);
    return finalizePcm(left, right, 0.38, 0.06);
}

function renderUiCelebrationImpact(): StereoPcm {
    const { left, right, length } = createStereo(0.09);
    addFoleyTap(left, right, length, 295, 0.52, 0.32, 0, 0, 2711);
    return finalizePcm(left, right, 0.22, 0.022);
}

function renderUiHeroBrowse(subtype: number, intensity: number): StereoPcm {
    const { left, right, length } = createStereo(0.07);
    const pan = (clamp(intensity, 0, 1) - 0.5) * 0.26;
    if (subtype === UiHeroBrowseSubtype.Locked) {
        addFoleyTap(left, right, length, 132, 0.22, 0.36, 0, 0, 2719);
    } else {
        addFoleyTap(left, right, length, 195 + intensity * 65, 0.24, 0.28, pan, 0, 2729);
    }
    return finalizePcm(left, right, 0.18, 0.018);
}

function renderUiInfoTab(subtype: number, intensity: number): StereoPcm {
    const level = clamp(intensity, 0, 1);
    const { left, right, length } = createStereo(0.06);
    const hz = subtype === UiInfoTabSubtype.Switch ? (level >= 0.5 ? 255 : 190) : 200 + level * 60;
    addFoleyTap(left, right, length, hz, 0.28, 0.28, (level - 0.5) * 0.2, 0, 2803);
    return finalizePcm(left, right, 0.16, 0.016);
}

function renderUiPurchaseAction(subtype: number): StereoPcm {
    const { left, right, length } = createStereo(0.14);
    if (subtype === UiPurchaseActionSubtype.Denied) {
        addFoleyTap(left, right, length, 135, 0.2, 0.38, -0.05, 0, 2833);
        addFoleyTap(left, right, length, 118, 0.18, 0.32, 0.05, 0.052, 2837);
    } else if (subtype === UiPurchaseActionSubtype.Confirm) {
        addFoleyTap(left, right, length, 235, 0.44, 0.38, -0.05, 0, 2843);
        addFoleyTap(left, right, length, 320, 0.54, 0.28, 0.06, 0.052, 2851);
    } else {
        addFoleyTap(left, right, length, 190, 0.24, 0.3, 0, 0, 2857);
    }
    return finalizePcm(left, right, subtype === UiPurchaseActionSubtype.Confirm ? 0.28 : 0.2, 0.028);
}

function renderUiBattleLaunch(subtype: number): StereoPcm {
    if (subtype !== UiBattleLaunchSubtype.Launch) {
        const { left, right, length } = createStereo(0.075);
        addFoleyTap(left, right, length, subtype === UiBattleLaunchSubtype.Submenu ? 185 : 225, 0.26, 0.3, 0, 0, 2903);
        return finalizePcm(left, right, 0.18, 0.02);
    }
    // Dignified start-match low resonance (no continuous tune, no hiss).
    const { left, right, length } = createStereo(0.68);
    addPartial(left, right, length, 73.42, 2.3, 0.36, 0, 0.0, 0.022);
    addPartial(left, right, length, 146.83, 2.8, 0.22, -0.12, 0.01, 0.022);
    addFoleyTap(left, right, length, 150, 0.38, 0.36, 0, 0.0, 2927);
    return finalizePcm(left, right, 0.48, 0.08);
}

const pHover = createPcmPlayer((k) => {
    const [s, i] = k.split(":").map(Number);
    return renderUiHover(s, i);
});
const pPress = createPcmPlayer((k) => renderUiPress(Number(k)));
const pClick = createPcmPlayer((k) => renderUiClick(Number(k)));
const pTab = createPcmPlayer((k) => renderUiTabSwitch(Number(k)));
const pModal = createPcmPlayer((k) => renderUiModal(k === "1"));
const pSlider = createPcmPlayer((k) => renderUiSliderTick(Number(k)));
const pToast = createPcmPlayer((k) => renderUiToast(Number(k)));
const pMatch = createPcmPlayer(() => renderUiMatchFound());
const pBuyOk = createPcmPlayer(() => renderUiPurchaseSuccess());
const pHeroEq = createPcmPlayer(() => renderUiHeroEquip());
const pCamp = createPcmPlayer(() => renderUiCampaignStep());
const pFan = createPcmPlayer(() => renderUiCelebrationFanfare());
const pImp = createPcmPlayer(() => renderUiCelebrationImpact());
const pHeroBr = createPcmPlayer((k) => {
    const [s, i] = k.split(":").map(Number);
    return renderUiHeroBrowse(s, i);
});
const pInfo = createPcmPlayer((k) => {
    const [s, i] = k.split(":").map(Number);
    return renderUiInfoTab(s, i);
});
const pBuyAct = createPcmPlayer((k) => renderUiPurchaseAction(Number(k)));
const pLaunch = createPcmPlayer((k) => renderUiBattleLaunch(Number(k)));

const q4 = (n: number) => Math.round(clamp(n, 0, 1) * 4) / 4;

export const playUiHover = (v: VoiceRenderCtx, sub: number, int: number) =>
    sub === UiHoverSubtype.Card ? pHover(v, `${sub}:${q4(int)}`, 0.72) : v.registerDuration(0.02);
export const playUiPress = (v: VoiceRenderCtx, sub: number) => pPress(v, String(sub), 0.75);
export const playUiClick = (v: VoiceRenderCtx, sub: number) => pClick(v, String(sub), 0.78);
export const playUiTabSwitch = (v: VoiceRenderCtx, sub: number) => pTab(v, String(sub), 0.72);
export const playUiModalOpen = (v: VoiceRenderCtx) => pModal(v, "1", 0.74);
export const playUiModalClose = (v: VoiceRenderCtx) => pModal(v, "0", 0.68);
export const playUiRadialOpen = (v: VoiceRenderCtx) => pModal(v, "1", 0.62);
export const playUiRadialClose = (v: VoiceRenderCtx) => pModal(v, "0", 0.56);
export const playUiSliderTick = (v: VoiceRenderCtx, int: number) =>
    pSlider(v, String(Math.round(clamp(int, 0, 1) * 8) / 8), 0.68);
export const playUiToast = (v: VoiceRenderCtx, tier: number) => pToast(v, String(clamp(Math.round(tier), 1, 4)), 0.7);
export const playUiMatchFound = (v: VoiceRenderCtx) => pMatch(v, "0", 0.86);
export const playUiPurchaseSuccess = (v: VoiceRenderCtx) => pBuyOk(v, "0", 0.76);
export const playUiHeroEquip = (v: VoiceRenderCtx) => pHeroEq(v, "0", 0.78);
export const playUiCampaignStep = (v: VoiceRenderCtx) => pCamp(v, "0", 0.65);
export const playUiCelebrationFanfare = (v: VoiceRenderCtx) => pFan(v, "0", 0.72);
export const playUiCelebrationFly = (v: VoiceRenderCtx) => v.registerDuration(0.02); // silent — stops spam
export const playUiCelebrationImpact = (v: VoiceRenderCtx) => pImp(v, "0", 0.6);
export const playUiHeroBrowse = (v: VoiceRenderCtx, sub: number, int: number) => pHeroBr(v, `${sub}:${q4(int)}`, 0.72);
export const playUiInfoTab = (v: VoiceRenderCtx, sub: number, int: number) => pInfo(v, `${sub}:${q4(int)}`, 0.72);
export const playUiPurchaseAction = (v: VoiceRenderCtx, sub: number) => pBuyAct(v, String(sub), 0.78);
export const playUiBattleLaunch = (v: VoiceRenderCtx, sub: number) => pLaunch(v, String(sub), 0.84);
