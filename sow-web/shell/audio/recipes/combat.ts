/**
 * Combat, Land Expansion, Command & Streak Procedural Recipes (`combat.ts`).
 *
 * Acoustic Identity (Clash Royale / Rise of Kingdoms / Casino Combo Ladder):
 *   - Tactical deployment & attacks hit with real `taikoDrum` leather slaps,
 *     banner cloth sweeps, and forged `steelClash` steel-on-shield sparks.
 *   - `LandExpand` uses rotated carved-wood/marble ASMR pops so rapid border
 *     growth feels tactile and non-fatiguing.
 *   - `CascadeStep` (1..8) and `KillStreak` (2..8) escalate like a luxury slot
 *     multiplier / 3-crown streak: climbing D Major9 celesta chimes, harp plucks,
 *     and cinema drums.
 */

import {
    clamp,
    MAJOR9_D,
    playBuffer,
    playFilteredNoise,
    playFmTone,
    playSubDrop,
    semitones,
    vary,
    type VoiceRenderCtx,
} from "../dsp.ts";
import {
    playBrassEnsemble,
    playCasinoChime,
    playChoirPad,
    playCinematicBlast,
    playGoldEarn,
    playHarpGliss,
    playHarpPluck,
    playLiquidSplash,
    playSteelImpact,
    playStereoWhoosh,
    playTactilePop,
    playTaikoHit,
} from "../instruments.ts";
import {
    CombatAudioSubtype,
    EliminationAudioSubtype,
    StreakStingerSubtype,
    type CueTrigger,
} from "../types.ts";

/** `DeployTroops` — Authoritative war-drum double-slam + silk banner snap + wooden crest seal. */
export function synthDeployTroops(v: VoiceRenderCtx, _t: CueTrigger): void {
    const pitch = vary(v.rng, 1.02, 0.05);
    const tapDelay = 0.064 + v.rng() * 0.014;

    // Primary warm war-drum drop + crisp rallying tap
    playTaikoHit(v, { heavy: false, pitch, gain: 0.5, rimCrack: 0.4, wetSend: 0.28 });
    playTaikoHit(v, { heavy: false, pitch: pitch * 1.18, delay: tapDelay, gain: 0.34, rimCrack: 0.28 });

    // Silk banner cloth unfurl
    playStereoWhoosh(v, { direction: 1, delay: 0.008, decay: 0.12, gain: 0.19, bright: false });

    // Grounded wooden crest seal (dry tactical feel, zero casino chime)
    playTactilePop(v, {
        material: "wood",
        pitch: 1.04,
        delay: tapDelay + 0.004,
        gain: 0.22,
        shimmerSend: 0.08,
    });
}

const ATTACK_COMBO_WINDOW_SEC = 1.25;
let lastAttackOrderCtxSec = -10;
let attackComboStep = 0;

/**
 * `AttackOrder` — Layered Foley-to-Harmony tap-to-attack (inspired by `UiHeroEquip`
 * and `LandCombat` Human/Nation, with ZERO boomy sub-bass so rapid tapping stays crisp).
 *
 * Bit-packed `subtype` (`(targetVariant << 2) | archetype`):
 *   - `archetype` (`0..3`):
 *       `0` Wilderness — agile jade/wood pop + silk flick + harp/celesta shimmer
 *       `1` Tribe      — taut carved-wood rim crack + bronze latch + tribal pentatonic snap
 *       `2` Nation     — disciplined forged steel + brassLatch[1] + tight royal brass accent
 *       `3` Human      — exhilarating dual stereo steel riposte (L→R) + brass lock + PvP glint
 *   - `targetVariant` (`0..7`): stable per-target timbre & root color so each opponent
 *     (and each wilderness sector) has a distinct, recognizable signature.
 *   - Live combo: consecutive taps within `1.25s` climb `D Major9` (`comboStep 0..7`).
 */
