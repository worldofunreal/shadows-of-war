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
import {
    AbilityAudioFamily,
    BetrayalSubtype,
    EmoteAudioKind,
    FleetOrderSubtype,
    MatchPhaseAudioKind,
    NukeAudioLevel,
    ResourceAudioSubtype,
    TradeDeliveryAudioSubtype,
} from "./types.ts";

// ── Diplomacy ─────────────────────────────────────────────────────────────────

function renderAllianceRequest(): StereoPcm {
    const { left, right, length } = createStereo(0.46);
    addNoiseSweep(left, right, length, 520, 1280, 1.6, 0.16, 0.14, -0.2, 0.2, 4101, 0, 0.22);
    addCobre(left, right, length, 0.625, 1.6, 0.56, -0.14, 0.02, 0.14, 0.58);
    addCobre(left, right, length, 0.75, 1.55, 0.52, 0.18, 0.11, 0.12, 0.62);
    return finalizePcm(left, right, 0.52, 0.05);
}

function renderAllianceFormed(): StereoPcm {
    const { left, right, length } = createStereo(0.84);
    addPartial(left, right, length, 146.83, 2.5, 0.24, 0, 0.0, 0.015);
    addCobre(left, right, length, 0.5, 1.3, 0.62, -0.28, 0.0, 0.16, 0.62);
    addCobre(left, right, length, 0.625, 1.25, 0.56, 0.28, 0.095, 0.14, 0.64);
    addCobre(left, right, length, 0.75, 1.25, 0.6, 0.0, 0.2, 0.16, 0.68);
    addPartial(left, right, length, 440.0, 2.8, 0.18, -0.18, 0.22, 0.014);
    addPartial(left, right, length, 587.33, 3.2, 0.12, 0.18, 0.26, 0.016);
    return finalizePcm(left, right, 0.62, 0.07);
}

function renderAllianceEnded(): StereoPcm {
    const { left, right, length } = createStereo(0.46);
    addCobre(left, right, length, 0.625, 1.75, 0.52, -0.18, 0.0, 0.12, 0.42);
    addCobre(left, right, length, 0.44, 1.5, 0.54, 0.18, 0.09, 0.12, 0.36);
    return finalizePcm(left, right, 0.48, 0.055);
}

function renderBetrayal(victim: boolean): StereoPcm {
    // Tense bronze/steel discord (no frog croak, no cicada).
    const { left, right, length } = createStereo(victim ? 1.12 : 0.72);
    addSubDrop(left, right, length, victim ? 96 : 112, 42, 11, victim ? 3.2 : 5.2, victim ? 0.64 : 0.5, 1.5, 0.16);
    addPartial(left, right, length, 146.83, 2.6, 0.32, -0.22, 0.0, 0.004); // D3
    addPartial(left, right, length, 155.56, 2.8, 0.28, 0.22, 0.018, 0.004); // Eb3 tense minor second
    addPartial(left, right, length, 207.65, 3.4, 0.2, -0.14, 0.06, 0.005); // Ab3 tritone
    addNoise(left, right, length, 1850, 620, 26, victim ? 0.22 : 0.16, 0.16, 4209, 0.0, 0.002);
    if (victim) {
        addPartial(left, right, length, 73.42, 1.9, 0.34, 0, 0.12, 0.012);
        addPartial(left, right, length, 138.59, 2.4, 0.2, 0.24, 0.18, 0.014);
        addNoiseSweep(left, right, length, 1200, 320, 1.8, 0.42, 0.18, -0.24, 0.24, 4229, 0.08, 0.14);
    }
    return finalizePcm(left, right, victim ? 0.78 : 0.64, 0.07);
}

