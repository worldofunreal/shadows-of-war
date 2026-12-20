import { clamp, play, type Sound, type VoiceRenderCtx } from "../dsp.ts";
import { fold, pod, sprout, trill } from "../instruments.ts";
import {
    ArsenalActionSubtype,
    BuildingAudioKind as Kind,
    BuildingModeSubtype,
    GoldFlowAudioSubtype,
    type CueTrigger,
} from "../types.ts";

// Each building keeps its own register and texture through selection, works and opening.
const buildings: Record<number, { hz: number; voice: Sound }> = {
    [Kind.City]: { hz: 196, voice: "canopy" },
    [Kind.Tower]: { hz: 368, voice: "call" },
    [Kind.TradingPost]: { hz: 230, voice: "soil" },
    [Kind.Port]: { hz: 284, voice: "surf" },
    [Kind.MilitaryCamp]: { hz: 174, voice: "answer" },
    [Kind.SAM]: { hz: 512, voice: "cicada" },
    [Kind.MissileSilo]: { hz: 139, voice: "rupture" },
};
function building(t: CueTrigger) {
    return buildings[Math.round(t.subtype)] ?? buildings[Kind.City];
}

export function synthBuildingPlace(v: VoiceRenderCtx, t: CueTrigger): void {
    const b = building(t);
    play(v, "sink", 0.81);
    pod(v, 175, 0.57, 0.013);
    play(v, b.voice, 0.39, { at: 0.035 });
    if (t.subtype === Kind.TradingPost) {
        sprout(v, 230, 0.27, 0.016, 0.35, 7);
        play(v, "canopy", 0.24, { at: 0.194, rate: 1.12 });
        play(v, "cicada", 0.137, { at: 0.387, rate: 1.28, pan: 0.58 });
        trill(v, 1440, 0.161, 0.464, -0.37);
    } else {
        pod(v, b.hz, 0.39, 0.088, 0.23);
        play(v, "soil", 0.23, { at: 0.119, length: 0.34 });
        if (t.subtype === Kind.Port) play(v, "spray", 0.3, { at: 0.171 });
        if (t.subtype === Kind.SAM || t.subtype === Kind.MissileSilo) play(v, "inward", 0.33, { at: 0.24 });
    }
}

export function synthBuildingUpgrade(v: VoiceRenderCtx, t: CueTrigger): void {
    const b = building(t);
    play(v, "inward", 0.43);
    play(v, b.voice, 0.32, { at: 0.073, length: 0.45 });
    pod(v, b.hz, 0.47, 0.101);
    play(v, "rise", 0.42, { at: 0.142, rate: 1.46 });
}

export function synthBuildingUpgradeProgress(v: VoiceRenderCtx, t: CueTrigger): void {
    const b = building(t);
    pod(v, b.hz * (0.94 + 0.12 * v.rng()), 0.27, 0, v.rng() * 0.38 - 0.19, 0.059);
    play(v, "pollen", 0.11, { at: 0.01, rate: 1.32, length: 0.061 });
}

export function synthBuildingComplete(v: VoiceRenderCtx, t: CueTrigger): void {
    const b = building(t);
    play(v, b.voice, 0.34, { rate: 1.12 });
    sprout(v, Math.min(285, b.hz), 0.36, 0.014, 0.216, 4);
    play(v, "bloom", 0.33, { at: 0.141 });
    trill(v, 962 + 2.24 * b.hz, 0.21, 0.225, 0.28);
}

export function synthBuildingSelect(v: VoiceRenderCtx, t: CueTrigger): void {
    const b = building(t);
    pod(v, b.hz, 0.41);
    play(v, b.voice, 0.21, { rate: 1.38, length: b.voice === "canopy" ? 0.26 : 0.16 });
}

export function synthBuildingModeEnter(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === BuildingModeSubtype.Exit) return fold(v, 0.33, 1.33);
    const enter = t.subtype === BuildingModeSubtype.Enter;
    play(v, "soil", enter ? 0.34 : 0.21, { length: enter ? 0.32 : 0.16, rate: 1.38 });
    pod(v, enter ? 201 : 372, 0.39, 0.022);
    if (enter) play(v, "call", 0.29, { at: 0.046 });
}

export function synthArsenalQueued(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === ArsenalActionSubtype.Cancel) return fold(v, 0.42);
    if (t.subtype === ArsenalActionSubtype.QueueWarship) play(v, "surf", 0.35, { rate: 1.38 });
    else if (t.subtype === ArsenalActionSubtype.QueueNuke) play(v, "croak", 0.43);
    else play(v, "cicada", 0.33, { rate: 1.35 });
    pod(v, 237, 0.46, 0.024);
    play(v, "inward", 0.33, { at: 0.099 });
}

export function synthBuildingDemolished(v: VoiceRenderCtx, t: CueTrigger): void {
    const tier = clamp(Math.round(t.subtype), 0, 2);
    const rate = 1.35 - tier * 0.25;
    play(v, "rupture", 0.31 + 0.24 * t.intensity, { rate, length: 0.25 + tier * 0.14 });
    play(v, "fall", 0.3, { at: 0.039, rate });
    play(v, "sink", 0.39 + t.intensity * 0.23, { at: 0.049, rate });
    if (tier === 2) play(v, "soil", 0.29, { at: 0.22 });
}

export function synthGoldFlow(v: VoiceRenderCtx, t: CueTrigger): void {
    // Placement, upgrade, interception and death already have their own bodies.
    const gain = 0.19 + 0.15 * t.intensity;
    if (t.subtype === GoldFlowAudioSubtype.Spend) {
        play(v, "inward", gain * 0.64, { rate: 1.67, pan: 0.14 });
        return;
    }
    pod(v, 612, gain, 0, -0.18);
    play(v, "pollen", gain * 0.68, { at: 0.016 });
    if (t.subtype === GoldFlowAudioSubtype.Bounty) {
        pod(v, 866, gain * 0.78, 0.06, 0.18);
        play(v, "spray", gain * 0.63, { at: 0.072, rate: 1.27 });
    }
}