export function synthAttackOrder(v: VoiceRenderCtx, t: CueTrigger): void {
    const rawSub = Math.max(0, Math.round(t.subtype));
    const archetype = rawSub & 0x03;
    const targetVariant = rawSub >= 4 ? (rawSub >> 2) & 0x07 : Math.floor(v.rng() * 8);
    const commit = clamp(t.intensity, 0.15, 1.0);

    // Live combo progression across rapid consecutive taps
    const ctxNow = v.ctx.currentTime;
    const dt = ctxNow - lastAttackOrderCtxSec;
    if (dt > 0.01 && dt <= ATTACK_COMBO_WINDOW_SEC) {
        attackComboStep = Math.min(7, attackComboStep + 1);
    } else if (dt > ATTACK_COMBO_WINDOW_SEC || dt < 0) {
        attackComboStep = 0;
    }
    lastAttackOrderCtxSec = ctxNow;

    const comboScale = [587.33, 659.25, 739.99, 880.0, 987.77, 1174.66, 1318.51, 1479.98]; // D5..F#6
    const comboRatio = attackComboStep / 7;
    // Per-target unique harmonic & pitch signature (0..7)
    const targetPitchBias = 0.92 + targetVariant * 0.024;
    const targetNote = comboScale[(targetVariant + attackComboStep) % comboScale.length];
    const flip = (Math.floor(v.rng() * 2) + attackComboStep) % 2 === 0 ? 1 : -1;

    if (archetype === CombatAudioSubtype.Wilderness) {
        // 0 · Wilderness: crisp carved wood/stone contact + airy parchment flick + harp combo chime
        const woodIdx = targetVariant % 3;
        playBuffer(v, {
            buffer: woodIdx === 0 ? v.bank.stoneClick[0] : v.bank.woodThock[woodIdx],
            rate: vary(v.rng, 1.06 * targetPitchBias + comboRatio * 0.1, 0.03),
            decay: 0.045,
            gain: 0.26 + commit * 0.08,
            filterType: "highpass",
            filterFreq: 340,
            shimmerSend: 0.14,
        });
        playFilteredNoise(v, {
            color: "parchment",
            delay: 0.002,
            attack: 0.003,
            decay: 0.048,
            gain: 0.12 + commit * 0.05,
            filterType: "bandpass",
            filterFreq: 1500 * targetPitchBias,
            filterFreqEnd: 2800 * targetPitchBias,
            filterQ: 1.3,
            pan: flip * 0.12,
        });
        playBuffer(v, {
            buffer: v.bank.harpPluck,
            delay: 0.006,
            rate: clamp(vary(v.rng, targetNote * 0.75, 0.006) / 293.6648, 0.5, 3.4),
            decay: 0.15 + commit * 0.04,
            gain: 0.16 + commit * 0.06,
            filterType: "lowpass",
            filterFreq: 2800,
            pan: -flip * 0.14,
            shimmerSend: 0.26,
        });
        if (attackComboStep >= 2) {
            playCasinoChime(v, {
                freq: targetNote,
                delay: 0.014,
                decay: 0.15,
                gain: 0.065 + comboRatio * 0.05,
                sparkle: 0.35 + comboRatio * 0.25,
                shimmerSend: 0.32,
            });
        }
        return;
    }

    if (archetype === CombatAudioSubtype.Tribe) {
        // 1 · Tribe: warm carved-wood drum tap + rim snap + crisp brass latch lock
        const woodIdx = (targetVariant % 2) + 1;
        playBuffer(v, {
            buffer: v.bank.woodThock[woodIdx],
            rate: vary(v.rng, 0.96 * targetPitchBias + comboRatio * 0.08, 0.04),
            decay: 0.072,
            gain: 0.34 + commit * 0.1,
            filterType: "highpass",
            filterFreq: 150,
            wetSend: 0.2,
        });
        playBuffer(v, {
            buffer: v.bank.woodThock[2],
            delay: 0.01,
            rate: vary(v.rng, 1.28 * targetPitchBias, 0.04),
            decay: 0.036,
            gain: 0.2 + commit * 0.06,
            filterType: "bandpass",
            filterFreq: 1500,
            filterQ: 0.75,
            pan: flip * 0.2,
        });
        playBuffer(v, {
            buffer: v.bank.brassLatch[targetVariant % 2],
            delay: 0.014,
            rate: vary(v.rng, 1.08 + comboRatio * 0.14, 0.03),
            decay: 0.045,
            gain: 0.16 + commit * 0.06,
            shimmerSend: 0.16,
        });
        playHarpPluck(v, {
            freq: targetNote * 0.75,
            delay: 0.018,
            decay: 0.14,
            gain: 0.09 + comboRatio * 0.04,
            shimmerSend: 0.22,
        });
        return;
    }

    if (archetype === CombatAudioSubtype.Nation) {
        // 2 · Nation: marble seal + forged steel + brassLatch[1] + tight royal horn breath
        playBuffer(v, {
            buffer: v.bank.stoneClick[0],
            rate: vary(v.rng, 1.04 * targetPitchBias, 0.04),
            decay: 0.048,
            gain: 0.24 + commit * 0.07,
            filterType: "highpass",
            filterFreq: 180,
        });
        playSteelImpact(v, {
            heavy: false,
            pitch: vary(v.rng, 1.08 * targetPitchBias + comboRatio * 0.08, 0.04),
            delay: 0.005,
            gain: 0.18 + commit * 0.06,
            wetSend: 0.2,
        });
        playBuffer(v, {
            buffer: v.bank.brassLatch[1],
            delay: 0.011,
            rate: vary(v.rng, 1.02 + targetVariant * 0.025 + comboRatio * 0.1, 0.03),
            decay: 0.052,
            gain: 0.2 + commit * 0.06,
            shimmerSend: 0.18,
        });
        const brassNotes = [293.66, 329.63, 369.99, 440.0]; // D4, E4, F#4, A4
        const brassFreq = brassNotes[(targetVariant + Math.floor(attackComboStep / 2)) % brassNotes.length];
        playBrassEnsemble(v, {
            freq: brassFreq,
            delay: 0.016,
            attack: 0.016,
            hold: 0.016,
            decay: 0.13 + commit * 0.04,
            gain: 0.17 + commit * 0.05,
            brightness: 1.05 + comboRatio * 0.2,
            goldenHall: true,
        });
        return;
    }

    // 3 · Human (PvP): tight drum weight + dual stereo blade-shear (L→R) + brass lock + combo glint
    playBuffer(v, {
        buffer: v.bank.taikoDrum[0],
        rate: vary(v.rng, 1.12 * targetPitchBias, 0.04),
        decay: 0.085,
        gain: 0.22 + commit * 0.07,
        filterType: "highpass",
        filterFreq: 120,
    });
    playSteelImpact(v, {
        heavy: false,
        pitch: vary(v.rng, 1.08 * targetPitchBias + comboRatio * 0.08, 0.04),
        delay: 0.004,
        gain: 0.19 + commit * 0.06,
        pan: -0.32 * flip,
        wetSend: 0.2,
    });
    playBuffer(v, {
        buffer: v.bank.brassLatch[0],
        delay: 0.01,
        rate: vary(v.rng, 1.14 + comboRatio * 0.14, 0.03),
        decay: 0.046,
        gain: 0.18 + commit * 0.05,
        shimmerSend: 0.18,
    });
    playSteelImpact(v, {
        heavy: false,
        pitch: vary(v.rng, 1.26 * targetPitchBias + comboRatio * 0.1, 0.04),
        delay: 0.022,
        gain: 0.16 + commit * 0.05,
        pan: 0.34 * flip,
        wetSend: 0.22,
    });
    if (attackComboStep >= 2) {
        playCasinoChime(v, {
            freq: targetNote,
            delay: 0.028,
            decay: 0.15,
            gain: 0.075 + comboRatio * 0.045,
            sparkle: 0.42 + comboRatio * 0.25,
            shimmerSend: 0.32,
        });
    }
}

