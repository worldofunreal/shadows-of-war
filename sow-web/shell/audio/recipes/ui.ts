/**
 * GUI, HUD & UX Micro-Interaction Procedural Recipes (`ui.ts`).
 *
 * Acoustic Identity (Supercell / Lilith Games / Luxury Casino Craft):
 *   - Buttons & controls feel physical: carved rosewood, polished marble, and
 *     machined brass latches with bouncy pitch springs — ZERO raw NES beeps.
 *   - Navigation & drawers glide with stereo Haas parchment/velvet whooshes.
 *   - Rewards, unlocks, store purchases, and celebration counters unleash the
 *     signature golden dopamine stack: Karplus-Strong harp glissandos, glassy
 *     celesta D Major9 chords, and physical gold coin cascades blooming into
 *     the 1.65 s `casinoHallIR` shimmer reverb.
 */

import {
    clamp,
    MAJOR9_D,
    playBuffer,
    playFilteredNoise,
    vary,
    type VoiceRenderCtx,
} from "../dsp.ts";
import {
    playBrassEnsemble,
    playBronzeBell,
    playCasinoChime,
    playChoirPad,
    playHarpPluck,
    playLutePluck,
    playLuteStrum,
    playSteelImpact,
    playStereoWhoosh,
    playStringSwell,
    playTactilePop,
    playTaikoHit,
    playTimpani,
    playWarHorn,
} from "../instruments.ts";
import {
    UiBattleLaunchSubtype,
    UiHeroBrowseSubtype,
    UiHoverSubtype,
    UiInfoTabSubtype,
    UiPressSubtype,
    UiPurchaseActionSubtype,
    type CueTrigger,
} from "../types.ts";

/** `UiClick` — Clean Pattern A (`Primary`/`Back`) & Pattern B (`Default`) button cues (zero harsh clack). */
export function synthUiClick(v: VoiceRenderCtx, t: CueTrigger): void {
    const variant = Math.round(t.subtype);

    if (variant === 1) {
        // Primary CTA (Play / Confirm / Buy — Pattern A): airy sweep + stone anchor + open fifth
        playStereoWhoosh(v, { direction: 1, decay: 0.1, gain: 0.14, bright: true });
        playTactilePop(v, {
            material: "stone",
            pitch: 1.0,
            popBend: 1.12,
            delay: 0.005,
            gain: 0.32,
            shimmerSend: 0.16,
        });
        playHarpPluck(v, {
            freq: 587.33,
            delay: 0.008,
            decay: 0.26,
            gain: 0.15,
            pan: -0.18,
            shimmerSend: 0.38,
        });
        playHarpPluck(v, {
            freq: 880.0,
            delay: 0.038,
            decay: 0.3,
            gain: 0.14,
            pan: 0.18,
            shimmerSend: 0.42,
        });
        return;
    }

    if (variant === 2) {
        // Back / Cancel (Pattern A descending): soft cushion settle + mellow harp fourth
        playStereoWhoosh(v, { direction: -1, decay: 0.1, gain: 0.14, bright: false });
        playTactilePop(v, {
            material: "wood",
            pitch: 0.84,
            popBend: 0.84,
            delay: 0.008,
            gain: 0.26,
            shimmerSend: 0.08,
        });
        playHarpPluck(v, {
            freq: 440.0,
            delay: 0.014,
            decay: 0.22,
            gain: 0.11,
            shimmerSend: 0.28,
        });
        return;
    }

    // Default UI button (Pattern B): crisp rosewood detent + subtle low-sparkle celesta ping (`3` = no ping, era panel)
    const subtleNotes = [587.33, 659.25, 739.99];
    const note = subtleNotes[Math.floor(v.rng() * subtleNotes.length)];
    playBuffer(v, {
        buffer: v.bank.woodThock[2],
        rate: vary(v.rng, 1.12, 0.04),
        decay: 0.048,
        gain: 0.26,
        shimmerSend: 0.1,
    });
    playBuffer(v, {
        buffer: v.bank.stoneClick[0],
        delay: 0.003,
        rate: vary(v.rng, 1.16, 0.04),
        decay: 0.036,
        gain: 0.11,
    });
    if (variant === 3) return;
    playCasinoChime(v, {
        freq: note,
        delay: 0.004,
        decay: 0.13,
        gain: 0.12,
        sparkle: 0.18,
        shimmerSend: 0.24,
    });
}