function renderResourceTransfer(subtype: number): StereoPcm {
    const { left, right, length } = createStereo(0.38);
    switch (subtype) {
        case ResourceAudioSubtype.Rejected:
            addCobre(left, right, length, 0.5, 2.5, 0.5, -0.08, 0, 0.12, 0.32);
            addCobre(left, right, length, 0.42, 2.4, 0.48, 0.08, 0.065, 0.1, 0.28);
            return finalizePcm(left, right, 0.4, 0.04);
        case ResourceAudioSubtype.HelpCall:
            addCobre(left, right, length, 0.66, 1.65, 0.56, -0.18, 0, 0.14, 0.58);
            addCobre(left, right, length, 0.88, 1.55, 0.54, 0.18, 0.095, 0.14, 0.64);
            return finalizePcm(left, right, 0.52, 0.045);
        case ResourceAudioSubtype.Requested:
            addCobre(left, right, length, 0.75, 1.9, 0.54, 0, 0, 0.14, 0.55);
            return finalizePcm(left, right, 0.42, 0.04);
        case ResourceAudioSubtype.Received:
            addPartial(left, right, length, 587.33, 11, 0.28, -0.14, 0.0, 0.003);
            addPartial(left, right, length, 739.99, 10, 0.24, 0.14, 0.065, 0.003);
            addPartial(left, right, length, 880.0, 12, 0.18, 0.0, 0.13, 0.003);
            return finalizePcm(left, right, 0.42, 0.04);
        default:
            addCobre(left, right, length, 0.72, 1.9, 0.5, -0.12, 0, 0.14, 0.58);
            addPartial(left, right, length, 587.33, 12, 0.2, 0.14, 0.05, 0.003);
            return finalizePcm(left, right, 0.4, 0.04);
    }
}

function renderHeroAbility(family: number): StereoPcm {
    const { left, right, length } = createStereo(0.58);
    const rootRates = [0.375, 0.5, 0.66, 0.625, 0.44, 0.562, 0.75, 0.42, 0.54];
    const rate = rootRates[clamp(Math.round(family), 0, rootRates.length - 1)];
    if (family === AbilityAudioFamily.Strength || family === AbilityAudioFamily.Conquest) {
        addSubDrop(left, right, length, 116, 56, 15, 6.8, 0.48, 1.5, 0.12);
    } else if (family === AbilityAudioFamily.Naval) {
        addNoiseSweep(left, right, length, 320, 1100, 1.4, 0.36, 0.24, -0.22, 0.22, 4307, 0, 0.24);
    } else {
        addNoiseSweep(left, right, length, 480, 1240, 1.7, 0.24, 0.14, -0.18, 0.18, 4327 + family, 0, 0.22);
    }
    addCobre(left, right, length, rate, 1.4, 0.68, -0.18, 0.0, 0.2, 0.6);
    addCobre(left, right, length, rate * 1.498, 1.35, 0.58, 0.18, 0.075, 0.18, 0.66);
    if (family === AbilityAudioFamily.Income) {
        addPartial(left, right, length, 880.0, 11, 0.16, 0.16, 0.13, 0.003);
    }
    return finalizePcm(left, right, 0.64, 0.06);
}

function renderEmote(kind: number): StereoPcm {
    const { left, right, length } = createStereo(0.32);
    switch (kind) {
        case EmoteAudioKind.Help:
            addCobre(left, right, length, 0.75, 1.9, 0.54, -0.12, 0, 0.14, 0.62);
            addCobre(left, right, length, 1.0, 1.8, 0.48, 0.12, 0.08, 0.12, 0.65);
            break;
        case EmoteAudioKind.Threat:
            addCobre(left, right, length, 0.42, 1.65, 0.62, -0.12, 0, 0.18, 0.45);
            addPartial(left, right, length, 155.56, 6.2, 0.22, 0.14, 0.03, 0.004);
            break;
        case EmoteAudioKind.Celebrate:
            addCobre(left, right, length, 0.75, 1.9, 0.52, -0.16, 0, 0.14, 0.65);
            addCobre(left, right, length, 0.945, 1.8, 0.5, 0.0, 0.055, 0.12, 0.68);
            addCobre(left, right, length, 1.125, 1.75, 0.46, 0.16, 0.11, 0.12, 0.7);
            break;
        default:
            addCobre(left, right, length, 0.68, 2.2, 0.48, 0, 0, 0.12, 0.55);
            break;
    }
    return finalizePcm(left, right, 0.48, 0.04);
}

