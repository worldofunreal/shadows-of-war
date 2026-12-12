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
    playFmTone,
    playSubDrop,
    playTone,
    vary,
    type VoiceRenderCtx,
} from "../dsp.ts";
import {
    playBrassEnsemble,
    playCasinoChime,
    playCinemaBraam,
    playCoinShower,
    playHarpGliss,
    playHarpPluck,
    playLiquidSplash,
    playSteamPiston,
    playSteelImpact,
    playStereoWhoosh,
    playStringSwell,
    playTactilePop,
    playTaikoHit,
} from "../instruments.ts";
import {
    ArsenalActionSubtype,
    BuildingAudioKind,
    BuildingModeSubtype,
    GoldFlowAudioSubtype,
    type CueTrigger,
} from "../types.ts";

/** `BuildingPlace` — Heavy Supercell-style structure seating modulated by `BuildingAudioKind`. */
export function synthBuildingPlace(v: VoiceRenderCtx, t: CueTrigger): void {
    const kind = Math.round(t.subtype);

    // Universal grounded foundation placement punch
    playTaikoHit(v, {
        heavy: kind === BuildingAudioKind.City || kind === BuildingAudioKind.MissileSilo,
        pitch: vary(v.rng, 1.0, 0.05),
        gain: 0.44,
        rimCrack: 0.35,
        wetSend: 0.28,
    });

    switch (kind) {
        case BuildingAudioKind.City:
            // Monumental marble slam + royal civic bronze sparkle
            playTactilePop(v, { material: "stone", pitch: 0.92, delay: 0.008, gain: 0.46, shimmerSend: 0.25 });
            playCasinoChime(v, { freq: 587.33, delay: 0.018, decay: 0.4, gain: 0.26, sparkle: 0.55 });
            playCasinoChime(v, { freq: 880.0, delay: 0.052, decay: 0.42, gain: 0.22, sparkle: 0.6, pan: 0.25 });
            break;

        case BuildingAudioKind.TradingPost:
            // Mercantile guild counter: carved oak thud + ledger brass latch + physical coins + harp trade chime
            playTactilePop(v, { material: "wood", pitch: 1.06, popBend: 1.16, delay: 0.006, gain: 0.38 });
            playBuffer(v, { buffer: v.bank.brassLatch[0], delay: 0.014, rate: 1.12, gain: 0.28, shimmerSend: 0.2 });
            playCoinShower(v, { count: 2, delay: 0.022, spacing: 0.036, pitch: 1.08, gain: 0.22, spread: 0.4 });
            playHarpPluck(v, { freq: 587.33, delay: 0.03, decay: 0.36, gain: 0.2, pan: 0.2, shimmerSend: 0.35 });
            break;

        case BuildingAudioKind.Port:
            // Heavy oak piling slam + foaming multi-bubble harbor splash
            playBuffer(v, {
                buffer: v.bank.woodThock[1],
                delay: 0.006,
                rate: vary(v.rng, 0.88, 0.05),
                gain: 0.46,
                wetSend: 0.26,
            });
            playLiquidSplash(v, { delay: 0.018, decay: 0.34, pitch: 0.98, gain: 0.34, heavy: false });
            playCasinoChime(v, { freq: 783.99, delay: 0.032, decay: 0.28, gain: 0.16, sparkle: 0.35 });
            break;

        case BuildingAudioKind.MilitaryCamp:
            // Taut barracks parade drum + forged spear/armor steel lock + disciplined horn call
            playBuffer(v, { buffer: v.bank.woodThock[1], delay: 0.006, rate: vary(v.rng, 1.04, 0.04), gain: 0.42, wetSend: 0.24 });
            playBuffer(v, { buffer: v.bank.woodThock[2], delay: 0.042, rate: vary(v.rng, 1.24, 0.04), decay: 0.05, gain: 0.28 });
            playSteelImpact(v, { heavy: false, pitch: 1.16, delay: 0.014, gain: 0.28, wetSend: 0.28 });
            playBrassEnsemble(v, {
                freq: 293.66, // D4 crisp barracks muster call
                delay: 0.026,
                attack: 0.018,
                hold: 0.025,
                decay: 0.22,
                gain: 0.22,
                brightness: 1.15,
                goldenHall: true,
            });
            break;

        case BuildingAudioKind.SAM:
            // Hydraulic pneumatic seat + double machined brass lock + crisp radar lock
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
            playFmTone(v, {
                carrierFreq: 1174.66,
                carrierFreqEnd: 1479.98,
                modRatio: 2.0,
                modIndex: 0.35,
                delay: 0.05,
                decay: 0.14,
                gain: 0.16,
                shimmerSend: 0.32,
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
            // Fortified stone block + heavy iron portcullis bolt
            playTactilePop(v, { material: "stone", pitch: 1.04, delay: 0.006, gain: 0.46 });
            playBuffer(v, { buffer: v.bank.brassLatch[1], delay: 0.022, rate: 0.96, gain: 0.32, wetSend: 0.25 });
            break;
    }
}

/**
 * `BuildingUpgrade` — Lush per-building craftsmanship power-up (`subtype`: `BuildingAudioKind`)
 * built to the same studio standard as `BuildingComplete` (ascending counterpart to Complete).
 */
export function synthBuildingUpgrade(v: VoiceRenderCtx, t: CueTrigger): void {
    const kind = Math.round(t.subtype);

    switch (kind) {
        case BuildingAudioKind.City:
            playTaikoHit(v, { heavy: false, pitch: 1.02, gain: 0.38, rimCrack: 0.35 });
            playStringSwell(v, [293.66, 369.99, 440.0, 587.33], {
                delay: 0.015,
                attack: 0.038,
                hold: 0.04,
                decay: 0.44,
                gain: 0.26,
                brightness: 1.22,
            });
            playBrassEnsemble(v, {
                freq: 293.66,
                freqEnd: 369.99,
                delay: 0.025,
                attack: 0.024,
                hold: 0.04,
                decay: 0.36,
                gain: 0.26,
                brightness: 1.18,
                goldenHall: true,
            });
            playCasinoChime(v, { freq: 880.0, delay: 0.07, decay: 0.38, gain: 0.18, sparkle: 0.55 });
            break;

        case BuildingAudioKind.TradingPost:
            playStereoWhoosh(v, { direction: 1, decay: 0.14, gain: 0.18, bright: true });
            playHarpGliss(v, [369.99, 440.0, 587.33, 739.99], {
                delay: 0.012,
                stepSec: 0.032,
                gain: 0.24,
                decay: 0.48,
                panStart: -0.4,
                panEnd: 0.4,
                shimmerSend: 0.56,
            });
            playCoinShower(v, {
                count: 3,
                delay: 0.055,
                spacing: 0.038,
                pitch: 1.08,
                pitchClimb: 0.05,
                gain: 0.2,
                spread: 0.48,
            });
            break;

        case BuildingAudioKind.Port:
            playTaikoHit(v, { heavy: false, pitch: 0.96, gain: 0.32, rimCrack: 0.28 });
            playLiquidSplash(v, { delay: 0.012, decay: 0.28, pitch: 1.05, gain: 0.24 });
            playBrassEnsemble(v, {
                freq: 220.0,
                freqEnd: 293.66,
                delay: 0.022,
                attack: 0.024,
                hold: 0.04,
                decay: 0.36,
                gain: 0.24,
                brightness: 1.02,
                goldenHall: true,
            });
            playStringSwell(v, [220.0, 329.63, 440.0], {
                delay: 0.028,
                attack: 0.04,
                decay: 0.4,
                gain: 0.22,
            });
            break;

        case BuildingAudioKind.MilitaryCamp:
            playTaikoHit(v, { heavy: false, pitch: 1.06, gain: 0.38, rimCrack: 0.45 });
            playSteelImpact(v, { heavy: false, pitch: 1.22, delay: 0.012, gain: 0.24, wetSend: 0.26 });
            playBrassEnsemble(v, {
                freq: 293.66,
                freqEnd: 440.0,
                delay: 0.024,
                attack: 0.02,
                hold: 0.03,
                decay: 0.34,
                gain: 0.26,
                brightness: 1.18,
                goldenHall: true,
            });
            playStringSwell(v, [293.66, 440.0], {
                delay: 0.028,
                attack: 0.032,
                decay: 0.34,
                gain: 0.2,
                brightness: 1.16,
            });
            break;

        case BuildingAudioKind.SAM:
            playBuffer(v, { buffer: v.bank.brassLatch[0], rate: 1.16, decay: 0.055, gain: 0.22 });
            playFmTone(v, {
                carrierFreq: 880.0,
                carrierFreqEnd: 1318.51,
                modRatio: 1.5,
                modIndex: 0.2,
                modIndexEnd: 0.04,
                delay: 0.01,
                decay: 0.2,
                gain: 0.16,
                shimmerSend: 0.38,
            });
            playStringSwell(v, [392.0, 587.33, 880.0], {
                delay: 0.016,
                attack: 0.03,
                decay: 0.38,
                gain: 0.22,
                brightness: 1.28,
            });
            break;

        case BuildingAudioKind.MissileSilo:
            playSteelImpact(v, { heavy: true, pitch: 0.78, gain: 0.34, wetSend: 0.34 });
            playSteamPiston(v, { delay: 0.015, decay: 0.3, pitch: 1.08, gain: 0.26, anvil: false });
            playCinemaBraam(v, { freq: 110.0, delay: 0.025, decay: 0.34, gain: 0.28 });
            playFmTone(v, {
                carrierFreq: 587.33,
                modRatio: 1.0,
                modIndex: 0.15,
                delay: 0.05,
                decay: 0.22,
                gain: 0.14,
                wetSend: 0.28,
            });
            break;

        case BuildingAudioKind.Tower:
        default:
            playTaikoHit(v, { heavy: false, pitch: 1.04, gain: 0.36, rimCrack: 0.35 });
            playStringSwell(v, [293.66, 440.0, 587.33], {
                delay: 0.016,
                attack: 0.032,
                decay: 0.4,
                gain: 0.24,
                brightness: 1.2,
            });
            playCasinoChime(v, { freq: 739.99, delay: 0.055, decay: 0.36, gain: 0.18, sparkle: 0.5 });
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

/** `BuildingComplete` — Iconic Clash of Clans / RoK golden completion bloom per `BuildingAudioKind`. */
export function synthBuildingComplete(v: VoiceRenderCtx, t: CueTrigger): void {
    const kind = Math.round(t.subtype);

    // Satisfying grounding pop
    playTaikoHit(v, { heavy: kind === BuildingAudioKind.City, pitch: 1.08, gain: 0.36, rimCrack: 0.4 });

    const isTactical = kind === BuildingAudioKind.SAM || kind === BuildingAudioKind.MissileSilo;
    const notes =
        kind === BuildingAudioKind.City
            ? [293.66, 369.99, 440.0, 587.33, 739.99, 1174.66] // Grand royal D Maj
            : isTactical
              ? [392.0, 587.33, 880.0, 1174.66] // Crisp stacked fifths online
              : [369.99, 440.0, 587.33, 659.25, 880.0]; // Radiant D Maj9 shimmer

    // Sweeping stereo Karplus-Strong golden harp glissando!
    playHarpGliss(v, notes, {
        delay: 0.012,
        stepSec: 0.036,
        gain: 0.28,
        decay: 0.72,
        panStart: -0.48,
        panEnd: 0.48,
        shimmerSend: 0.62,
    });

    // Glassy celesta crown chord
    const topNotes = notes.slice(-3);
    topNotes.forEach((freq, i) => {
        playCasinoChime(v, {
            freq,
            delay: 0.08 + i * 0.044,
            decay: 0.56 + i * 0.06,
            gain: 0.24,
            sparkle: 0.85,
            pan: (i - 1) * 0.34,
            shimmerSend: 0.68,
        });
    });

    // Celebratory gold sparkle or signature building flourish
    if (kind === BuildingAudioKind.City) {
        playBrassEnsemble(v, {
            freq: 293.66,
            delay: 0.05,
            attack: 0.03,
            hold: 0.06,
            decay: 0.55,
            gain: 0.3,
            brightness: 1.25,
            goldenHall: true,
        });
        playCoinShower(v, { count: 4, delay: 0.12, spacing: 0.04, pitch: 1.08, gain: 0.22, spread: 0.55 });
    } else if (kind === BuildingAudioKind.TradingPost) {
        playBuffer(v, { buffer: v.bank.brassLatch[0], delay: 0.015, rate: 1.14, gain: 0.24 });
        playCoinShower(v, { count: 4, delay: 0.08, spacing: 0.038, pitch: 1.1, pitchClimb: 0.05, gain: 0.24, spread: 0.56 });
    } else if (kind === BuildingAudioKind.Port) {
        playBrassEnsemble(v, {
            freq: 220.0,
            delay: 0.03,
            attack: 0.03,
            decay: 0.38,
            gain: 0.22,
            brightness: 0.95,
            goldenHall: true,
        });
        playLiquidSplash(v, { delay: 0.04, decay: 0.26, gain: 0.2 });
    } else if (kind === BuildingAudioKind.MilitaryCamp) {
        playSteelImpact(v, { heavy: false, pitch: 1.24, delay: 0.02, gain: 0.24, wetSend: 0.26 });
        playBrassEnsemble(v, {
            freq: 293.66,
            delay: 0.04,
            attack: 0.024,
            hold: 0.04,
            decay: 0.38,
            gain: 0.24,
            brightness: 1.16,
            goldenHall: true,
        });
    } else if (isTactical) {
        playBuffer(v, { buffer: v.bank.brassLatch[1], delay: 0.02, rate: 1.15, gain: 0.28 });
        playFmTone(v, {
            carrierFreq: 1479.98,
            modRatio: 2.0,
            modIndex: 0.35,
            delay: 0.14,
            decay: 0.22,
            gain: 0.16,
            shimmerSend: 0.45,
        });
    } else {
        playCoinShower(v, { count: 3, delay: 0.11, spacing: 0.042, pitch: 1.1, gain: 0.2, spread: 0.48 });
    }
}

/**
 * `ArsenalQueued` — Heavy precision mechanical latch for queueing or cancelling arsenal builds.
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
            ? 440.0
            : action === ArsenalActionSubtype.QueueAntiNuke
              ? 659.25
              : 587.33;

    playTactilePop(v, {
        material: "brass",
        pitch: action === ArsenalActionSubtype.QueueNuke ? 0.92 : 1.12,
        popBend: 1.18,
        noteHz: freq,
        gain: 0.38,
        shimmerSend: 0.22,
    });
    playSteelImpact(v, {
        heavy: action === ArsenalActionSubtype.QueueNuke,
        pitch: action === ArsenalActionSubtype.QueueAntiNuke ? 1.35 : 1.05,
        delay: 0.012,
        gain: 0.18,
        wetSend: 0.2,
    });
    playCasinoChime(v, {
        freq: freq * 1.5,
        delay: 0.02,
        decay: 0.2,
        gain: 0.16,
        sparkle: 0.45,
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

    // Subtle warm marimba accent on beat 2 (gentle craftsmanship cadence, no metallic clang)
    if (beat === 2) {
        playCasinoChime(v, {
            freq: tech ? 880.0 : 587.33,
            delay: 0.016,
            decay: 0.14,
            gain: 0.075,
            sparkle: 0.15,
            shimmerSend: 0.2,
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
        playCasinoChime(v, {
            freq: 587.33,
            delay: 0.006,
            decay: 0.13,
            gain: 0.12,
            sparkle: 0.18,
            shimmerSend: 0.22,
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
            playFmTone(v, { carrierFreq: 1318.51, modRatio: 2.0, modIndex: 0.3, delay: 0.016, decay: 0.08, gain: 0.11, shimmerSend: 0.22 });
            break;
        case BuildingAudioKind.MissileSilo:
            playBuffer(v, { buffer: v.bank.brassLatch[1], delay: 0.008, rate: 0.86, gain: 0.24, wetSend: 0.2 });
            playFmTone(v, { carrierFreq: 523.25, modRatio: 1.5, modIndex: 0.35, delay: 0.018, decay: 0.1, gain: 0.11, wetSend: 0.2 });
            break;
        case BuildingAudioKind.Tower:
        default:
            playBuffer(v, { buffer: v.bank.brassLatch[0], delay: 0.01, rate: 0.98, gain: 0.2 });
            break;
    }
}