/** `UiTabSwitch` — Clean Pattern A directional card glide + suede detent + single harmonic pluck. */
export function synthUiTabSwitch(v: VoiceRenderCtx, t: CueTrigger): void {
    const back = Math.round(t.subtype) === 2;
    playStereoWhoosh(v, {
        direction: back ? -1 : 1,
        decay: 0.11,
        gain: 0.22,
        bright: !back,
    });
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        delay: 0.006,
        rate: back ? 0.94 : 1.12,
        decay: 0.065,
        gain: 0.24,
        filterType: "highpass",
        filterFreq: 220,
        shimmerSend: 0.14,
    });
    playHarpPluck(v, {
        freq: back ? 440.0 : 659.25,
        delay: 0.012,
        decay: 0.24,
        gain: 0.14,
        pan: back ? -0.2 : 0.2,
        shimmerSend: 0.36,
    });
}

/** `UiModalOpen` — Velvet drawer whoosh + crisp marble latch + warm golden harp lift (`subtype` 1 = no harp, era panel). */
export function synthUiModalOpen(v: VoiceRenderCtx, t: CueTrigger): void {
    playStereoWhoosh(v, { direction: 1, decay: 0.15, gain: 0.26, bright: true });
    playTactilePop(v, {
        material: "stone",
        pitch: 0.96,
        popBend: 1.15,
        delay: 0.008,
        gain: 0.24,
        shimmerSend: 0.15,
    });
    if (Math.round(t.subtype) === 1) return;
    playHarpPluck(v, {
        freq: 587.33, // D5
        delay: 0.014,
        decay: 0.34,
        gain: 0.2,
        pan: -0.22,
        shimmerSend: 0.42,
    });
    playHarpPluck(v, {
        freq: 880.0, // A5
        delay: 0.052,
        decay: 0.4,
        gain: 0.18,
        pan: 0.22,
        shimmerSend: 0.48,
    });
}

/** `UiModalClose` — Descending Pattern A mirror of `UiModalOpen`: reverse glide + wood settle + soft descending fifth (`subtype` 1 = no harp, era panel). */
export function synthUiModalClose(v: VoiceRenderCtx, t: CueTrigger): void {
    playStereoWhoosh(v, { direction: -1, decay: 0.13, gain: 0.22, bright: false });
    playTactilePop(v, {
        material: "wood",
        pitch: 0.82,
        popBend: 0.84,
        delay: 0.008,
        gain: 0.24,
        shimmerSend: 0.1,
    });
    if (Math.round(t.subtype) === 1) return;
    playHarpPluck(v, {
        freq: 880.0,
        delay: 0.014,
        decay: 0.24,
        gain: 0.13,
        pan: 0.2,
        shimmerSend: 0.34,
    });
    playHarpPluck(v, {
        freq: 587.33,
        delay: 0.048,
        decay: 0.32,
        gain: 0.14,
        pan: -0.2,
        shimmerSend: 0.38,
    });
}

/** `UiRadialOpen` — Clean compass unfold: silky stereo air + twin wood detents + low-sparkle chime. */
export function synthUiRadialOpen(v: VoiceRenderCtx, _t: CueTrigger): void {
    playStereoWhoosh(v, { direction: 1, decay: 0.12, gain: 0.22, bright: true });
    playBuffer(v, {
        buffer: v.bank.woodThock[2],
        delay: 0.004,
        rate: vary(v.rng, 1.04, 0.03),
        decay: 0.045,
        gain: 0.18,
        pan: -0.24,
        shimmerSend: 0.14,
    });
    playBuffer(v, {
        buffer: v.bank.woodThock[2],
        delay: 0.032,
        rate: vary(v.rng, 1.24, 0.03),
        decay: 0.045,
        gain: 0.2,
        pan: 0.24,
        shimmerSend: 0.16,
    });
    playCasinoChime(v, {
        freq: 739.99,
        delay: 0.028,
        decay: 0.18,
        gain: 0.14,
        sparkle: 0.2,
        shimmerSend: 0.3,
    });
}

/** `UiRadialClose` — Clean cushioned retract: reverse air + soft leather seal + subtle low-sparkle ping. */
export function synthUiRadialClose(v: VoiceRenderCtx, _t: CueTrigger): void {
    playStereoWhoosh(v, { direction: -1, decay: 0.11, gain: 0.18, bright: false });
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        delay: 0.006,
        rate: vary(v.rng, 0.9, 0.03),
        decay: 0.065,
        gain: 0.24,
        filterType: "lowpass",
        filterFreq: 2200,
    });
    playCasinoChime(v, {
        freq: 587.33,
        delay: 0.016,
        decay: 0.14,
        gain: 0.11,
        sparkle: 0.16,
        shimmerSend: 0.22,
    });
}