// ── Match ─────────────────────────────────────────────────────────────────────

function renderMatchPhaseStart(kind: number): StereoPcm {
    const playing = kind === MatchPhaseAudioKind.Playing;
    const { left, right, length } = createStereo(playing ? 0.92 : 0.62);
    if (playing) {
        addSubDrop(left, right, length, 98, 56, 12, 4.2, 0.5, 1.5, 0.12);
        addCobre(left, right, length, 0.5, 1.25, 0.68, -0.22, 0.0, 0.2, 0.65);
        addCobre(left, right, length, 0.75, 1.2, 0.66, 0.22, 0.11, 0.18, 0.72);
        addCobre(left, right, length, 1.0, 1.15, 0.56, 0.0, 0.24, 0.16, 0.74);
        return finalizePcm(left, right, 0.68, 0.07);
    }
    addCobre(left, right, length, 0.44, 1.4, 0.6, -0.14, 0.0, 0.16, 0.52);
    addCobre(left, right, length, 0.625, 1.35, 0.56, 0.16, 0.12, 0.14, 0.58);
    return finalizePcm(left, right, 0.56, 0.06);
}

function renderActionError(): StereoPcm {
    const { left, right, length } = createStereo(0.24);
    addCobre(left, right, length, 0.44, 2.7, 0.5, -0.08, 0.0, 0.12, 0.34);
    addCobre(left, right, length, 0.375, 2.6, 0.48, 0.08, 0.065, 0.1, 0.3);
    return finalizePcm(left, right, 0.42, 0.035);
}

// ── Naval & Trade ─────────────────────────────────────────────────────────────

function renderTransportLaunch(): StereoPcm {
    const { left, right, length } = createStereo(0.56);
    addNoiseSweep(left, right, length, 240, 820, 1.2, 0.44, 0.32, -0.26, 0.26, 5101, 0, 0.28);
    addPartial(left, right, length, 110.0, 3.8, 0.22, -0.1, 0.02, 0.02);
    addCobre(left, right, length, 0.5, 1.7, 0.42, 0.14, 0.05, 0.14, 0.42);
    return finalizePcm(left, right, 0.54, 0.06);
}

function renderTransportLanded(): StereoPcm {
    const { left, right, length } = createStereo(0.46);
    addSubDrop(left, right, length, 112, 54, 16, 7.6, 0.48, 1.5, 0.12);
    addNoiseSweep(left, right, length, 920, 340, 1.5, 0.28, 0.24, -0.18, 0.18, 5209, 0.02, 0.18);
    addCobre(left, right, length, 0.52, 1.85, 0.48, 0, 0.03, 0.16, 0.45);
    return finalizePcm(left, right, 0.58, 0.05);
}

function renderFleetOrder(patrol: boolean): StereoPcm {
    const { left, right, length } = createStereo(patrol ? 0.36 : 0.26);
    addNoiseSweep(left, right, length, 420, 960, 1.5, 0.2, 0.18, -0.16, 0.16, 5303, 0, 0.22);
    addCobre(left, right, length, patrol ? 0.625 : 0.562, 1.8, 0.58, 0, 0.014, 0.16, 0.52);
    if (patrol) {
        addCobre(left, right, length, 0.75, 1.7, 0.48, 0.18, 0.095, 0.12, 0.56);
    }
    return finalizePcm(left, right, 0.52, 0.045);
}

