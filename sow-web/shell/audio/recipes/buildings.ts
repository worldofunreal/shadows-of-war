/**
 * Buildings, Upgrades, Arsenal Production & Demolition Recipes (`buildings.ts`).
 *
 * Acoustic Identity (Clash of Clans / Rise of Kingdoms Craft):
 *   Every one of the 7 structures carries tactile physical foley when placed
 *   AND a signature flourish when completed:
 *     - City:        Marble foundation slam + royal civic brass & celesta
 *     - Tower:       Granite block seat + iron portcullis latch
 *     - TradingPost:     Forged hammer-on-anvil strike + pressurized steam hiss
 *     - Port:        Oak dock piling thud + multi-bubble harbor splash
 *     - MilitaryCamp:        Warm timber knock + acoustic Karplus-Strong harp fifth
 *     - SAM:         Hydraulic servo + machined double brass lock + radar chime
 *     - MissileSilo: Subterranean steel blast-door slam + bunker lock
 *   `BuildingComplete` blooms with a sweeping harp glissando, D Major9 celesta,
 *   and celebratory gold-coin sparkle in the 1.65 s golden hall.
 */

import {
    clamp,
    playBuffer,
    playFilteredNoise,
    playSubDrop,
    playTone,
    vary,
    type VoiceRenderCtx,
} from "../dsp.ts";
import {
    playAnvilCraft,
    playBronzeBell,
    playHarpPluck,
    playLiquidSplash,
    playLutePluck,
    playLuteStrum,
    playSteamPiston,
    playSteelImpact,
    playStereoWhoosh,
    playStringSwell,
    playTactilePop,
    playTaikoHit,
    playTimpani,
    playWarHorn,
} from "../instruments.ts";
import {
    ArsenalActionSubtype,
    BuildingAudioKind,
    BuildingModeSubtype,
    GoldFlowAudioSubtype,
    type CueTrigger,
} from "../types.ts";