/** `UiSliderTick` — Tactile marimba/wood detent climbing musically along D Major9 (`intensity` ∈ [0..1]). */
export function synthUiSliderTick(v: VoiceRenderCtx, t: CueTrigger): void {
    const ratio = clamp(t.intensity, 0, 1);
    const noteIdx = Math.round(ratio * (MAJOR9_D.length - 4)) + 2;
    const freq = MAJOR9_D[clamp(noteIdx, 0, MAJOR9_D.length - 1)];

    playBuffer(v, {
        buffer: v.bank.woodThock[2],
        rate: 0.82 + ratio * 0.62,
        decay: 0.045,
        gain: 0.24,
        shimmerSend: 0.1,
    });
    playCasinoChime(v, {
        freq,
        decay: 0.11,
        gain: 0.12,
        sparkle: 0.18,
        shimmerSend: 0.2,
    });
}

/** `UiToast` — Clean Civ-style parchment & lute notification scaled by priority (`subtype`: 1..4). */
export function synthUiToast(v: VoiceRenderCtx, t: CueTrigger): void {
    const prio = clamp(Math.round(t.subtype), 1, 4);
    const baseNote = prio >= 4 ? 587.33 : prio === 3 ? 440.0 : 369.99;

    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        rate: 1.14,
        decay: 0.055,
        gain: 0.2,
        filterType: "highpass",
        filterFreq: 240,
    });
    playLutePluck(v, {
        freq: baseNote,
        delay: 0.008,
        decay: 0.45,
        gain: 0.22 + prio * 0.015,
        pan: -0.16,
        hall: true,
    });
    if (prio >= 3) {
        playBronzeBell(v, {
            freq: prio >= 4 ? 587.33 : 440.0,
            delay: 0.058,
            decay: 0.62,
            gain: 0.16,
            pan: 0.18,
            hall: true,
            bright: 0.9,
        });
    }
    if (prio >= 4) {
        playStringSwell(v, [440.0, 587.33], {
            delay: 0.048,
            attack: 0.04,
            decay: 0.36,
            gain: 0.16,
            brightness: 1.08,
            goldenHall: true,
        });
    }
}

/** `UiMatchFound` — Call to arms: blade salute, kettle-drum roll, noble war horn, warm strings & bronze bell. */
export function synthUiMatchFound(v: VoiceRenderCtx, _t: CueTrigger): void {
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        rate: 0.96,
        decay: 0.09,
        gain: 0.32,
        filterType: "highpass",
        filterFreq: 160,
    });
    playSteelImpact(v, { heavy: false, pitch: 1.06, delay: 0.004, gain: 0.26, pan: -0.35, wetSend: 0.28 });
    playSteelImpact(v, { heavy: false, pitch: 1.24, delay: 0.028, gain: 0.22, pan: 0.35, wetSend: 0.32 });
    playStereoWhoosh(v, { direction: 1, delay: 0.008, decay: 0.18, gain: 0.2, bright: false });

    playTimpani(v, { freq: 146.83, heavy: true, roll: true, decay: 1.05, gain: 0.56, wetSend: 0.4 });
    playWarHorn(v, {
        freq: 220.0,
        delay: 0.04,
        attack: 0.024,
        hold: 0.02,
        decay: 0.14,
        gain: 0.3,
        warmth: 0.96,
        width: 0.24,
        hall: true,
    });
    playWarHorn(v, {
        freq: 293.66,
        delay: 0.15,
        attack: 0.032,
        hold: 0.1,
        decay: 0.68,
        gain: 0.38,
        warmth: 1.06,
        width: 0.3,
        hall: true,
    });
    playStringSwell(v, [293.66, 440.0, 587.33], {
        delay: 0.08,
        attack: 0.05,
        hold: 0.08,
        decay: 0.68,
        gain: 0.26,
        brightness: 1.14,
        goldenHall: true,
    });
    playBronzeBell(v, {
        freq: 587.33,
        delay: 0.18,
        decay: 1.1,
        gain: 0.22,
        pan: 0.2,
        hall: true,
        bright: 0.95,
    });
}