/** `AttackStalled` — Muted shield-wall halt, damped steel disengage, wood crunch, and dark horn sigh. */
export function synthAttackStalled(v: VoiceRenderCtx, t: CueTrigger): void {
    const sev = clamp(t.intensity, 0.25, 1.0);
    playBuffer(v, {
        buffer: v.bank.woodThock[1],
        rate: vary(v.rng, 0.68, 0.06),
        gain: 0.4 + sev * 0.12,
        wetSend: 0.24,
    });
    playSteelImpact(v, {
        heavy: false,
        pitch: 0.86,
        delay: 0.008,
        gain: 0.18 + sev * 0.06,
        wetSend: 0.22,
    });
    playBuffer(v, {
        buffer: v.bank.brassLatch[1],
        delay: 0.016,
        rate: 0.82,
        gain: 0.22,
    });
    playBrassEnsemble(v, {
        freq: vary(v.rng, 220.0, 0.03), // A3
        freqEnd: 164.81, // E3
        delay: 0.024,
        attack: 0.022,
        hold: 0.02,
        decay: 0.28 + sev * 0.08,
        gain: 0.24 + sev * 0.1,
        brightness: 0.72,
        goldenHall: false,
    });
    playFilteredNoise(v, {
        color: "brown",
        attack: 0.012,
        decay: 0.22,
        gain: 0.2 * sev,
        filterType: "bandpass",
        filterFreq: 420,
        filterFreqEnd: 140,
        filterQ: 1.0,
    });
}

