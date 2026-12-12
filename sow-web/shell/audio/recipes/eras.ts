/**
 * Era Transitions (`UiEraAdvance`) & Unique Era Policy Perks (`UiEraPerk`).
 *
 * Each of the 8 historical Eras (`0..7`) has its own acoustic soundscape
 * (Ancient stone/wood -> Classical lyre/marble -> Medieval steel/cathedral ->
 * Renaissance vellum/brass -> Industrial steam/anvil -> Atomic Geiger/bunker ->
 * Modern jet/telemetry -> Future crystalline synth/choir), and each of the
 * 25 Era Perks (`0..24`) layers its own thematic signature over its owning Era.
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
    playChoirPad,
    playCoinShower,
    playGoldEarn,
    playHarpGliss,
    playHarpPluck,
    playLiquidSplash,
    playSteelImpact,
    playStereoWhoosh,
    playTactilePop,
    playTaikoHit,
} from "../instruments.ts";
import type { CueTrigger } from "../types.ts";

/** Historical Era index (`0..7`) owning each of the 25 `ERA_PERK_KEYS`. */
const PERK_OWNER_ERA: readonly number[] = [
    0, 0, 0, // terra_nullius, good_fences, squatters_rights
    1, 1, 1, // civilizing_mission, spoils_of_war, bread_and_circuses
    2, 2, 2, // divine_right, feudal_obligations, royal_treasury
    3, 3, 3, // tactical_withdrawal, hold_the_line, maritime_economy
    4, 4, 4, // mass_mobilization, perimeter_doctrine, coal_and_steel
    5, 5, 5, // peaceful_atom, peace_through_strength, peace_dividend
    6, 6, 6, // shock_and_awe, too_big_to_fail, military_industrial_complex
    7, 7, 7, // end_of_history, mission_accomplished, gunboat_diplomacy
    3,       // proudly_landlocked (defensive civic stronghold)
];

/** Plays a compact era-specific tactile material foundation (`bedGain` controls weight). */
function playEraMaterialBed(v: VoiceRenderCtx, eraIdx: number, bedGain: number): void {
    switch (eraIdx) {
        case 0: // Ancient: carved wood + primal monolith stone
            playBuffer(v, { buffer: v.bank.woodThock[1], rate: 0.9, decay: 0.08, gain: bedGain });
            playBuffer(v, { buffer: v.bank.stoneClick[1], delay: 0.012, rate: 0.94, decay: 0.07, gain: bedGain * 0.85, wetSend: 0.25 });
            break;
        case 1: // Classical: polished marble seal
            playTactilePop(v, { material: "stone", pitch: 1.0, popBend: 1.16, gain: bedGain, shimmerSend: 0.24 });
            break;
        case 2: // Medieval: forged steel + iron latch
            playSteelImpact(v, { heavy: false, pitch: 0.98, gain: bedGain * 0.85, wetSend: 0.28 });
            playBuffer(v, { buffer: v.bank.brassLatch[1], delay: 0.014, rate: 0.95, gain: bedGain * 0.78 });
            break;
        case 3: // Renaissance: silk vellum + gilded compass latch
            playStereoWhoosh(v, { direction: 1, decay: 0.14, gain: bedGain * 0.65, bright: true });
            playBuffer(v, { buffer: v.bank.brassLatch[0], delay: 0.008, rate: 1.15, gain: bedGain * 0.82, shimmerSend: 0.25 });
            break;
        case 4: // Industrial: steam vent + iron rivet
            playFilteredNoise(v, {
                color: "pink",
                attack: 0.006,
                decay: 0.14,
                gain: bedGain * 0.62,
                filterType: "bandpass",
                filterFreq: 2600,
                filterFreqEnd: 880,
                filterQ: 1.5,
            });
            playSteelImpact(v, { heavy: false, pitch: 1.12, delay: 0.01, gain: bedGain * 0.78, wetSend: 0.26 });
            break;
        case 5: // Atomic: bunker door + dual radar chirp
            playBuffer(v, { buffer: v.bank.brassLatch[1], rate: 0.86, gain: bedGain * 0.88, wetSend: 0.24 });
            playFmTone(v, {
                carrierFreq: 1174.66,
                modRatio: 2.0,
                modIndex: 0.45,
                delay: 0.012,
                decay: 0.08,
                gain: bedGain * 0.42,
                shimmerSend: 0.3,
            });
            break;
        case 6: // Modern: precision servo + telemetry ping
            playFmTone(v, {
                carrierFreq: 987.77,
                carrierFreqEnd: 1318.51,
                modRatio: 1.5,
                modIndex: 0.38,
                decay: 0.09,
                gain: bedGain * 0.5,
                shimmerSend: 0.32,
            });
            playBuffer(v, { buffer: v.bank.brassLatch[0], delay: 0.008, rate: 1.24, gain: bedGain * 0.72 });
            break;
        case 7: // Future: crystalline harmonic swell
        default:
            playFmTone(v, {
                carrierFreq: 880.0,
                carrierFreqEnd: 1479.98,
                modRatio: 2.5,
                modIndex: 0.28,
                decay: 0.16,
                gain: bedGain * 0.52,
                shimmerSend: 0.58,
            });
            break;
    }
}

