/**
 * Match Lifecycle, Tactile Errors, Victory & Defeat Recipes (`match.ts`).
 *
 * Acoustic Identity (Blockbuster Strategy / Supercell / Royal Triumph):
 *   - `MatchPhaseStart`: War-room parchment & marble setup (`Spawning`), erupting
 *     into cinema taiko rolls, stereo orchestral war horns, and gleaming steel (`Playing`).
 *   - `ActionError`: Soft tactile double wooden *bup-bup* (zero buzzer fatigue).
 *   - `Victory`: Full AAA triumphant D Major9 orchestral brass + Karplus-Strong harp
 *     glissando + casino gold coin shower + velvet choir in the 1.65 s golden hall.
 *   - `Defeat`: Cinematic solemn D-minor orchestral brass & choir descent over deep
 *     funeral war-drums and fading arena wind.
 */

import {
    playBuffer,
    playFilteredNoise,
    playModalHit,
    type VoiceRenderCtx,
} from "../dsp.ts";
import {
    playBrassEnsemble,
    playBreathFlute,
    playCasinoChime,
    playChoirPad,
    playCoinShower,
    playHarpGliss,
    playHarpPluck,
    playOrganChord,
    playSteelImpact,
    playStereoWhoosh,
    playStringSwell,
    playTactilePop,
    playTaikoHit,
} from "../instruments.ts";
import { MatchPhaseAudioKind, type CueTrigger } from "../types.ts";

/** `MatchPhaseStart` — `subtype`: 0 = Spawning begins, 1 = Battle starts (`Playing`). */
export function synthMatchPhaseStart(v: VoiceRenderCtx, t: CueTrigger): void {
    const isPlaying = Math.round(t.subtype) === MatchPhaseAudioKind.Playing;

    if (!isPlaying) {
        // Spawning phase opens: war-map unfurl + marble piece placement + inviting harp triad
        playStereoWhoosh(v, { direction: 1, decay: 0.22, gain: 0.24, bright: false });
        playTactilePop(v, { material: "stone", pitch: 0.94, delay: 0.015, gain: 0.36 });
        playHarpGliss(v, [293.66, 440.0, 587.33], {
            delay: 0.03,
            stepSec: 0.065,
            gain: 0.28,
            decay: 0.72,
            panStart: -0.35,
            panEnd: 0.35,
            shimmerSend: 0.56,
        });
        return;
    }

    // Playing phase opens: war-taiko roll + heroic stereo war horns + steel flash!
    playTaikoHit(v, { heavy: false, pitch: 0.94, delay: 0, gain: 0.44, rimCrack: 0.5 });
    playTaikoHit(v, { heavy: false, pitch: 1.06, delay: 0.11, gain: 0.48, rimCrack: 0.65 });
    playTaikoHit(v, { heavy: true, pitch: 0.96, delay: 0.24, gain: 0.72, rimCrack: 0.85, wetSend: 0.54 });
    playSteelImpact(v, { heavy: false, pitch: 1.24, delay: 0.245, gain: 0.32, wetSend: 0.45 });

    const hornNotes = [
        { f: 146.83, d: 0.03, len: 0.28, br: 1.0 }, // D3
        { f: 220.0, d: 0.14, len: 0.28, br: 1.15 }, // A3
        { f: 293.66, d: 0.25, len: 0.76, br: 1.35 }, // D4 rallying roar
    ];
    for (const n of hornNotes) {
        playBrassEnsemble(v, {
            freq: n.f,
            delay: n.d,
            attack: 0.026,
            hold: 0.06,
            decay: n.len,
            gain: n.f > 250 ? 0.46 : 0.34,
            brightness: n.br,
            width: 0.45,
            goldenHall: true,
        });
    }
    playCasinoChime(v, { freq: 587.33, delay: 0.26, decay: 0.64, gain: 0.24, sparkle: 0.7 });
    playCasinoChime(v, { freq: 880.0, delay: 0.31, decay: 0.68, gain: 0.22, sparkle: 0.8, pan: 0.3 });
}

