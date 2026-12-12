/**
 * Era Transitions (`UiEraAdvance`) & Unique Era Policy Perks (`UiEraPerk`).
 *
 * Anti-Monotony Architecture:
 * Every historical Era (`0..7`) occupies an exclusive timbral world and musical mode
 * so advancing through Ages or picking any of the 25 Era Perks immediately evokes
 * its century rather than reshuffling generic plucks:
 *   0 · Ancient     (D Pentatonic)   — bone/bamboo breath flute, dry hide drum, leather, bowstring
 *   1 · Classical   (D Dorian)       — lyrical bowed strings, Roman war brass, legionary steel
 *   2 · Medieval    (D Aeolian)      — cathedral pipe organ, solemn choir, forged steel, war drum
 *   3 · Renaissance (G Lydian)       — bright chamber strings, court harp gliss, silky air, gilded brass
 *   4 · Industrial  (A Minor / 5th)  — locomotive steam valve, heavy cast-iron anvil, factory foghorn
 *   5 · Atomic      (C# Tritone/Maj) — stochastic Geiger counter, 60 Hz reactor hum, sonar ping, bunker seal
 *   6 · Modern      (E Minor)        — supersonic jet pass-by, tactical radio squelch, cinema braam, strings
 *   7 · Future      (D Maj9 Lydian)  — supersynth glass pad, crystalline plasma sweeps, ethereal choir
 */

import {
    clamp,
    playBuffer,
    playFilteredNoise,
    playFmTone,
    playSubDrop,
    type VoiceRenderCtx,
} from "../dsp.ts";
import {
    playBrassEnsemble,
    playBreathFlute,
    playChoirPad,
    playCinemaBraam,
    playCoinShower,
    playGeigerBurst,
    playHarpGliss,
    playLiquidSplash,
    playOrganChord,
    playSciFiPad,
    playSteamPiston,
    playSteelImpact,
    playStereoWhoosh,
    playStringSwell,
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
    3,       // proudly_landlocked (Renaissance/civic bastion)
];

/** Era-authentic tactile/atmospheric anchor (zero shared wood/brassLatch boilerplate). */
function playEraMaterialBed(v: VoiceRenderCtx, eraIdx: number, bedGain: number): void {
    switch (eraIdx) {
        case 0: // Ancient: dry suede/hide leather snap
            playBuffer(v, {
                buffer: v.bank.leatherSnap,
                rate: 0.92,
                decay: 0.09,
                gain: bedGain * 1.15,
                filterType: "lowpass",
                filterFreq: 2400,
                wetSend: 0.2,
            });
            break;
        case 1: // Classical: taut legionary war-drum skin tap
            playBuffer(v, {
                buffer: v.bank.taikoDrum[0],
                rate: 1.04,
                decay: 0.068,
                gain: bedGain * 0.95,
                filterType: "bandpass",
                filterFreq: 360,
                filterQ: 0.85,
                wetSend: 0.24,
            });
            break;
        case 2: // Medieval: brisk forged-steel edge check
            playSteelImpact(v, { heavy: false, pitch: 0.96, gain: bedGain * 0.75, wetSend: 0.28 });
            break;
        case 3: // Renaissance: silky court vellum air sweep
            playStereoWhoosh(v, { direction: 1, decay: 0.12, gain: bedGain * 0.68, bright: true });
            break;
        case 4: // Industrial: crisp pressurized steam valve burst
            playBuffer(v, {
                buffer: v.bank.steamPress,
                rate: 1.12,
                attack: 0.006,
                decay: 0.14,
                gain: bedGain * 0.78,
                filterType: "highpass",
                filterFreq: 650,
                wetSend: 0.25,
            });
            break;
        case 5: // Atomic: brief stochastic Geiger scatter
            playBuffer(v, {
                buffer: v.bank.geigerClicks,
                randomOffset: true,
                loop: true,
                attack: 0.005,
                decay: 0.14,
                gain: bedGain * 0.78,
                filterType: "highpass",
                filterFreq: 1800,
                wetSend: 0.2,
            });
            break;
        case 6: // Modern: crisp tactical radio squelch burst
            playFilteredNoise(v, {
                color: "pink",
                attack: 0.003,
                decay: 0.032,
                gain: bedGain * 0.56,
                filterType: "bandpass",
                filterFreq: 2050,
                filterQ: 3.4,
                wetSend: 0.16,
            });
            break;
        case 7: // Future: luminous harmonic whisper sweep
        default:
            playFmTone(v, {
                carrierFreq: 880.0,
                carrierFreqEnd: 1479.98,
                modRatio: 2.0,
                modIndex: 0.18,
                modIndexEnd: 0.04,
                attack: 0.014,
                decay: 0.13,
                gain: bedGain * 0.45,
                shimmerSend: 0.62,
            });
            break;
    }
}