/**
 * `UiEraAdvance` — 8 bespoke historical soundscapes (`subtype`: `0..7` = Ancient..Future)
 * so every Era crossing announces its distinct civilization milestone.
 */
export function synthUiEraAdvance(v: VoiceRenderCtx, t: CueTrigger): void {
    const eraIdx = clamp(Math.round(t.subtype), 0, 7);

    switch (eraIdx) {
        case 0: // Ancient: primal stone monolith + carved wood drums + low earth horn + open lyre fifth
            playBuffer(v, { buffer: v.bank.stoneClick[1], rate: 0.86, gain: 0.4, wetSend: 0.32 });
            playBuffer(v, { buffer: v.bank.woodThock[1], delay: 0.02, rate: 0.92, gain: 0.38, wetSend: 0.28 });
            playBuffer(v, { buffer: v.bank.woodThock[2], delay: 0.14, rate: 1.06, gain: 0.34, wetSend: 0.28 });
            playBrassEnsemble(v, { freq: 146.83, delay: 0.08, attack: 0.045, hold: 0.12, decay: 0.72, gain: 0.36, brightness: 0.84, goldenHall: false });
            playHarpPluck(v, { freq: 293.66, delay: 0.18, decay: 0.65, gain: 0.26, pan: -0.28, shimmerSend: 0.42 });
            playHarpPluck(v, { freq: 440.0, delay: 0.29, decay: 0.75, gain: 0.26, pan: 0.28, shimmerSend: 0.48 });
            break;

        case 1: // Classical: marble seal + D-Dorian lyre arpeggio + gleaming bronze trumpet fifth
            playTactilePop(v, { material: "stone", pitch: 0.98, popBend: 1.18, gain: 0.36, shimmerSend: 0.26 });
            playTaikoHit(v, { heavy: false, pitch: 0.94, delay: 0.06, gain: 0.38, rimCrack: 0.45, wetSend: 0.42 });
            playHarpGliss(v, [293.66, 329.63, 440.0, 523.25, 587.33, 880.0], {
                delay: 0.08,
                stepSec: 0.046,
                gain: 0.3,
                decay: 0.88,
                panStart: -0.5,
                panEnd: 0.5,
                shimmerSend: 0.62,
            });
            playBrassEnsemble(v, { freq: 293.66, delay: 0.12, attack: 0.028, hold: 0.07, decay: 0.52, gain: 0.34, brightness: 1.12, goldenHall: true });
            playBrassEnsemble(v, { freq: 440.0, delay: 0.24, attack: 0.028, hold: 0.1, decay: 0.84, gain: 0.36, brightness: 1.2, goldenHall: true });
            break;

        case 2: // Medieval: forged steel + war taiko double slam + royal brass fifth + cathedral choir
            playSteelImpact(v, { heavy: true, pitch: 0.94, gain: 0.36, wetSend: 0.4 });
            playTaikoHit(v, { heavy: false, pitch: 0.96, delay: 0.04, gain: 0.42, rimCrack: 0.55, wetSend: 0.48 });
            playTaikoHit(v, { heavy: true, pitch: 0.88, delay: 0.2, gain: 0.58, rimCrack: 0.6, wetSend: 0.6 });
            playBrassEnsemble(v, { freq: 146.83, delay: 0.08, attack: 0.032, hold: 0.08, decay: 0.56, gain: 0.34, brightness: 0.98, goldenHall: true });
            playBrassEnsemble(v, { freq: 220.0, delay: 0.21, attack: 0.032, hold: 0.1, decay: 0.82, gain: 0.38, brightness: 1.12, goldenHall: true });
            playChoirPad(v, [220.0, 293.66, 440.0], { delay: 0.24, attack: 0.12, decay: 1.15, gain: 0.28, goldenHall: true });
            break;

        case 3: // Renaissance: silk vellum sweep + ornate harp flourish + gilded chamber brass & celesta
            playStereoWhoosh(v, { direction: 1, decay: 0.24, gain: 0.24, bright: true });
            playBuffer(v, { buffer: v.bank.brassLatch[0], delay: 0.015, rate: 1.14, gain: 0.28, shimmerSend: 0.28 });
            playHarpGliss(v, [293.66, 369.99, 440.0, 587.33, 739.99, 880.0, 1174.66], {
                delay: 0.06,
                stepSec: 0.038,
                gain: 0.3,
                decay: 0.98,
                panStart: -0.58,
                panEnd: 0.58,
                shimmerSend: 0.72,
            });
            playBrassEnsemble(v, { freq: 293.66, delay: 0.1, attack: 0.025, hold: 0.05, decay: 0.38, gain: 0.28, brightness: 1.2, goldenHall: true });
            playBrassEnsemble(v, { freq: 369.99, delay: 0.21, attack: 0.025, hold: 0.06, decay: 0.42, gain: 0.3, brightness: 1.26, goldenHall: true });
            playBrassEnsemble(v, { freq: 587.33, delay: 0.32, attack: 0.026, hold: 0.12, decay: 0.85, gain: 0.34, brightness: 1.32, goldenHall: true });
            playCasinoChime(v, { freq: 1174.66, delay: 0.35, decay: 0.82, gain: 0.2, sparkle: 0.72, shimmerSend: 0.76 });
            break;

        case 4: // Industrial: pressurized steam blast + twin iron anvil strikes + heavy factory brass
            playFilteredNoise(v, {
                color: "pink",
                attack: 0.012,
                decay: 0.32,
                gain: 0.32,
                filterType: "bandpass",
                filterFreq: 3100,
                filterFreqEnd: 780,
                filterQ: 1.4,
                wetSend: 0.4,
            });
            playSteelImpact(v, { heavy: false, pitch: 1.16, delay: 0.02, gain: 0.36, pan: -0.26, wetSend: 0.36 });
            playSteelImpact(v, { heavy: true, pitch: 0.92, delay: 0.16, gain: 0.42, pan: 0.26, wetSend: 0.44 });
            playTaikoHit(v, { heavy: true, pitch: 0.86, delay: 0.18, gain: 0.52, rimCrack: 0.5, wetSend: 0.48 });
            playBrassEnsemble(v, { freq: 110.0, delay: 0.12, attack: 0.03, hold: 0.08, decay: 0.56, gain: 0.34, brightness: 0.96, goldenHall: false });
            playBrassEnsemble(v, { freq: 146.83, delay: 0.24, attack: 0.032, hold: 0.14, decay: 0.88, gain: 0.4, brightness: 1.15, goldenHall: true });
            break;

        case 5: // Atomic: bunker vault seal + 3 ascending Geiger/radar FM pulses + majestic atomic brass
            playSteelImpact(v, { heavy: true, pitch: 0.74, gain: 0.38, wetSend: 0.42 });
            playSubDrop(v, 138, 46, 0.28, 0.42, 0.01);
            [880.0, 1174.66, 1479.98].forEach((freq, i) => {
                playFmTone(v, {
                    carrierFreq: freq,
                    modRatio: 2.0,
                    modIndex: 0.55,
                    delay: 0.04 + i * 0.075,
                    decay: 0.14,
                    gain: 0.17,
                    pan: (i - 1) * 0.34,
                    shimmerSend: 0.48,
                });
            });
            playBrassEnsemble(v, { freq: 146.83, delay: 0.18, attack: 0.04, hold: 0.1, decay: 0.82, gain: 0.38, brightness: 1.18, goldenHall: true });
            playChoirPad(v, [220.0, 293.66, 440.0, 659.25], { delay: 0.26, attack: 0.14, decay: 1.1, gain: 0.26, goldenHall: true });
            playCasinoChime(v, { freq: 1479.98, delay: 0.34, decay: 0.78, gain: 0.18, sparkle: 0.75, shimmerSend: 0.78 });
            break;

        case 6: // Modern: supersonic stereo air sweep + tactical FM telemetry triad + hybrid brass chord
            playStereoWhoosh(v, { direction: 1, decay: 0.34, gain: 0.28, bright: true });
            playFilteredNoise(v, {
                color: "parchment",
                delay: 0.02,
                attack: 0.02,
                decay: 0.28,
                gain: 0.2,
                filterType: "bandpass",
                filterFreq: 950,
                filterFreqEnd: 4600,
                filterQ: 2.2,
                shimmerSend: 0.42,
            });
            [987.77, 1318.51, 1760.0].forEach((freq, i) => {
                playFmTone(v, {
                    carrierFreq: freq,
                    modRatio: 1.5,
                    modIndex: 0.32,
                    delay: 0.03 + i * 0.06,
                    decay: 0.18,
                    gain: 0.16,
                    pan: (i - 1) * 0.32,
                    shimmerSend: 0.5,
                });
            });
            playTaikoHit(v, { heavy: true, pitch: 0.95, delay: 0.16, gain: 0.5, rimCrack: 0.65, wetSend: 0.48 });
            playBrassEnsemble(v, { freq: 293.66, delay: 0.18, attack: 0.026, hold: 0.1, decay: 0.78, gain: 0.36, brightness: 1.3, goldenHall: true });
            playBrassEnsemble(v, { freq: 440.0, delay: 0.22, attack: 0.026, hold: 0.1, decay: 0.84, gain: 0.28, brightness: 1.35, goldenHall: true });
            break;

        case 7: // Future: crystalline harmonic bloom + ethereal choir + glass harp shimmer cascade
        default:
            playFmTone(v, {
                carrierFreq: 587.33,
                carrierFreqEnd: 1174.66,
                modRatio: 2.5,
                modIndex: 0.4,
                attack: 0.02,
                decay: 0.44,
                gain: 0.22,
                shimmerSend: 0.72,
            });
            playTone(v, {
                wave: v.bank.choirWave,
                freq: 293.66,
                freqEnd: 587.33,
                delay: 0.04,
                attack: 0.06,
                decay: 0.65,
                gain: 0.2,
                filterType: "bandpass",
                filterFreq: 1200,
                filterFreqEnd: 3600,
                filterQ: 1.1,
                shimmerSend: 0.68,
            });
            playHarpGliss(v, [440.0, 587.33, 659.25, 739.99, 880.0, 1174.66, 1318.51, 1479.98], {
                delay: 0.1,
                stepSec: 0.036,
                gain: 0.26,
                decay: 1.05,
                panStart: -0.64,
                panEnd: 0.64,
                shimmerSend: 0.84,
            });
            playChoirPad(v, [293.66, 440.0, 587.33, 739.99, 987.77], {
                delay: 0.14,
                attack: 0.14,
                decay: 1.35,
                gain: 0.28,
                filterFreq: 2400,
                goldenHall: true,
            });
            playCasinoChime(v, { freq: 1479.98, delay: 0.28, decay: 0.96, gain: 0.2, sparkle: 0.92, shimmerSend: 0.86 });
            break;
    }
}