/** `BuildingPlace` — Grounded AoE / Civ structure seating modulated by `BuildingAudioKind`. */
export function synthBuildingPlace(v: VoiceRenderCtx, t: CueTrigger): void {
    const kind = Math.round(t.subtype);

    // Universal grounded foundation placement punch
    playTaikoHit(v, {
        heavy: kind === BuildingAudioKind.City || kind === BuildingAudioKind.MissileSilo,
        pitch: vary(v.rng, 0.98, 0.05),
        gain: 0.42,
        rimCrack: 0.3,
        wetSend: 0.26,
    });

    switch (kind) {
        case BuildingAudioKind.City:
            // Monumental stone masonry seat + civic bronze bell + warm stone hall
            playTactilePop(v, { material: "stone", pitch: 0.92, delay: 0.008, gain: 0.44, shimmerSend: 0.22 });
            playBronzeBell(v, { freq: 293.66, delay: 0.02, decay: 0.85, gain: 0.22, hall: true, bright: 0.9 });
            playStringSwell(v, [293.66, 440.0], { delay: 0.03, attack: 0.04, decay: 0.38, gain: 0.18, goldenHall: true });
            break;

        case BuildingAudioKind.TradingPost:
            // Mercantile counter: carved oak thud + ledger brass latch + dry sovereign coin + lute pluck
            playTactilePop(v, { material: "wood", pitch: 1.04, popBend: 1.14, delay: 0.006, gain: 0.36 });
            playBuffer(v, { buffer: v.bank.brassLatch[0], delay: 0.014, rate: 1.08, gain: 0.26, shimmerSend: 0.18 });
            playBuffer(v, {
                buffer: v.bank.goldCoin[0],
                delay: 0.024,
                rate: vary(v.rng, 0.94, 0.004),
                decay: 0.14,
                gain: 0.18,
                filterType: "bandpass",
                filterFreq: 2300,
                filterQ: 0.9,
                shimmerSend: 0.2,
            });
            playLutePluck(v, { freq: 440.0, delay: 0.028, decay: 0.44, gain: 0.22, pan: 0.2, hall: true });
            break;

        case BuildingAudioKind.Port:
            // Heavy oak piling slam + foaming multi-bubble harbor splash + ship's bronze bell
            playBuffer(v, {
                buffer: v.bank.woodThock[1],
                delay: 0.006,
                rate: vary(v.rng, 0.88, 0.05),
                gain: 0.46,
                wetSend: 0.26,
            });
            playLiquidSplash(v, { delay: 0.018, decay: 0.34, pitch: 0.98, gain: 0.34, heavy: false });
            playBronzeBell(v, { freq: 392.0, delay: 0.032, decay: 0.68, gain: 0.18, hall: true, bright: 0.9 });
            break;

        case BuildingAudioKind.MilitaryCamp:
            // Barracks parade drum + blacksmith anvil tap + disciplined D4 war horn call
            playBuffer(v, { buffer: v.bank.woodThock[1], delay: 0.006, rate: vary(v.rng, 1.04, 0.04), gain: 0.4, wetSend: 0.24 });
            playAnvilCraft(v, { pitch: 1.08, delay: 0.016, gain: 0.26 });
            playWarHorn(v, {
                freq: 293.66, // D4 crisp barracks muster call
                delay: 0.026,
                attack: 0.022,
                hold: 0.03,
                decay: 0.26,
                gain: 0.24,
                warmth: 0.96,
                hall: true,
            });
            break;

        case BuildingAudioKind.SAM:
            // Hydraulic pneumatic seat + double machined brass lock + bronze radar chime
            playFilteredNoise(v, {
                color: "pink",
                attack: 0.004,
                decay: 0.1,
                gain: 0.22,
                filterType: "bandpass",
                filterFreq: 3100,
                filterFreqEnd: 1200,
                filterQ: 2.0,
            });
            playBuffer(v, { buffer: v.bank.brassLatch[0], delay: 0.012, rate: 1.12, gain: 0.36 });
            playBuffer(v, { buffer: v.bank.brassLatch[1], delay: 0.055, rate: 1.24, gain: 0.28 });
            playBronzeBell(v, {
                freq: 587.33,
                delay: 0.05,
                decay: 0.24,
                gain: 0.14,
                hall: true,
                bright: 0.9,
            });
            break;

        case BuildingAudioKind.MissileSilo:
            // Colossal armored blast-door slam + subterranean steel seal
            playSteelImpact(v, { heavy: true, pitch: 0.68, delay: 0.012, gain: 0.48, wetSend: 0.46 });
            playBuffer(v, { buffer: v.bank.brassLatch[1], delay: 0.045, rate: 0.72, gain: 0.38, wetSend: 0.32 });
            playFilteredNoise(v, {
                color: "brown",
                delay: 0.03,
                attack: 0.015,
                decay: 0.26,
                gain: 0.26,
                filterType: "lowpass",
                filterFreq: 680,
                filterFreqEnd: 180,
                wetSend: 0.36,
            });
            break;

        case BuildingAudioKind.Tower:
        default:
            // Fortified stone block + iron portcullis latch + blacksmith stone/iron tap
            playTactilePop(v, { material: "stone", pitch: 1.02, delay: 0.006, gain: 0.44 });
            playBuffer(v, { buffer: v.bank.brassLatch[1], delay: 0.02, rate: 0.94, gain: 0.3, wetSend: 0.24 });
            playAnvilCraft(v, { pitch: 0.94, delay: 0.03, gain: 0.18 });
            break;
    }
}

/**
 * `BuildingUpgrade` — Per-building AoE / Civ craftsmanship expansion (`subtype`: `BuildingAudioKind`).
 */