function renderFleetRecallOrScuttle(scuttle: boolean): StereoPcm {
    const { left, right, length } = createStereo(scuttle ? 0.56 : 0.28);
    if (scuttle) {
        // Low weighty hull sink without "FFFFF" noise sweep.
        addSubDrop(left, right, length, 96, 38, 10, 4.4, 0.58, 1.5, 0.14);
        addPartial(left, right, length, 146.83, 4.2, 0.24, -0.12, 0.0, 0.01);
        addPartial(left, right, length, 110.0, 3.6, 0.26, 0.12, 0.11, 0.012);
        return finalizePcm(left, right, 0.54, 0.07);
    }
    // Calm two-step recall settle (no marimba, no noise sweep).
    addPartial(left, right, length, 220.0, 18, 0.34, 0.1, 0.0, 0.006);
    addPartial(left, right, length, 146.83, 15, 0.32, -0.1, 0.055, 0.008);
    return finalizePcm(left, right, 0.38, 0.05);
}

function renderWarshipSpawned(): StereoPcm {
    const { left, right, length } = createStereo(0.76);
    addSubDrop(left, right, length, 92, 46, 11, 3.8, 0.52, 1.5, 0.12);
    addNoiseSweep(left, right, length, 240, 780, 1.2, 0.5, 0.28, -0.26, 0.26, 5501, 0.02, 0.3);
    addCobre(left, right, length, 0.44, 1.4, 0.6, -0.18, 0.06, 0.18, 0.55);
    addCobre(left, right, length, 0.66, 1.35, 0.54, 0.18, 0.18, 0.16, 0.6);
    return finalizePcm(left, right, 0.66, 0.07);
}

function renderNavalShot(): StereoPcm {
    const { left, right, length } = createStereo(0.32);
    addSubDrop(left, right, length, 138, 46, 20, 9.8, 0.64, 1.5, 0.18);
    addNoise(left, right, length, 640, 420, 22, 0.34, 0, 5603, 0, 0.002);
    addNoise(left, right, length, 1950, 820, 34, 0.18, 0, 5609, 0.004, 0.001);
    return finalizePcm(left, right, 0.64, 0.045);
}

function renderNavalImpact(): StereoPcm {
    const { left, right, length } = createStereo(0.36);
    addSubDrop(left, right, length, 108, 44, 16, 8.2, 0.56, 1.5, 0.14);
    addNoiseSweep(left, right, length, 760, 260, 1.4, 0.28, 0.26, -0.16, 0.16, 5701, 0.01, 0.14);
    return finalizePcm(left, right, 0.58, 0.045);
}

function renderNavalSink(): StereoPcm {
    const { left, right, length } = createStereo(0.92);
    addSubDrop(left, right, length, 94, 34, 9, 3.0, 0.62, 1.5, 0.16);
    addNoiseSweep(left, right, length, 920, 180, 1.2, 0.72, 0.34, -0.26, 0.26, 5807, 0.02, 0.16);
    addPartial(left, right, length, 73.42, 2.2, 0.28, 0, 0.06, 0.015);
    return finalizePcm(left, right, 0.7, 0.08);
}

function renderTradeDelivered(isCart: boolean, intensity: number): StereoPcm {
    if (isCart) {
        const { left, right, length } = createStereo(0.24);
        addPartial(left, right, length, 493.88, 13, 0.28, 0, 0, 0.003);
        addPartial(left, right, length, 739.99, 15, 0.18, 0.1, 0.035, 0.003);
        return finalizePcm(left, right, 0.32, 0.035);
    }
    const w = 0.6 + 0.4 * clamp(intensity, 0.2, 1);
    const { left, right, length } = createStereo(0.56);
    addCobre(left, right, length, 0.75, 1.75, 0.54 * w, -0.18, 0.0, 0.14, 0.62);
    addCobre(left, right, length, 1.0, 1.65, 0.5 * w, 0.18, 0.095, 0.14, 0.66);
    if (intensity > 0.5) {
        addPartial(left, right, length, 739.99, 8.5, 0.2 * w, 0.24, 0.18, 0.004);
    }
    return finalizePcm(left, right, 0.48, 0.05);
}