/** `UiPurchaseSuccess` — Royal Charter / Wonder unlock: wax seal, kettle drum, lute strum, warm strings, bronze bell & subtle sovereigns. */
export function synthUiPurchaseSuccess(v: VoiceRenderCtx, _t: CueTrigger): void {
    playTimpani(v, { freq: 146.83, heavy: false, decay: 0.78, gain: 0.44 });
    playTactilePop(v, { material: "stone", pitch: 1.12, gain: 0.32 });

    playLuteStrum(v, [293.66, 369.99, 440.0, 587.33], {
        delay: 0.015,
        stepSec: 0.04,
        gain: 0.3,
        decay: 0.85,
        panStart: -0.45,
        panEnd: 0.45,
        hall: true,
    });
    playStringSwell(v, [293.66, 440.0, 587.33], {
        delay: 0.05,
        attack: 0.06,
        hold: 0.08,
        decay: 0.75,
        gain: 0.24,
        brightness: 1.12,
        goldenHall: true,
    });
    playBronzeBell(v, { freq: 587.33, delay: 0.12, decay: 1.15, gain: 0.22, hall: true, bright: 0.95 });

    // Two understated warm sovereign coin clinks (zero slot-machine scatter)
    playBuffer(v, {
        buffer: v.bank.goldCoin[0],
        delay: 0.09,
        rate: vary(v.rng, 0.94, 0.004),
        decay: 0.16,
        gain: 0.18,
        filterType: "bandpass",
        filterFreq: 2300,
        filterQ: 0.9,
        pan: -0.22,
        shimmerSend: 0.28,
    });
    playBuffer(v, {
        buffer: v.bank.goldCoin[1],
        delay: 0.15,
        rate: vary(v.rng, 1.0, 0.004),
        decay: 0.18,
        gain: 0.18,
        filterType: "bandpass",
        filterFreq: 2300,
        filterQ: 0.9,
        pan: 0.22,
        shimmerSend: 0.3,
    });
}

/** `UiHeroEquip` — Heavy royal armor & crest seal lock when selecting a leader or skin. */
export function synthUiHeroEquip(v: VoiceRenderCtx, _t: CueTrigger): void {
    playTaikoHit(v, { heavy: false, pitch: 1.05, gain: 0.45, rimCrack: 0.45 });
    playSteelImpact(v, { heavy: false, pitch: 1.2, delay: 0.006, gain: 0.22, wetSend: 0.28 });
    playBuffer(v, {
        buffer: v.bank.brassLatch[1],
        delay: 0.014,
        rate: 1.02,
        gain: 0.32,
        shimmerSend: 0.2,
    });
    // Proud royal fifth bloom
    playBrassEnsemble(v, {
        freq: 293.66,
        delay: 0.025,
        attack: 0.022,
        hold: 0.04,
        decay: 0.34,
        gain: 0.28,
        brightness: 1.15,
        goldenHall: true,
    });
    playCasinoChime(v, {
        freq: 880.0,
        delay: 0.03,
        decay: 0.36,
        gain: 0.22,
        sparkle: 0.6,
    });
}

/** `UiCampaignStep` — Clean Pattern A parchment turn + leather detent + single warm harp pluck. */
export function synthUiCampaignStep(v: VoiceRenderCtx, _t: CueTrigger): void {
    playStereoWhoosh(v, { direction: 1, decay: 0.1, gain: 0.18, bright: false });
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        delay: 0.008,
        rate: vary(v.rng, 1.12, 0.03),
        decay: 0.06,
        gain: 0.22,
        filterType: "highpass",
        filterFreq: 240,
    });
    playHarpPluck(v, {
        freq: 587.33,
        delay: 0.012,
        decay: 0.26,
        gain: 0.14,
        shimmerSend: 0.36,
    });
}

/**
 * `UiCelebrationFanfare` — Civilization Tech / Wonder Ceremony: kettle-drum roll,
 * wooden lute flourish, warm orchestral strings, noble horn, and abbey bronze bells.
 */
export function synthUiCelebrationFanfare(v: VoiceRenderCtx, _t: CueTrigger): void {
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        rate: 1.06,
        decay: 0.08,
        gain: 0.24,
        filterType: "highpass",
        filterFreq: 200,
        shimmerSend: 0.18,
    });
    playStereoWhoosh(v, { direction: 1, decay: 0.22, gain: 0.2, bright: false });
    playTimpani(v, { freq: 146.83, heavy: false, roll: true, decay: 0.92, gain: 0.44 });

    playLuteStrum(v, [293.66, 369.99, 440.0, 587.33, 739.99], {
        delay: 0.02,
        stepSec: 0.038,
        gain: 0.28,
        decay: 0.85,
        panStart: -0.48,
        panEnd: 0.48,
        hall: true,
    });
    playStringSwell(v, [293.66, 440.0, 587.33, 739.99], {
        delay: 0.13,
        attack: 0.07,
        hold: 0.12,
        decay: 0.88,
        gain: 0.28,
        brightness: 1.14,
        goldenHall: true,
    });
    playWarHorn(v, {
        freq: 293.66,
        delay: 0.14,
        attack: 0.035,
        hold: 0.09,
        decay: 0.68,
        gain: 0.28,
        warmth: 0.88,
        hall: true,
    });
    playBronzeBell(v, {
        freq: 440.0,
        delay: 0.18,
        decay: 1.15,
        gain: 0.18,
        pan: -0.24,
        hall: true,
        bright: 0.92,
    });
    playBronzeBell(v, {
        freq: 587.33,
        delay: 0.25,
        decay: 1.25,
        gain: 0.2,
        pan: 0.24,
        hall: true,
        bright: 0.95,
    });
}