/** Era-matched HUD confirmation crest when `intensity >= 0.75` (replaces generic celesta ping). */
function playEraImpactCrown(v: VoiceRenderCtx, eraIdx: number, perkId: number): void {
    switch (eraIdx) {
        case 0: { // Ancient: short breath-flute pentatonic seal
            const notes = [440.0, 523.25, 587.33];
            playBreathFlute(v, {
                freq: notes[perkId % notes.length],
                delay: 0.052,
                attack: 0.02,
                decay: 0.22,
                gain: 0.22,
                breath: 0.22,
            });
            break;
        }
        case 1: // Classical: brief warm Dorian string chord seal
            playStringSwell(v, [440.0, 587.33], {
                delay: 0.048,
                attack: 0.03,
                hold: 0.02,
                decay: 0.28,
                gain: 0.22,
                brightness: 1.18,
            });
            break;
        case 2: // Medieval: solemn cathedral organ fifth confirm
            playOrganChord(v, [293.66, 440.0], {
                delay: 0.045,
                attack: 0.022,
                hold: 0.04,
                decay: 0.34,
                gain: 0.22,
            });
            break;
        case 3: // Renaissance: bright Lydian court string seal
            playStringSwell(v, [587.33, 783.99], {
                delay: 0.045,
                attack: 0.024,
                hold: 0.02,
                decay: 0.3,
                gain: 0.22,
                brightness: 1.32,
            });
            break;
        case 4: // Industrial: sharp secondary steam hiss confirmation
            playSteamPiston(v, {
                delay: 0.055,
                decay: 0.24,
                pitch: 1.18,
                gain: 0.24,
                anvil: false,
            });
            break;
        case 5: // Atomic: clean Cold-War sonar confirmation ping
            playFmTone(v, {
                carrierFreq: 1108.73, // C#6
                modRatio: 1.0,
                modIndex: 0.14,
                delay: 0.052,
                attack: 0.008,
                decay: 0.28,
                gain: 0.18,
                shimmerSend: 0.42,
            });
            break;
        case 6: // Modern: crisp tactical telemetry double-beep
            playFmTone(v, {
                carrierFreq: 1318.51,
                modRatio: 1.5,
                modIndex: 0.12,
                delay: 0.046,
                attack: 0.004,
                decay: 0.075,
                gain: 0.15,
            });
            playFmTone(v, {
                carrierFreq: 1648.14,
                modRatio: 1.5,
                modIndex: 0.1,
                delay: 0.095,
                attack: 0.004,
                decay: 0.12,
                gain: 0.16,
                shimmerSend: 0.28,
            });
            break;
        case 7: // Future: crystalline supersynth shimmer crown
        default:
            playSciFiPad(v, [587.33, 880.0], {
                delay: 0.045,
                attack: 0.032,
                decay: 0.38,
                gain: 0.22,
                sweepUp: true,
            });
            break;
    }
}

/**
 * `UiEraAdvance` — 8 unmistakable historical soundscapes (`subtype`: `0..7` = Ancient..Future)
 * preserving strong 3-part narrative arc with zero cross-era instrument monotony.
 */
