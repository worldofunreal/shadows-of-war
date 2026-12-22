import { clamp, type VoiceRenderCtx } from "./dsp.ts";
import { addFoleyTap, addNoise, addSubDrop, createPcmPlayer, createStereo, finalizePcm, type StereoPcm } from "./modal_kit.ts";
import { ArsenalActionSubtype, BuildingAudioKind as Kind, BuildingModeSubtype, GoldFlowAudioSubtype } from "./types.ts";

/**
 * Civilization-style restrained building & economy foley.
 * Zero marimba, zero continuous upgrade ticks, zero gold-flow spam tunes.
 */

const BUILDING_BASE: Record<number, { hz: number; hard: number }> = {
    [Kind.City]: { hz: 142, hard: 0.44 },
    [Kind.Tower]: { hz: 178, hard: 0.56 },
    [Kind.TradingPost]: { hz: 162, hard: 0.36 },
    [Kind.Port]: { hz: 132, hard: 0.32 },
    [Kind.MilitaryCamp]: { hz: 152, hard: 0.4 },
    [Kind.SAM]: { hz: 196, hard: 0.66 },
    [Kind.MissileSilo]: { hz: 118, hard: 0.6 },
};

function spec(kind: number) {
    return BUILDING_BASE[Math.round(kind)] ?? BUILDING_BASE[Kind.City];
}

function renderBuildingPlace(kind: number): StereoPcm {
    const b = spec(kind);
    const { left, right, length } = createStereo(0.24);
    addSubDrop(left, right, length, b.hz * 0.72, b.hz * 0.36, 18, 12, 0.44, 1.5, 0.08);
    addFoleyTap(left, right, length, b.hz, b.hard, 0.42, 0, 0, 3101 + kind);
    addFoleyTap(left, right, length, b.hz * 1.45, Math.min(0.8, b.hard + 0.14), 0.22, 0.06, 0.048, 3131 + kind);
    return finalizePcm(left, right, 0.46, 0.04);
}

function renderBuildingUpgrade(kind: number): StereoPcm {
    const b = spec(kind);
    const { left, right, length } = createStereo(0.18);
    addFoleyTap(left, right, length, b.hz * 0.95, b.hard, 0.36, -0.05, 0, 3209 + kind);
    addFoleyTap(left, right, length, b.hz * 1.28, b.hard + 0.1, 0.3, 0.06, 0.055, 3229 + kind);
    return finalizePcm(left, right, 0.36, 0.035);
}

function renderBuildingComplete(kind: number): StereoPcm {
    const b = spec(kind);
    const { left, right, length } = createStereo(0.28);
    addSubDrop(left, right, length, b.hz * 0.8, b.hz * 0.4, 18, 10, 0.36, 1.5, 0.08);
    addFoleyTap(left, right, length, b.hz, b.hard, 0.38, -0.06, 0, 3251 + kind);
    addFoleyTap(left, right, length, b.hz * 1.5, b.hard + 0.12, 0.3, 0.08, 0.072, 3271 + kind);
    return finalizePcm(left, right, 0.42, 0.045);
}

function renderBuildingSelect(kind: number): StereoPcm {
    const b = spec(kind);
    const { left, right, length } = createStereo(0.08);
    addFoleyTap(left, right, length, b.hz * 1.2, b.hard * 0.8, 0.32, 0, 0, 3299 + kind);
    return finalizePcm(left, right, 0.22, 0.02);
}

function renderBuildingModeEnter(subtype: number): StereoPcm {
    const exit = subtype === BuildingModeSubtype.Exit;
    const { left, right, length } = createStereo(0.11);
    addFoleyTap(left, right, length, exit ? 142 : 178, 0.24, 0.32, 0, 0, exit ? 3307 : 3313);
    return finalizePcm(left, right, 0.22, 0.025);
}

