import { clamp, type VoiceRenderCtx } from "./dsp.ts";
import {
    addCobre,
    addNoise,
    addNoiseSweep,
    addPartial,
    addSubDrop,
    createPcmPlayer,
    createStereo,
    finalizePcm,
    type StereoPcm,
} from "./modal_kit.ts";
import { ArsenalActionSubtype, BuildingAudioKind as Kind, BuildingModeSubtype, GoldFlowAudioSubtype } from "./types.ts";

const COBRE_REF_HZ = 391.11;

interface BuildingTone {
    readonly hz: number;
    readonly warmth: number;
    readonly metal: boolean;
}

const BUILDING_TONES: Record<number, BuildingTone> = {
    [Kind.City]: { hz: 196.0, warmth: 0.56, metal: false },
    [Kind.Tower]: { hz: 293.66, warmth: 0.62, metal: false },
    [Kind.TradingPost]: { hz: 246.94, warmth: 0.68, metal: true },
    [Kind.Port]: { hz: 220.0, warmth: 0.52, metal: false },
    [Kind.MilitaryCamp]: { hz: 174.61, warmth: 0.48, metal: false },
    [Kind.SAM]: { hz: 329.63, warmth: 0.78, metal: true },
    [Kind.MissileSilo]: { hz: 138.59, warmth: 0.55, metal: true },
};

function toneFor(kind: number): BuildingTone {
    return BUILDING_TONES[Math.round(kind)] ?? BUILDING_TONES[Kind.City];
}

function renderBuildingPlace(kind: number): StereoPcm {
    const b = toneFor(kind);
    const { left, right, length } = createStereo(0.48);
    // Solid stone/timber placement settle + material resonance.
    addSubDrop(left, right, length, b.hz * 0.75, b.hz * 0.36, 18, 9.5, 0.46, 1.5, 0.12);
    addNoise(left, right, length, b.metal ? 1400 : 520, 340, 26, 0.2, -0.08, 3101 + kind, 0, 0.004);
    addCobre(left, right, length, b.hz / COBRE_REF_HZ, 1.6, 0.72, 0.06, 0.014, 0.22, b.warmth);
    if (kind === Kind.Port) {
        addNoiseSweep(left, right, length, 380, 1100, 1.5, 0.3, 0.18, -0.2, 0.2, 3119, 0.04, 0.25);
    } else if (kind === Kind.TradingPost) {
        addCobre(left, right, length, (b.hz * 1.5) / COBRE_REF_HZ, 1.8, 0.42, 0.18, 0.085, 0.14, 0.7);
    } else if (kind === Kind.SAM || kind === Kind.MissileSilo) {
        addPartial(left, right, length, b.hz * 2.0, 9.0, 0.16, 0.16, 0.04, 0.003);
    }
    return finalizePcm(left, right, 0.66, 0.05);
}

function renderBuildingUpgrade(kind: number): StereoPcm {
    const b = toneFor(kind);
    const { left, right, length } = createStereo(0.44);
    addCobre(left, right, length, b.hz / COBRE_REF_HZ, 1.75, 0.64, -0.14, 0.0, 0.18, b.warmth);
    addCobre(left, right, length, (b.hz * 1.25) / COBRE_REF_HZ, 1.65, 0.62, 0.14, 0.075, 0.18, b.warmth + 0.08);
    addNoise(left, right, length, b.metal ? 1650 : 720, 360, 28, 0.16, 0, 3209 + kind, 0.01, 0.003);
    return finalizePcm(left, right, 0.6, 0.05);
}

function renderBuildingUpgradeProgress(kind: number): StereoPcm {
    const b = toneFor(kind);
    const { left, right, length } = createStereo(0.14);
    addCobre(left, right, length, (b.hz * 1.12) / COBRE_REF_HZ, 3.2, 0.36, 0, 0, 0.12, b.warmth * 0.75);
    return finalizePcm(left, right, 0.24, 0.03);
}

function renderBuildingComplete(kind: number): StereoPcm {
    const b = toneFor(kind);
    const { left, right, length } = createStereo(0.6);
    addCobre(left, right, length, b.hz / COBRE_REF_HZ, 1.45, 0.66, -0.18, 0.0, 0.18, b.warmth);
    addCobre(left, right, length, (b.hz * 1.25) / COBRE_REF_HZ, 1.45, 0.6, 0.08, 0.08, 0.16, b.warmth + 0.06);
    addCobre(left, right, length, (b.hz * 1.5) / COBRE_REF_HZ, 1.4, 0.62, 0.2, 0.16, 0.16, b.warmth + 0.1);
    addPartial(left, right, length, b.hz * 2.0, 4.8, 0.14, 0, 0.2, 0.006);
    return finalizePcm(left, right, 0.66, 0.06);
}

function renderBuildingSelect(kind: number): StereoPcm {
    const b = toneFor(kind);
    const { left, right, length } = createStereo(0.18);
    addCobre(left, right, length, b.hz / COBRE_REF_HZ, 2.7, 0.5, 0, 0, 0.14, b.warmth * 0.8);
    return finalizePcm(left, right, 0.34, 0.035);
}