export function synthUiEraAdvance(v: VoiceRenderCtx, t: CueTrigger): void {
    const eraIdx = clamp(Math.round(t.subtype), 0, 7);

    switch (eraIdx) {
        case 0: // 0 · Ancient (D Pentatonic): dry hide drums, leather snap, rising bone/bamboo breath flute
            playBuffer(v, { buffer: v.bank.leatherSnap, rate: 0.9, gain: 0.36, wetSend: 0.22 });
            playBuffer(v, {
                buffer: v.bank.taikoDrum[1],
                delay: 0.015,
                rate: 0.88,
                decay: 0.32,
                gain: 0.46,
                filterType: "lowpass",
                filterFreq: 480,
                wetSend: 0.34,
            });
            playBuffer(v, {
                buffer: v.bank.taikoDrum[0],
                delay: 0.17,
                rate: 1.04,
                decay: 0.22,
                gain: 0.34,
                filterType: "lowpass",
                filterFreq: 540,
                wetSend: 0.3,
            });
            playFilteredNoise(v, {
                color: "pink",
                delay: 0.02,
                attack: 0.06,
                decay: 0.55,
                gain: 0.14,
                filterType: "bandpass",
                filterFreq: 680,
                filterFreqEnd: 1150,
                filterQ: 1.8,
            });
            playBreathFlute(v, {
                freq: 293.66, // D4
                freqEnd: 440.0, // A4 slide
                delay: 0.09,
                attack: 0.045,
                decay: 0.42,
                gain: 0.32,
                pan: -0.22,
                breath: 0.3,
            });
            playBreathFlute(v, {
                freq: 523.25, // C5
                freqEnd: 587.33, // D5
                delay: 0.34,
                attack: 0.04,
                decay: 0.62,
                gain: 0.34,
                pan: 0.22,
                breath: 0.26,
            });
            break;

        case 1: // 1 · Classical (D Dorian): warm taiko + soaring Dorian bowed strings + Roman war brass fifth
            playTaikoHit(v, { heavy: false, pitch: 0.96, gain: 0.44, rimCrack: 0.3, wetSend: 0.38 });
            playStringSwell(v, [293.66, 349.23, 440.0, 523.25], {
                delay: 0.04,
                attack: 0.085,
                hold: 0.12,
                decay: 0.82,
                gain: 0.34,
                brightness: 1.18,
            });
            playBrassEnsemble(v, {
                freq: 293.66, // D4
                delay: 0.1,
                attack: 0.03,
                hold: 0.07,
                decay: 0.5,
                gain: 0.34,
                brightness: 1.1,
                goldenHall: true,
            });
            playBrassEnsemble(v, {
                freq: 440.0, // A4
                delay: 0.24,
                attack: 0.028,
                hold: 0.12,
                decay: 0.8,
                gain: 0.38,
                brightness: 1.2,
                goldenHall: true,
            });
            break;

        case 2: // 2 · Medieval (D Aeolian): unsheathed steel + double war taiko + cathedral pipe organ + choir
            playSteelImpact(v, { heavy: true, pitch: 0.94, gain: 0.36, wetSend: 0.42 });
            playTaikoHit(v, { heavy: false, pitch: 0.96, delay: 0.04, gain: 0.44, rimCrack: 0.45, wetSend: 0.46 });
            playTaikoHit(v, { heavy: true, pitch: 0.86, delay: 0.2, gain: 0.56, rimCrack: 0.52, wetSend: 0.58 });
            playOrganChord(v, [146.83, 220.0, 293.66, 349.23], {
                delay: 0.08,
                attack: 0.055,
                hold: 0.14,
                decay: 0.92,
                gain: 0.34,
                brightness: 1.12,
            });
            playChoirPad(v, [220.0, 293.66, 440.0], {
                delay: 0.22,
                attack: 0.12,
                decay: 1.05,
                gain: 0.28,
                goldenHall: true,
            });
            break;

        case 3: // 3 · Renaissance (G Lydian): silk air + bright Lydian strings + ornate court harp gliss + chamber brass
            playStereoWhoosh(v, { direction: 1, decay: 0.26, gain: 0.25, bright: true });
            playStringSwell(v, [392.0, 493.88, 554.37, 783.99], {
                delay: 0.03,
                attack: 0.06,
                hold: 0.1,
                decay: 0.85,
                gain: 0.32,
                brightness: 1.32,
            });
            playHarpGliss(v, [392.0, 493.88, 554.37, 587.33, 783.99, 987.77], {
                delay: 0.07,
                stepSec: 0.04,
                gain: 0.28,
                decay: 0.92,
                panStart: -0.56,
                panEnd: 0.56,
                shimmerSend: 0.68,
            });
            playBrassEnsemble(v, {
                freq: 392.0, // G4
                freqEnd: 587.33, // D5
                delay: 0.22,
                attack: 0.026,
                hold: 0.12,
                decay: 0.78,
                gain: 0.32,
                brightness: 1.28,
                goldenHall: true,
            });
            break;

        case 4: // 4 · Industrial (A Minor / Iron 5th): locomotive steam piston + twin iron anvils + deep factory foghorn
            playSteamPiston(v, {
                delay: 0.0,
                decay: 0.85,
                pitch: 0.98,
                gain: 0.44,
                anvil: true,
                pan: -0.18,
            });
            playSteelImpact(v, {
                heavy: true,
                pitch: 0.78,
                delay: 0.22,
                gain: 0.42,
                pan: 0.26,
                wetSend: 0.44,
            });
            playBrassEnsemble(v, {
                freq: 110.0, // A2 iron foghorn
                delay: 0.1,
                attack: 0.038,
                hold: 0.08,
                decay: 0.56,
                gain: 0.36,
                brightness: 0.92,
                goldenHall: false,
            });
            playBrassEnsemble(v, {
                freq: 164.81, // E3 fifth
                delay: 0.25,
                attack: 0.036,
                hold: 0.14,
                decay: 0.84,
                gain: 0.38,
                brightness: 1.12,
                goldenHall: false,
            });
            break;

        case 5: // 5 · Atomic (C# Tritone -> Maj): bunker vault drop + stochastic Geiger burst + sonar + dark C# brass
            playSteelImpact(v, { heavy: true, pitch: 0.68, gain: 0.38, wetSend: 0.42 });
            playSubDrop(v, 130, 42, 0.34, 0.44, 0.01);
            playGeigerBurst(v, {
                delay: 0.04,
                decay: 0.68,
                gain: 0.36,
                hum: true,
            });
            playFmTone(v, {
                carrierFreq: 920.0,
                modRatio: 1.0,
                modIndex: 0.18,
                modIndexEnd: 0.03,
                delay: 0.12,
                attack: 0.008,
                decay: 0.36,
                gain: 0.2,
                pan: -0.32,
                wetSend: 0.36,
            });
            playFmTone(v, {
                carrierFreq: 1380.0,
                modRatio: 1.0,
                modIndex: 0.16,
                modIndexEnd: 0.03,
                delay: 0.28,
                attack: 0.008,
                decay: 0.42,
                gain: 0.2,
                pan: 0.32,
                wetSend: 0.4,
            });
            playBrassEnsemble(v, {
                freq: 138.59, // C#3
                delay: 0.2,
                attack: 0.045,
                hold: 0.14,
                decay: 0.85,
                gain: 0.36,
                brightness: 1.04,
                goldenHall: false,
            });
            break;

        case 6: // 6 · Modern (E Minor): supersonic jet pass-by + tactical radio squelch + cinema braam + modern strings
            playStereoWhoosh(v, { direction: 1, decay: 0.42, gain: 0.3, bright: true });
            playFilteredNoise(v, {
                color: "crackle",
                delay: 0.01,
                attack: 0.04,
                decay: 0.42,
                gain: 0.24,
                filterType: "bandpass",
                filterFreq: 420,
                filterFreqEnd: 3600,
                filterQ: 1.1,
                wetSend: 0.32,
            });
            playFilteredNoise(v, {
                color: "pink",
                delay: 0.06,
                attack: 0.004,
                decay: 0.035,
                gain: 0.18,
                filterType: "bandpass",
                filterFreq: 1950,
                filterQ: 3.4,
                pan: -0.24,
            });
            playCinemaBraam(v, {
                freq: 82.41, // E2
                delay: 0.14,
                attack: 0.036,
                hold: 0.12,
                decay: 0.72,
                gain: 0.46,
                drive: 1.1,
            });
            playStringSwell(v, [329.63, 493.88, 659.25], {
                delay: 0.18,
                attack: 0.08,
                hold: 0.1,
                decay: 0.84,
                gain: 0.28,
                brightness: 1.28,
            });
            break;

        case 7: // 7 · Future (D Maj9 Lydian): supersynth/glass pad + plasma sweep + ethereal choir (zero medieval drums)
        default:
            playSciFiPad(v, [293.66, 440.0, 554.37, 739.99, 987.77], {
                delay: 0.02,
                attack: 0.12,
                decay: 1.25,
                gain: 0.34,
                sweepUp: true,
            });
            playFmTone(v, {
                carrierFreq: 440.0,
                carrierFreqEnd: 1318.51,
                modRatio: 2.0,
                modIndex: 0.25,
                modIndexEnd: 0.05,
                delay: 0.04,
                attack: 0.04,
                decay: 0.62,
                gain: 0.2,
                shimmerSend: 0.78,
            });
            playChoirPad(v, [587.33, 880.0, 1174.66], {
                delay: 0.18,
                attack: 0.12,
                decay: 1.25,
                gain: 0.26,
                filterFreq: 2600,
                goldenHall: true,
            });
            break;
    }
}