function renderTradeCaptured(isCart: boolean): StereoPcm {
    const { left, right, length } = createStereo(0.42);
    addSubDrop(left, right, length, 128, 62, 18, 9.0, 0.42, 1.5, 0.12);
    addNoiseSweep(left, right, length, 820, 320, 1.6, 0.24, 0.2, -0.16, 0.16, 5903, 0, 0.18);
    addCobre(left, right, length, isCart ? 0.52 : 0.46, 1.85, 0.54, 0.12, 0.04, 0.16, 0.45);
    return finalizePcm(left, right, 0.52, 0.045);
}

// ── Nukes & Air Defense (smooth, sub-driven, zero static/sirens) ──────────────

function nukeRate(level: number): number {
    switch (level) {
        case NukeAudioLevel.Hydrogen:
            return 0.74;
        case NukeAudioLevel.MirvCarrier:
            return 0.88;
        case NukeAudioLevel.MirvWarhead:
            return 1.32;
        default:
            return 1.0;
    }
}

function renderNukeArmed(level: number): StereoPcm {
    const r = nukeRate(level);
    const { left, right, length } = createStereo(0.54);
    addPartial(left, right, length, 110 * r, 3.6, 0.3, -0.14, 0.0, 0.012);
    addPartial(left, right, length, 116.54 * r, 4.0, 0.22, 0.14, 0.06, 0.012); // tense semitone
    addCobre(left, right, length, 0.38 * r, 1.8, 0.48, 0, 0.08, 0.14, 0.45);
    return finalizePcm(left, right, 0.54, 0.06);
}

function renderNukeLaunch(level: number): StereoPcm {
    const r = nukeRate(level);
    const { left, right, length } = createStereo(0.95);
    addSubDrop(left, right, length, 72 * r, 118 * r, 2.8, 2.2, 0.52, 1.5, 0.1);
    addNoiseSweep(left, right, length, 180 * r, 1100 * r, 0.9, 0.84, 0.38, -0.22, 0.22, 7103, 0, 0.28);
    addNoiseSweep(left, right, length, 480 * r, 2200 * r, 1.1, 0.76, 0.2, 0.18, -0.18, 7109, 0.06, 0.32);
    return finalizePcm(left, right, 0.72, 0.08);
}

function renderMirvSplit(): StereoPcm {
    const { left, right, length } = createStereo(0.58);
    addNoiseSweep(left, right, length, 2400, 420, 1.2, 0.48, 0.32, -0.68, -0.12, 7207, 0.0, 0.14);
    addNoiseSweep(left, right, length, 2100, 380, 1.2, 0.48, 0.32, 0.68, 0.12, 7213, 0.04, 0.14);
    addPartial(left, right, length, 146.83, 4.8, 0.22, 0, 0.0, 0.008);
    return finalizePcm(left, right, 0.62, 0.06);
}

/** `bomb`: 0 Atom (thump and crackle), 1 Hydrogen (double thump, wind tail), 2 MIRV (short snap). */
function renderSamIntercept(bomb: number): StereoPcm {
    if (bomb === 2) {
        const { left, right, length } = createStereo(0.2);
        addNoiseSweep(left, right, length, 2400, 900, 1.8, 0.09, 0.3, -0.2, 0.2, 7331, 0.0, 0.08);
        addSubDrop(left, right, length, 190, 90, 22, 14, 0.28, 1.5, 0.1, 0.0);
        return finalizePcm(left, right, 0.5, 0.03);
    }
    if (bomb === 1) {
        const { left, right, length } = createStereo(0.95);
        addNoiseSweep(left, right, length, 900, 2600, 1.6, 0.12, 0.2, -0.24, 0.18, 7307, 0.0, 0.25);
        addSubDrop(left, right, length, 130, 46, 14, 7.0, 0.36, 1.5, 0.12, 0.05);
        addSubDrop(left, right, length, 118, 38, 12, 5.4, 0.55, 1.5, 0.14, 0.15);
        addNoiseSweep(left, right, length, 1400, 240, 1.2, 0.34, 0.26, 0.2, -0.2, 7321, 0.17, 0.12);
        addNoiseSweep(left, right, length, 700, 160, 0.7, 0.7, 0.2, -0.3, 0.3, 7339, 0.22, 0.3);
        return finalizePcm(left, right, 0.68, 0.12);
    }
    const { left, right, length } = createStereo(0.42);
    addNoiseSweep(left, right, length, 900, 2600, 1.6, 0.12, 0.24, -0.24, 0.18, 7307, 0.0, 0.25);
    addSubDrop(left, right, length, 146, 52, 16, 8.2, 0.5, 1.5, 0.14, 0.065);
    addNoiseSweep(left, right, length, 1600, 360, 1.3, 0.28, 0.28, 0.18, -0.18, 7321, 0.07, 0.12);
    return finalizePcm(left, right, 0.62, 0.045);
}

