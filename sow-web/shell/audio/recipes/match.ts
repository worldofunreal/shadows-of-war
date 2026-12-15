/**
 * Match Lifecycle, Tactile Errors, Victory & Defeat Recipes (`match.ts`).
 *
 * Acoustic Identity (Age of Empires / Age of Mythology / Civilization):
 *   - `MatchPhaseStart`: Parchment & marble deployment (`Spawning`), erupting into
 *     orchestral timpani rolls, rallying war horns, forged steel, and bronze abbey bell (`Playing`).
 *   - `ActionError`: Soft tactile double carved-wood *bup-bup* (zero buzzer fatigue).
 *   - `Victory`: 3 non-repetitive historical triumph signatures (Imperial Horn Fanfare,
 *     Chronicle Lute & Steel, Dawn Flute & Abbey Bells).
 *   - `Defeat`: Solemn D-Phrygian dusk requiem with pitched kettle drums, distant mourning
 *     war horn, cast bronze toll, solo lament flute, pipe organ, and fading wind.
 */

import {
    playBuffer,
    playFilteredNoise,
    type VoiceRenderCtx,
} from "../dsp.ts";
import {
    playBreathFlute,
    playBronzeBell,
    playChoirPad,
    playLuteStrum,
    playOrganChord,
    playSteelImpact,
    playStereoWhoosh,
    playStringSwell,
    playTactilePop,
    playTimpani,
    playWarHorn,
} from "../instruments.ts";
import { MatchPhaseAudioKind, type CueTrigger } from "../types.ts";