/** `ActionError` — Supercell-style tactile double carved-wood *bup-bup* + stone lock edge (zero harsh buzzer). */
export function synthActionError(v: VoiceRenderCtx, _t: CueTrigger): void {
    playBuffer(v, {
        buffer: v.bank.stoneClick[1],
        rate: 0.72,
        decay: 0.055,
        gain: 0.2,
    });
    playTactilePop(v, {
        material: "wood",
        pitch: 0.76,
        popBend: 0.84,
        noteHz: 220.0,
        gain: 0.38,
        shimmerSend: 0.05,
    });
    playTactilePop(v, {
        material: "wood",
        pitch: 0.64,
        popBend: 0.78,
        noteHz: 185.0,
        delay: 0.072,
        gain: 0.36,
        shimmerSend: 0.05,
    });
}

/**
 * `Victory` — 3 distinct, non-repetitive studio Victory signatures (zero buzzy brass/organ synths):
 *   - `1` Cristal & Arpa:     Dual crossing Karplus-Strong harp waves + clean celesta D5->A5->D6 + golden bell
 *   - `2` Acero & Gloria:     Heroic stereo blade salute + double war-taiko + temple gong + harp chord
 *   - `3` Amanecer & Campanas: Dove of peace + solo breath flute melody + sunlit carillon bells
 * Game calls (`subtype: 0`) rotate deterministically across all 3 via `v.rng()`.
 */
