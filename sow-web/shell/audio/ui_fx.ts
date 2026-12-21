import { clamp, DORIAN_D, type VoiceRenderCtx } from "./dsp.ts";
import { addNoise, addPartial, createPcmPlayer, createStereo, finalizePcm, type StereoPcm } from "./modal_kit.ts";
import {
    UiBattleLaunchSubtype,
    UiHeroBrowseSubtype,
    UiHoverSubtype,
    UiInfoTabSubtype,
    UiPressSubtype,
    UiPurchaseActionSubtype,
} from "./types.ts";

/** Ultra-soft dry wood/ceramic tap — matches the clean feel loved in UiHover and UiClick. */
function addTactileTap(
    left: Float32Array,
    right: Float32Array,
    length: number,
    hz: number,
    decay: number,
    amp: number,
    pan: number,
    delaySec = 0,
): void {
    addPartial(left, right, length, hz, decay, amp, pan, delaySec, 0.0018);
    addPartial(left, right, length, hz * 2.0, decay * 1.9, amp * 0.2, pan, delaySec, 0.0015);
    addNoise(
        left,
        right,
        length,
        clamp(hz * 2.2, 500, 2600),
        380,
        decay * 2.4,
        amp * 0.14,
        pan,
        1301 + Math.round(hz),
        delaySec,
        0.0015,
    );
}

/** Pure silky harmonic pip (zero noise sweep "FFFF", zero marimba). */
function addPurePip(
    left: Float32Array,
    right: Float32Array,
    length: number,
    hz: number,
    decay: number,
    amp: number,
    pan: number,
    delaySec = 0,
    attackSec = 0.004,
): void {
    addPartial(left, right, length, hz, decay, amp, pan, delaySec, attackSec);
    addPartial(left, right, length, hz * 2.0, decay * 1.65, amp * 0.14, -pan * 0.3, delaySec, attackSec);
}

// Preserved as-is — user explicitly loves card hover ("me encanta el sonido del hover entre cartas").
function renderUiHover(subtype: number, intensity: number): StereoPcm {
    const { left, right, length } = createStereo(0.085);
    const card = subtype === UiHoverSubtype.Card;
    const primary = subtype === UiHoverSubtype.Primary;
    const hz = card ? 520 + 260 * intensity : primary ? 480 : 620;
    const pan = card ? (intensity - 0.5) * 0.36 : 0;
    addNoise(left, right, length, hz * 2.2, 460, 72, 0.14, pan, 2101 + subtype, 0, 0.003);
    addPartial(left, right, length, hz, 62, 0.16, pan, 0, 0.003);
    return finalizePcm(left, right, card ? 0.22 : 0.16, 0.02);
}

function renderUiPress(subtype: number): StereoPcm {
    const { left, right, length } = createStereo(0.09);
    const primary = subtype === UiPressSubtype.Primary;
    const soft = subtype === UiPressSubtype.Soft;
    addTactileTap(left, right, length, primary ? 235 : soft ? 196 : 275, primary ? 38 : 46, 0.5, 0);
    return finalizePcm(left, right, primary ? 0.34 : soft ? 0.2 : 0.26, 0.02);
}

function renderUiClick(subtype: number): StereoPcm {
    const { left, right, length } = createStereo(subtype === 1 ? 0.14 : 0.11);
    if (subtype === 2) {
        // Back / cancel — clean falling tactile pair (no noise sweep).
        addTactileTap(left, right, length, 260, 42, 0.42, -0.06);
        addPurePip(left, right, length, 196, 36, 0.2, -0.1, 0.026, 0.003);
    } else if (subtype === 1) {
        // Primary confirm — crisp tactile tap + subtle warm lift.
        addTactileTap(left, right, length, 310, 38, 0.4, 0);
        addPurePip(left, right, length, 440, 26, 0.24, 0.06, 0.012, 0.004);
    } else {
        addTactileTap(left, right, length, 340, 42, 0.44, 0);
    }
    return finalizePcm(left, right, subtype === 1 ? 0.34 : 0.28, 0.025);
}

function renderUiTabSwitch(subtype: number): StereoPcm {
    const back = subtype === 2;
    const { left, right, length } = createStereo(0.12);
    addTactileTap(left, right, length, back ? 286 : 368, 42, 0.36, back ? -0.1 : 0.1, 0);
    addPurePip(left, right, length, back ? 261.63 : 392.0, 38, 0.18, back ? -0.12 : 0.12, 0.014, 0.004);
    return finalizePcm(left, right, 0.24, 0.025);
}