export function synthBuildingUpgrade(v: VoiceRenderCtx, t: CueTrigger): void {
    const kind = Math.round(t.subtype);

    switch (kind) {
        case BuildingAudioKind.City:
            playTimpani(v, { freq: 146.83, decay: 0.72, gain: 0.36 });
            playStringSwell(v, [293.66, 369.99, 440.0, 587.33], {
                delay: 0.015,
                attack: 0.04,
                hold: 0.05,
                decay: 0.48,
                gain: 0.24,
                brightness: 1.12,
                goldenHall: true,
            });
            playWarHorn(v, {
                freq: 293.66,
                delay: 0.02,
                attack: 0.024,
                hold: 0.02,
                decay: 0.12,
                gain: 0.24,
                warmth: 0.94,
                hall: true,
            });
            playWarHorn(v, {
                freq: 369.99,
                delay: 0.11,
                attack: 0.024,
                hold: 0.04,
                decay: 0.36,
                gain: 0.26,
                warmth: 0.98,
                hall: true,
            });
            playBronzeBell(v, { freq: 587.33, delay: 0.07, decay: 0.85, gain: 0.18, hall: true, bright: 0.92 });
            break;

        case BuildingAudioKind.TradingPost:
            playStereoWhoosh(v, { direction: 1, decay: 0.14, gain: 0.18, bright: false });
            playLuteStrum(v, [369.99, 440.0, 587.33], {
                delay: 0.012,
                stepSec: 0.038,
                gain: 0.24,
                decay: 0.56,
                panStart: -0.35,
                panEnd: 0.35,
                hall: true,
            });
            playBuffer(v, {
                buffer: v.bank.goldCoin[0],
                delay: 0.06,
                rate: vary(v.rng, 0.94, 0.004),
                decay: 0.15,
                gain: 0.18,
                filterType: "bandpass",
                filterFreq: 2300,
                filterQ: 0.9,
                pan: -0.18,
                shimmerSend: 0.24,
            });
            playBuffer(v, {
                buffer: v.bank.goldCoin[1],
                delay: 0.115,
                rate: vary(v.rng, 1.0, 0.004),
                decay: 0.16,
                gain: 0.18,
                filterType: "bandpass",
                filterFreq: 2300,
                filterQ: 0.9,
                pan: 0.18,
                shimmerSend: 0.26,
            });
            break;

        case BuildingAudioKind.Port:
            playTimpani(v, { freq: 110.0, decay: 0.62, gain: 0.32 });
            playLiquidSplash(v, { delay: 0.012, decay: 0.28, pitch: 1.04, gain: 0.24 });
            playWarHorn(v, {
                freq: 220.0,
                delay: 0.02,
                attack: 0.024,
                hold: 0.02,
                decay: 0.12,
                gain: 0.22,
                warmth: 0.9,
                hall: true,
            });
            playWarHorn(v, {
                freq: 293.66,
                delay: 0.11,
                attack: 0.024,
                hold: 0.04,
                decay: 0.36,
                gain: 0.24,
                warmth: 0.94,
                hall: true,
            });
            playBronzeBell(v, { freq: 392.0, delay: 0.055, decay: 0.78, gain: 0.17, hall: true, bright: 0.9 });
            break;

        case BuildingAudioKind.MilitaryCamp:
            playTimpani(v, { freq: 146.83, decay: 0.65, gain: 0.36 });
            playAnvilCraft(v, { pitch: 1.12, woodTap: true, delay: 0.01, gain: 0.26 });
            playWarHorn(v, {
                freq: 293.66,
                delay: 0.025,
                attack: 0.022,
                hold: 0.02,
                decay: 0.12,
                gain: 0.24,
                warmth: 0.98,
                hall: true,
            });
            playWarHorn(v, {
                freq: 440.0,
                delay: 0.115,
                attack: 0.024,
                hold: 0.04,
                decay: 0.36,
                gain: 0.26,
                warmth: 1.02,
                hall: true,
            });
            playStringSwell(v, [293.66, 440.0], {
                delay: 0.036,
                attack: 0.035,
                decay: 0.36,
                gain: 0.2,
                brightness: 1.08,
                goldenHall: true,
            });
            break;

        case BuildingAudioKind.SAM:
            playBuffer(v, { buffer: v.bank.brassLatch[0], rate: 1.16, decay: 0.055, gain: 0.22 });
            playBuffer(v, { buffer: v.bank.brassLatch[1], delay: 0.045, rate: 1.24, gain: 0.2 });
            playBronzeBell(v, {
                freq: 587.33,
                delay: 0.05,
                decay: 0.3,
                gain: 0.15,
                hall: true,
                bright: 0.9,
            });
            playStringSwell(v, [392.0, 587.33, 880.0], {
                delay: 0.016,
                attack: 0.03,
                decay: 0.38,
                gain: 0.22,
                brightness: 1.16,
            });
            break;

        case BuildingAudioKind.MissileSilo:
            playTimpani(v, { freq: 110.0, heavy: true, decay: 0.78, gain: 0.36 });
            playSteelImpact(v, { heavy: true, pitch: 0.78, delay: 0.01, gain: 0.3, wetSend: 0.34 });
            playSteamPiston(v, { delay: 0.018, decay: 0.3, pitch: 1.06, gain: 0.24, anvil: false });
            playWarHorn(v, { freq: 110.0, delay: 0.028, attack: 0.03, hold: 0.05, decay: 0.4, gain: 0.26, warmth: 0.76, hall: false });
            break;

        case BuildingAudioKind.Tower:
        default:
            playTimpani(v, { freq: 146.83, decay: 0.62, gain: 0.32 });
            playAnvilCraft(v, { pitch: 0.96, woodTap: true, delay: 0.008, gain: 0.24 });
            playStringSwell(v, [293.66, 440.0, 587.33], {
                delay: 0.02,
                attack: 0.035,
                decay: 0.42,
                gain: 0.22,
                brightness: 1.1,
                goldenHall: true,
            });
            break;
    }
}