/**
 * `UiEraPerk` — Distinct, Era-anchored signature for all 25 Era Policy Perks (`subtype`: `0..24`).
 * Every perk lives strictly inside its owning Era's sonic world while differentiating its tactical role
 * (Military / Economy / Defense-Civic). `intensity >= 0.75` adds the Era-matched confirmation crest.
 */
export function synthUiEraPerk(v: VoiceRenderCtx, t: CueTrigger): void {
    const perkId = clamp(Math.round(t.subtype), 0, 24);
    const eraIdx = PERK_OWNER_ERA[perkId] ?? 0;
    const isImpact = t.intensity >= 0.75;
    const bedGain = isImpact ? 0.28 : 0.22;

    // Layer 1 (0–14ms): Era-authentic anchor
    playEraMaterialBed(v, eraIdx, bedGain);

    // Layer 2 (10–120ms): Era-exclusive instruments tailored to each perk's theme
    switch (perkId) {
        // ── Era 0: Ancient (breath flute, dry hide drum, leather, bowstring) ──
        case 0: // terra_nullius — Frontier breeze + rising open bone-flute fifth
            playFilteredNoise(v, {
                color: "pink",
                delay: 0.01,
                attack: 0.015,
                decay: 0.18,
                gain: 0.15,
                filterType: "bandpass",
                filterFreq: 720,
                filterFreqEnd: 1450,
                filterQ: 1.6,
            });
            playBreathFlute(v, { freq: 293.66, freqEnd: 440.0, delay: 0.014, decay: 0.34, gain: 0.28 });
            break;

        case 1: // good_fences — Twin earth-and-hide thuds + taut bow perimeter + low flute
            playBuffer(v, {
                buffer: v.bank.taikoDrum[1],
                delay: 0.01,
                rate: 0.86,
                decay: 0.18,
                gain: 0.34,
                filterType: "lowpass",
                filterFreq: 240,
            });
            playBuffer(v, { buffer: v.bank.bowLoose, delay: 0.022, rate: 0.92, decay: 0.14, gain: 0.28, pan: 0.2 });
            playBreathFlute(v, { freq: 220.0, delay: 0.032, decay: 0.28, gain: 0.24 });
            break;

        case 2: // squatters_rights — Quick leather slap + playful hide bounce + grace flute
            playBuffer(v, { buffer: v.bank.leatherSnap, delay: 0.016, rate: 1.14, decay: 0.08, gain: 0.28, pan: -0.2 });
            playBuffer(v, {
                buffer: v.bank.taikoDrum[0],
                delay: 0.038,
                rate: 1.24,
                decay: 0.1,
                gain: 0.24,
                filterType: "lowpass",
                filterFreq: 520,
            });
            playBreathFlute(v, { freq: 349.23, freqEnd: 440.0, delay: 0.02, decay: 0.3, gain: 0.26 });
            break;

        // ── Era 1: Classical (bowed strings, Roman brass, legionary steel, D Dorian) ──
        case 3: // civilizing_mission — Legionary steel draw + heroic Roman brass Dorian lift
            playSteelImpact(v, { heavy: false, pitch: 1.14, delay: 0.012, gain: 0.22, wetSend: 0.26 });
            playBrassEnsemble(v, {
                freq: 293.66,
                freqEnd: 440.0,
                delay: 0.02,
                attack: 0.022,
                hold: 0.035,
                decay: 0.28,
                gain: 0.26,
                brightness: 1.18,
                goldenHall: true,
            });
            break;

        case 4: // spoils_of_war — Bold legionary steel + warm string dyad + gold coins
            playSteelImpact(v, { heavy: false, pitch: 1.22, delay: 0.012, gain: 0.24, wetSend: 0.28 });
            playStringSwell(v, [293.66, 440.0], { delay: 0.018, attack: 0.03, decay: 0.3, gain: 0.22, brightness: 1.2 });
            playCoinShower(v, { count: isImpact ? 4 : 3, delay: 0.028, spacing: 0.036, pitch: 1.08, pitchClimb: 0.05, gain: 0.24, spread: 0.48 });
            break;

        case 5: // bread_and_circuses — Festive D-Dorian bowed strings + arena drum accent
            playTaikoHit(v, { heavy: false, pitch: 1.12, delay: 0.014, gain: 0.28, rimCrack: 0.25 });
            playStringSwell(v, [293.66, 349.23, 440.0, 523.25], {
                delay: 0.018,
                attack: 0.045,
                hold: 0.04,
                decay: 0.42,
                gain: 0.28,
                brightness: 1.26,
            });
            break;

        // ── Era 2: Medieval (cathedral pipe organ, choir, steel, war taiko, D Aeolian) ──
        case 6: // divine_right — Solemn cathedral pipe organ chord + radiant choir halo
            playOrganChord(v, [146.83, 220.0, 293.66], { delay: 0.014, attack: 0.028, hold: 0.05, decay: 0.44, gain: 0.28 });
            playChoirPad(v, [293.66, 440.0, 587.33], { delay: 0.028, attack: 0.06, decay: 0.48, gain: 0.24, goldenHall: true });
            break;

        case 7: // feudal_obligations — Double war-drum muster + stern cathedral organ fifth
            playTaikoHit(v, { heavy: false, pitch: 1.06, delay: 0.012, gain: 0.34, rimCrack: 0.45 });
            playTaikoHit(v, { heavy: true, pitch: 0.9, delay: 0.072, gain: 0.36, rimCrack: 0.4 });
            playOrganChord(v, [146.83, 220.0], { delay: 0.024, attack: 0.025, hold: 0.04, decay: 0.36, gain: 0.24 });
            break;

        case 8: // royal_treasury — Heavy iron vault strike + cathedral organ + royal gold cascade
            playSteelImpact(v, { heavy: true, pitch: 1.05, delay: 0.012, gain: 0.22, wetSend: 0.26 });
            playOrganChord(v, [220.0, 329.63], { delay: 0.018, attack: 0.024, hold: 0.03, decay: 0.34, gain: 0.2 });
            playCoinShower(v, { count: isImpact ? 5 : 3, delay: 0.026, spacing: 0.034, pitch: 1.06, pitchClimb: 0.055, gain: 0.25, spread: 0.56 });
            break;

        // ── Era 3: Renaissance (bright Lydian chamber strings, gilded harp gliss, harbor wave) ──
        case 9: // tactical_withdrawal — Twin directional stereo air sweeps + agile Lydian strings
            playStereoWhoosh(v, { direction: -1, delay: 0.008, decay: 0.11, gain: 0.19, bright: false });
            playStereoWhoosh(v, { direction: 1, delay: 0.048, decay: 0.13, gain: 0.21, bright: true });
            playStringSwell(v, [392.0, 554.37], { delay: 0.02, attack: 0.028, decay: 0.32, gain: 0.22, brightness: 1.28 });
            break;

        case 10: // hold_the_line — Heavy parry steel + steadfast G-Lydian brass + strings
            playSteelImpact(v, { heavy: true, pitch: 0.92, delay: 0.012, gain: 0.26, wetSend: 0.3 });
            playBrassEnsemble(v, { freq: 392.0, delay: 0.022, attack: 0.022, hold: 0.04, decay: 0.28, gain: 0.24, brightness: 1.15, goldenHall: true });
            playStringSwell(v, [293.66, 392.0], { delay: 0.028, attack: 0.035, decay: 0.32, gain: 0.2, brightness: 1.12 });
            break;

        case 11: // maritime_economy — Harbor wave + bright G-Lydian court harp gliss + merchant coins
            playLiquidSplash(v, { delay: 0.012, decay: 0.26, pitch: 1.04, gain: 0.24 });
            playHarpGliss(v, [392.0, 493.88, 587.33, 783.99], { delay: 0.02, stepSec: 0.032, gain: 0.24, decay: 0.4, shimmerSend: 0.52 });
            playCoinShower(v, { count: 3, delay: 0.048, spacing: 0.036, pitch: 1.1, pitchClimb: 0.05, gain: 0.2, spread: 0.44 });
            break;

        // ── Era 4: Industrial (locomotive steam, iron anvils, factory foghorn — ZERO plucks) ──
        case 12: // mass_mobilization — Rhythmic locomotive steam piston chug + rising factory horn
            playSteamPiston(v, { delay: 0.01, decay: 0.42, pitch: 1.08, gain: 0.34, anvil: true });
            playBrassEnsemble(v, {
                freq: 164.81,
                freqEnd: 220.0,
                delay: 0.048,
                attack: 0.026,
                hold: 0.04,
                decay: 0.3,
                gain: 0.26,
                brightness: 1.12,
                goldenHall: false,
            });
            break;

        case 13: // perimeter_doctrine — Heavy iron bunker bolts + low factory foghorn + steam vent
            playSteelImpact(v, { heavy: true, pitch: 0.86, delay: 0.012, gain: 0.28, pan: -0.18, wetSend: 0.32 });
            playSteelImpact(v, { heavy: false, pitch: 1.04, delay: 0.064, gain: 0.24, pan: 0.18, wetSend: 0.28 });
            playBrassEnsemble(v, { freq: 110.0, delay: 0.026, attack: 0.028, hold: 0.05, decay: 0.32, gain: 0.24, brightness: 0.9, goldenHall: false });
            break;

        case 14: // coal_and_steel — Ringing stereo foundry anvil strikes + full boiler steam press
            playSteamPiston(v, { delay: 0.01, decay: 0.48, pitch: 0.94, gain: 0.36, anvil: false });
            playSteelImpact(v, { heavy: false, pitch: 1.22, delay: 0.014, gain: 0.28, pan: -0.26, wetSend: 0.3 });
            playSteelImpact(v, { heavy: true, pitch: 0.84, delay: 0.07, gain: 0.3, pan: 0.26, wetSend: 0.36 });
            playSubDrop(v, 110, 52, 0.16, 0.28, 0.016);
            break;

        // ── Era 5: Atomic (Geiger counter, 60 Hz reactor hum, Cold-War sonar, bunker drop) ──
        case 15: // peaceful_atom — Stochastic Geiger clicks + 60 Hz reactor hum + warm C# major halo
            playGeigerBurst(v, { delay: 0.01, decay: 0.36, gain: 0.3, hum: true });
            playChoirPad(v, [277.18, 415.3, 554.37], { delay: 0.026, attack: 0.075, decay: 0.48, gain: 0.22, goldenHall: true });
            break;

        case 16: // peace_through_strength — Heavy silo seal + Geiger clicks + ominous C#3 brass + descending sonar
            playSubDrop(v, 135, 44, 0.22, 0.34, 0.01);
            playGeigerBurst(v, { delay: 0.016, decay: 0.28, gain: 0.24, hum: false });
            playFmTone(v, { carrierFreq: 920.0, carrierFreqEnd: 690.0, modRatio: 1.0, modIndex: 0.18, delay: 0.024, decay: 0.22, gain: 0.16, wetSend: 0.32 });
            playBrassEnsemble(v, { freq: 138.59, delay: 0.032, attack: 0.026, hold: 0.05, decay: 0.34, gain: 0.26, brightness: 0.96, goldenHall: false });
            break;

        case 17: // peace_dividend — Calming Cold-War radar triad + warm C# strings + fading Geiger tail
            playGeigerBurst(v, { delay: 0.01, decay: 0.2, rate: 0.9, gain: 0.18, hum: true });
            [554.37, 698.46, 830.61].forEach((freq, i) => {
                playFmTone(v, {
                    carrierFreq: freq,
                    modRatio: 1.0,
                    modIndex: 0.12,
                    delay: 0.016 + i * 0.042,
                    decay: 0.24,
                    gain: 0.15,
                    pan: (i - 1) * 0.26,
                    shimmerSend: 0.36,
                });
            });
            playStringSwell(v, [277.18, 415.3], { delay: 0.028, attack: 0.05, decay: 0.38, gain: 0.2, brightness: 1.08 });
            break;

        // ── Era 6: Modern (supersonic jet, radio squelch, cinema braam, modern strings) ──
        case 18: // shock_and_awe — Jet pass-by + tight E2 cinema braam + sharp ordnance impact
            playStereoWhoosh(v, { direction: 1, delay: 0.008, decay: 0.24, gain: 0.26, bright: true });
            playCinemaBraam(v, { freq: 82.41, delay: 0.02, attack: 0.022, hold: 0.04, decay: 0.32, gain: 0.38, drive: 1.1 });
            playSteelImpact(v, { heavy: false, pitch: 1.35, delay: 0.032, gain: 0.24, wetSend: 0.32 });
            break;

        case 19: // too_big_to_fail — Vault braam + digital market confirmation + metallic coin surge
            playCinemaBraam(v, { freq: 110.0, delay: 0.014, attack: 0.024, hold: 0.04, decay: 0.32, gain: 0.32 });
            playFmTone(v, { carrierFreq: 880.0, carrierFreqEnd: 1318.51, modRatio: 1.5, modIndex: 0.16, delay: 0.022, decay: 0.14, gain: 0.16 });
            playCoinShower(v, { count: isImpact ? 5 : 4, delay: 0.03, spacing: 0.03, pitch: 1.04, pitchClimb: 0.05, gain: 0.24, spread: 0.54 });
            break;

        case 20: // military_industrial_complex — Tactical radio squelch + hydraulic steel + G2 cinema braam
            playFilteredNoise(v, { color: "pink", delay: 0.012, attack: 0.003, decay: 0.034, gain: 0.16, filterType: "bandpass", filterFreq: 2150, filterQ: 3.6 });
            playSteelImpact(v, { heavy: false, pitch: 1.16, delay: 0.024, gain: 0.24, wetSend: 0.26 });
            playCinemaBraam(v, { freq: 98.0, delay: 0.028, attack: 0.024, hold: 0.04, decay: 0.32, gain: 0.34 });
            break;

        // ── Era 7: Future (supersynth glass pad, plasma sweeps, ethereal choir — zero drums) ──
        case 21: // end_of_history — Transcendent sci-fi glass pad + luminous high choir
            playSciFiPad(v, [293.66, 440.0, 554.37, 739.99], { delay: 0.014, attack: 0.06, decay: 0.56, gain: 0.32, sweepUp: true });
            playChoirPad(v, [587.33, 880.0], { delay: 0.04, attack: 0.08, decay: 0.58, gain: 0.22, filterFreq: 2500, goldenHall: true });
            break;

        case 22: // mission_accomplished — Crisp futuristic plasma chord + rising orbital FM sweep
            playSciFiPad(v, [440.0, 554.37, 659.25, 880.0], { delay: 0.012, attack: 0.032, decay: 0.44, gain: 0.3, sweepUp: true });
            playFmTone(v, { carrierFreq: 880.0, carrierFreqEnd: 1760.0, modRatio: 2.0, modIndex: 0.22, modIndexEnd: 0.04, delay: 0.024, attack: 0.02, decay: 0.26, gain: 0.18, shimmerSend: 0.72 });
            break;

        case 23: // gunboat_diplomacy — Deep futuristic orbital/oceanic sonar + splash + low sci-fi pad
            playFmTone(v, { carrierFreq: 440.0, modRatio: 1.0, modIndex: 0.2, delay: 0.012, decay: 0.26, gain: 0.18, shimmerSend: 0.52 });
            playLiquidSplash(v, { delay: 0.018, decay: 0.28, pitch: 0.94, gain: 0.22 });
            playSciFiPad(v, [146.83, 220.0, 329.63], { delay: 0.026, attack: 0.045, decay: 0.42, gain: 0.26, sweepUp: false });
            break;

        // ── Legacy Civic Stronghold (Era 3) ──
        case 24: // proudly_landlocked — Grounded bastion drum + warm Lydian strings + steadfast G4 horn
        default:
            playTaikoHit(v, { heavy: false, pitch: 0.94, delay: 0.012, gain: 0.32, rimCrack: 0.25, wetSend: 0.26 });
            playStringSwell(v, [293.66, 392.0, 587.33], { delay: 0.02, attack: 0.042, decay: 0.4, gain: 0.26, brightness: 1.18 });
            playBrassEnsemble(v, { freq: 392.0, delay: 0.032, attack: 0.026, hold: 0.04, decay: 0.3, gain: 0.22, brightness: 1.1, goldenHall: true });
            break;
    }

    // Layer 3 (on HUD landing impact): Era-matched confirmation crest
    if (isImpact) {
        playEraImpactCrown(v, eraIdx, perkId);
    }
}