function renderUiModal(open: boolean): StereoPcm {
    // Clean, quiet double tactile pip matching UiHover's silky aesthetic (ZERO "FFFF" noise sweep, ZERO marimba).
    const { left, right, length } = createStereo(open ? 0.18 : 0.15);
    if (open) {
        addTactileTap(left, right, length, 330, 48, 0.28, -0.08, 0);
        addPurePip(left, right, length, 440, 28, 0.22, 0.08, 0.032, 0.008);
    } else {
        addTactileTap(left, right, length, 352, 48, 0.26, 0.06, 0);
        addPurePip(left, right, length, 261.63, 30, 0.2, -0.08, 0.028, 0.008);
    }
    return finalizePcm(left, right, open ? 0.26 : 0.22, 0.035);
}

function renderUiSliderTick(intensity: number): StereoPcm {
    const { left, right, length } = createStereo(0.065);
    const hz = 290 + 230 * clamp(intensity, 0, 1);
    const pan = (clamp(intensity, 0, 1) - 0.5) * 0.3;
    addPartial(left, right, length, hz, 72, 0.42, pan, 0, 0.001);
    addNoise(left, right, length, hz * 3, 520, 95, 0.14, pan, 2503 + Math.round(hz), 0, 0.001);
    return finalizePcm(left, right, 0.22, 0.015);
}

function renderUiToast(tierRaw: number): StereoPcm {
    const tier = clamp(Math.round(tierRaw), 1, 4);
    const { left, right, length } = createStereo(tier >= 3 ? 0.32 : 0.2);
    const hz = [293.66, 329.63, 392.0, 440.0][tier - 1];
    addPurePip(left, right, length, hz, 18, 0.36, -0.06, 0, 0.006);
    if (tier >= 3) {
        addPurePip(left, right, length, hz * 1.25, 16, 0.26, 0.08, 0.065, 0.008);
    }
    return finalizePcm(left, right, 0.26 + tier * 0.03, 0.04);
}

function renderUiMatchFound(): StereoPcm {
    const { left, right, length } = createStereo(0.7);
    addPartial(left, right, length, 146.83, 3.2, 0.28, 0, 0.0, 0.016);
    addPurePip(left, right, length, 293.66, 4.4, 0.34, -0.2, 0.0, 0.012);
    addPurePip(left, right, length, 440.0, 4.2, 0.3, 0.2, 0.12, 0.012);
    addPurePip(left, right, length, 587.33, 4.0, 0.24, 0.0, 0.24, 0.014);
    return finalizePcm(left, right, 0.5, 0.065);
}

function renderUiPurchaseSuccess(): StereoPcm {
    const { left, right, length } = createStereo(0.42);
    addPurePip(left, right, length, 392.0, 12, 0.34, -0.1, 0.0, 0.006);
    addPurePip(left, right, length, 493.88, 11, 0.3, 0.06, 0.07, 0.006);
    addPurePip(left, right, length, 587.33, 10, 0.26, 0.14, 0.14, 0.008);
    return finalizePcm(left, right, 0.38, 0.05);
}

function renderUiHeroEquip(): StereoPcm {
    // Grounded, refined ceramic/wood lock + warm quiet settle (zero marimba, zero "FFFF").
    const { left, right, length } = createStereo(0.24);
    addTactileTap(left, right, length, 220, 34, 0.38, -0.06, 0);
    addPurePip(left, right, length, 293.66, 16, 0.28, 0.06, 0.018, 0.008);
    addPurePip(left, right, length, 440.0, 18, 0.16, 0.12, 0.042, 0.01);
    return finalizePcm(left, right, 0.32, 0.04);
}

function renderUiCampaignStep(): StereoPcm {
    // Gentle card advance matching UiHover's clean personality (zero marimba, zero "FFFF").
    const { left, right, length } = createStereo(0.14);
    addTactileTap(left, right, length, 360, 48, 0.26, 0, 0);
    addPurePip(left, right, length, 493.88, 32, 0.18, 0.04, 0.018, 0.006);
    return finalizePcm(left, right, 0.22, 0.03);
}