/** `UiCelebrationFly` — Parchment glide + warm string dyad + airy ascending lute notes. */
export function synthUiCelebrationFly(v: VoiceRenderCtx, _t: CueTrigger): void {
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        rate: vary(v.rng, 1.14, 0.04),
        decay: 0.055,
        gain: 0.2,
        filterType: "highpass",
        filterFreq: 260,
        shimmerSend: 0.16,
    });
    playStereoWhoosh(v, { direction: 1, delay: 0.004, decay: 0.18, gain: 0.2, bright: false });
    playStringSwell(v, [440.0, 659.25], {
        delay: 0.008,
        attack: 0.028,
        hold: 0.02,
        decay: 0.24,
        gain: 0.18,
        brightness: 1.1,
        goldenHall: true,
    });
    playLuteStrum(v, [440.0, 587.33], {
        delay: 0.012,
        stepSec: 0.042,
        gain: 0.22,
        decay: 0.42,
        hall: true,
    });
}

/** `UiCelebrationImpact` — Soft felt seal + warm string bloom + single cast bronze bell + lute anchor. */
export function synthUiCelebrationImpact(v: VoiceRenderCtx, _t: CueTrigger): void {
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        rate: vary(v.rng, 1.06, 0.04),
        decay: 0.065,
        gain: 0.24,
        filterType: "highpass",
        filterFreq: 220,
        shimmerSend: 0.16,
    });
    playStringSwell(v, [587.33, 880.0], {
        delay: 0.008,
        attack: 0.025,
        hold: 0.02,
        decay: 0.26,
        gain: 0.18,
        brightness: 1.12,
        goldenHall: true,
    });
    playBronzeBell(v, {
        freq: 587.33,
        delay: 0.012,
        decay: 0.55,
        gain: 0.2,
        hall: true,
        bright: 0.92,
    });
    playLutePluck(v, {
        freq: 587.33,
        delay: 0.01,
        decay: 0.38,
        gain: 0.16,
        hall: true,
    });
}

// ── Subtle AAA Menu, Battle & Hero Micro-Interactions (60–65) ────────────────

/**
 * `UiHover` — Silky, clearly audible suede/leather hover brush (mouse/pen only).
 * `subtype`: `0` = standard button/nav, `1` = primary Battle/Purchase CTA,
 *            `2` = hero/lobby/episode card (`intensity` ∈ [0..1] glides softly in pitch).
 */
export function synthUiHover(v: VoiceRenderCtx, t: CueTrigger): void {
    const kind = Math.round(t.subtype);
    const slot = clamp(t.intensity, 0, 1);

    if (kind === UiHoverSubtype.Primary) {
        // Primary CTA hover: crisp suede snap + subtle outward silky whoosh
        playBuffer(v, {
            buffer: v.bank.leatherSnap,
            rate: vary(v.rng, 1.24, 0.03),
            decay: 0.08,
            gain: 0.28,
            filterType: "highpass",
            filterFreq: 320,
            shimmerSend: 0.16,
        });
        playStereoWhoosh(v, { direction: 1, delay: 0.004, decay: 0.075, gain: 0.16, bright: true });
        return;
    }

    if (kind === UiHoverSubtype.Card) {
        // Hero / Lobby / Episode card hover: pitch-gliding leather/parchment brush
        playBuffer(v, {
            buffer: v.bank.leatherSnap,
            rate: vary(v.rng, 1.12 + slot * 0.42, 0.025),
            decay: 0.078,
            gain: 0.28,
            filterType: "highpass",
            filterFreq: 260,
            shimmerSend: 0.12,
        });
        playFilteredNoise(v, {
            color: "parchment",
            delay: 0.003,
            attack: 0.005,
            decay: 0.072,
            gain: 0.16,
            filterType: "bandpass",
            filterFreq: 1200 + slot * 1100,
            filterFreqEnd: 2100 + slot * 1200,
            filterQ: 1.2,
            shimmerSend: 0.14,
        });
        return;
    }

    // Standard button / tab / dropdown hover: crisp light suede micro-brush
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        rate: vary(v.rng, 1.38, 0.04),
        decay: 0.068,
        gain: 0.24,
        filterType: "highpass",
        filterFreq: 420,
    });
    playFilteredNoise(v, {
        color: "parchment",
        attack: 0.005,
        decay: 0.065,
        gain: 0.14,
        filterType: "bandpass",
        filterFreq: 1800,
        filterFreqEnd: 2800,
        filterQ: 1.2,
    });
}

/**
 * `UiPress` — Tactile mechanical key depression (`pointerdown`, crisp weighted detent).
 * Paired with click release cues to form a cohesive two-part physical switch.
 * `subtype`: `0` = standard, `1` = primary CTA, `2` = soft/back/close.
 */