/** `UnderAttack` — Spine-tingling dual stereo war-horn alert + fortress drum + alarm bronze bell. */
export function synthUnderAttack(v: VoiceRenderCtx, t: CueTrigger): void {
    const sev = clamp(t.intensity, 0.25, 1.0);
    const base = vary(v.rng, 196.0, 0.02); // G3

    // Urgent war-drum heartbeat
    playTaikoHit(v, { heavy: true, pitch: 0.9, gain: 0.5 + sev * 0.14, wetSend: 0.42 });
    playTaikoHit(v, { heavy: false, pitch: 1.02, delay: 0.16, gain: 0.36 + sev * 0.1 });

    // Tense minor-second stereo brass blasts (G3 -> Ab3 classic battle alarm)
    for (let i = 0; i < 2; i++) {
        const delay = i * 0.165;
        const pitch = i === 0 ? base : semitones(base, 1);
        playBrassEnsemble(v, {
            freq: pitch,
            freqEnd: pitch * 0.988,
            delay,
            attack: 0.022,
            hold: 0.05,
            decay: 0.24 + sev * 0.08,
            gain: (0.36 + sev * 0.14) * (i === 1 ? 1.12 : 0.94),
            brightness: 1.15 + sev * 0.25,
            goldenHall: false,
        });
        // Subtle fortress steel warning glint
        playSteelImpact(v, {
            heavy: false,
            pitch: i === 0 ? 1.08 : 1.2,
            delay,
            gain: 0.1 + sev * 0.04,
            wetSend: 0.32,
        });
    }
}

/**
 * `LandExpand` — Addictive, non-fatiguing ASMR territorial capture pop.
 * Rotates across 3 carved-wood/ivory perspectives so rapid expansion feels crisp & organic.
 */
export function synthLandExpand(v: VoiceRenderCtx, t: CueTrigger): void {
    const scale = clamp(t.intensity, 0.2, 1.0);
    const variant = Math.floor(v.rng() * 3);
    const notes = [369.99, 440.0, 587.33]; // F#4, A4, D5 warm soft triad

    playTactilePop(v, {
        material: variant === 2 ? "stone" : "wood",
        pitch: vary(v.rng, 0.96 + variant * 0.1, 0.06),
        popBend: 1.15,
        noteHz: notes[variant],
        gain: 0.28 + scale * 0.14,
        shimmerSend: 0.1,
    });
    // Subtle soil/parchment brush
    playFilteredNoise(v, {
        color: "parchment",
        attack: 0.004,
        decay: 0.065,
        gain: 0.09 + scale * 0.05,
        filterType: "bandpass",
        filterFreq: vary(v.rng, 1150 + variant * 240, 0.15),
        filterFreqEnd: 520,
        filterQ: 1.2,
    });
}

/**
 * `LandCombat` — Visceral battlefield skirmish differentiated by opponent archetype.
 * `subtype`: Tribe (wood/hide drum), Nation (forged steel clash), Human (dual stereo PvP riposte).
 */
export function synthLandCombat(v: VoiceRenderCtx, t: CueTrigger): void {
    const scale = clamp(t.intensity, 0.2, 1.0);
    const variant = Math.floor(v.rng() * 3);
    const kind = Math.round(t.subtype);

    // Compact battlefield impact weight
    playTaikoHit(v, {
        heavy: false,
        pitch: vary(v.rng, kind === CombatAudioSubtype.Human ? 1.14 : 1.0, 0.08),
        gain: 0.24 + scale * 0.16,
        rimCrack: kind === CombatAudioSubtype.Tribe ? 0.6 : 0.25,
        wetSend: 0.22,
    });

    if (kind === CombatAudioSubtype.Tribe) {
        // Taut wood-and-hide skirmish drum + spear knock
        playBuffer(v, {
            buffer: v.bank.woodThock[variant],
            rate: vary(v.rng, 0.92 + variant * 0.15, 0.08),
            gain: 0.34 + scale * 0.12,
            wetSend: 0.24,
        });
    } else if (kind === CombatAudioSubtype.Nation || kind === CombatAudioSubtype.Human) {
        // Forged sword-on-shield steel clash
        playSteelImpact(v, {
            heavy: variant === 2,
            pitch: vary(v.rng, kind === CombatAudioSubtype.Human ? 1.12 : 0.96, 0.12),
            gain: 0.26 + scale * 0.14,
            pan: kind === CombatAudioSubtype.Human ? -0.35 : 0,
            wetSend: 0.28,
        });
        if (kind === CombatAudioSubtype.Human) {
            // Secondary swift counter-parry on opposite ear for exhilarating PvP crunch!
            playSteelImpact(v, {
                heavy: false,
                pitch: vary(v.rng, 1.28, 0.1),
                delay: 0.032 + v.rng() * 0.02,
                gain: 0.22 + scale * 0.12,
                pan: 0.38,
                wetSend: 0.32,
            });
        }
    } else {
        // Crisp tactical skirmish rustle & shield knock
        playBuffer(v, {
            buffer: v.bank.woodThock[1],
            rate: vary(v.rng, 0.88, 0.1),
            gain: 0.28 + scale * 0.1,
            wetSend: 0.22,
        });
        playFilteredNoise(v, {
            color: "crackle",
            attack: 0.003,
            decay: 0.075,
            gain: 0.14 + scale * 0.08,
            filterType: "bandpass",
            filterFreq: vary(v.rng, 1650, 0.18),
            filterFreqEnd: 620,
            filterQ: 1.3,
        });
    }
}

