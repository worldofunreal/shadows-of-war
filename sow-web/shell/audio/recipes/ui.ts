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
    playSubDrop,
    vary,
    type VoiceRenderCtx,
} from "../dsp.ts";
import {
    playBrassEnsemble,
    playCasinoChime,
    playChoirPad,
    playCinemaBraam,
    playCoinShower,
    playHarpGliss,
    playHarpPluck,
    playSteelImpact,
    playStereoWhoosh,
    playStringSwell,
    playTactilePop,
    playTaikoHit,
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

    // Default UI button (Pattern B): crisp rosewood detent + subtle low-sparkle celesta ping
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

/** `UiModalOpen` — Velvet drawer whoosh + crisp marble latch + warm golden harp lift. */
export function synthUiModalOpen(v: VoiceRenderCtx, _t: CueTrigger): void {
    playStereoWhoosh(v, { direction: 1, decay: 0.15, gain: 0.26, bright: true });
    playTactilePop(v, {
        material: "stone",
        pitch: 0.96,
        popBend: 1.15,
        delay: 0.008,
        gain: 0.24,
        shimmerSend: 0.15,
    });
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

/** `UiModalClose` — Descending Pattern A mirror of `UiModalOpen`: reverse glide + wood settle + soft descending fifth. */
export function synthUiModalClose(v: VoiceRenderCtx, _t: CueTrigger): void {
    playStereoWhoosh(v, { direction: -1, decay: 0.13, gain: 0.22, bright: false });
    playTactilePop(v, {
        material: "wood",
        pitch: 0.82,
        popBend: 0.84,
        delay: 0.008,
        gain: 0.24,
        shimmerSend: 0.1,
    });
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

/** `UiToast` — Clean Pattern B notification chime scaled by priority (`subtype`: 1..4) with warm VIP strings. */
export function synthUiToast(v: VoiceRenderCtx, t: CueTrigger): void {
    const prio = clamp(Math.round(t.subtype), 1, 4);
    const baseNote = prio >= 4 ? 880.0 : prio === 3 ? 739.99 : 587.33;

    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        rate: 1.15,
        decay: 0.055,
        gain: 0.2,
        filterType: "highpass",
        filterFreq: 240,
    });
    playCasinoChime(v, {
        freq: baseNote,
        delay: 0.008,
        decay: 0.26,
        gain: 0.18 + prio * 0.015,
        sparkle: 0.2,
        pan: -0.16,
        shimmerSend: 0.36,
    });
    if (prio >= 3) {
        playCasinoChime(v, {
            freq: prio >= 4 ? 1174.66 : 987.77, // D6 (over A5) or B5 (over F#5) in D Major9
            delay: 0.062,
            decay: 0.32,
            gain: 0.19,
            sparkle: 0.22,
            pan: 0.18,
            shimmerSend: 0.42,
        });
    }
    if (prio >= 4) {
        playStringSwell(v, [587.33, 880.0], {
            delay: 0.05,
            attack: 0.04,
            decay: 0.36,
            gain: 0.16,
            brightness: 1.15,
        });
    }
}

/** `UiMatchFound` — High-adrenaline tactical lock-in: blade draw + cinema braam + soaring strings (zero brass cliché). */
export function synthUiMatchFound(v: VoiceRenderCtx, _t: CueTrigger): void {
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        rate: 0.96,
        decay: 0.09,
        gain: 0.34,
        filterType: "highpass",
        filterFreq: 160,
    });
    playSteelImpact(v, { heavy: false, pitch: 1.08, delay: 0.004, gain: 0.28, pan: -0.35, wetSend: 0.28 });
    playSteelImpact(v, { heavy: false, pitch: 1.28, delay: 0.026, gain: 0.24, pan: 0.35, wetSend: 0.32 });
    playStereoWhoosh(v, { direction: 1, delay: 0.008, decay: 0.16, gain: 0.24, bright: true });

    playTaikoHit(v, { heavy: true, pitch: 0.94, delay: 0.042, gain: 0.58, rimCrack: 0.45, wetSend: 0.44 });
    playCinemaBraam(v, {
        freq: 110.0, // A2 tactical lock braam
        delay: 0.04,
        attack: 0.025,
        hold: 0.08,
        decay: 0.56,
        gain: 0.44,
        drive: 1.08,
    });
    playStringSwell(v, [293.66, 440.0, 587.33], {
        delay: 0.05,
        attack: 0.045,
        hold: 0.08,
        decay: 0.62,
        gain: 0.28,
        brightness: 1.28,
    });
    playCasinoChime(v, {
        freq: 587.33,
        delay: 0.055,
        decay: 0.42,
        gain: 0.2,
        sparkle: 0.24,
        pan: -0.24,
        shimmerSend: 0.48,
    });
    playCasinoChime(v, {
        freq: 880.0,
        delay: 0.15,
        decay: 0.58,
        gain: 0.22,
        sparkle: 0.26,
        pan: 0.24,
        shimmerSend: 0.56,
    });
}