export function synthVictory(v: VoiceRenderCtx, t: CueTrigger): void {
    const raw = Math.round(t.subtype);
    const style = raw >= 1 && raw <= 3 ? raw : Math.floor(v.rng() * 3) + 1;

    if (style === 2) {
        // 2 · Acero & Gloria: Dual blade salute + war drums + temple gong + acoustic harp chord
        playSteelImpact(v, { heavy: false, pitch: 1.08, delay: 0.0, gain: 0.24, pan: -0.34, wetSend: 0.32 });
        playSteelImpact(v, { heavy: false, pitch: 1.32, delay: 0.055, gain: 0.22, pan: 0.34, wetSend: 0.36 });
        playBuffer(v, {
            buffer: v.bank.bowLoose,
            delay: 0.012,
            rate: 0.92,
            decay: 0.12,
            gain: 0.26,
            filterType: "lowpass",
            filterFreq: 2800,
        });
        playStereoWhoosh(v, { direction: 1, decay: 0.28, gain: 0.26, bright: true });

        playTaikoHit(v, { heavy: false, pitch: 1.04, delay: 0.14, gain: 0.42, rimCrack: 0.32, wetSend: 0.4 });
        playTaikoHit(v, { heavy: true, pitch: 0.9, delay: 0.26, gain: 0.58, rimCrack: 0.35, wetSend: 0.52 });

        playModalHit(v, {
            baseFreq: 146.83, // D3 temple gong-bell
            ratios: [0.5, 1.0, 1.5, 2.0, 2.25],
            gains: [0.34, 0.72, 0.38, 0.24, 0.16],
            decay: 1.8,
            delay: 0.265,
            gain: 0.3,
            shimmerSend: 0.62,
        });

        const chord = [293.66, 440.0, 587.33, 739.99, 880.0];
        chord.forEach((freq, i) => {
            playHarpPluck(v, {
                freq,
                delay: 0.27 + i * 0.04,
                decay: 1.1,
                gain: 0.22,
                pan: -0.5 + i * 0.25,
                shimmerSend: 0.68,
            });
        });

        playChoirPad(v, [293.66, 587.33, 880.0], {
            delay: 0.34,
            attack: 0.18,
            decay: 1.4,
            gain: 0.22,
            filterFreq: 1650,
            goldenHall: true,
        });
        return;
    }

    if (style === 3) {
        // 3 · Amanecer & Campanas: Dove of peace + solo breath flute + sunlit carillon bells + harp
        playStereoWhoosh(v, { direction: 1, decay: 0.34, gain: 0.22, bright: true });
        playBuffer(v, {
            buffer: v.bank.doveFoley,
            delay: 0.02,
            rate: 1.06,
            decay: 0.85,
            gain: 0.22,
            filterType: "highpass",
            filterFreq: 420,
            wetSend: 0.48,
        });

        playBreathFlute(v, {
            freq: 440.0, // A4 -> D5
            freqEnd: 587.33,
            delay: 0.08,
            attack: 0.045,
            decay: 0.36,
            gain: 0.28,
            pan: -0.2,
            breath: 0.28,
        });
        playBreathFlute(v, {
            freq: 659.25, // E5 -> F#5
            freqEnd: 739.99,
            delay: 0.36,
            attack: 0.05,
            decay: 0.72,
            gain: 0.3,
            pan: 0.2,
            breath: 0.26,
        });

        const bells = [
            { f: 587.33, d: 0.34, pan: -0.36 },
            { f: 880.0, d: 0.48, pan: 0.0 },
            { f: 1174.66, d: 0.62, pan: 0.36 },
        ];
        for (const b of bells) {
            playModalHit(v, {
                baseFreq: b.f,
                ratios: [1.0, 2.0, 3.0, 4.0],
                gains: [0.72, 0.3, 0.14, 0.08],
                decay: 1.25,
                delay: b.d,
                gain: 0.2,
                pan: b.pan,
                shimmerSend: 0.74,
            });
        }

        playHarpGliss(v, [293.66, 440.0, 587.33, 739.99, 1174.66], {
            delay: 0.36,
            stepSec: 0.055,
            gain: 0.24,
            decay: 1.15,
            panStart: -0.5,
            panEnd: 0.5,
            shimmerSend: 0.72,
        });
        playChoirPad(v, [293.66, 369.99, 587.33], {
            delay: 0.42,
            attack: 0.2,
            decay: 1.45,
            gain: 0.22,
            filterFreq: 1750,
            goldenHall: true,
        });
        return;
    }

    // 1 · Cristal & Arpa (default style 1): Dual crossing harp waves + D5->A5->D6 celesta + pure bell
    playStereoWhoosh(v, { direction: 1, decay: 0.28, gain: 0.26, bright: true });
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        rate: 0.94,
        decay: 0.09,
        gain: 0.26,
        filterType: "highpass",
        filterFreq: 180,
    });
    playTaikoHit(v, { heavy: false, pitch: 0.98, delay: 0.01, gain: 0.36, rimCrack: 0.25, wetSend: 0.38 });

    playHarpGliss(v, [293.66, 369.99, 440.0, 587.33, 659.25, 739.99, 880.0, 1174.66], {
        delay: 0.03,
        stepSec: 0.042,
        gain: 0.32,
        decay: 1.05,
        panStart: -0.62,
        panEnd: 0.62,
        shimmerSend: 0.72,
    });
    playHarpGliss(v, [587.33, 880.0, 1174.66, 1479.98], {
        delay: 0.38,
        stepSec: 0.055,
        gain: 0.24,
        decay: 1.15,
        panStart: 0.48,
        panEnd: -0.48,
        shimmerSend: 0.78,
    });

    playCasinoChime(v, {
        freq: 587.33, // D5
        delay: 0.16,
        decay: 0.62,
        gain: 0.22,
        sparkle: 0.22,
        pan: -0.3,
        shimmerSend: 0.62,
    });
    playCasinoChime(v, {
        freq: 880.0, // A5
        delay: 0.32,
        decay: 0.72,
        gain: 0.24,
        sparkle: 0.24,
        pan: 0.3,
        shimmerSend: 0.68,
    });
    playCasinoChime(v, {
        freq: 1174.66, // D6 crown
        delay: 0.5,
        decay: 1.15,
        gain: 0.26,
        sparkle: 0.26,
        pan: 0.0,
        shimmerSend: 0.78,
    });

    playCoinShower(v, {
        count: 3,
        delay: 0.48,
        spacing: 0.065,
        pitch: 1.08,
        pitchClimb: 0.04,
        gain: 0.16,
        spread: 0.55,
    });
    playModalHit(v, {
        baseFreq: 293.66,
        ratios: [0.5, 1.0, 1.5, 2.0],
        gains: [0.32, 0.68, 0.34, 0.22],
        decay: 1.35,
        delay: 0.48,
        gain: 0.18,
        shimmerSend: 0.58,
    });
}