export function synthUiPress(v: VoiceRenderCtx, t: CueTrigger): void {
    const kind = Math.round(t.subtype);

    if (kind === UiPressSubtype.Primary) {
        // Authoritative marble-and-leather mechanical switch depression
        playBuffer(v, {
            buffer: v.bank.stoneClick[0],
            rate: vary(v.rng, 0.9, 0.03),
            rateEnd: 0.76,
            decay: 0.085,
            gain: 0.38,
            filterType: "lowpass",
            filterFreq: 2400,
        });
        playBuffer(v, {
            buffer: v.bank.leatherSnap,
            delay: 0.003,
            rate: vary(v.rng, 0.92, 0.03),
            decay: 0.08,
            gain: 0.26,
            filterType: "highpass",
            filterFreq: 160,
        });
        playBuffer(v, {
            buffer: v.bank.brassLatch[0],
            delay: 0.005,
            rate: vary(v.rng, 0.92, 0.03),
            decay: 0.06,
            gain: 0.18,
            filterType: "lowpass",
            filterFreq: 2800,
        });
        return;
    }

    if (kind === UiPressSubtype.Soft) {
        // Cushioned leather & muted skin back depression
        playBuffer(v, {
            buffer: v.bank.leatherSnap,
            rate: vary(v.rng, 0.82, 0.03),
            decay: 0.075,
            gain: 0.3,
            filterType: "lowpass",
            filterFreq: 1800,
        });
        playBuffer(v, {
            buffer: v.bank.taikoDrum[0],
            delay: 0.003,
            rate: vary(v.rng, 0.96, 0.03),
            decay: 0.065,
            gain: 0.18,
            filterType: "bandpass",
            filterFreq: 240,
            filterQ: 0.9,
        });
        return;
    }

    // Standard leather-and-rosewood key depression
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        rate: vary(v.rng, 0.96, 0.03),
        rateEnd: 0.8,
        decay: 0.08,
        gain: 0.36,
        filterType: "lowpass",
        filterFreq: 2600,
    });
    playBuffer(v, {
        buffer: v.bank.woodThock[0],
        delay: 0.002,
        rate: vary(v.rng, 0.88, 0.03),
        decay: 0.068,
        gain: 0.26,
        filterType: "lowpass",
        filterFreq: 1450,
    });
}

/**
 * `UiHeroBrowse` — Subtle aristocratic card flip when browsing heroes or campaign episodes.
 * `subtype`: `0` = available/unlocked hero, `1` = locked hero, `2` = random hero.
 * `intensity`: normalized roster position [0..1] for delicate harmonic variety.
 */
export function synthUiHeroBrowse(v: VoiceRenderCtx, t: CueTrigger): void {
    const kind = Math.round(t.subtype);
    const slot = clamp(t.intensity, 0, 1);

    if (kind === UiHeroBrowseSubtype.Locked) {
        // Locked commander preview: cooler damped slate settle + delicate brass lock clink
        playBuffer(v, {
            buffer: v.bank.stoneClick[1],
            rate: vary(v.rng, 0.9, 0.03),
            decay: 0.058,
            gain: 0.24,
            filterType: "lowpass",
            filterFreq: 2200,
        });
        playBuffer(v, {
            buffer: v.bank.brassLatch[0],
            delay: 0.01,
            rate: vary(v.rng, 1.12, 0.03),
            decay: 0.048,
            gain: 0.16,
            shimmerSend: 0.14,
        });
        return;
    }

    if (kind === UiHeroBrowseSubtype.Random) {
        // Random hero option: playful crisp wood flick + twin rising harp shimmer
        playTactilePop(v, { material: "wood", pitch: 1.18, popBend: 1.24, gain: 0.22 });
        playHarpPluck(v, { freq: 587.33, delay: 0.008, decay: 0.26, gain: 0.17, pan: -0.2, shimmerSend: 0.42 });
        playHarpPluck(v, { freq: 880.0, delay: 0.044, decay: 0.34, gain: 0.18, pan: 0.2, shimmerSend: 0.5 });
        return;
    }

    // Unlocked hero browse: silky portrait glide + polished marble detent + single harp harmonic
    const noteIdx = clamp(Math.round(slot * 5) + 5, 5, MAJOR9_D.length - 3);
    const noteHz = MAJOR9_D[noteIdx];
    playStereoWhoosh(v, { direction: 1, decay: 0.09, gain: 0.14, bright: true });
    playBuffer(v, {
        buffer: v.bank.stoneClick[0],
        delay: 0.004,
        rate: vary(v.rng, 1.04 + slot * 0.12, 0.03),
        decay: 0.056,
        gain: 0.24,
        shimmerSend: 0.18,
    });
    playHarpPluck(v, {
        freq: noteHz,
        delay: 0.01,
        decay: 0.32,
        gain: 0.16,
        pan: (slot - 0.5) * 0.32,
        shimmerSend: 0.42,
    });
}