/**
 * `GoldFlow` — Crystal-clean economy cues (`0` = Spend, `1` = Earn, `2` = Bounty).
 * Zero stacked clacks or chirpy sparkle noise — just pure gold resonance.
 */
export function synthGoldFlow(v: VoiceRenderCtx, t: CueTrigger): void {
    const kind = Math.round(t.subtype);
    const scale = clamp(t.intensity, 0.25, 1.0);

    if (kind === GoldFlowAudioSubtype.Spend) {
        playBuffer(v, {
            buffer: v.bank.leatherSnap,
            rate: vary(v.rng, 0.94, 0.03),
            decay: 0.06,
            gain: 0.22 + scale * 0.06,
            filterType: "lowpass",
            filterFreq: 1800,
        });
        playBuffer(v, {
            buffer: v.bank.goldCoin[0],
            delay: 0.016,
            rate: vary(v.rng, 0.75, 0.004), // E6 warm sovereign drop
            decay: 0.14,
            gain: 0.24 + scale * 0.08,
            filterType: "bandpass",
            filterFreq: 2200,
            filterQ: 0.9,
            shimmerSend: 0.22,
        });
        return;
    }

    if (kind === GoldFlowAudioSubtype.Bounty) {
        playStereoWhoosh(v, { direction: 1, decay: 0.1, gain: 0.13, bright: true });
        playBuffer(v, {
            buffer: v.bank.goldCoin[1],
            delay: 0.015,
            rate: vary(v.rng, 1.0, 0.004), // D7
            decay: 0.18,
            gain: 0.26 + scale * 0.07,
            filterType: "bandpass",
            filterFreq: 2500,
            filterQ: 0.85,
            pan: -0.18,
            shimmerSend: 0.36,
        });
        playBuffer(v, {
            buffer: v.bank.goldCoin[2],
            delay: 0.068,
            rate: vary(v.rng, 1.0, 0.004), // F#7
            decay: 0.18,
            gain: 0.26 + scale * 0.07,
            filterType: "bandpass",
            filterFreq: 2500,
            filterQ: 0.85,
            pan: 0.18,
            shimmerSend: 0.36,
        });
        playStringSwell(v, [587.33, 880.0], {
            delay: 0.025,
            attack: 0.03,
            hold: 0.02,
            decay: 0.28,
            gain: 0.16 + scale * 0.04,
            brightness: 1.12,
        });
        return;
    }

    // 1 · Earn: two crisp coins (A6 -> D7) + clean harmonic sine shimmer
    playBuffer(v, {
        buffer: v.bank.goldCoin[0],
        rate: vary(v.rng, 1.0, 0.004), // A6
        decay: 0.16,
        gain: 0.24 + scale * 0.07,
        filterType: "bandpass",
        filterFreq: 2400,
        filterQ: 0.85,
        pan: -0.14,
        shimmerSend: 0.32,
    });
    playBuffer(v, {
        buffer: v.bank.goldCoin[1],
        delay: 0.058,
        rate: vary(v.rng, 1.0, 0.004), // D7
        decay: 0.16,
        gain: 0.24 + scale * 0.07,
        filterType: "bandpass",
        filterFreq: 2400,
        filterQ: 0.85,
        pan: 0.14,
        shimmerSend: 0.32,
    });
    playTone(v, {
        type: "sine",
        freq: 880.0,
        delay: 0.055,
        attack: 0.008,
        decay: 0.22,
        gain: 0.13 + scale * 0.04,
        shimmerSend: 0.42,
    });
}