/**
 * `UiEraPerk` — Unique composed signature for all 25 Era Policy Perks (`subtype`: `0..24`).
 * `intensity >= 0.75` (HUD landing delivery) adds the Era confirmation crest/crown;
 * `< 0.75` (initial card click) stays snappy while still revealing the perk's unique voice.
 */
export function synthUiEraPerk(v: VoiceRenderCtx, t: CueTrigger): void {
    const perkId = clamp(Math.round(t.subtype), 0, 24);
    const eraIdx = PERK_OWNER_ERA[perkId] ?? 0;
    const isImpact = t.intensity >= 0.75;
    const bedGain = isImpact ? 0.3 : 0.22;

    // Layer 1 (0–14ms): subtle era material anchor
    playEraMaterialBed(v, eraIdx, bedGain);

    // Layer 2 (12–95ms): bespoke motif per perk
    switch (perkId) {
        case 0: // terra_nullius — Frontier breeze + wood pop + bright pioneer open fifth
            playFilteredNoise(v, { color: "parchment", delay: 0.012, attack: 0.008, decay: 0.14, gain: 0.16, filterType: "bandpass", filterFreq: 1400, filterFreqEnd: 2900, filterQ: 1.3 });
            playHarpPluck(v, { freq: 440.0, delay: 0.018, decay: 0.3, gain: 0.2, pan: -0.2 });
            playHarpPluck(v, { freq: 659.25, delay: 0.056, decay: 0.34, gain: 0.2, pan: 0.2 });
            break;
        case 1: // good_fences — Heavy granite wall set + twin palisade lock
            playTactilePop(v, { material: "stone", pitch: 0.88, delay: 0.012, gain: 0.3 });
            playBuffer(v, { buffer: v.bank.woodThock[1], delay: 0.036, rate: 0.84, gain: 0.28 });
            break;
        case 2: // squatters_rights — Quick wood chest pop + gold rush coins
            playTactilePop(v, { material: "wood", pitch: 1.18, popBend: 1.25, delay: 0.012, gain: 0.26 });
            playGoldEarn(v, { delay: 0.022, count: isImpact ? 3 : 2, gain: 0.22, chimeFreq: 880.0 });
            break;
        case 3: // civilizing_mission — Imperial horn third + bronze sword snap
            playSteelImpact(v, { heavy: false, pitch: 1.16, delay: 0.014, gain: 0.2, wetSend: 0.24 });
            playBrassEnsemble(v, { freq: 293.66, freqEnd: 369.99, delay: 0.024, attack: 0.02, hold: 0.03, decay: 0.24, gain: 0.24, brightness: 1.18, goldenHall: true });
            break;
        case 4: // spoils_of_war — Combat steel clash + triumphant plunder coins
            playSteelImpact(v, { heavy: false, pitch: 1.24, delay: 0.012, gain: 0.24, wetSend: 0.28 });
            playCoinShower(v, { count: isImpact ? 4 : 3, delay: 0.024, spacing: 0.036, pitch: 1.1, pitchClimb: 0.05, gain: 0.24, spread: 0.5 });
            break;
        case 5: // bread_and_circuses — Festive lyre triad + bright crowd bell
            playHarpGliss(v, [440.0, 587.33, 739.99], { delay: 0.014, stepSec: 0.034, gain: 0.22, decay: 0.36, shimmerSend: 0.45 });
            playCasinoChime(v, { freq: 1174.66, delay: 0.045, decay: 0.28, gain: 0.16, sparkle: 0.55 });
            break;
        case 6: // divine_right — Royal cathedral choir halo + celesta fifth
            playChoirPad(v, [293.66, 440.0, 587.33], { delay: 0.018, attack: 0.06, decay: 0.44, gain: 0.22, goldenHall: true });
            playCasinoChime(v, { freq: 880.0, delay: 0.032, decay: 0.36, gain: 0.18, sparkle: 0.65 });
            break;
        case 7: // feudal_obligations — Drum double-tap muster + crisp iron seal
            playTaikoHit(v, { heavy: false, pitch: 1.06, delay: 0.012, gain: 0.34, rimCrack: 0.55 });
            playBrassEnsemble(v, { freq: 220.0, delay: 0.03, attack: 0.018, hold: 0.03, decay: 0.24, gain: 0.22, brightness: 1.08, goldenHall: true });
            break;
        case 8: // royal_treasury — Heavy vault clasp + royal gold cascade
            playBuffer(v, { buffer: v.bank.brassLatch[1], delay: 0.012, rate: 1.05, gain: 0.28, shimmerSend: 0.24 });
            playCoinShower(v, { count: isImpact ? 5 : 3, delay: 0.022, spacing: 0.034, pitch: 1.08, pitchClimb: 0.06, gain: 0.26, spread: 0.56 });
            playCasinoChime(v, { freq: 1174.66, delay: 0.05, decay: 0.36, gain: 0.18, sparkle: 0.72 });
            break;
        case 9: // tactical_withdrawal — Double stereo maneuver glide + crisp ivory snap
            playStereoWhoosh(v, { direction: -1, delay: 0.01, decay: 0.1, gain: 0.18, bright: false });
            playStereoWhoosh(v, { direction: 1, delay: 0.048, decay: 0.12, gain: 0.2, bright: true });
            playTactilePop(v, { material: "wood", pitch: 1.18, delay: 0.026, gain: 0.22 });
            break;
        case 10: // hold_the_line — Twin shield steel parry + steadfast A3 brass anchor
            playSteelImpact(v, { heavy: true, pitch: 0.9, delay: 0.012, gain: 0.26, wetSend: 0.28 });
            playBrassEnsemble(v, { freq: 220.0, delay: 0.025, attack: 0.016, hold: 0.04, decay: 0.26, gain: 0.24, brightness: 1.02, goldenHall: true });
            break;
        case 11: // maritime_economy — Harbor wave + wood pier knock + merchant gold
            playLiquidSplash(v, { delay: 0.014, decay: 0.24, pitch: 1.04, gain: 0.24 });
            playGoldEarn(v, { delay: 0.032, count: 2, gain: 0.22, chimeFreq: 783.99 });
            break;
        case 12: // mass_mobilization — Crisp snare-like wood cadence + brass rally
            playBuffer(v, { buffer: v.bank.woodThock[2], delay: 0.012, rate: 1.24, decay: 0.04, gain: 0.24 });
            playBuffer(v, { buffer: v.bank.woodThock[2], delay: 0.052, rate: 1.34, decay: 0.04, gain: 0.24 });
            playBrassEnsemble(v, { freq: 293.66, delay: 0.068, attack: 0.016, hold: 0.03, decay: 0.24, gain: 0.24, brightness: 1.18, goldenHall: true });
            break;
        case 13: // perimeter_doctrine — Reinforced steel impacts + steady defensive horn
            playSteelImpact(v, { heavy: true, pitch: 0.92, delay: 0.012, gain: 0.28, pan: -0.12, wetSend: 0.3 });
            playSteelImpact(v, { heavy: false, pitch: 1.08, delay: 0.06, gain: 0.24, pan: 0.12, wetSend: 0.25 });
            playBrassEnsemble(v, { freq: 196.0, delay: 0.03, attack: 0.024, hold: 0.05, decay: 0.28, gain: 0.2, brightness: 0.9, goldenHall: false });
            break;
        case 14: // coal_and_steel — Double foundry anvil clang + deep steam pressure
            playSteelImpact(v, { heavy: false, pitch: 1.2, delay: 0.012, gain: 0.28, pan: -0.2, wetSend: 0.28 });
            playSteelImpact(v, { heavy: true, pitch: 0.88, delay: 0.062, gain: 0.28, pan: 0.2, wetSend: 0.34 });
            playBrassEnsemble(v, { freq: 146.83, delay: 0.04, attack: 0.02, hold: 0.04, decay: 0.28, gain: 0.24, brightness: 1.05, goldenHall: false });
            break;
        case 15: // peaceful_atom — Clean harmonic reactor chime + radiant choir glow
            playFmTone(v, { carrierFreq: 880.0, modRatio: 1.0, modIndex: 0.22, delay: 0.012, decay: 0.28, gain: 0.16, shimmerSend: 0.55 });
            playChoirPad(v, [293.66, 440.0, 739.99], { delay: 0.024, attack: 0.07, decay: 0.46, gain: 0.2, goldenHall: true });
            break;
        case 16: // peace_through_strength — Heavy silo lock + radar FM confirmation + dark horn
            playSteelImpact(v, { heavy: true, pitch: 0.78, delay: 0.012, gain: 0.26, wetSend: 0.32 });
            playFmTone(v, { carrierFreq: 659.25, carrierFreqEnd: 440.0, modRatio: 2.0, modIndex: 0.75, delay: 0.022, decay: 0.16, gain: 0.16 });
            playBrassEnsemble(v, { freq: 146.83, delay: 0.03, attack: 0.02, hold: 0.05, decay: 0.32, gain: 0.26, brightness: 0.95, goldenHall: false });
            break;
        case 17: // peace_dividend — Gentle harp diplomacy sweep + warm treasury chime
            playHarpGliss(v, [440.0, 587.33, 659.25, 880.0], { delay: 0.012, stepSec: 0.032, gain: 0.22, decay: 0.42, shimmerSend: 0.58 });
            playGoldEarn(v, { delay: 0.048, count: 2, gain: 0.18, chimeFreq: 1174.66 });
            break;
        case 18: // shock_and_awe — Supersonic air strike whoosh + crisp sub punch + high horn
            playStereoWhoosh(v, { direction: 1, delay: 0.01, decay: 0.22, gain: 0.24, bright: true });
            playSubDrop(v, 145, 52, 0.16, 0.28, 0.022);
            playSteelImpact(v, { heavy: false, pitch: 1.32, delay: 0.026, gain: 0.24, wetSend: 0.32 });
            playBrassEnsemble(v, { freq: 392.0, freqEnd: 587.33, delay: 0.035, attack: 0.016, hold: 0.02, decay: 0.22, gain: 0.24, brightness: 1.3, goldenHall: true });
            break;
        case 19: // too_big_to_fail — Vault lock + dense golden chord + coin flourish
            playBuffer(v, { buffer: v.bank.brassLatch[1], delay: 0.012, rate: 0.9, gain: 0.28 });
            playCoinShower(v, { count: isImpact ? 5 : 3, delay: 0.024, spacing: 0.03, pitch: 1.02, pitchClimb: 0.05, gain: 0.25, spread: 0.55 });
            playBrassEnsemble(v, { freq: 220.0, delay: 0.032, attack: 0.022, hold: 0.05, decay: 0.34, gain: 0.24, brightness: 1.1, goldenHall: true });
            break;
        case 20: // military_industrial_complex — Precision servo lock + steel arm + FM lock
            playBuffer(v, { buffer: v.bank.brassLatch[0], delay: 0.012, rate: 1.24, gain: 0.22 });
            playSteelImpact(v, { heavy: false, pitch: 1.18, delay: 0.032, gain: 0.24, wetSend: 0.26 });
            playFmTone(v, { carrierFreq: 1318.51, carrierFreqEnd: 1760.0, modRatio: 1.5, modIndex: 0.4, delay: 0.05, decay: 0.14, gain: 0.16 });
            break;
        case 21: // end_of_history — Ethereal luminous choir + ascending crystal sweep
            playTone(v, { wave: v.bank.choirWave, freq: 587.33, freqEnd: 880.0, delay: 0.014, attack: 0.03, decay: 0.32, gain: 0.16, shimmerSend: 0.65 });
            playChoirPad(v, [293.66, 440.0, 739.99, 987.77], { delay: 0.024, attack: 0.08, decay: 0.54, gain: 0.22, filterFreq: 2400, goldenHall: true });
            break;
        case 22: // mission_accomplished — Sleek telemetry victory chord + noble chime
            playFmTone(v, { carrierFreq: 880.0, modRatio: 2.0, modIndex: 0.25, delay: 0.012, decay: 0.18, gain: 0.16, shimmerSend: 0.52 });
            playBrassEnsemble(v, { freq: 440.0, delay: 0.026, attack: 0.018, hold: 0.04, decay: 0.32, gain: 0.24, brightness: 1.28, goldenHall: true });
            playCasinoChime(v, { freq: 1479.98, delay: 0.045, decay: 0.38, gain: 0.2, sparkle: 0.85, shimmerSend: 0.68 });
            break;
        case 23: // gunboat_diplomacy — Deep futuristic sonar FM + harbor wave + stern brass
            playFmTone(v, { carrierFreq: 739.99, modRatio: 1.0, modIndex: 0.28, delay: 0.012, decay: 0.22, gain: 0.18, shimmerSend: 0.52 });
            playLiquidSplash(v, { delay: 0.02, decay: 0.26, pitch: 0.94, gain: 0.22 });
            playBrassEnsemble(v, { freq: 196.0, delay: 0.032, attack: 0.022, hold: 0.04, decay: 0.28, gain: 0.24, brightness: 1.05, goldenHall: true });
            break;
        case 24: // proudly_landlocked — Grounded granite bastion + brass lock + warm hearth harp
        default:
            playTactilePop(v, { material: "stone", pitch: 0.92, delay: 0.012, gain: 0.3, shimmerSend: 0.2 });
            playHarpPluck(v, { freq: 369.99, delay: 0.026, decay: 0.36, gain: 0.2, pan: -0.2, shimmerSend: 0.38 });
            playHarpPluck(v, { freq: 587.33, delay: 0.06, decay: 0.4, gain: 0.2, pan: 0.2, shimmerSend: 0.42 });
            break;
    }

    // Layer 3 (on HUD landing impact): crystalline confirmation seal scaled to Era brightness
    if (isImpact) {
        const crownNotes = [587.33, 659.25, 739.99, 880.0, 987.77, 1174.66, 1318.51, 1479.98];
        const crownFreq = vary(v.rng, crownNotes[(eraIdx + perkId) % crownNotes.length], 0.008);
        playCasinoChime(v, {
            freq: crownFreq,
            delay: 0.055,
            decay: 0.36,
            gain: 0.19,
            sparkle: 0.45 + eraIdx * 0.06,
            shimmerSend: 0.56,
        });
    }
}