/**
 * `UiInfoTab` — Clean Pattern A (dossier tabs) & Pattern B (filter chips / switches), zero brassLatch clutter.
 * `subtype`: `0` = dossier/profile/saga tab flip, `1` = filter chip / segmented pill,
 *            `2` = toggle switch (`intensity >= 0.5` = ON, `< 0.5` = OFF).
 */
export function synthUiInfoTab(v: VoiceRenderCtx, t: CueTrigger): void {
    const kind = Math.round(t.subtype);
    const ratio = clamp(t.intensity, 0, 1);

    if (kind === UiInfoTabSubtype.Switch) {
        const on = ratio >= 0.5;
        playBuffer(v, {
            buffer: v.bank.woodThock[2],
            rate: vary(v.rng, on ? 1.18 : 0.86, 0.03),
            decay: 0.045,
            gain: 0.24,
            shimmerSend: 0.1,
        });
        playCasinoChime(v, {
            freq: on ? 880.0 : 587.33,
            delay: 0.006,
            decay: 0.12,
            gain: 0.11,
            sparkle: 0.16,
            shimmerSend: 0.2,
        });
        return;
    }

    if (kind === UiInfoTabSubtype.Chip) {
        // Filter chip / segmented option / dropdown pick: clean Pattern B rosewood detent + subtle chime
        const chipFreq = MAJOR9_D[clamp(Math.round(ratio * 4) + 4, 4, 8)];
        playBuffer(v, {
            buffer: v.bank.woodThock[2],
            rate: vary(v.rng, 1.0 + ratio * 0.28, 0.03),
            decay: 0.045,
            gain: 0.24,
            shimmerSend: 0.1,
        });
        playCasinoChime(v, {
            freq: chipFreq,
            delay: 0.004,
            decay: 0.11,
            gain: 0.11,
            sparkle: 0.16,
            shimmerSend: 0.2,
        });
        return;
    }

    // Dossier / Info Panel tab flip (Pattern A): silky page turn + leather detent + soft harp
    playFilteredNoise(v, {
        color: "parchment",
        attack: 0.005,
        decay: 0.08,
        gain: 0.16,
        filterType: "bandpass",
        filterFreq: 1350,
        filterFreqEnd: 2650,
        filterQ: 1.4,
        pan: (ratio - 0.5) * 0.3,
        shimmerSend: 0.12,
    });
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        delay: 0.006,
        rate: vary(v.rng, 1.06 + ratio * 0.16, 0.025),
        decay: 0.055,
        gain: 0.2,
        filterType: "highpass",
        filterFreq: 240,
    });
    const tabNotes = [587.33, 739.99, 880.0]; // D5, F#5, A5
    playHarpPluck(v, {
        freq: tabNotes[clamp(Math.round(ratio * 2), 0, 2)],
        delay: 0.01,
        decay: 0.24,
        gain: 0.13,
        pan: (ratio - 0.5) * 0.28,
        shimmerSend: 0.34,
    });
}

/**
 * `UiPurchaseAction` — Clean Pattern A luxury purchase funnel cues (zero brassLatch or coin soup).
 * `subtype`: `0` = open purchase modal, `1` = confirm purchase / spend, `2` = denied / insufficient.
 */