/** `BuildingComplete` — Authentic AoE / Civ structure completion per `BuildingAudioKind`. */
export function synthBuildingComplete(v: VoiceRenderCtx, t: CueTrigger): void {
    const kind = Math.round(t.subtype);

    // Pitched kettle-drum foundation
    playTimpani(v, { freq: kind === BuildingAudioKind.City ? 146.83 : 164.81, heavy: kind === BuildingAudioKind.City, decay: 0.78, gain: 0.38 });

    const isTactical = kind === BuildingAudioKind.SAM || kind === BuildingAudioKind.MissileSilo;
    const notes =
        kind === BuildingAudioKind.City
            ? [293.66, 369.99, 440.0, 587.33]
            : isTactical
              ? [392.0, 587.33, 880.0]
              : [369.99, 440.0, 587.33, 739.99];

    playLuteStrum(v, notes, {
        delay: 0.015,
        stepSec: 0.042,
        gain: 0.26,
        decay: 0.68,
        panStart: -0.42,
        panEnd: 0.42,
        hall: true,
    });
    playStringSwell(v, notes.slice(0, 3), {
        delay: 0.04,
        attack: 0.048,
        hold: 0.05,
        decay: 0.56,
        gain: 0.22,
        brightness: 1.12,
        goldenHall: true,
    });

    if (kind === BuildingAudioKind.City) {
        playWarHorn(v, {
            freq: 293.66,
            delay: 0.045,
            attack: 0.032,
            hold: 0.06,
            decay: 0.55,
            gain: 0.28,
            warmth: 1.0,
            hall: true,
        });
        playBronzeBell(v, { freq: 587.33, delay: 0.09, decay: 1.1, gain: 0.22, hall: true, bright: 0.94 });
    } else if (kind === BuildingAudioKind.TradingPost) {
        playBuffer(v, { buffer: v.bank.brassLatch[0], delay: 0.015, rate: 1.12, gain: 0.22 });
        playBuffer(v, {
            buffer: v.bank.goldCoin[0],
            delay: 0.07,
            rate: vary(v.rng, 0.94, 0.004),
            decay: 0.16,
            gain: 0.18,
            filterType: "bandpass",
            filterFreq: 2300,
            filterQ: 0.9,
            pan: -0.18,
            shimmerSend: 0.26,
        });
        playBuffer(v, {
            buffer: v.bank.goldCoin[1],
            delay: 0.125,
            rate: vary(v.rng, 1.0, 0.004),
            decay: 0.16,
            gain: 0.18,
            filterType: "bandpass",
            filterFreq: 2300,
            filterQ: 0.9,
            pan: 0.18,
            shimmerSend: 0.28,
        });
    } else if (kind === BuildingAudioKind.Port) {
        playWarHorn(v, {
            freq: 220.0,
            delay: 0.03,
            attack: 0.032,
            decay: 0.42,
            gain: 0.24,
            warmth: 0.9,
            hall: true,
        });
        playLiquidSplash(v, { delay: 0.04, decay: 0.26, gain: 0.2 });
        playBronzeBell(v, { freq: 392.0, delay: 0.08, decay: 0.88, gain: 0.18, hall: true, bright: 0.9 });
    } else if (kind === BuildingAudioKind.MilitaryCamp) {
        playAnvilCraft(v, { pitch: 1.12, delay: 0.018, gain: 0.24 });
        playWarHorn(v, {
            freq: 293.66,
            delay: 0.04,
            attack: 0.026,
            hold: 0.04,
            decay: 0.4,
            gain: 0.24,
            warmth: 1.0,
            hall: true,
        });
    } else if (isTactical) {
        playBuffer(v, { buffer: v.bank.brassLatch[1], delay: 0.02, rate: 1.15, gain: 0.26 });
        playBronzeBell(v, {
            freq: 587.33,
            delay: 0.08,
            decay: 0.42,
            gain: 0.16,
            hall: true,
            bright: 0.92,
        });
    } else {
        playAnvilCraft(v, { pitch: 0.96, woodTap: true, delay: 0.012, gain: 0.2 });
        playBronzeBell(v, { freq: 440.0, delay: 0.09, decay: 0.85, gain: 0.17, hall: true, bright: 0.9 });
    }
}