function renderUiCelebrationFanfare(): StereoPcm {
    const { left, right, length } = createStereo(0.76);
    addPartial(left, right, length, 146.83, 2.8, 0.26, 0, 0.0, 0.018);
    addPurePip(left, right, length, 293.66, 4.2, 0.32, -0.2, 0.0, 0.014);
    addPurePip(left, right, length, 369.99, 4.0, 0.28, 0.1, 0.09, 0.014);
    addPurePip(left, right, length, 440.0, 3.8, 0.3, -0.1, 0.18, 0.014);
    addPurePip(left, right, length, 587.33, 3.6, 0.24, 0.2, 0.28, 0.016);
    return finalizePcm(left, right, 0.48, 0.07);
}

function renderUiCelebrationFly(): StereoPcm {
    // Soft ascending glint without "FFFF" noise sweep.
    const { left, right, length } = createStereo(0.16);
    addPurePip(left, right, length, 440.0, 22, 0.22, -0.18, 0.0, 0.008);
    addPurePip(left, right, length, 587.33, 20, 0.2, 0.18, 0.04, 0.008);
    return finalizePcm(left, right, 0.24, 0.035);
}

function renderUiCelebrationImpact(): StereoPcm {
    const { left, right, length } = createStereo(0.22);
    addPurePip(left, right, length, 587.33, 14, 0.32, 0, 0, 0.004);
    addPurePip(left, right, length, 880.0, 18, 0.14, 0.1, 0.015, 0.004);
    return finalizePcm(left, right, 0.32, 0.04);
}

function renderUiHeroBrowse(subtype: number, intensity: number): StereoPcm {
    const { left, right, length } = createStereo(0.14);
    if (subtype === UiHeroBrowseSubtype.Locked) {
        addTactileTap(left, right, length, 185, 38, 0.4, 0);
        addPurePip(left, right, length, 164.81, 24, 0.2, 0, 0.032, 0.004);
        return finalizePcm(left, right, 0.24, 0.025);
    }
    const slot = clamp(intensity, 0, 1);
    const hz = DORIAN_D[Math.round(6 * slot)];
    const pan = (slot - 0.5) * 0.36;
    if (subtype === UiHeroBrowseSubtype.Random) {
        addPurePip(left, right, length, 392.0, 26, 0.24, -0.14, 0.0, 0.005);
        addPurePip(left, right, length, 523.25, 24, 0.22, 0.14, 0.035, 0.005);
        return finalizePcm(left, right, 0.24, 0.03);
    }
    // Same silky card family as UiHover.
    addTactileTap(left, right, length, hz * 0.8, 52, 0.22, pan, 0);
    addPurePip(left, right, length, hz, 34, 0.2, pan, 0.006, 0.005);
    return finalizePcm(left, right, 0.24, 0.025);
}

function renderUiInfoTab(subtype: number, intensity: number): StereoPcm {
    const level = clamp(intensity, 0, 1);
    const { left, right, length } = createStereo(0.12);
    if (subtype === UiInfoTabSubtype.Switch) {
        addTactileTap(left, right, length, level >= 0.5 ? 392 : 270, 44, 0.4, 0);
    } else if (subtype === UiInfoTabSubtype.Chip) {
        addTactileTap(left, right, length, 320 + 110 * level, 48, 0.36, 0);
    } else {
        addTactileTap(left, right, length, 285 + 88 * level, 44, 0.3, (level - 0.5) * 0.3);
        addPurePip(left, right, length, 330 + 100 * level, 36, 0.16, (level - 0.5) * 0.24, 0.014, 0.005);
    }
    return finalizePcm(left, right, 0.22, 0.025);
}

function renderUiPurchaseAction(subtype: number): StereoPcm {
    const { left, right, length } = createStereo(subtype === UiPurchaseActionSubtype.Confirm ? 0.3 : 0.18);
    if (subtype === UiPurchaseActionSubtype.Denied) {
        addPurePip(left, right, length, 220, 22, 0.3, -0.06, 0, 0.004);
        addPurePip(left, right, length, 185, 20, 0.28, 0.06, 0.055, 0.004);
    } else if (subtype === UiPurchaseActionSubtype.Confirm) {
        addPurePip(left, right, length, 392, 16, 0.34, -0.08, 0, 0.005);
        addPurePip(left, right, length, 587.33, 14, 0.28, 0.12, 0.065, 0.006);
    } else {
        addTactileTap(left, right, length, 310, 42, 0.32, 0, 0);
        addPurePip(left, right, length, 415, 28, 0.2, 0.06, 0.018, 0.006);
    }
    return finalizePcm(left, right, subtype === UiPurchaseActionSubtype.Confirm ? 0.34 : 0.24, 0.035);
}