export function synthUiPurchaseAction(v: VoiceRenderCtx, t: CueTrigger): void {
    const kind = Math.round(t.subtype);

    if (kind === UiPurchaseActionSubtype.Denied) {
        // Dignified soft wooden double-tap
        playBuffer(v, {
            buffer: v.bank.woodThock[1],
            rate: vary(v.rng, 0.78, 0.03),
            decay: 0.06,
            gain: 0.24,
        });
        playBuffer(v, {
            buffer: v.bank.woodThock[1],
            delay: 0.068,
            rate: vary(v.rng, 0.66, 0.03),
            decay: 0.07,
            gain: 0.22,
        });
        return;
    }

    if (kind === UiPurchaseActionSubtype.Confirm) {
        // Purchase confirm: clean marble anchor + two tuned D Major coins (A6 -> D7) + rising fifth harp
        playTactilePop(v, { material: "stone", pitch: 1.04, popBend: 1.16, gain: 0.3, shimmerSend: 0.2 });
        playBuffer(v, {
            buffer: v.bank.goldCoin[0],
            delay: 0.012,
            rate: vary(v.rng, 1.0, 0.004),
            decay: 0.16,
            gain: 0.22,
            filterType: "bandpass",
            filterFreq: 2400,
            filterQ: 0.85,
            pan: -0.18,
            shimmerSend: 0.34,
        });
        playBuffer(v, {
            buffer: v.bank.goldCoin[1],
            delay: 0.056,
            rate: vary(v.rng, 1.0, 0.004),
            decay: 0.16,
            gain: 0.22,
            filterType: "bandpass",
            filterFreq: 2400,
            filterQ: 0.85,
            pan: 0.18,
            shimmerSend: 0.36,
        });
        playHarpPluck(v, { freq: 587.33, delay: 0.014, decay: 0.28, gain: 0.16, pan: -0.2, shimmerSend: 0.38 });
        playHarpPluck(v, { freq: 880.0, delay: 0.052, decay: 0.36, gain: 0.16, pan: 0.2, shimmerSend: 0.44 });
        return;
    }

    // Open purchase modal (Pattern A): silky air + marble seal + tuned D7 coin glint + warm F#5 harp
    playStereoWhoosh(v, { direction: 1, decay: 0.13, gain: 0.2, bright: true });
    playBuffer(v, {
        buffer: v.bank.stoneClick[0],
        delay: 0.006,
        rate: vary(v.rng, 1.06, 0.03),
        decay: 0.055,
        gain: 0.22,
        shimmerSend: 0.18,
    });
    playBuffer(v, {
        buffer: v.bank.goldCoin[1],
        delay: 0.014,
        rate: vary(v.rng, 1.0, 0.004),
        decay: 0.18,
        gain: 0.18,
        filterType: "bandpass",
        filterFreq: 2400,
        filterQ: 0.85,
        shimmerSend: 0.36,
    });
    playHarpPluck(v, { freq: 739.99, delay: 0.018, decay: 0.28, gain: 0.14, shimmerSend: 0.38 });
}

/**
 * `UiBattleLaunch` — Clean Pattern A (`Submenu`/`Launch`) & Pattern B (`TactileStep`) battle menu cues.
 * `subtype`: `0` = enter submenu (Campaign/Browser/Create), `1` = launch battle/lobby CTA,
 *            `2` = tactile step (cycle map, dice seed, copy code).
 */
export function synthUiBattleLaunch(v: VoiceRenderCtx, t: CueTrigger): void {
    const kind = Math.round(t.subtype);

    if (kind === UiBattleLaunchSubtype.TactileStep) {
        // Pattern B: crisp rosewood detent + subtle low-sparkle ping
        playBuffer(v, {
            buffer: v.bank.woodThock[2],
            rate: vary(v.rng, 1.14, 0.05),
            decay: 0.045,
            gain: 0.24,
            pan: -0.12,
        });
        playCasinoChime(v, {
            freq: 739.99,
            delay: 0.012,
            decay: 0.12,
            gain: 0.12,
            sparkle: 0.18,
            pan: 0.14,
            shimmerSend: 0.22,
        });
        return;
    }

    if (kind === UiBattleLaunchSubtype.Launch) {
        // Macro Pattern A "To Battle!" confirm: banner whoosh + marble seal + open fifth harp + warm string swell
        playStereoWhoosh(v, { direction: 1, decay: 0.16, gain: 0.24, bright: true });
        playTactilePop(v, { material: "stone", pitch: 1.04, popBend: 1.18, delay: 0.006, gain: 0.32, shimmerSend: 0.22 });
        playHarpPluck(v, { freq: 587.33, delay: 0.012, decay: 0.36, gain: 0.18, pan: -0.24, shimmerSend: 0.45 });
        playHarpPluck(v, { freq: 880.0, delay: 0.046, decay: 0.42, gain: 0.18, pan: 0.24, shimmerSend: 0.5 });
        playStringSwell(v, [293.66, 440.0, 587.33], {
            delay: 0.018,
            attack: 0.045,
            hold: 0.03,
            decay: 0.42,
            gain: 0.2,
            brightness: 1.18,
        });
        return;
    }

    // Enter Battle submenu (Pattern A — already clean): blueprint unfold + marble anchor + open harp fourth
    playStereoWhoosh(v, { direction: 1, decay: 0.13, gain: 0.19, bright: true });
    playBuffer(v, {
        buffer: v.bank.stoneClick[0],
        delay: 0.008,
        rate: vary(v.rng, 1.04, 0.03),
        decay: 0.062,
        gain: 0.26,
        shimmerSend: 0.18,
    });
    playHarpPluck(v, { freq: 440.0, delay: 0.014, decay: 0.28, gain: 0.15, pan: -0.18, shimmerSend: 0.36 });
    playHarpPluck(v, { freq: 587.33, delay: 0.048, decay: 0.34, gain: 0.16, pan: 0.18, shimmerSend: 0.42 });
}