/**
 * `SamLaunch` (#71): ignition snap and a rising hiss, one grain per missile in the salvo (up to 3,
 * 0.07 s apart). Tier 1 low roar, tier 2 dry whistle, tier 3 electric hum.
 */
function renderSamLaunch(tier: number, grains: number): StereoPcm {
    const { left, right, length } = createStereo(0.5 + 0.07 * (grains - 1));
    for (let g = 0; g < grains; g++) {
        const at = 0.07 * g;
        const pan = (g - (grains - 1) / 2) * 0.3;
        const seed = 7351 + 13 * g + 101 * tier;
        addNoiseSweep(left, right, length, 3200, 1800, 2.0, 0.035, 0.3, pan, pan, seed, at, 0.05);
        if (tier === 1) {
            addNoiseSweep(left, right, length, 220, 700, 0.8, 0.42, 0.34, pan, pan * 0.5, seed + 1, at + 0.01, 0.2);
            addSubDrop(left, right, length, 70, 52, 4, 5, 0.26, 1.5, 0.2, at, pan);
        } else if (tier === 2) {
            addNoiseSweep(left, right, length, 1600, 4200, 2.4, 0.36, 0.26, pan, pan * 0.5, seed + 1, at + 0.01, 0.18);
        } else {
            addPartial(left, right, length, 220 + 30 * g, 6, 0.16, 0, at, 0.02);
            addPartial(left, right, length, 330 + 45 * g, 7, 0.1, 0, at, 0.02);
            addNoiseSweep(left, right, length, 2600, 5200, 3.0, 0.3, 0.12, pan, pan * 0.5, seed + 1, at + 0.01, 0.2);
        }
    }
    return finalizePcm(left, right, 0.56, 0.06);
}

/**
 * Layered nuke impact (docs/nuke-vfx.md § Sonido). Every bomb: the pressure-wave hit. Atom and
 * Hydrogen add a sub rumble when the shock wave reaches the outer radius and a filtered wind
 * tail under the mushroom; Hydrogen also opens with a 60 ms fission pre-snap and crackles
 * debris through its longer tail. MIRV warheads keep the short hit alone.
 */