function renderUiBattleLaunch(subtype: number): StereoPcm {
    if (subtype === UiBattleLaunchSubtype.TactileStep) {
        const { left, right, length } = createStereo(0.11);
        addTactileTap(left, right, length, 352, 42, 0.4, 0);
        return finalizePcm(left, right, 0.24, 0.025);
    }
    if (subtype === UiBattleLaunchSubtype.Submenu) {
        const { left, right, length } = createStereo(0.18);
        addTactileTap(left, right, length, 310, 44, 0.32, -0.06, 0);
        addPurePip(left, right, length, 415.3, 26, 0.22, 0.08, 0.024, 0.008);
        return finalizePcm(left, right, 0.26, 0.035);
    }
    // Launch match — smooth warm harmonic swell matching Victory/Defeat/Umbral (ZERO "FFFFF" noise sweep).
    const { left, right, length } = createStereo(0.84);
    addPartial(left, right, length, 73.42, 2.2, 0.36, 0, 0.0, 0.024);
    addPartial(left, right, length, 146.83, 2.5, 0.28, -0.18, 0.01, 0.022);
    addPartial(left, right, length, 220.0, 2.8, 0.22, 0.18, 0.09, 0.024);
    addPartial(left, right, length, 293.66, 2.7, 0.22, -0.12, 0.19, 0.026);
    addPartial(left, right, length, 440.0, 3.0, 0.14, 0.16, 0.26, 0.03);
    return finalizePcm(left, right, 0.52, 0.08);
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
const pFly = createPcmPlayer(() => renderUiCelebrationFly());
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

export const playUiHover = (v: VoiceRenderCtx, sub: number, int: number) => pHover(v, `${sub}:${q4(int)}`, 0.9);
export const playUiPress = (v: VoiceRenderCtx, sub: number) => pPress(v, String(sub), 0.9);
export const playUiClick = (v: VoiceRenderCtx, sub: number) => pClick(v, String(sub), 0.9);
export const playUiTabSwitch = (v: VoiceRenderCtx, sub: number) => pTab(v, String(sub), 0.9);
export const playUiModalOpen = (v: VoiceRenderCtx) => pModal(v, "1", 0.9);
export const playUiModalClose = (v: VoiceRenderCtx) => pModal(v, "0", 0.9);
export const playUiRadialOpen = (v: VoiceRenderCtx) => pModal(v, "1", 0.78);
export const playUiRadialClose = (v: VoiceRenderCtx) => pModal(v, "0", 0.72);
export const playUiSliderTick = (v: VoiceRenderCtx, int: number) =>
    pSlider(v, String(Math.round(clamp(int, 0, 1) * 10) / 10), 0.9);
export const playUiToast = (v: VoiceRenderCtx, tier: number) => pToast(v, String(clamp(Math.round(tier), 1, 4)), 0.9);
export const playUiMatchFound = (v: VoiceRenderCtx) => pMatch(v, "0", 0.9);
export const playUiPurchaseSuccess = (v: VoiceRenderCtx) => pBuyOk(v, "0", 0.9);
export const playUiHeroEquip = (v: VoiceRenderCtx) => pHeroEq(v, "0", 0.9);
export const playUiCampaignStep = (v: VoiceRenderCtx) => pCamp(v, "0", 0.85);
export const playUiCelebrationFanfare = (v: VoiceRenderCtx) => pFan(v, "0", 0.9);
export const playUiCelebrationFly = (v: VoiceRenderCtx) => pFly(v, "0", 0.85);
export const playUiCelebrationImpact = (v: VoiceRenderCtx) => pImp(v, "0", 0.88);
export const playUiHeroBrowse = (v: VoiceRenderCtx, sub: number, int: number) => pHeroBr(v, `${sub}:${q4(int)}`, 0.9);
export const playUiInfoTab = (v: VoiceRenderCtx, sub: number, int: number) => pInfo(v, `${sub}:${q4(int)}`, 0.9);
export const playUiPurchaseAction = (v: VoiceRenderCtx, sub: number) => pBuyAct(v, String(sub), 0.9);
export const playUiBattleLaunch = (v: VoiceRenderCtx, sub: number) => pLaunch(v, String(sub), 0.9);