function renderBuildingModeEnter(subtype: number): StereoPcm {
    const exit = subtype === BuildingModeSubtype.Exit;
    const { left, right, length } = createStereo(exit ? 0.18 : 0.26);
    if (exit) {
        addNoiseSweep(left, right, length, 1100, 460, 1.7, 0.12, 0.14, 0.12, -0.12, 3307, 0, 0.15);
        addCobre(left, right, length, 0.5, 2.8, 0.42, 0, 0.01, 0.1, 0.36);
    } else {
        addNoiseSweep(left, right, length, 480, 1240, 1.6, 0.18, 0.16, -0.14, 0.14, 3313, 0, 0.22);
        addCobre(left, right, length, subtype === BuildingModeSubtype.Enter ? 0.562 : 0.72, 2.2, 0.5, 0, 0.018, 0.14, 0.5);
    }
    return finalizePcm(left, right, 0.34, 0.035);
}

function renderArsenalQueued(subtype: number): StereoPcm {
    const { left, right, length } = createStereo(0.3);
    if (subtype === ArsenalActionSubtype.Cancel) {
        addCobre(left, right, length, 0.48, 2.6, 0.46, 0, 0, 0.1, 0.32);
        return finalizePcm(left, right, 0.34, 0.03);
    }
    if (subtype === ArsenalActionSubtype.QueueWarship) {
        addNoiseSweep(left, right, length, 320, 920, 1.4, 0.22, 0.18, -0.16, 0.16, 3407, 0, 0.22);
        addCobre(left, right, length, 0.5, 2.0, 0.54, 0, 0.015, 0.16, 0.52);
    } else if (subtype === ArsenalActionSubtype.QueueNuke) {
        addSubDrop(left, right, length, 108, 56, 14, 8.2, 0.44, 1.5, 0.12);
        addCobre(left, right, length, 0.375, 1.9, 0.52, 0, 0.02, 0.18, 0.55);
    } else {
        addCobre(left, right, length, 0.66, 2.1, 0.52, -0.08, 0.0, 0.18, 0.65);
        addPartial(left, right, length, 587.33, 12, 0.14, 0.1, 0.055, 0.003);
    }
    return finalizePcm(left, right, 0.46, 0.04);
}

/** Demolition material, from the Era of the highest building that fell (docs/city-wipe-vfx.md § Sonido). */
const enum DemolitionMaterial {
    Wood = 0,
    Stone = 1,
    Metal = 2,
    Glass = 3,
}

/**
 * Subtype: size tier (bits 0–1), material (bits 2–3) and a City that fell (bit 4). The base
 * thump and debris sweep stay; the material adds its crunch on top and a City a deep collapse.
 */
function renderBuildingDemolished(subRaw: number, intensity: number): StereoPcm {
    const sub = Math.max(0, Math.round(subRaw));
    const tier = clamp(sub & 3, 0, 2);
    const material = ((sub >> 2) & 3) as DemolitionMaterial;
    const city = (sub & 16) !== 0;
    const scale = 0.72 + 0.28 * clamp(intensity, 0.2, 1);
    const { left, right, length } = createStereo(0.36 + tier * 0.16 + (city ? 0.4 : 0));
    addSubDrop(left, right, length, 118 - tier * 14, 42, 12, 5.8 - tier * 0.9, 0.54 * scale, 1.5, 0.16);
    addNoiseSweep(left, right, length, 980 - tier * 140, 220, 1.2, 0.28 + tier * 0.12, 0.3 * scale, -0.18, 0.18, 3511 + tier, 0.01, 0.1);
    addNoise(left, right, length, 420, 220, 16, 0.2 * scale, 0.12, 3529 + tier, 0.04, 0.006);
    const crunch = 0.5 + 0.25 * tier;
    if (material === DemolitionMaterial.Wood) {
        // Planks snapping: dry cracks with a hollow knock.
        [0.02, 0.07, 0.12, 0.2].forEach((at, i) => {
            addNoise(left, right, length, 1700 + 260 * i, 900, 70, 0.2 * scale * crunch, (i % 2 ? 0.25 : -0.25), 3541 + i, at, 0.001);
        });
        addPartial(left, right, length, 182, 26, 0.12 * scale * crunch, 0, 0.03);
    } else if (material === DemolitionMaterial.Stone) {
        // Masonry: a low grinding slide and two heavy blocks landing.
        addNoiseSweep(left, right, length, 620, 170, 0.9, 0.34 + 0.1 * tier, 0.24 * scale * crunch, 0.12, -0.12, 3553, 0.03, 0.2);
        addPartial(left, right, length, 92, 18, 0.16 * scale * crunch, -0.15, 0.08);
        addPartial(left, right, length, 78, 16, 0.14 * scale * crunch, 0.15, 0.19);
    } else if (material === DemolitionMaterial.Metal) {
        // Steel and rebar: a bent-girder creak over two inharmonic clangs.
        addNoiseSweep(left, right, length, 1400, 650, 6, 0.3 + 0.08 * tier, 0.12 * scale * crunch, -0.2, 0.2, 3567, 0.02, 0.3);
        addPartial(left, right, length, 523, 9, 0.07 * scale * crunch, -0.2, 0.05);
        addPartial(left, right, length, 1307, 12, 0.05 * scale * crunch, 0.2, 0.06);
    } else {
        // Glass: a bright shatter and a few tinkles falling after it.
        addNoise(left, right, length, 6200, 3200, 38, 0.16 * scale * crunch, 0, 3581, 0.015, 0.001);
        [3100, 4250, 5330, 3720].forEach((hz, i) => {
            addPartial(left, right, length, hz, 26, 0.05 * scale * crunch, (i % 2 ? 0.3 : -0.3), 0.04 + 0.06 * i);
        });
    }
    if (city) {
        // A whole City coming down: a deep, long rumble under the rest.
        addSubDrop(left, right, length, 64, 30, 3, 2.2, 0.42 * scale, 1.5, 0.1, 0.06);
        addNoiseSweep(left, right, length, 360, 90, 0.8, 0.7, 0.18 * scale, -0.1, 0.1, 3593, 0.1, 0.25);
    }
    return finalizePcm(left, right, 0.6 + tier * 0.06 + (city ? 0.04 : 0), 0.08);
}