/** `CounterAttack` — Crisp unsheathed stereo steel riposte + tight drum snap + heroic brass surge (zero boomy sub). */
export function synthCounterAttack(v: VoiceRenderCtx, _t: CueTrigger): void {
    playBuffer(v, {
        buffer: v.bank.taikoDrum[0],
        rate: vary(v.rng, 1.14, 0.04),
        decay: 0.12,
        gain: 0.36,
        filterType: "highpass",
        filterFreq: 120,
        wetSend: 0.26,
    });
    playBuffer(v, {
        buffer: v.bank.woodThock[2],
        delay: 0.002,
        rate: vary(v.rng, 1.38, 0.05),
        decay: 0.05,
        gain: 0.24,
        filterType: "highpass",
        filterFreq: 780,
    });
    playSteelImpact(v, { heavy: false, pitch: 1.2, delay: 0.005, gain: 0.28, pan: -0.28, wetSend: 0.3 });
    playSteelImpact(v, { heavy: false, pitch: 1.36, delay: 0.022, gain: 0.24, pan: 0.3, wetSend: 0.34 });
    playStereoWhoosh(v, { direction: 1, decay: 0.12, gain: 0.24, bright: true });
    playBrassEnsemble(v, {
        freq: 392.0, // G4
        freqEnd: 587.33, // D5 triumphant thrust
        delay: 0.016,
        attack: 0.015,
        hold: 0.02,
        decay: 0.22,
        gain: 0.3,
        brightness: 1.32,
        goldenHall: true,
    });
}

/** `AttackCancelled` — Cushioned directional pullback whoosh + muted wooden recall knock. */
export function synthAttackCancelled(v: VoiceRenderCtx, _t: CueTrigger): void {
    playStereoWhoosh(v, { direction: -1, decay: 0.12, gain: 0.22, bright: false });
    playTactilePop(v, {
        material: "wood",
        pitch: 0.8,
        popBend: 0.82,
        noteHz: 293.66,
        delay: 0.012,
        gain: 0.3,
    });
}

/**
 * `CascadeStep` — Pure Supercell / Casino Combo Escalator (`subtype`: chain step `1..8`).
 * Climbs `MAJOR9_D` while dynamically stacking harp plucks, gold coin clinks,
 * stereo sparkle, and chest-thumping taiko weight at peak momentum!
 */
export function synthCascadeStep(v: VoiceRenderCtx, t: CueTrigger): void {
    const step = clamp(Math.round(t.subtype), 1, 8);
    const idx = clamp(step + 3, 4, MAJOR9_D.length - 2);
    const freq = MAJOR9_D[idx];
    const ratio = (step - 1) / 7;

    // Tactile pop anchor so every combo hit feels physically crisp
    playTactilePop(v, {
        material: step >= 5 ? "stone" : "wood",
        pitch: 1.0 + ratio * 0.42,
        popBend: 1.24,
        gain: 0.28 + ratio * 0.1,
        shimmerSend: 0.18 + ratio * 0.2,
    });
    if (step >= 4) {
        playBuffer(v, {
            buffer: v.bank.brassLatch[0],
            delay: 0.008,
            rate: 1.08 + ratio * 0.24,
            decay: 0.048,
            gain: 0.16,
            shimmerSend: 0.22,
        });
    }

    // Glassy celesta main pitch climbing the golden ladder
    playCasinoChime(v, {
        freq,
        decay: 0.34 + ratio * 0.32,
        gain: 0.3 + ratio * 0.14,
        sparkle: 0.35 + ratio * 0.65,
        shimmerSend: 0.42 + ratio * 0.3,
    });

    // Step 3+: Karplus-Strong harp fifth blooms alongside!
    if (step >= 3) {
        playHarpPluck(v, {
            freq: MAJOR9_D[Math.min(idx + 1, MAJOR9_D.length - 1)],
            delay: 0.022,
            decay: 0.44 + ratio * 0.22,
            gain: 0.24 + ratio * 0.08,
            pan: (step % 2 === 0 ? 1 : -1) * 0.35,
            shimmerSend: 0.55,
        });
    }

    // Step 6+: Grounding taiko chest punch + upper harmony chord!
    if (step >= 6) {
        playTaikoHit(v, { heavy: step >= 8, pitch: 1.02, gain: 0.42 + (step - 6) * 0.08, rimCrack: 0.5 });
        playCasinoChime(v, {
            freq: MAJOR9_D[Math.min(idx + 2, MAJOR9_D.length - 1)],
            delay: 0.042,
            decay: 0.58,
            gain: 0.22,
            sparkle: 0.95,
            pan: 0.38,
            shimmerSend: 0.72,
        });
    }
}