/** `MatchPhaseStart` — `subtype`: 0 = Spawning begins, 1 = Battle starts (`Playing`). */
export function synthMatchPhaseStart(v: VoiceRenderCtx, t: CueTrigger): void {
    const isPlaying = Math.round(t.subtype) === MatchPhaseAudioKind.Playing;

    if (!isPlaying) {
        // Spawning phase opens: parchment map unfurl + marble marker + inviting lute triad + subtle bronze gleam
        playStereoWhoosh(v, { direction: 1, decay: 0.22, gain: 0.22, bright: false });
        playTactilePop(v, { material: "stone", pitch: 0.94, delay: 0.015, gain: 0.34 });
        playLuteStrum(v, [293.66, 440.0, 587.33], {
            delay: 0.03,
            stepSec: 0.068,
            gain: 0.26,
            decay: 0.72,
            panStart: -0.34,
            panEnd: 0.34,
            hall: true,
        });
        playBronzeBell(v, { freq: 587.33, delay: 0.16, decay: 0.95, gain: 0.14, pan: 0.2, hall: true, bright: 0.9 });
        return;
    }

    // Playing phase opens: kettle-drum roll -> steel flash -> rallying war horn -> cast bronze citadel bell
    playTimpani(v, { freq: 146.83, heavy: true, roll: true, decay: 1.05, gain: 0.6, wetSend: 0.44 });
    playSteelImpact(v, { heavy: false, pitch: 1.2, delay: 0.135, gain: 0.26, wetSend: 0.36 });

    const hornNotes = [
        { f: 146.83, d: 0.05, len: 0.28, w: 0.9 }, // D3
        { f: 220.0, d: 0.16, len: 0.32, w: 1.0 }, // A3
        { f: 293.66, d: 0.29, len: 0.85, w: 1.15 }, // D4 rallying horn
    ];
    for (const n of hornNotes) {
        playWarHorn(v, {
            freq: n.f,
            delay: n.d,
            attack: 0.03,
            hold: 0.07,
            decay: n.len,
            gain: n.f > 250 ? 0.44 : 0.34,
            warmth: n.w,
            width: 0.32,
            hall: true,
        });
    }
    playBronzeBell(v, { freq: 293.66, delay: 0.3, decay: 1.45, gain: 0.24, hall: true, bright: 0.95 });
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
 * `Victory` — 3 distinct AoE / AoM / Civ historical triumph signatures (zero casino/chiptune):
 *   - `1` Fanfarria Imperial:  Kettle-drum roll + D-Mixolydian horn cadence + warm strings + bronze bells
 *   - `2` Crónica y Laúd:      Crossed steel salute + timpani fifths + modal lute chronicle + warm choir
 *   - `3` Amanecer de Paz:     Dove flight + solo pastoral flute + lyre/lute strum + abbey bronze bells
 * Game calls (`subtype: 0`) rotate deterministically across all 3 via `v.rng()`.
 */
export function synthVictory(v: VoiceRenderCtx, t: CueTrigger): void {
    const raw = Math.round(t.subtype);
    const style = raw >= 1 && raw <= 3 ? raw : Math.floor(v.rng() * 3) + 1;

    if (style === 2) {
        // 2 · Crónica y Laúd: Crossed blade salute + pitched timpani + D-Mixolydian lute + bronze bell + choir
        playSteelImpact(v, { heavy: false, pitch: 1.04, delay: 0.0, gain: 0.24, pan: -0.34, wetSend: 0.32 });
        playSteelImpact(v, { heavy: false, pitch: 1.28, delay: 0.06, gain: 0.22, pan: 0.34, wetSend: 0.36 });
        playBuffer(v, {
            buffer: v.bank.bowLoose,
            delay: 0.014,
            rate: 0.9,
            decay: 0.12,
            gain: 0.22,
            filterType: "lowpass",
            filterFreq: 2400,
        });
        playStereoWhoosh(v, { direction: 1, decay: 0.26, gain: 0.2, bright: false });

        playTimpani(v, { freq: 146.83, heavy: false, delay: 0.13, decay: 0.72, gain: 0.48, pan: -0.18 });
        playTimpani(v, { freq: 110.0, heavy: true, delay: 0.27, decay: 1.15, gain: 0.58, pan: 0.14, wetSend: 0.42 });

        playLuteStrum(v, [293.66, 329.63, 369.99, 440.0, 587.33], {
            delay: 0.26,
            stepSec: 0.052,
            gain: 0.3,
            decay: 1.05,
            panStart: -0.45,
            panEnd: 0.45,
            hall: true,
        });
        playBronzeBell(v, {
            freq: 293.66,
            delay: 0.28,
            decay: 1.65,
            gain: 0.3,
            hall: true,
            bright: 0.92,
        });
        playChoirPad(v, [293.66, 440.0, 587.33], {
            delay: 0.36,
            attack: 0.18,
            decay: 1.35,
            gain: 0.24,
            filterFreq: 1300,
            goldenHall: true,
        });
        return;
    }

    if (style === 3) {
        // 3 · Amanecer de Paz: Dove of peace + pastoral flute + lute arpeggio + abbey bronze bells + strings
        playStereoWhoosh(v, { direction: 1, decay: 0.32, gain: 0.18, bright: false });
        playBuffer(v, {
            buffer: v.bank.doveFoley,
            delay: 0.02,
            rate: 1.04,
            decay: 0.85,
            gain: 0.24,
            filterType: "highpass",
            filterFreq: 420,
            wetSend: 0.44,
        });

        // Articulated 4-note pastoral flute melody (A4 -> D5 -> E5 -> F#5)
        const flutePhrases = [
            { f: 440.0, d: 0.08, len: 0.18, pan: -0.22, g: 0.26 },
            { f: 587.33, d: 0.24, len: 0.24, pan: -0.08, g: 0.28 },
            { f: 659.25, d: 0.44, len: 0.18, pan: 0.12, g: 0.28 },
            { f: 739.99, d: 0.6, len: 0.68, pan: 0.22, g: 0.3 },
        ];
        for (const n of flutePhrases) {
            playBreathFlute(v, {
                freq: n.f,
                delay: n.d,
                attack: 0.038,
                decay: n.len,
                gain: n.g,
                pan: n.pan,
                breath: 0.26,
            });
        }

        playLuteStrum(v, [293.66, 440.0, 587.33, 739.99], {
            delay: 0.34,
            stepSec: 0.058,
            gain: 0.28,
            decay: 1.05,
            panStart: -0.46,
            panEnd: 0.46,
            hall: true,
        });

        const abbeyBells = [
            { f: 293.66, d: 0.34, pan: -0.34, g: 0.22 },
            { f: 440.0, d: 0.5, pan: 0.0, g: 0.24 },
            { f: 587.33, d: 0.66, pan: 0.34, g: 0.24 },
        ];
        for (const b of abbeyBells) {
            playBronzeBell(v, {
                freq: b.f,
                delay: b.d,
                decay: 1.45,
                gain: b.g,
                pan: b.pan,
                hall: true,
                bright: 0.94,
            });
        }

        playStringSwell(v, [293.66, 369.99, 587.33], {
            delay: 0.42,
            attack: 0.16,
            hold: 0.14,
            decay: 1.35,
            gain: 0.26,
            brightness: 1.08,
            goldenHall: true,
        });
        return;
    }

    // 1 · Fanfarria Imperial (default style 1): Timpani roll + D-Mixolydian War Horn cadence + warm strings + bronze bell
    playTimpani(v, { freq: 146.83, heavy: true, roll: true, decay: 1.05, gain: 0.58, wetSend: 0.4 });
    playWarHorn(v, {
        freq: 146.83, // D3 pickups
        delay: 0.04,
        attack: 0.032,
        hold: 0.04,
        decay: 0.28,
        gain: 0.3,
        warmth: 0.9,
        hall: true,
    });
    playWarHorn(v, {
        freq: 220.0, // A3
        delay: 0.18,
        attack: 0.028,
        hold: 0.05,
        decay: 0.32,
        gain: 0.32,
        warmth: 0.96,
        hall: true,
    });
    playWarHorn(v, {
        freq: 261.63, // C4 Mixolydian stepping note
        delay: 0.3,
        attack: 0.028,
        hold: 0.02,
        decay: 0.14,
        gain: 0.32,
        warmth: 1.02,
        width: 0.26,
        hall: true,
    });
    playWarHorn(v, {
        freq: 293.66, // D4 heroic tonic resolution
        delay: 0.42,
        attack: 0.032,
        hold: 0.16,
        decay: 1.0,
        gain: 0.42,
        warmth: 1.12,
        width: 0.32,
        hall: true,
    });
    playWarHorn(v, {
        freq: 440.0, // A4 crowning open fifth
        delay: 0.46,
        attack: 0.045,
        hold: 0.14,
        decay: 1.0,
        gain: 0.28,
        warmth: 1.06,
        width: 0.28,
        hall: true,
    });

    playStringSwell(v, [293.66, 369.99, 440.0, 587.33], {
        delay: 0.34,
        attack: 0.12,
        hold: 0.18,
        decay: 1.35,
        gain: 0.28,
        brightness: 1.12,
        goldenHall: true,
    });
    playBronzeBell(v, {
        freq: 293.66,
        delay: 0.34,
        decay: 1.65,
        gain: 0.28,
        pan: -0.22,
        hall: true,
        bright: 0.92,
    });
    playBronzeBell(v, {
        freq: 587.33,
        delay: 0.48,
        decay: 1.55,
        gain: 0.22,
        pan: 0.24,
        hall: true,
        bright: 0.96,
    });
}

/** `Defeat` / non-victory endgame cues (`1` = FFA podium, `2` = FFA placement, `0` = Defeat Dusk Requiem). */
export function synthDefeat(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === 1) {
        // FFA Podium (2nd/3rd): pitched timpani + warm strings + chronicle lute strum + bronze bell + pipe organ
        playTimpani(v, { freq: 146.83, heavy: false, decay: 0.9, gain: 0.46, wetSend: 0.42 });
        playStringSwell(v, [293.66, 369.99, 440.0, 587.33], {
            delay: 0.03,
            attack: 0.075,
            hold: 0.12,
            decay: 0.98,
            gain: 0.28,
            brightness: 1.12,
            goldenHall: true,
        });
        playLuteStrum(v, [293.66, 440.0, 587.33], {
            delay: 0.08,
            stepSec: 0.055,
            gain: 0.24,
            decay: 0.85,
            hall: true,
        });
        playOrganChord(v, [146.83, 220.0, 293.66], {
            delay: 0.05,
            attack: 0.06,
            decay: 1.0,
            gain: 0.22,
        });
        playBronzeBell(v, { freq: 293.66, delay: 0.14, decay: 1.35, gain: 0.2, hall: true, bright: 0.9 });
        return;
    }

    if (t.subtype === 2) {
        // FFA Placement: dignified kettle drum + warm string fifth + solemn organ + bronze abbey bell
        playTimpani(v, { freq: 146.83, heavy: true, decay: 1.0, gain: 0.46, wetSend: 0.44 });
        playStringSwell(v, [293.66, 440.0], {
            delay: 0.03,
            attack: 0.08,
            decay: 0.95,
            gain: 0.25,
            brightness: 0.96,
            goldenHall: true,
        });
        playOrganChord(v, [146.83, 220.0], {
            delay: 0.08,
            attack: 0.08,
            decay: 1.0,
            gain: 0.22,
        });
        playBronzeBell(v, { freq: 293.66, delay: 0.24, decay: 1.25, gain: 0.16, hall: true, bright: 0.8 });
        return;
    }

    // 0 · Defeat — Haunting Battlefield Dusk Requiem
    // Distant funeral kettle drum heartbeat (D3 -> A2)
    playTimpani(v, { freq: 146.83, heavy: true, delay: 0.0, decay: 1.15, gain: 0.52, wetSend: 0.56 });
    playTimpani(v, { freq: 110.0, heavy: true, delay: 0.68, decay: 1.25, gain: 0.44, wetSend: 0.6 });

    // Cathedral cast bronze funeral toll (dark D3 tone)
    playBronzeBell(v, {
        freq: 146.83,
        delay: 0.04,
        decay: 1.95,
        gain: 0.34,
        hall: false,
        bright: 0.72,
    });

    // Articulated distant mourning war horn cadence (F3 -> D3 D-Phrygian gravity)
    playWarHorn(v, {
        freq: 174.61,
        delay: 0.14,
        attack: 0.06,
        hold: 0.06,
        decay: 0.34,
        gain: 0.26,
        warmth: 0.64,
        width: 0.18,
        hall: false,
    });
    playWarHorn(v, {
        freq: 146.83,
        delay: 0.48,
        attack: 0.07,
        hold: 0.12,
        decay: 0.92,
        gain: 0.28,
        warmth: 0.6,
        width: 0.18,
        hall: false,
    });

    // Articulated solo lament flute (F4 -> E4 -> D4)
    const lamentFlutes = [
        { f: 349.23, d: 0.18, len: 0.28, pan: -0.22, g: 0.25 },
        { f: 329.63, d: 0.46, len: 0.28, pan: -0.04, g: 0.26 },
        { f: 293.66, d: 0.74, len: 0.85, pan: 0.14, g: 0.28 },
    ];
    for (const n of lamentFlutes) {
        playBreathFlute(v, {
            freq: n.f,
            delay: n.d,
            attack: 0.055,
            decay: n.len,
            gain: n.g,
            pan: n.pan,
            breath: 0.34,
        });
    }

    // Dark cathedral pipe organ + hushed low-passed choir
    playOrganChord(v, [73.42, 146.83, 174.61], {
        delay: 0.12,
        attack: 0.14,
        hold: 0.16,
        decay: 1.5,
        gain: 0.24,
        brightness: 0.68,
    });
    playChoirPad(v, [146.83, 220.0, 293.66], {
        delay: 0.34,
        attack: 0.18,
        decay: 1.48,
        gain: 0.22,
        filterFreq: 820,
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