function renderGoldFlow(subtype: number, intensity: number): StereoPcm {
    // Clean restrained bronze/gold chime — zero static or casino chirping.
    const w = 0.65 + 0.35 * clamp(intensity, 0.1, 1);
    const { left, right, length } = createStereo(subtype === GoldFlowAudioSubtype.Bounty ? 0.32 : 0.18);
    if (subtype === GoldFlowAudioSubtype.Spend) {
        addPartial(left, right, length, 392.0, 22, 0.26 * w, 0.12, 0.0, 0.002);
        addPartial(left, right, length, 293.66, 18, 0.28 * w, 0.08, 0.028, 0.002);
        return finalizePcm(left, right, 0.28, 0.03);
    }
    addPartial(left, right, length, 587.33, 12, 0.3 * w, -0.1, 0.0, 0.002); // D5
    addPartial(left, right, length, 880.0, 16, 0.16 * w, 0.1, 0.012, 0.002); // A5
    if (subtype === GoldFlowAudioSubtype.Bounty) {
        addPartial(left, right, length, 739.99, 10, 0.26 * w, 0.14, 0.065, 0.002); // F#5
        addPartial(left, right, length, 1174.66, 14, 0.15 * w, -0.14, 0.11, 0.002); // D6
    }
    return finalizePcm(left, right, subtype === GoldFlowAudioSubtype.Bounty ? 0.36 : 0.26, 0.035);
}

const pPlace = createPcmPlayer((k) => renderBuildingPlace(Number(k)));
const pUpgrade = createPcmPlayer((k) => renderBuildingUpgrade(Number(k)));
const pProg = createPcmPlayer((k) => renderBuildingUpgradeProgress(Number(k)));
const pComplete = createPcmPlayer((k) => renderBuildingComplete(Number(k)));
const pSelect = createPcmPlayer((k) => renderBuildingSelect(Number(k)));
const pMode = createPcmPlayer((k) => renderBuildingModeEnter(Number(k)));
const pQueue = createPcmPlayer((k) => renderArsenalQueued(Number(k)));
const pDemo = createPcmPlayer((k) => {
    const [t, i] = k.split(":").map(Number);
    return renderBuildingDemolished(t, i);
});
const pGold = createPcmPlayer((k) => {
    const [s, i] = k.split(":").map(Number);
    return renderGoldFlow(s, i);
});

export const playBuildingPlace = (v: VoiceRenderCtx, kind: number) => pPlace(v, String(kind), 0.88);
export const playBuildingUpgrade = (v: VoiceRenderCtx, kind: number) => pUpgrade(v, String(kind), 0.84);
export const playBuildingUpgradeProgress = (v: VoiceRenderCtx, kind: number) => pProg(v, String(kind), 0.72);
export const playBuildingComplete = (v: VoiceRenderCtx, kind: number) => pComplete(v, String(kind), 0.88);
export const playBuildingSelect = (v: VoiceRenderCtx, kind: number) => pSelect(v, String(kind), 0.82);
export const playBuildingModeEnter = (v: VoiceRenderCtx, sub: number) => pMode(v, String(sub), 0.82);
export const playArsenalQueued = (v: VoiceRenderCtx, sub: number) => pQueue(v, String(sub), 0.82);
export const playBuildingDemolished = (v: VoiceRenderCtx, tier: number, int: number) =>
    pDemo(v, `${clamp(Math.round(tier), 0, 2)}:${Math.round(clamp(int, 0.2, 1) * 2) / 2}`, 0.86);
export const playGoldFlow = (v: VoiceRenderCtx, sub: number, int: number) =>
    pGold(v, `${sub}:${Math.round(clamp(int, 0.1, 1) * 2) / 2}`, 0.76);