/** `Defeat` / non-victory endgame cues (`1` = FFA podium, `2` = FFA placement, `0` = Defeat Dusk Requiem). */
export function synthDefeat(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === 1) {
        // FFA Podium (2nd/3rd): noble warm strings + cathedral organ + harp gliss + choir
        playTaikoHit(v, { heavy: false, pitch: 0.96, delay: 0, gain: 0.48, wetSend: 0.48 });
        playStringSwell(v, [293.66, 369.99, 440.0, 587.33], {
            delay: 0.02,
            attack: 0.07,
            hold: 0.12,
            decay: 0.95,
            gain: 0.3,
            brightness: 1.22,
        });
        playOrganChord(v, [146.83, 220.0, 293.66], {
            delay: 0.04,
            attack: 0.06,
            decay: 1.0,
            gain: 0.22,
        });
        playHarpGliss(v, [293.66, 440.0, 587.33, 739.99, 880.0], {
            delay: 0.08,
            stepSec: 0.044,
            gain: 0.24,
            decay: 0.85,
            shimmerSend: 0.65,
        });
        playChoirPad(v, [293.66, 440.0, 587.33], {
            delay: 0.2,
            attack: 0.12,
            decay: 1.0,
            gain: 0.24,
            goldenHall: true,
        });
        return;
    }

    if (t.subtype === 2) {
        // FFA Placement: dignified warm string fifth + solemn organ + clean chime
        playTaikoHit(v, { heavy: true, pitch: 0.86, delay: 0, gain: 0.44, wetSend: 0.48 });
        playStringSwell(v, [293.66, 440.0], {
            delay: 0.03,
            attack: 0.08,
            decay: 0.95,
            gain: 0.26,
            brightness: 1.0,
        });
        playOrganChord(v, [146.83, 220.0], {
            delay: 0.08,
            attack: 0.08,
            decay: 1.0,
            gain: 0.22,
        });
        playCasinoChime(v, {
            freq: 587.33,
            delay: 0.24,
            decay: 0.75,
            gain: 0.15,
            sparkle: 0.2,
            shimmerSend: 0.52,
        });
        return;
    }

    // 0 · Defeat — Haunting Battlefield Dusk Requiem (ZERO brass horns)
    // Distant muffled funeral drum heartbeat
    playBuffer(v, {
        buffer: v.bank.taikoDrum[1],
        rate: 0.74,
        decay: 0.55,
        gain: 0.48,
        filterType: "lowpass",
        filterFreq: 290,
        wetSend: 0.6,
    });
    playBuffer(v, {
        buffer: v.bank.taikoDrum[1],
        delay: 0.68,
        rate: 0.66,
        decay: 0.55,
        gain: 0.4,
        filterType: "lowpass",
        filterFreq: 260,
        wetSend: 0.64,
    });

    // Cathedral bronze funeral bell toll (authentic minor-third 1.183x hum partial)
    playBuffer(v, {
        buffer: v.bank.steelClash[1],
        delay: 0.038,
        rate: 0.52,
        decay: 0.28,
        gain: 0.16,
        filterType: "lowpass",
        filterFreq: 900,
        wetSend: 0.58,
    });
    playModalHit(v, {
        baseFreq: 146.83, // D3
        ratios: [0.5, 1.0, 1.183, 1.506, 2.0, 2.514],
        gains: [0.36, 0.72, 0.44, 0.26, 0.22, 0.12],
        decay: 1.85,
        delay: 0.04,
        gain: 0.34,
        shimmerSend: 0.25,
    });

    // Mournful solo lament flute (F4 -> E4 -> D4)
    playBreathFlute(v, {
        freq: 349.23,
        freqEnd: 329.63,
        delay: 0.18,
        attack: 0.06,
        decay: 0.48,
        gain: 0.28,
        pan: -0.22,
        breath: 0.34,
    });
    playBreathFlute(v, {
        freq: 329.63,
        freqEnd: 293.66,
        delay: 0.68,
        attack: 0.07,
        decay: 0.88,
        gain: 0.3,
        pan: 0.14,
        breath: 0.36,
    });

    // Dark cathedral pipe organ + hushed low-passed choir
    playOrganChord(v, [73.42, 146.83, 174.61], {
        delay: 0.12,
        attack: 0.14,
        hold: 0.16,
        decay: 1.5,
        gain: 0.26,
        brightness: 0.68,
    });
    playChoirPad(v, [146.83, 220.0, 293.66], {
        delay: 0.34,
        attack: 0.18,
        decay: 1.48,
        gain: 0.24,
        filterFreq: 840,
        goldenHall: false,
    });

    // Fading battlefield dusk wind & distant dove
    playFilteredNoise(v, {
        color: "parchment",
        delay: 0.35,
        attack: 0.18,
        decay: 1.15,
        gain: 0.16,
        filterType: "bandpass",
        filterFreq: 480,
        filterFreqEnd: 180,
        filterQ: 1.4,
        wetSend: 0.55,
    });
    playBuffer(v, {
        buffer: v.bank.doveFoley,
        delay: 0.58,
        rate: 0.94,
        decay: 0.88,
        gain: 0.18,
        filterType: "lowpass",
        filterFreq: 1850,
        wetSend: 0.62,
    });
}