/** `UiPurchaseSuccess` — PURE CASINO JACKPOT / SUPERCELL CHEST UNLOCK! */
export function synthUiPurchaseSuccess(v: VoiceRenderCtx, _t: CueTrigger): void {
    // Punchy chest lock burst
    playTaikoHit(v, { heavy: false, pitch: 1.08, gain: 0.48, rimCrack: 0.65 });
    playTactilePop(v, { material: "stone", pitch: 1.15, gain: 0.36 });

    // Sweeping stereo Karplus-Strong golden harp glissando (D Major9)
    playHarpGliss(v, [293.66, 369.99, 440.0, 587.33, 659.25, 739.99, 880.0, 1174.66], {
        delay: 0.015,
        stepSec: 0.032,
        gain: 0.32,
        decay: 0.78,
        panStart: -0.58,
        panEnd: 0.58,
        shimmerSend: 0.62,
    });

    // Sparkling physical gold coin cascade!
    playCoinShower(v, {
        count: 5,
        delay: 0.09,
        spacing: 0.042,
        pitch: 1.04,
        pitchClimb: 0.045,
        gain: 0.28,
        spread: 0.62,
    });

    // Crown celesta D Major9 bloom + velvet choir pad
    [587.33, 739.99, 1174.66, 1318.51].forEach((freq, i) => {
        playCasinoChime(v, {
            freq,
            delay: 0.18 + i * 0.038,
            decay: 0.75,
            gain: 0.24,
            sparkle: 0.9,
            pan: -0.45 + i * 0.3,
            shimmerSend: 0.72,
        });
    });
    playChoirPad(v, [293.66, 440.0, 739.99], {
        delay: 0.14,
        attack: 0.08,
        decay: 0.95,
        gain: 0.24,
        goldenHall: true,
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
 * `UiCelebrationFanfare` — Luxury velvet-and-gold ribbon unveil matching `UiCelebrationFly` / `UiCelebrationImpact` (zero brass cliché).
 */
export function synthUiCelebrationFanfare(v: VoiceRenderCtx, _t: CueTrigger): void {
    // Silky ribbon unveil + sweeping golden harp
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        rate: 1.08,
        decay: 0.08,
        gain: 0.26,
        filterType: "highpass",
        filterFreq: 200,
        shimmerSend: 0.2,
    });
    playStereoWhoosh(v, { direction: 1, decay: 0.2, gain: 0.24, bright: true });
    playHarpGliss(v, [293.66, 369.99, 440.0, 587.33, 739.99, 880.0], {
        delay: 0.015,
        stepSec: 0.03,
        gain: 0.26,
        decay: 0.72,
        panStart: -0.55,
        panEnd: 0.55,
        shimmerSend: 0.66,
    });

    // Velvet orchestral strings + warm drum crest + choir halo
    playTaikoHit(v, { heavy: false, pitch: 1.06, delay: 0.165, gain: 0.42, rimCrack: 0.28, wetSend: 0.36 });
    playStringSwell(v, [293.66, 440.0, 587.33, 739.99], {
        delay: 0.15,
        attack: 0.07,
        hold: 0.12,
        decay: 0.82,
        gain: 0.3,
        brightness: 1.28,
    });
    playChoirPad(v, [440.0, 587.33, 880.0], {
        delay: 0.19,
        attack: 0.1,
        decay: 0.9,
        gain: 0.22,
        goldenHall: true,
    });

    // Spotless D Major9 gold shimmer crown
    playCoinShower(v, {
        count: 4,
        delay: 0.2,
        spacing: 0.042,
        pitch: 1.08,
        pitchClimb: 0.04,
        gain: 0.22,
        spread: 0.58,
    });
    playCasinoChime(v, {
        freq: 880.0,
        delay: 0.18,
        decay: 0.48,
        gain: 0.18,
        sparkle: 0.22,
        pan: -0.24,
        shimmerSend: 0.56,
    });
    playCasinoChime(v, {
        freq: 1174.66,
        delay: 0.25,
        decay: 0.62,
        gain: 0.18,
        sparkle: 0.24,
        pan: 0.24,
        shimmerSend: 0.64,
    });
}

/** `UiCelebrationFly` — Lush airborne silk/leather launch + string dyad + shimmering coin trail (matches `UiCelebrationImpact`). */
export function synthUiCelebrationFly(v: VoiceRenderCtx, _t: CueTrigger): void {
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        rate: vary(v.rng, 1.16, 0.04),
        decay: 0.055,
        gain: 0.2,
        filterType: "highpass",
        filterFreq: 280,
        shimmerSend: 0.2,
    });
    playStereoWhoosh(v, { direction: 1, delay: 0.004, decay: 0.18, gain: 0.22, bright: true });
    playStringSwell(v, [440.0, 659.25], {
        delay: 0.008,
        attack: 0.028,
        hold: 0.02,
        decay: 0.22,
        gain: 0.19,
        brightness: 1.22,
    });
    playCoinShower(v, {
        count: 3,
        delay: 0.012,
        spacing: 0.034,
        pitch: 1.04,
        pitchClimb: 0.075,
        gain: 0.22,
        spread: 0.56,
    });
}

/** `UiCelebrationImpact` — Soft felt/leather settle + warm string chord bloom + crisp coin cascade (zero plucks). */
export function synthUiCelebrationImpact(v: VoiceRenderCtx, _t: CueTrigger): void {
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        rate: vary(v.rng, 1.08, 0.04),
        decay: 0.065,
        gain: 0.24,
        filterType: "highpass",
        filterFreq: 220,
        shimmerSend: 0.18,
    });
    playStringSwell(v, [587.33, 880.0], {
        delay: 0.008,
        attack: 0.025,
        hold: 0.02,
        decay: 0.24,
        gain: 0.2,
        brightness: 1.25,
    });
    playCoinShower(v, {
        count: 3,
        delay: 0.01,
        spacing: 0.028,
        pitch: 1.12,
        pitchClimb: 0.055,
        gain: 0.24,
        spread: 0.45,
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