/**
 * `KillStreak` — Heroic Jackpot / Multi-Kill Fanfare Stab (`subtype`: tier `2..8`).
 * Scales dramatically from crisp x2 brass+chime up to a full `RAMPAGE!` celebration burst!
 */
export function synthKillStreak(v: VoiceRenderCtx, t: CueTrigger): void {
    const tier = clamp(Math.round(t.subtype), 2, 8);
    const level = (tier - 2) / 6;
    const baseIdx = clamp(tier + 2, 4, MAJOR9_D.length - 4);
    const chord =
        tier >= 5
            ? [MAJOR9_D[baseIdx], MAJOR9_D[baseIdx + 1], MAJOR9_D[baseIdx + 2], MAJOR9_D[baseIdx + 3]]
            : [MAJOR9_D[baseIdx], MAJOR9_D[baseIdx + 2]];

    // Deep cinema impact slam
    playTaikoHit(v, {
        heavy: tier >= 4,
        pitch: 1.04 - level * 0.1,
        gain: 0.52 + level * 0.16,
        rimCrack: 0.75,
        wetSend: 0.45,
    });

    // Heroic orchestral brass stab
    playBrassEnsemble(v, {
        freq: chord[0] * 0.5,
        delay: 0.015,
        attack: 0.02,
        hold: 0.05,
        decay: 0.38 + level * 0.28,
        gain: 0.34 + level * 0.12,
        brightness: 1.2 + level * 0.3,
        goldenHall: true,
    });

    // Ascending celesta sparkle cascade
    chord.forEach((freq, i) => {
        playCasinoChime(v, {
            freq,
            delay: 0.015 + i * 0.044,
            decay: 0.45 + i * 0.08,
            gain: 0.28 + level * 0.08,
            sparkle: 0.65 + level * 0.35,
            pan: -0.4 + (chord.length > 1 ? (0.8 * i) / (chord.length - 1) : 0.4),
            shimmerSend: 0.66,
        });
    });

    // High-tier RAMPAGE / MONSTER / BEYOND GODLIKE sweeps a golden harp gliss!
    if (tier >= 5) {
        playHarpGliss(v, chord, {
            delay: 0.03,
            stepSec: 0.03,
            gain: 0.28,
            decay: 0.72,
            shimmerSend: 0.68,
        });
    }

    // Tier 8 (BEYOND GODLIKE!): deep monster roar sub-growl layered underneath.
    if (tier >= 8) {
        playSubDrop(v, 96, 32, 0.58, 0.38, 0.01);
        playFmTone(v, {
            carrierType: "sawtooth",
            modType: "triangle",
            carrierFreq: 118,
            carrierFreqEnd: 48,
            modRatio: 1.41,
            modIndex: 4.2,
            modIndexEnd: 0.7,
            delay: 0.02,
            attack: 0.035,
            decay: 0.56,
            gain: 0.24,
            wetSend: 0.32,
        });
    }
}

/**
 * `PlayerEliminated` — Monumental kingdom fall differentiated by victim archetype.
 * `subtype`: 0 = Bot/Tribe, 1 = Nation, 2 = Human player.
 */
export function synthPlayerEliminated(v: VoiceRenderCtx, t: CueTrigger): void {
    const subtype = Math.round(t.subtype);
    const kind = subtype & (EliminationAudioSubtype.Bounty - 1);
    const isHuman = kind === EliminationAudioSubtype.Human;
    const isNation = kind === EliminationAudioSubtype.Nation;

    if (isHuman) {
        // Full cinema kingdom-collapse event!
        playCinematicBlast(v, { scale: 0.72, tailSec: 0.75, gain: 0.56 });
        playSteelImpact(v, { heavy: true, pitch: 0.78, delay: 0.015, gain: 0.44, wetSend: 0.55 });
        playBrassEnsemble(v, {
            freq: 146.83, // D3 monumental dark brass
            freqEnd: 110.0, // A2 solemn drop
            delay: 0.04,
            attack: 0.03,
            hold: 0.12,
            decay: 0.85,
            gain: 0.46,
            brightness: 0.92,
            goldenHall: false,
        });
        playChoirPad(v, [146.83, 174.61, 220.0], {
            delay: 0.08,
            attack: 0.08,
            decay: 0.95,
            gain: 0.26,
            filterFreq: 1100,
            goldenHall: false,
        });
        return;
    }

    // Nation (1) or Bot/Tribe (0) elimination
    playTaikoHit(v, {
        heavy: true,
        pitch: isNation ? 0.88 : 0.98,
        gain: isNation ? 0.62 : 0.48,
        rimCrack: 0.6,
        wetSend: 0.48,
    });
    playBuffer(v, {
        buffer: v.bank.stoneClick[1],
        delay: 0.012,
        rate: 0.72,
        gain: 0.36,
        wetSend: 0.35,
    });
    if (isNation) {
        playSteelImpact(v, { heavy: true, pitch: 0.9, delay: 0.02, gain: 0.34, wetSend: 0.44 });
        playBrassEnsemble(v, {
            freq: 164.81, // E3
            freqEnd: 146.83, // D3
            delay: 0.035,
            attack: 0.025,
            hold: 0.04,
            decay: 0.48,
            gain: 0.34,
            brightness: 0.88,
            goldenHall: false,
        });
    } else {
        playFilteredNoise(v, {
            color: "crackle",
            delay: 0.015,
            attack: 0.008,
            decay: 0.28,
            gain: 0.24,
            filterType: "lowpass",
            filterFreq: 950,
            filterFreqEnd: 180,
            wetSend: 0.3,
        });
    }
}