function renderNukeImpact(level: number, intensity: number): StereoPcm {
    const r = nukeRate(level);
    const split = level === NukeAudioLevel.MirvWarhead;
    const hydrogen = level === NukeAudioLevel.Hydrogen;
    const w = 0.72 + 0.28 * clamp(intensity, 0.2, 1);
    const pre = hydrogen ? 0.06 : 0;
    // When the wave reaches the outer radius: `nuke_wave_time(1, crater_expand_duration(inner))`
    // in the client, 0.91 s for inner 12 and 1.05 s for the Hydrogen's 30.
    const waveEnd = hydrogen ? 1.05 : 0.91;
    const tail = hydrogen ? 2.5 : 1.5;
    const { left, right, length } = createStereo(split ? 0.92 : 0.5 + tail + 0.15);
    if (hydrogen) {
        addNoiseSweep(left, right, length, 3200, 1400, 2.0, 0.05, 0.3 * w, -0.15, 0.15, 7431, 0, 0.05);
        addSubDrop(left, right, length, 160, 80, 20, 16, 0.22 * w, 1.5, 0.1, 0);
    }
    // Smooth monumental pressure wave (deep sub drop + low broadband air roll, zero harsh crackle).
    addSubDrop(left, right, length, 92 * r, 28 * r, 5.2, split ? 2.8 : 1.55, 0.76 * w, 1.5, 0.09, 0.02 + pre);
    addPartial(left, right, length, 44 * r, split ? 2.2 : 1.25, 0.42 * w, 0, 0.03 + pre, 0.03);
    addNoiseSweep(
        left,
        right,
        length,
        540 * r,
        92,
        0.75,
        split ? 0.78 : 1.56,
        0.46 * w,
        -0.32,
        0.32,
        7411 + level,
        0.025 + pre,
        0.1,
    );
    if (split) {
        return finalizePcm(left, right, 0.74, 0.14);
    }
    addNoiseSweep(left, right, length, 1400, 180, 0.9, 1.15, 0.22 * w, 0.28, -0.28, 7417 + level, 0.04 + pre, 0.08);
    // The wave reaching the edge: a second, lower roll.
    addSubDrop(left, right, length, 70 * r, 30 * r, 3, hydrogen ? 1.4 : 2.2, 0.38 * w, 1.5, 0.08, waveEnd);
    // The mushroom's wind.
    addNoiseSweep(left, right, length, 700, 160, 0.6, tail, 0.2 * w, -0.4, 0.4, 7441 + level, 0.5, 0.35);
    if (hydrogen) {
        let seed = 7451;
        for (let i = 0; i < 9; i++) {
            seed = (seed * 1103515245 + 12345) >>> 0;
            const at = 0.6 + ((seed >>> 8) / 0xffffff) * 2.2;
            const pan = ((seed & 0xff) / 255) * 1.2 - 0.6;
            addNoiseSweep(left, right, length, 2600, 1200, 1.4, 0.025, 0.08 * w, pan, pan, seed & 0xffff, at, 0.1);
        }
    }
    return finalizePcm(left, right, 0.86, 0.14);
}

const pAllyReq = createPcmPlayer(() => renderAllianceRequest());
const pAllyForm = createPcmPlayer(() => renderAllianceFormed());
const pAllyEnd = createPcmPlayer(() => renderAllianceEnded());
const pBetray = createPcmPlayer((k) => renderBetrayal(k === "1"));
const pTransfer = createPcmPlayer((k) => renderResourceTransfer(Number(k)));
const pAbility = createPcmPlayer((k) => renderHeroAbility(Number(k)));
const pEmote = createPcmPlayer((k) => renderEmote(Number(k)));

const pPhase = createPcmPlayer((k) => renderMatchPhaseStart(Number(k)));
const pErr = createPcmPlayer(() => renderActionError());

const pTLaunch = createPcmPlayer(() => renderTransportLaunch());
const pTLand = createPcmPlayer(() => renderTransportLanded());
const pFOrder = createPcmPlayer((k) => renderFleetOrder(k === "1"));
const pFRecall = createPcmPlayer((k) => renderFleetRecallOrScuttle(k === "1"));
const pWSpawn = createPcmPlayer(() => renderWarshipSpawned());
const pNShot = createPcmPlayer(() => renderNavalShot());
const pNImp = createPcmPlayer(() => renderNavalImpact());
const pNSink = createPcmPlayer(() => renderNavalSink());
const pTradeOk = createPcmPlayer((k) => {
    const [c, i] = k.split(":").map(Number);
    return renderTradeDelivered(c === 1, i);
});
const pTradeCap = createPcmPlayer((k) => renderTradeCaptured(k === "1"));

const pNArm = createPcmPlayer((k) => renderNukeArmed(Number(k)));
const pNLaunch = createPcmPlayer((k) => renderNukeLaunch(Number(k)));
const pMirv = createPcmPlayer(() => renderMirvSplit());
const pSam = createPcmPlayer((k) => renderSamIntercept(Number(k)));
const pSamLaunch = createPcmPlayer((k) => {
    const [t, g] = k.split(":").map(Number);
    return renderSamLaunch(t, g);
});
const pNImpact = createPcmPlayer((k) => {
    const [l, i] = k.split(":").map(Number);
    return renderNukeImpact(l, i);
});