/**
 * `ArsenalQueued` — Heavy forge/precision latch for queueing or cancelling arsenal builds.
 * `subtype`: 0 = Warship, 1 = Nuke, 2 = AntiNuke, 3 = Cancel.
 */
export function synthArsenalQueued(v: VoiceRenderCtx, t: CueTrigger): void {
    const action = Math.round(t.subtype);
    if (action === ArsenalActionSubtype.Cancel) {
        playTactilePop(v, { material: "wood", pitch: 0.82, popBend: 0.82, noteHz: 349.23, gain: 0.32 });
        return;
    }

    const freq =
        action === ArsenalActionSubtype.QueueNuke
            ? 392.0
            : action === ArsenalActionSubtype.QueueAntiNuke
              ? 587.33
              : 440.0;

    playTactilePop(v, {
        material: "brass",
        pitch: action === ArsenalActionSubtype.QueueNuke ? 0.92 : 1.08,
        popBend: 1.14,
        noteHz: freq,
        gain: 0.34,
        shimmerSend: 0.16,
    });
    playAnvilCraft(v, {
        pitch: action === ArsenalActionSubtype.QueueNuke ? 0.84 : 1.06,
        delay: 0.012,
        gain: 0.16,
    });
    playBronzeBell(v, {
        freq,
        delay: 0.022,
        decay: 0.42,
        gain: 0.15,
        hall: true,
        bright: 0.9,
    });
}

/**
 * `BuildingDemolished` — Batched structural collapse scaled by blast count:
 *   `0` = single building, `1` = cluster (2–6), `2` = mass/nuke collapse (7–100+, single O(1) voice).
 */
export function synthBuildingDemolished(v: VoiceRenderCtx, t: CueTrigger): void {
    const scaleTier = clamp(Math.round(t.subtype), 0, 2);
    const sev = clamp(t.intensity, 0.3, 1.0);

    if (scaleTier >= 2) {
        playSubDrop(v, 95, 32, 0.48, 0.42 * sev, 0.0);
        playTaikoHit(v, { heavy: true, pitch: 0.68, gain: 0.6 * sev, wetSend: 0.52 });
        playFilteredNoise(v, {
            color: "crackle",
            delay: 0.012,
            attack: 0.012,
            decay: 0.82,
            gain: 0.46 * sev,
            filterType: "lowpass",
            filterFreq: 1450,
            filterFreqEnd: 140,
            wetSend: 0.55,
        });
        playFilteredNoise(v, {
            color: "brown",
            delay: 0.025,
            attack: 0.02,
            decay: 0.85,
            gain: 0.36 * sev,
            filterType: "lowpass",
            filterFreq: 380,
            filterFreqEnd: 90,
            wetSend: 0.48,
        });
        const pans = [-0.62, 0.54, -0.32, 0.28, -0.48];
        for (let i = 0; i < 5; i++) {
            playBuffer(v, {
                buffer: i % 2 === 0 ? v.bank.stoneClick[i % 2] : v.bank.steelClash[1],
                delay: 0.04 + i * 0.068 + v.rng() * 0.025,
                rate: vary(v.rng, 0.64 + i * 0.07, 0.1),
                decay: 0.16,
                gain: (0.28 - i * 0.03) * sev,
                filterType: "lowpass",
                filterFreq: 2200,
                pan: pans[i],
                wetSend: 0.4,
            });
        }
        return;
    }

    const isCluster = scaleTier === 1;
    playTaikoHit(v, { heavy: true, pitch: isCluster ? 0.76 : 0.84, gain: (isCluster ? 0.58 : 0.52) * sev, wetSend: 0.45 });
    playFilteredNoise(v, {
        color: "crackle",
        delay: 0.01,
        attack: 0.008,
        decay: isCluster ? 0.58 : 0.42,
        gain: (isCluster ? 0.44 : 0.38) * sev,
        filterType: "lowpass",
        filterFreq: isCluster ? 1280 : 1120,
        filterFreqEnd: 150,
        wetSend: 0.44,
    });
    if (isCluster) {
        playFilteredNoise(v, {
            color: "brown",
            delay: 0.02,
            attack: 0.015,
            decay: 0.5,
            gain: 0.26 * sev,
            filterType: "lowpass",
            filterFreq: 320,
            filterFreqEnd: 95,
            wetSend: 0.36,
        });
    }
    const pans = [-0.45, 0.34, -0.22, 0.48];
    const count = isCluster ? 4 : 3;
    for (let i = 0; i < count; i++) {
        const useStone = i % 2 === 0;
        playBuffer(v, {
            buffer: useStone ? v.bank.stoneClick[i % 2] : v.bank.woodThock[1],
            delay: 0.045 + i * 0.052 + v.rng() * 0.024,
            rate: vary(v.rng, 0.72 + i * 0.11, 0.12),
            gain: (0.28 - i * 0.04) * sev,
            pan: pans[i],
            wetSend: 0.35,
        });
    }
}

