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
    playSubDrop,
    vary,
    type VoiceRenderCtx,
} from "../dsp.ts";
import {
    playAnvilCraft,
    playBreathFlute,
    playBronzeBell,
    playChoirPad,
    playGeigerBurst,
    playHarpGliss,
    playLiquidSplash,
    playLutePluck,
    playLuteStrum,
    playOrganChord,
    playSciFiPad,
    playSteamPiston,
    playSteelImpact,
    playStereoWhoosh,
    playStringSwell,
    playTaikoHit,
    playTimpani,
    playWarHorn,
} from "../instruments.ts";
import type { CueTrigger } from "../types.ts";

/** Historical Era index (`0..7`) owning each of the 25 `ERA_PERK_KEYS`. */
const PERK_OWNER_ERA: readonly number[] = [
    0, 0, 0, // terra_nullius, good_fences, squatters_rights
    1, 1, 1, // civilizing_mission, spoils_of_war, bread_and_circuses
    2, 2, 2, // divine_right, feudal_obligations, royal_treasury
    3, 3, 3, // tactical_withdrawal, hold_the_line, maritime_economy
    4, 4, 4, // mass_mobilization, perimeter_doctrine, coal_and_steel
    5, 5, 5, // peaceful_atom, mechanized_advance, impenetrable_terrain
    6, 7, 6, // shock_and_awe, trade_corridors, military_industrial_complex
    7, 6, 7, // end_of_history, mission_accomplished, overpressure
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
        case 7: // Future: airy crystalline shimmer + bell tap
        default:
            playStereoWhoosh(v, { direction: 1, decay: 0.14, gain: 0.16, bright: true });
            playBronzeBell(v, {
                freq: 587.33,
                delay: 0.01,
                decay: 0.36,
                gain: 0.13,
                hall: true,
                bright: 1.1,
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
        case 5: // Atomic: clean Cold-War bronze ping + harmonic resonance
            playBronzeBell(v, {
                freq: 554.37, // C#5
                delay: 0.048,
                decay: 0.42,
                gain: 0.18,
                hall: true,
                bright: 0.88,
            });
            break;
        case 6: // Modern: crisp tactical brass latch + bronze bell + modern strings
            playBuffer(v, { buffer: v.bank.brassLatch[0], delay: 0.045, rate: 1.18, gain: 0.2 });
            playBronzeBell(v, { freq: 587.33, delay: 0.05, decay: 0.34, gain: 0.15, hall: true, bright: 0.95 });
            playStringSwell(v, [329.63, 493.88], {
                delay: 0.05,
                attack: 0.025,
                hold: 0.02,
                decay: 0.28,
                gain: 0.18,
                brightness: 1.12,
                goldenHall: true,
            });
            break;
        case 7: // Future: luminous crystal bronze bell + sci-fi pad
        default:
            playSciFiPad(v, [587.33, 880.0], {
                delay: 0.045,
                attack: 0.032,
                decay: 0.38,
                gain: 0.2,
                sweepUp: true,
            });
            playBronzeBell(v, {
                freq: 587.33,
                delay: 0.052,
                decay: 0.56,
                gain: 0.14,
                hall: true,
                bright: 1.12,
            });
            break;
    }
}

/**
 * `UiEraAdvance` — 8 unmistakable Civilization / AoE historical soundscapes (`subtype`: `0..7`).
 */
export function synthUiEraAdvance(v: VoiceRenderCtx, t: CueTrigger): void {
    const eraIdx = clamp(Math.round(t.subtype), 0, 7);

    switch (eraIdx) {
        case 0: // 0 · Ancient (D Pentatonic): dry hide drums, leather snap, primitive lyre pluck & bone flute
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
            playLutePluck(v, { freq: 293.66, delay: 0.04, decay: 0.65, gain: 0.26, pan: -0.24, hall: false });
            playLutePluck(v, { freq: 440.0, delay: 0.17, decay: 0.65, gain: 0.24, pan: 0.24, hall: false });
            // Clean 4-note articulated bone/bamboo pentatonic flute phrase (D4 -> A4 -> C5 -> D5)
            const ancientFlutes = [
                { f: 293.66, d: 0.09, len: 0.16, pan: -0.22, g: 0.28 },
                { f: 440.0, d: 0.21, len: 0.18, pan: -0.06, g: 0.3 },
                { f: 523.25, d: 0.36, len: 0.16, pan: 0.1, g: 0.3 },
                { f: 587.33, d: 0.48, len: 0.54, pan: 0.22, g: 0.32 },
            ];
            for (const n of ancientFlutes) {
                playBreathFlute(v, {
                    freq: n.f,
                    delay: n.d,
                    attack: 0.032,
                    decay: n.len,
                    gain: n.g,
                    pan: n.pan,
                    breath: 0.28,
                });
            }
            break;

        case 1: // 1 · Classical (D Dorian): kettle drum + Dorian lute strum + bowed strings + Roman war horn fifth
            playTimpani(v, { freq: 146.83, heavy: false, decay: 0.85, gain: 0.46, wetSend: 0.38 });
            playLuteStrum(v, [293.66, 349.23, 440.0, 523.25], {
                delay: 0.03,
                stepSec: 0.046,
                gain: 0.26,
                decay: 0.78,
                hall: true,
            });
            playStringSwell(v, [293.66, 349.23, 440.0, 523.25], {
                delay: 0.05,
                attack: 0.085,
                hold: 0.12,
                decay: 0.82,
                gain: 0.3,
                brightness: 1.12,
                goldenHall: true,
            });
            playWarHorn(v, {
                freq: 293.66, // D4
                delay: 0.1,
                attack: 0.03,
                hold: 0.07,
                decay: 0.52,
                gain: 0.34,
                warmth: 1.0,
                hall: true,
            });
            playWarHorn(v, {
                freq: 440.0, // A4
                delay: 0.24,
                attack: 0.028,
                hold: 0.12,
                decay: 0.82,
                gain: 0.36,
                warmth: 1.08,
                hall: true,
            });
            break;

        case 2: // 2 · Medieval (D Aeolian): forged steel + kettle drum roll + cathedral organ + abbey bronze bell + choir
            playSteelImpact(v, { heavy: true, pitch: 0.94, gain: 0.34, wetSend: 0.4 });
            playTimpani(v, { freq: 146.83, heavy: true, roll: true, decay: 1.05, gain: 0.52, wetSend: 0.44 });
            playOrganChord(v, [146.83, 220.0, 293.66, 349.23], {
                delay: 0.08,
                attack: 0.055,
                hold: 0.14,
                decay: 0.94,
                gain: 0.32,
                brightness: 1.02,
            });
            playBronzeBell(v, { freq: 293.66, delay: 0.13, decay: 1.45, gain: 0.28, hall: true, bright: 0.92 });
            playChoirPad(v, [220.0, 293.66, 440.0], {
                delay: 0.22,
                attack: 0.12,
                decay: 1.05,
                gain: 0.24,
                filterFreq: 1280,
                goldenHall: true,
            });
            break;

        case 3: // 3 · Renaissance (G Lydian): silk air + Lydian strings + court lute & harp + chamber horn
            playStereoWhoosh(v, { direction: 1, decay: 0.24, gain: 0.2, bright: false });
            playStringSwell(v, [392.0, 493.88, 554.37, 783.99], {
                delay: 0.03,
                attack: 0.06,
                hold: 0.1,
                decay: 0.85,
                gain: 0.3,
                brightness: 1.18,
                goldenHall: true,
            });
            playLuteStrum(v, [392.0, 493.88, 587.33], {
                delay: 0.05,
                stepSec: 0.044,
                gain: 0.24,
                decay: 0.78,
                hall: true,
            });
            playHarpGliss(v, [392.0, 493.88, 554.37, 587.33, 783.99], {
                delay: 0.1,
                stepSec: 0.045,
                gain: 0.22,
                decay: 0.85,
                panStart: -0.5,
                panEnd: 0.5,
                shimmerSend: 0.56,
            });
            playWarHorn(v, {
                freq: 392.0, // G4 articulated step
                delay: 0.18,
                attack: 0.026,
                hold: 0.03,
                decay: 0.16,
                gain: 0.26,
                warmth: 1.08,
                hall: true,
            });
            playWarHorn(v, {
                freq: 587.33, // D5 bright fifth resolution
                delay: 0.3,
                attack: 0.028,
                hold: 0.12,
                decay: 0.72,
                gain: 0.3,
                warmth: 1.14,
                hall: true,
            });
            break;

        case 4: // 4 · Industrial (A Minor / Iron 5th): locomotive steam piston + twin blacksmith anvils + deep horn + timpani
            playSteamPiston(v, {
                delay: 0.0,
                decay: 0.82,
                pitch: 0.98,
                gain: 0.42,
                anvil: true,
                pan: -0.18,
            });
            playAnvilCraft(v, { pitch: 0.86, delay: 0.08, woodTap: true, gain: 0.32, pan: 0.22 });
            playAnvilCraft(v, { pitch: 0.76, delay: 0.22, gain: 0.34, pan: -0.2 });
            playTimpani(v, { freq: 110.0, heavy: true, delay: 0.22, decay: 0.95, gain: 0.44, wetSend: 0.38 });
            playWarHorn(v, {
                freq: 110.0, // A2 foundry horn
                delay: 0.1,
                attack: 0.04,
                hold: 0.08,
                decay: 0.58,
                gain: 0.34,
                warmth: 0.76,
                hall: false,
            });
            playWarHorn(v, {
                freq: 164.81, // E3 fifth
                delay: 0.25,
                attack: 0.038,
                hold: 0.14,
                decay: 0.84,
                gain: 0.36,
                warmth: 0.84,
                hall: false,
            });
            break;

        case 5: // 5 · Atomic (C# Tritone -> Maj): bunker steel + sub drop + Geiger burst + clean bronze bell + solemn horn
            playSteelImpact(v, { heavy: true, pitch: 0.68, gain: 0.36, wetSend: 0.4 });
            playSubDrop(v, 130, 42, 0.34, 0.4, 0.01);
            playGeigerBurst(v, {
                delay: 0.04,
                decay: 0.65,
                gain: 0.34,
                hum: true,
            });
            playBronzeBell(v, { freq: 554.37, delay: 0.12, decay: 0.95, gain: 0.2, pan: -0.28, hall: true, bright: 0.86 });
            playBronzeBell(v, { freq: 830.61, delay: 0.28, decay: 0.9, gain: 0.18, pan: 0.28, hall: true, bright: 0.88 });
            playWarHorn(v, {
                freq: 138.59, // C#3
                delay: 0.2,
                attack: 0.045,
                hold: 0.14,
                decay: 0.85,
                gain: 0.36,
                warmth: 0.72,
                hall: false,
            });
            break;

        case 6: // 6 · Modern (E Minor): smooth supersonic air whoosh + tactical radio + kettle drum + cinematic war horn + strings
            playStereoWhoosh(v, { direction: 1, decay: 0.42, gain: 0.28, bright: true });
            playFilteredNoise(v, {
                color: "pink",
                delay: 0.01,
                attack: 0.045,
                decay: 0.38,
                gain: 0.2,
                filterType: "bandpass",
                filterFreq: 380,
                filterFreqEnd: 2400,
                filterQ: 1.1,
                wetSend: 0.3,
            });
            playFilteredNoise(v, {
                color: "pink",
                delay: 0.06,
                attack: 0.004,
                decay: 0.032,
                gain: 0.16,
                filterType: "bandpass",
                filterFreq: 1950,
                filterQ: 3.2,
                pan: -0.24,
            });
            playTimpani(v, { freq: 164.81, heavy: true, delay: 0.14, decay: 0.9, gain: 0.46, wetSend: 0.38 });
            playWarHorn(v, {
                freq: 164.81, // E3
                delay: 0.14,
                attack: 0.034,
                hold: 0.1,
                decay: 0.72,
                gain: 0.38,
                warmth: 0.94,
                hall: true,
            });
            playWarHorn(v, {
                freq: 246.94, // B3
                delay: 0.26,
                attack: 0.038,
                hold: 0.1,
                decay: 0.75,
                gain: 0.28,
                warmth: 0.98,
                hall: true,
            });
            playStringSwell(v, [329.63, 493.88, 659.25], {
                delay: 0.18,
                attack: 0.08,
                hold: 0.1,
                decay: 0.84,
                gain: 0.28,
                brightness: 1.18,
                goldenHall: true,
            });
            break;

        case 7: // 7 · Future (D Maj9 Lydian): clean sci-fi glass pad + crystal bronze bell + ethereal choir
        default:
            playSciFiPad(v, [293.66, 440.0, 554.37, 739.99, 987.77], {
                delay: 0.02,
                attack: 0.12,
                decay: 1.2,
                gain: 0.32,
                sweepUp: true,
            });
            playBronzeBell(v, {
                freq: 587.33,
                delay: 0.08,
                decay: 1.25,
                gain: 0.22,
                hall: true,
                bright: 1.15,
            });
            playChoirPad(v, [587.33, 880.0, 1174.66], {
                delay: 0.18,
                attack: 0.12,
                decay: 1.2,
                gain: 0.24,
                filterFreq: 1950,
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
        case 0: // terra_nullius — Frontier breeze + articulated open bone-flute fifth (D4 -> A4)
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
            playBreathFlute(v, { freq: 293.66, delay: 0.014, decay: 0.14, gain: 0.25 });
            playBreathFlute(v, { freq: 440.0, delay: 0.12, decay: 0.32, gain: 0.28 });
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

        case 2: // squatters_rights — Quick leather slap + hide bounce + articulated F4 -> A4 flute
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
            playBreathFlute(v, { freq: 349.23, delay: 0.018, decay: 0.12, gain: 0.24 });
            playBreathFlute(v, { freq: 440.0, delay: 0.11, decay: 0.28, gain: 0.26 });
            break;

        // ── Era 1: Classical (bowed strings, Roman war horn, legionary steel, lute, D Dorian) ──
        case 3: // civilizing_mission — Legionary steel draw + articulated D4 -> A4 Roman war horn
            playSteelImpact(v, { heavy: false, pitch: 1.14, delay: 0.012, gain: 0.22, wetSend: 0.26 });
            playWarHorn(v, {
                freq: 293.66,
                delay: 0.018,
                attack: 0.022,
                hold: 0.02,
                decay: 0.12,
                gain: 0.25,
                warmth: 0.98,
                hall: true,
            });
            playWarHorn(v, {
                freq: 440.0,
                delay: 0.11,
                attack: 0.024,
                hold: 0.04,
                decay: 0.32,
                gain: 0.28,
                warmth: 1.04,
                hall: true,
            });
            break;

        case 4: // spoils_of_war — Bold legionary steel + warm string dyad + wooden lute & sovereign bronze coin
            playSteelImpact(v, { heavy: false, pitch: 1.22, delay: 0.012, gain: 0.22, wetSend: 0.28 });
            playStringSwell(v, [293.66, 440.0], { delay: 0.018, attack: 0.03, decay: 0.34, gain: 0.22, brightness: 1.1 });
            playLutePluck(v, { freq: 440.0, delay: 0.024, decay: 0.45, gain: 0.22, pan: -0.18, hall: true });
            playBuffer(v, {
                buffer: v.bank.goldCoin[0],
                delay: 0.036,
                rate: vary(v.rng, 0.88, 0.004),
                decay: 0.14,
                gain: 0.18,
                filterType: "bandpass",
                filterFreq: 2300,
                filterQ: 0.9,
                pan: 0.2,
                shimmerSend: 0.24,
            });
            break;

        case 5: // bread_and_circuses — Festive D-Dorian bowed strings + arena drum accent
            playTimpani(v, { freq: 146.83, delay: 0.014, decay: 0.45, gain: 0.28 });
            playStringSwell(v, [293.66, 349.23, 440.0, 523.25], {
                delay: 0.018,
                attack: 0.045,
                hold: 0.04,
                decay: 0.42,
                gain: 0.28,
                brightness: 1.14,
                goldenHall: true,
            });
            break;

        // ── Era 2: Medieval (cathedral pipe organ, choir, steel, abbey bell, kettle drum, D Aeolian) ──
        case 6: // divine_right — Solemn cathedral pipe organ chord + radiant choir halo + abbey bronze bell
            playOrganChord(v, [146.83, 220.0, 293.66], { delay: 0.014, attack: 0.028, hold: 0.05, decay: 0.46, gain: 0.26 });
            playBronzeBell(v, { freq: 293.66, delay: 0.024, decay: 0.95, gain: 0.18, hall: true, bright: 0.92 });
            playChoirPad(v, [293.66, 440.0, 587.33], { delay: 0.032, attack: 0.06, decay: 0.48, gain: 0.22, goldenHall: true });
            break;

        case 7: // feudal_obligations — Double kettle-drum muster + stern cathedral organ fifth
            playTimpani(v, { freq: 146.83, delay: 0.012, decay: 0.48, gain: 0.34 });
            playTimpani(v, { freq: 110.0, heavy: true, delay: 0.078, decay: 0.56, gain: 0.36 });
            playOrganChord(v, [146.83, 220.0], { delay: 0.024, attack: 0.025, hold: 0.04, decay: 0.36, gain: 0.24 });
            break;

        case 8: // royal_treasury — Blacksmith iron vault strike + cathedral organ + warm treasury sovereigns
            playAnvilCraft(v, { pitch: 0.92, woodTap: true, delay: 0.012, gain: 0.22 });
            playOrganChord(v, [220.0, 329.63], { delay: 0.022, attack: 0.024, hold: 0.03, decay: 0.34, gain: 0.2 });
            playBronzeBell(v, { freq: 440.0, delay: 0.032, decay: 0.72, gain: 0.16, hall: true, bright: 0.9 });
            playBuffer(v, {
                buffer: v.bank.goldCoin[1],
                delay: 0.056,
                rate: vary(v.rng, 0.94, 0.004),
                decay: 0.15,
                gain: 0.18,
                filterType: "bandpass",
                filterFreq: 2300,
                filterQ: 0.9,
                shimmerSend: 0.26,
            });
            break;

        // ── Era 3: Renaissance (Lydian strings, court lute & harp, chamber horn, harbor wave) ──
        case 9: // tactical_withdrawal — Twin directional stereo air sweeps + agile Lydian strings
            playStereoWhoosh(v, { direction: -1, delay: 0.008, decay: 0.11, gain: 0.18, bright: false });
            playStereoWhoosh(v, { direction: 1, delay: 0.048, decay: 0.13, gain: 0.2, bright: false });
            playStringSwell(v, [392.0, 554.37], { delay: 0.02, attack: 0.028, decay: 0.32, gain: 0.22, brightness: 1.16 });
            break;

        case 10: // hold_the_line — Heavy parry steel + steadfast G-Lydian war horn + strings
            playSteelImpact(v, { heavy: true, pitch: 0.92, delay: 0.012, gain: 0.26, wetSend: 0.3 });
            playWarHorn(v, { freq: 392.0, delay: 0.022, attack: 0.024, hold: 0.04, decay: 0.32, gain: 0.24, warmth: 1.0, hall: true });
            playStringSwell(v, [293.66, 392.0], { delay: 0.028, attack: 0.035, decay: 0.32, gain: 0.2, brightness: 1.08 });
            break;

        case 11: // maritime_economy — Harbor wave + bright G-Lydian court lute strum + ship bronze bell
            playLiquidSplash(v, { delay: 0.012, decay: 0.26, pitch: 1.04, gain: 0.24 });
            playLuteStrum(v, [392.0, 493.88, 587.33], { delay: 0.02, stepSec: 0.038, gain: 0.24, decay: 0.52, hall: true });
            playBronzeBell(v, { freq: 587.33, delay: 0.068, decay: 0.65, gain: 0.15, pan: 0.24, hall: true, bright: 0.92 });
            break;

        // ── Era 4: Industrial (locomotive steam, blacksmith anvils, deep factory horn) ──
        case 12: // mass_mobilization — Rhythmic locomotive steam piston chug + articulated E3 -> A3 factory horn
            playSteamPiston(v, { delay: 0.01, decay: 0.42, pitch: 1.08, gain: 0.34, anvil: true });
            playWarHorn(v, {
                freq: 164.81,
                delay: 0.04,
                attack: 0.024,
                hold: 0.02,
                decay: 0.13,
                gain: 0.24,
                warmth: 0.88,
                hall: false,
            });
            playWarHorn(v, {
                freq: 220.0,
                delay: 0.14,
                attack: 0.028,
                hold: 0.04,
                decay: 0.34,
                gain: 0.26,
                warmth: 0.94,
                hall: false,
            });
            break;

        case 13: // perimeter_doctrine — Heavy iron bunker bolts + low factory foghorn
            playAnvilCraft(v, { pitch: 0.88, delay: 0.012, gain: 0.26, pan: -0.18 });
            playSteelImpact(v, { heavy: false, pitch: 1.04, delay: 0.064, gain: 0.22, pan: 0.18, wetSend: 0.28 });
            playWarHorn(v, { freq: 110.0, delay: 0.026, attack: 0.03, hold: 0.05, decay: 0.36, gain: 0.26, warmth: 0.78, hall: false });
            break;

        case 14: // coal_and_steel — Ringing stereo foundry anvil strikes + full boiler steam press
            playSteamPiston(v, { delay: 0.01, decay: 0.48, pitch: 0.94, gain: 0.34, anvil: false });
            playAnvilCraft(v, { pitch: 1.08, delay: 0.014, gain: 0.28, pan: -0.24 });
            playAnvilCraft(v, { pitch: 0.84, delay: 0.072, gain: 0.28, pan: 0.24 });
            playSubDrop(v, 110, 52, 0.16, 0.26, 0.016);
            break;

        // ── Era 5: Atomic (Geiger counter, 60 Hz reactor hum, Cold-War bronze ping, bunker drop) ──
        case 15: // peaceful_atom — Stochastic Geiger clicks + 60 Hz reactor hum + warm C# major halo
            playGeigerBurst(v, { delay: 0.01, decay: 0.36, gain: 0.3, hum: true });
            playChoirPad(v, [277.18, 415.3, 554.37], { delay: 0.026, attack: 0.075, decay: 0.48, gain: 0.22, goldenHall: true });
            break;

        case 16: // mechanized_advance — Reactor drive + Geiger clicks + bronze radar chime + low horn
            playSubDrop(v, 135, 44, 0.22, 0.32, 0.01);
            playGeigerBurst(v, { delay: 0.016, decay: 0.28, gain: 0.24, hum: false });
            playBronzeBell(v, { freq: 277.18, delay: 0.024, decay: 0.4, gain: 0.15, hall: true, bright: 0.85 });
            playWarHorn(v, { freq: 138.59, delay: 0.032, attack: 0.028, hold: 0.05, decay: 0.36, gain: 0.26, warmth: 0.82, hall: false });
            break;

        case 17: // impenetrable_terrain — Geiger hum + Cold-War radar chimes + warm strings
            playGeigerBurst(v, { delay: 0.01, decay: 0.2, rate: 0.9, gain: 0.18, hum: true });
            playBronzeBell(v, { freq: 277.18, delay: 0.02, decay: 0.65, gain: 0.16, pan: -0.22, hall: true, bright: 0.86 });
            playStringSwell(v, [277.18, 415.3], { delay: 0.028, attack: 0.05, decay: 0.38, gain: 0.22, brightness: 1.06 });
            break;

        // ── Era 6: Modern (supersonic jet, radio squelch, kettle drum, war horn, modern strings) ──
        case 18: // shock_and_awe — Jet pass-by + tight E3 war horn + heavy kettle drum + steel impact
            playStereoWhoosh(v, { direction: 1, delay: 0.008, decay: 0.24, gain: 0.24, bright: true });
            playTimpani(v, { freq: 164.81, heavy: true, delay: 0.016, decay: 0.56, gain: 0.36 });
            playWarHorn(v, { freq: 164.81, delay: 0.022, attack: 0.024, hold: 0.05, decay: 0.34, gain: 0.3, warmth: 0.96, hall: true });
            playSteelImpact(v, { heavy: false, pitch: 1.3, delay: 0.032, gain: 0.22, wetSend: 0.32 });
            break;

        case 19: // trade_corridors — Kettle drum vault + mechanical latch + warm treasury coin + lute
            playTimpani(v, { freq: 110.0, delay: 0.014, decay: 0.52, gain: 0.32 });
            playBuffer(v, { buffer: v.bank.brassLatch[0], delay: 0.022, rate: 1.18, gain: 0.2 });
            playLutePluck(v, { freq: 440.0, delay: 0.026, decay: 0.42, gain: 0.22, pan: -0.18, hall: true });
            playBuffer(v, {
                buffer: v.bank.goldCoin[0],
                delay: 0.044,
                rate: vary(v.rng, 0.94, 0.004),
                decay: 0.14,
                gain: 0.18,
                filterType: "bandpass",
                filterFreq: 2300,
                filterQ: 0.9,
                pan: 0.22,
                shimmerSend: 0.28,
            });
            break;

        case 20: // military_industrial_complex — Tactical radio squelch + anvil/steel + G3 war horn
            playFilteredNoise(v, { color: "pink", delay: 0.012, attack: 0.003, decay: 0.034, gain: 0.16, filterType: "bandpass", filterFreq: 2150, filterQ: 3.6 });
            playAnvilCraft(v, { pitch: 1.04, delay: 0.022, gain: 0.22 });
            playWarHorn(v, { freq: 196.0, delay: 0.028, attack: 0.026, hold: 0.04, decay: 0.34, gain: 0.3, warmth: 0.9, hall: true });
            break;

        // ── Era 7: Future (supersynth glass pad, plasma sweeps, ethereal choir — zero drums) ──
        case 21: // end_of_history — Transcendent sci-fi glass pad + luminous high choir
            playSciFiPad(v, [293.66, 440.0, 554.37, 739.99], { delay: 0.014, attack: 0.06, decay: 0.56, gain: 0.32, sweepUp: true });
            playChoirPad(v, [587.33, 880.0], { delay: 0.04, attack: 0.08, decay: 0.58, gain: 0.22, filterFreq: 1950, goldenHall: true });
            break;

        case 22: // mission_accomplished — Crisp futuristic plasma chord + crystal bell
            playSciFiPad(v, [440.0, 554.37, 659.25, 880.0], { delay: 0.012, attack: 0.032, decay: 0.44, gain: 0.28, sweepUp: true });
            playBronzeBell(v, { freq: 587.33, delay: 0.024, decay: 0.65, gain: 0.16, hall: true, bright: 1.15 });
            break;

        case 23: // overpressure — Deep pulse + impact + low sci-fi pad
            playSubDrop(v, 105, 44, 0.22, 0.26, 0.012);
            playLiquidSplash(v, { delay: 0.018, decay: 0.28, pitch: 0.94, gain: 0.22 });
            playSciFiPad(v, [146.83, 220.0, 329.63], { delay: 0.026, attack: 0.045, decay: 0.42, gain: 0.26, sweepUp: false });
            break;

        // ── Legacy Civic Stronghold (Era 3) ──
        case 24: // proudly_landlocked — Grounded bastion kettle drum + warm Lydian strings + steadfast G4 horn
        default:
            playTimpani(v, { freq: 146.83, delay: 0.012, decay: 0.62, gain: 0.32, wetSend: 0.26 });
            playStringSwell(v, [293.66, 392.0, 587.33], { delay: 0.02, attack: 0.042, decay: 0.4, gain: 0.26, brightness: 1.12 });
            playWarHorn(v, { freq: 392.0, delay: 0.032, attack: 0.026, hold: 0.04, decay: 0.32, gain: 0.22, warmth: 1.0, hall: true });
            break;
    }

    // Layer 3 (on HUD landing impact): Era-matched confirmation crest
    if (isImpact) {
        playEraImpactCrown(v, eraIdx, perkId);
    }
}