export const playAllianceRequest = (v: VoiceRenderCtx) => pAllyReq(v, "0", 0.86);
export const playAllianceFormed = (v: VoiceRenderCtx) => pAllyForm(v, "0", 0.9);
export const playAllianceEnded = (v: VoiceRenderCtx) => pAllyEnd(v, "0", 0.84);
export const playBetrayal = (v: VoiceRenderCtx, sub: number) => pBetray(v, sub === BetrayalSubtype.Victim ? "1" : "0", 0.92);
export const playResourceTransfer = (v: VoiceRenderCtx, sub: number) => pTransfer(v, String(sub), 0.84);
export const playHeroAbility = (v: VoiceRenderCtx, family: number) => pAbility(v, String(family), 0.88);
export const playEmote = (v: VoiceRenderCtx, kind: number) => pEmote(v, String(kind), 0.8);

export const playMatchPhaseStart = (v: VoiceRenderCtx, kind: number) => pPhase(v, String(kind), 0.9);
export const playActionError = (v: VoiceRenderCtx) => pErr(v, "0", 0.82);

export const playTransportLaunch = (v: VoiceRenderCtx) => pTLaunch(v, "0", 0.82);
export const playTransportLanded = (v: VoiceRenderCtx) => pTLand(v, "0", 0.84);
export const playFleetOrder = (v: VoiceRenderCtx, sub: number) => pFOrder(v, sub === FleetOrderSubtype.Patrol ? "1" : "0", 0.84);
export const playFleetRecallOrScuttle = (v: VoiceRenderCtx, sub: number) =>
    pFRecall(v, sub === FleetOrderSubtype.Scuttle ? "1" : "0", 0.84);
export const playWarshipSpawned = (v: VoiceRenderCtx) => pWSpawn(v, "0", 0.86);
export const playNavalShot = (v: VoiceRenderCtx) => pNShot(v, "0", 0.82);
export const playNavalImpact = (v: VoiceRenderCtx) => pNImp(v, "0", 0.84);
export const playNavalSink = (v: VoiceRenderCtx) => pNSink(v, "0", 0.88);
export const playTradeDelivered = (v: VoiceRenderCtx, sub: number, int: number) =>
    pTradeOk(v, `${sub === TradeDeliveryAudioSubtype.Cart ? 1 : 0}:${Math.round(clamp(int, 0.2, 1) * 2) / 2}`, 0.78);
export const playTradeCaptured = (v: VoiceRenderCtx, sub: number) => pTradeCap(v, sub === 0 ? "1" : "0", 0.84);

export const playNukeArmed = (v: VoiceRenderCtx, level: number) => pNArm(v, String(level), 0.86);
export const playNukeLaunch = (v: VoiceRenderCtx, level: number) => pNLaunch(v, String(level), 0.9);
export const playMirvSplit = (v: VoiceRenderCtx) => pMirv(v, "0", 0.88);
export const playSamIntercept = (v: VoiceRenderCtx, bomb: number) =>
    pSam(v, String(clamp(Math.round(bomb), 0, 2)), 0.88);
/** Subtype: tier − 1 (bits 0–1) | (grains − 1) << 2, as `SfxState::play_sam_launch` packs it. */
export const playSamLaunch = (v: VoiceRenderCtx, sub: number) =>
    pSamLaunch(v, `${clamp((sub & 3) + 1, 1, 3)}:${clamp(((sub >> 2) & 3) + 1, 1, 3)}`, 0.8);
export const playNukeImpact = (v: VoiceRenderCtx, level: number, int: number) =>
    pNImpact(v, `${level}:${Math.round(clamp(int, 0.2, 1) * 2) / 2}`, 0.95);