/**
 * `BuildingUpgradeProgress` — Cozy single-channel artisan hammer/ratchet tick while an upgrade
 * is underway (`subtype`: representative `BuildingAudioKind`, strictly singleton-gated against stacking).
 */
export function synthBuildingUpgradeProgress(v: VoiceRenderCtx, t: CueTrigger): void {
    const kind = Math.round(t.subtype);
    const beat = Math.floor(v.rng() * 3);
    const tech =
        kind === BuildingAudioKind.SAM ||
        kind === BuildingAudioKind.MissileSilo ||
        kind === BuildingAudioKind.TradingPost;

    // Warm carpenter / mason scaffold tap (rotates pitch slightly per beat for organic cadence)
    playBuffer(v, {
        buffer: v.bank.woodThock[beat % 3],
        rate: vary(v.rng, 0.96 + beat * 0.08, 0.05),
        decay: 0.085,
        gain: 0.24,
        pan: beat === 1 ? -0.18 : 0.14,
        wetSend: 0.22,
    });

    if (tech) {
        // Light precision ratchet / wrench click for industrial & missile buildings
        playBuffer(v, {
            buffer: v.bank.brassLatch[beat % 2],
            delay: 0.018,
            rate: vary(v.rng, 1.08 + (beat % 2) * 0.14, 0.04),
            decay: 0.065,
            gain: 0.2,
            pan: -0.14,
            wetSend: 0.2,
        });
    } else {
        // Crisp forged chisel-on-stone / timber hammer tap on alternate beats
        playBuffer(v, {
            buffer: v.bank.stoneClick[beat % 2],
            delay: 0.022,
            rate: vary(v.rng, 1.04 + beat * 0.07, 0.05),
            decay: 0.08,
            gain: 0.2,
            pan: 0.16,
            wetSend: 0.22,
        });
    }

    // Subtle warm acoustic lute accent on beat 2 (gentle craftsmanship cadence, no metallic clang)
    if (beat === 2) {
        playLutePluck(v, {
            freq: tech ? 440.0 : 293.66,
            delay: 0.016,
            decay: 0.22,
            gain: 0.09,
            hall: true,
        });
    }
}

/**
 * `BuildingModeEnter` — Standardized Pattern A (`Enter`/`Exit`) & Pattern B (`Switch`) blueprint workflow.
 * `subtype`: `0` = Enter mode, `1` = Switch building type, `2` = Exit mode.
 */