function renderArsenalQueued(subtype: number): StereoPcm {
    const { left, right, length } = createStereo(0.14);
    if (subtype === ArsenalActionSubtype.Cancel) {
        addFoleyTap(left, right, length, 138, 0.18, 0.32, 0, 0, 3407);
        return finalizePcm(left, right, 0.22, 0.025);
    }
    const hz = subtype === ArsenalActionSubtype.QueueNuke ? 124 : subtype === ArsenalActionSubtype.QueueWarship ? 148 : 210;
    addFoleyTap(left, right, length, hz, 0.52, 0.38, 0, 0, 3413 + subtype);
    return finalizePcm(left, right, 0.28, 0.03);
}

function renderBuildingDemolished(tierRaw: number, intensity: number): StereoPcm {
    const tier = clamp(Math.round(tierRaw), 0, 2);
    const scale = 0.72 + 0.28 * clamp(intensity, 0.2, 1);
    const { left, right, length } = createStereo(0.32 + tier * 0.12);
    addSubDrop(left, right, length, 108 - tier * 12, 38, 12, 6.2 - tier * 0.9, 0.5 * scale, 1.5, 0.12);
    addNoise(left, right, length, 380, 190, 18, 0.22 * scale, 0, 3529 + tier, 0.015, 0.008);
    addFoleyTap(left, right, length, 180, 0.45, 0.28 * scale, -0.1, 0.03, 3541 + tier);
    return finalizePcm(left, right, 0.48 + tier * 0.06, 0.055);
}

function renderGoldFlowBounty(): StereoPcm {
    const { left, right, length } = createStereo(0.11);
    addFoleyTap(left, right, length, 520, 0.72, 0.26, 0.08, 0, 3607);
    return finalizePcm(left, right, 0.2, 0.025);
}

const pPlace = createPcmPlayer((k) => renderBuildingPlace(Number(k)));
const pUpgrade = createPcmPlayer((k) => renderBuildingUpgrade(Number(k)));
const pComplete = createPcmPlayer((k) => renderBuildingComplete(Number(k)));
const pSelect = createPcmPlayer((k) => renderBuildingSelect(Number(k)));
const pMode = createPcmPlayer((k) => renderBuildingModeEnter(Number(k)));
const pQueue = createPcmPlayer((k) => renderArsenalQueued(Number(k)));
const pDemo = createPcmPlayer((k) => {
    const [t, i] = k.split(":").map(Number);
    return renderBuildingDemolished(t, i);
});
const pBounty = createPcmPlayer(() => renderGoldFlowBounty());

export const playBuildingPlace = (v: VoiceRenderCtx, kind: number) => pPlace(v, String(kind), 0.78);
export const playBuildingUpgrade = (v: VoiceRenderCtx, kind: number) => pUpgrade(v, String(kind), 0.72);
// Continuous upgrade ticking is intentionally silent — eliminates nagging repetitive audio.
export const playBuildingUpgradeProgress = (v: VoiceRenderCtx, _kind: number) => v.registerDuration(0.02);
export const playBuildingComplete = (v: VoiceRenderCtx, kind: number) => pComplete(v, String(kind), 0.76);
export const playBuildingSelect = (v: VoiceRenderCtx, kind: number) => pSelect(v, String(kind), 0.68);
export const playBuildingModeEnter = (v: VoiceRenderCtx, sub: number) => pMode(v, String(sub), 0.66);
export const playArsenalQueued = (v: VoiceRenderCtx, sub: number) => pQueue(v, String(sub), 0.7);
export const playBuildingDemolished = (v: VoiceRenderCtx, tier: number, int: number) =>
    pDemo(v, `${clamp(Math.round(tier), 0, 2)}:${Math.round(clamp(int, 0.2, 1) * 2) / 2}`, 0.78);
export const playGoldFlow = (v: VoiceRenderCtx, sub: number, _int: number) =>
    sub === GoldFlowAudioSubtype.Bounty ? pBounty(v, "0", 0.54) : v.registerDuration(0.02);