/**
 * `StreakStinger` — Distinct, composed stingers for every activity & posture streak.
 * Bit-packed `subtype` (`(step << 4) | kind`):
 *   - `kind`: `0` Naval, `1` Nuclear, `2` Upgrade, `3` Capture, `4` Landing,
 *             `5` ComboOffense, `6` ComboDefense, `7` TerritoryAdvance.
 *   - `step`: `1..8` milestone escalation (controls pitch lift & upper harmonic layer).
 */
export function synthStreakStinger(v: VoiceRenderCtx, t: CueTrigger): void {
    const rawSub = Math.max(0, Math.round(t.subtype));
    const kind = rawSub <= 7 ? rawSub : rawSub & 0x0f;
    const step = rawSub >= 16 ? clamp((rawSub >> 4) & 0x0f, 1, 8) : clamp(Math.round(t.intensity * 8), 1, 8);
    const ratio = (step - 1) / 7;
    const note = MAJOR9_D[step - 1] * 2; // D5..F#6

    if (kind === StreakStingerSubtype.Naval) {
        // 0 · NavalStreak: ship bronze bell + clean sea spray + heroic fifth horn
        playLiquidSplash(v, { gain: 0.22, decay: 0.26, pitch: 1.04 + ratio * 0.12 });
        playBuffer(v, {
            buffer: v.bank.brassLatch[1],
            delay: 0.008,
            rate: vary(v.rng, 1.06 + ratio * 0.16, 0.03),
            gain: 0.26,
            shimmerSend: 0.24,
        });
        playBrassEnsemble(v, {
            freq: 293.66 * (1 + ratio * 0.12),
            delay: 0.022,
            attack: 0.018,
            hold: 0.04,
            decay: 0.28,
            gain: 0.26 + ratio * 0.08,
            brightness: 1.1 + ratio * 0.25,
            goldenHall: true,
        });
        playCasinoChime(v, {
            freq: note,
            delay: 0.032,
            decay: 0.32,
            gain: 0.18 + ratio * 0.08,
            sparkle: 0.55,
            pan: 0.2,
        });
        return;
    }

    if (kind === StreakStingerSubtype.Nuclear) {
        // 1 · NuclearStreak: radar FM lock + heavy steel seal + ominous dark fifth
        playFmTone(v, {
            carrierFreq: 680 + ratio * 220,
            carrierFreqEnd: 480 + ratio * 160,
            modRatio: 2.41,
            modIndex: 2.2,
            modIndexEnd: 0.3,
            attack: 0.004,
            decay: 0.16,
            gain: 0.24,
            wetSend: 0.32,
        });
        playSteelImpact(v, { heavy: true, pitch: 0.92 + ratio * 0.14, delay: 0.015, gain: 0.32, wetSend: 0.36 });
        playBrassEnsemble(v, {
            freq: 146.83, // D3 ominous command
            delay: 0.032,
            attack: 0.022,
            hold: 0.06,
            decay: 0.38,
            gain: 0.32,
            brightness: 1.0 + ratio * 0.28,
            goldenHall: false,
        });
        return;
    }

    if (kind === StreakStingerSubtype.Upgrade) {
        // 2 · UpgradeStreak: anvil steel tap + brass latch + rising coin/economy sparkle
        playBuffer(v, {
            buffer: v.bank.woodThock[2],
            rate: 1.08 + ratio * 0.16,
            decay: 0.05,
            gain: 0.28,
        });
        playSteelImpact(v, { heavy: false, pitch: 1.15 + ratio * 0.2, delay: 0.01, gain: 0.24, wetSend: 0.24 });
        playBuffer(v, {
            buffer: v.bank.brassLatch[0],
            delay: 0.022,
            rate: 1.12 + ratio * 0.16,
            gain: 0.26,
            shimmerSend: 0.2,
        });
        playGoldEarn(v, { delay: 0.036, gain: 0.2 + ratio * 0.1, chimeFreq: note });
        return;
    }

    if (kind === StreakStingerSubtype.Capture) {
        // 3 · StructureCaptureStreak: fortress taiko + steel lock + fifth fanfare
        playTaikoHit(v, { heavy: false, pitch: 1.02 + ratio * 0.1, gain: 0.38, rimCrack: 0.55 });
        playSteelImpact(v, { heavy: false, pitch: 1.18, delay: 0.008, gain: 0.26, wetSend: 0.28 });
        playBrassEnsemble(v, {
            freq: 293.66,
            freqEnd: 440.0,
            delay: 0.024,
            attack: 0.018,
            hold: 0.03,
            decay: 0.26,
            gain: 0.26 + ratio * 0.08,
            brightness: 1.15 + ratio * 0.2,
            goldenHall: true,
        });
        playCasinoChime(v, { freq: note, delay: 0.035, decay: 0.28, gain: 0.16 + ratio * 0.06, sparkle: 0.5 });
        return;
    }

    if (kind === StreakStingerSubtype.Landing) {
        // 4 · LandingStreak: surf splash + amphibious twin drum + horn lift
        playLiquidSplash(v, { gain: 0.22, decay: 0.25, pitch: 1.02 + ratio * 0.1 });
        playTaikoHit(v, { heavy: false, pitch: 1.0 + ratio * 0.12, delay: 0.015, gain: 0.36, rimCrack: 0.5 });
        playBrassEnsemble(v, {
            freq: 220.0 * (1 + ratio * 0.12),
            delay: 0.035,
            attack: 0.02,
            hold: 0.03,
            decay: 0.24,
            gain: 0.24 + ratio * 0.08,
            brightness: 1.12,
            goldenHall: true,
        });
        return;
    }

    if (kind === StreakStingerSubtype.ComboOffense) {
        // 5 · AttackCombo (Offense): rapid stereo steel flurry + ascending harmonic rush
        playStereoWhoosh(v, { direction: 1, decay: 0.11, gain: 0.22, bright: true });
        playSteelImpact(v, { heavy: false, pitch: 1.14 + ratio * 0.22, gain: 0.26, pan: -0.32, wetSend: 0.24 });
        playSteelImpact(v, { heavy: false, pitch: 1.32 + ratio * 0.24, delay: 0.028, gain: 0.24, pan: 0.34, wetSend: 0.28 });
        playCasinoChime(v, { freq: note, delay: 0.036, decay: 0.24, gain: 0.18 + ratio * 0.08, sparkle: 0.6 });
        return;
    }

    if (kind === StreakStingerSubtype.ComboDefense) {
        // 6 · AttackCombo (Defense / HeavyDefense): solid shield wall lock + low-mid brass anchor
        playBuffer(v, {
            buffer: v.bank.stoneClick[1],
            rate: 0.92 + ratio * 0.1,
            gain: 0.34,
            wetSend: 0.25,
        });
        playSteelImpact(v, { heavy: true, pitch: 0.96 + ratio * 0.12, delay: 0.008, gain: 0.28, wetSend: 0.3 });
        playBuffer(v, {
            buffer: v.bank.brassLatch[1],
            delay: 0.018,
            rate: 0.94,
            gain: 0.28,
            shimmerSend: 0.2,
        });
        playBrassEnsemble(v, {
            freq: 220.0, // A3 firm bulwark
            delay: 0.025,
            attack: 0.016,
            hold: 0.03,
            decay: 0.22,
            gain: 0.26 + ratio * 0.08,
            brightness: 1.05 + ratio * 0.2,
            goldenHall: true,
        });
        return;
    }

    // 7 · TerritoryAdvance (+50 / +100 / +250... TILES milestone): crisp banner + harp lift
    playStereoWhoosh(v, { direction: 1, decay: 0.12, gain: 0.2, bright: true });
    playTactilePop(v, { material: "stone", pitch: 1.06 + ratio * 0.16, gain: 0.28, shimmerSend: 0.22 });
    playHarpPluck(v, { freq: note * 0.5, delay: 0.014, decay: 0.24, gain: 0.2, shimmerSend: 0.42 });
    if (step >= 3) {
        playCasinoChime(v, { freq: note, delay: 0.028, decay: 0.22, gain: 0.14 + ratio * 0.06, sparkle: 0.45 });
    }
}