export function synthBuildingModeEnter(v: VoiceRenderCtx, t: CueTrigger): void {
    const mode = Math.round(t.subtype);
    if (mode === BuildingModeSubtype.Exit) {
        playStereoWhoosh(v, { direction: -1, decay: 0.12, gain: 0.2, bright: false });
        playTactilePop(v, {
            material: "wood",
            pitch: 0.84,
            popBend: 0.86,
            delay: 0.008,
            gain: 0.24,
            shimmerSend: 0.1,
        });
        playHarpPluck(v, { freq: 587.33, delay: 0.014, decay: 0.22, gain: 0.12, pan: 0.18, shimmerSend: 0.32 });
        playHarpPluck(v, { freq: 440.0, delay: 0.044, decay: 0.26, gain: 0.12, pan: -0.18, shimmerSend: 0.34 });
        return;
    }

    if (mode === BuildingModeSubtype.Switch) {
        playBuffer(v, {
            buffer: v.bank.woodThock[2],
            rate: vary(v.rng, 1.14, 0.04),
            decay: 0.045,
            gain: 0.24,
            shimmerSend: 0.12,
        });
        playLutePluck(v, {
            freq: 440.0,
            delay: 0.006,
            decay: 0.24,
            gain: 0.14,
            hall: true,
        });
        return;
    }

    // Enter building mode (Pattern A): drafting parchment unfurl + stone anchor + open fifth harp
    playStereoWhoosh(v, { direction: 1, decay: 0.15, gain: 0.24, bright: true });
    playTactilePop(v, {
        material: "stone",
        pitch: 0.98,
        popBend: 1.15,
        delay: 0.008,
        gain: 0.26,
        shimmerSend: 0.18,
    });
    playHarpPluck(v, { freq: 587.33, delay: 0.014, decay: 0.32, gain: 0.18, pan: -0.2, shimmerSend: 0.4 });
    playHarpPluck(v, { freq: 880.0, delay: 0.048, decay: 0.38, gain: 0.16, pan: 0.2, shimmerSend: 0.44 });
}

/**
 * `BuildingSelect` — Selecting an existing structure on the map (`BuildingDetails` card opens).
 * Clean per-structure tactile foley (no casino sparkle on manual inspection).
 */
export function synthBuildingSelect(v: VoiceRenderCtx, t: CueTrigger): void {
    const kind = Math.round(t.subtype);

    playTactilePop(v, {
        material: kind === BuildingAudioKind.MilitaryCamp || kind === BuildingAudioKind.Port ? "wood" : "stone",
        pitch: 1.04,
        popBend: 1.12,
        gain: 0.28,
        shimmerSend: 0.1,
    });

    switch (kind) {
        case BuildingAudioKind.City:
            playHarpPluck(v, { freq: 587.33, delay: 0.008, decay: 0.28, gain: 0.18, shimmerSend: 0.28 });
            break;
        case BuildingAudioKind.TradingPost:
            playBuffer(v, {
                buffer: v.bank.goldCoin[0],
                delay: 0.008,
                rate: vary(v.rng, 1.0, 0.004),
                decay: 0.12,
                gain: 0.16,
                shimmerSend: 0.28,
            });
            playBuffer(v, { buffer: v.bank.brassLatch[0], delay: 0.016, rate: 1.16, gain: 0.18 });
            break;
        case BuildingAudioKind.Port:
            playBuffer(v, { buffer: v.bank.woodThock[1], delay: 0.01, rate: 0.94, decay: 0.08, gain: 0.2 });
            break;
        case BuildingAudioKind.MilitaryCamp:
            playBuffer(v, { buffer: v.bank.woodThock[2], delay: 0.008, rate: 1.18, decay: 0.06, gain: 0.18 });
            playBuffer(v, {
                buffer: v.bank.steelClash[0],
                delay: 0.014,
                rate: vary(v.rng, 1.24, 0.04),
                decay: 0.08,
                gain: 0.13,
                wetSend: 0.18,
            });
            break;
        case BuildingAudioKind.SAM:
            playBuffer(v, { buffer: v.bank.brassLatch[0], delay: 0.008, rate: 1.18, gain: 0.22 });
            playBuffer(v, { buffer: v.bank.brassLatch[1], delay: 0.022, rate: 1.24, gain: 0.18 });
            playBuffer(v, {
                buffer: v.bank.steelClash[0],
                delay: 0.014,
                rate: vary(v.rng, 1.18, 0.04),
                decay: 0.08,
                gain: 0.12,
                wetSend: 0.18,
            });
            break;
        case BuildingAudioKind.MissileSilo:
            playBuffer(v, { buffer: v.bank.brassLatch[1], delay: 0.008, rate: 0.86, gain: 0.24, wetSend: 0.2 });
            playBuffer(v, {
                buffer: v.bank.steelClash[0],
                delay: 0.018,
                rate: vary(v.rng, 0.88, 0.04),
                decay: 0.08,
                gain: 0.12,
                wetSend: 0.2,
            });
            break;
        case BuildingAudioKind.Tower:
        default:
            playBuffer(v, { buffer: v.bank.brassLatch[0], delay: 0.01, rate: 0.98, gain: 0.2 });
            break;
    }
}
