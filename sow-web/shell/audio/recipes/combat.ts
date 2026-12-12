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
    playTone,
    semitones,
    vary,
    type VoiceRenderCtx,
} from "../dsp.ts";
import {
    playBrassEnsemble,
    playCasinoChime,
    playChoirPad,
    playCinemaBraam,
    playCinematicBlast,
    playCoinShower,
    playGeigerBurst,
    playGoldEarn,
    playHarpGliss,
    playHarpPluck,
    playLiquidSplash,
    playOrganChord,
    playSteelImpact,
    playStereoWhoosh,
    playStringSwell,
    playTactilePop,
    playTaikoHit,
} from "../instruments.ts";
import {
    CombatAudioSubtype,
    EliminationAudioSubtype,
    LandExpandSubtype,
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
 * `AttackOrder` — Organic kinetic tap-to-attack across all 4 archetypes following
 * the dry, crisp, non-annoying `Tribe` pattern (`bowLoose` + bandpass `taikoDrum` +
 * `leatherSnap` + subtle air-shear on combo).
 *
 * Bit-packed `subtype` (`(targetVariant << 2) | archetype`):
 *   - `archetype` (`0..3`):
 *       `0` Wilderness — nimble, lighter bow/hide snap + crisp leather edge
 *       `1` Tribe      — taut bowstring release + dry muted hide war-slap
 *       `2` Nation     — disciplined, weightier bow/drum punch + grounded leather
 *       `3` Human      — intense stereo L→R double-snap kinetic volley
 *   - `targetVariant` (`0..7`): stable per-target pitch character.
 *   - Live combo: consecutive taps within `1.25s` lift subtly (`comboStep 0..7`).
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

    const comboRatio = attackComboStep / 7;
    const targetPitchBias = 0.92 + targetVariant * 0.024;
    const flip = (Math.floor(v.rng() * 2) + attackComboStep) % 2 === 0 ? 1 : -1;

    if (archetype === CombatAudioSubtype.Wilderness) {
        // 0 · Wilderness: nimbler Tribe-style kinetic snap
        playBuffer(v, {
            buffer: v.bank.bowLoose,
            rate: vary(v.rng, 1.08 * targetPitchBias + comboRatio * 0.12, 0.035),
            decay: 0.1,
            gain: 0.3 + commit * 0.1,
            pan: flip * 0.14,
            wetSend: 0.18,
        });
        playBuffer(v, {
            buffer: v.bank.taikoDrum[0],
            delay: 0.005,
            rate: vary(v.rng, 1.3 * targetPitchBias, 0.04),
            decay: 0.062,
            gain: 0.22 + commit * 0.08,
            filterType: "bandpass",
            filterFreq: 420,
            filterQ: 0.9,
            wetSend: 0.14,
        });
        playBuffer(v, {
            buffer: v.bank.leatherSnap,
            delay: 0.003,
            rate: vary(v.rng, 1.06 * targetPitchBias, 0.03),
            decay: 0.075,
            gain: 0.22 + commit * 0.07,
            filterType: "highpass",
            filterFreq: 260,
        });
        if (attackComboStep >= 2) {
            playFilteredNoise(v, {
                color: "parchment",
                delay: 0.01,
                attack: 0.004,
                decay: 0.06,
                gain: 0.1 + comboRatio * 0.05,
                filterType: "bandpass",
                filterFreq: 1600 * targetPitchBias,
                filterFreqEnd: 3100 * targetPitchBias,
                filterQ: 1.35,
                pan: -flip * 0.18,
            });
        }
        return;
    }

    if (archetype === CombatAudioSubtype.Tribe) {
        // 1 · Tribe: taut bowstring loose + dry muted war-hide tap + taut air shear
        playBuffer(v, {
            buffer: v.bank.bowLoose,
            rate: vary(v.rng, 0.94 * targetPitchBias + comboRatio * 0.1, 0.035),
            decay: 0.12,
            gain: 0.36 + commit * 0.12,
            pan: flip * 0.14,
            wetSend: 0.22,
        });
        playBuffer(v, {
            buffer: v.bank.taikoDrum[0],
            delay: 0.005,
            rate: vary(v.rng, 1.18 * targetPitchBias, 0.04),
            decay: 0.075,
            gain: 0.28 + commit * 0.09,
            filterType: "bandpass",
            filterFreq: 320,
            filterQ: 0.85,
            wetSend: 0.18,
        });
        if (attackComboStep >= 2) {
            playFilteredNoise(v, {
                color: "pink",
                delay: 0.012,
                attack: 0.005,
                decay: 0.065,
                gain: 0.09 + comboRatio * 0.05,
                filterType: "bandpass",
                filterFreq: 1800 * targetPitchBias,
                filterFreqEnd: 3400 * targetPitchBias,
                filterQ: 1.4,
                pan: -flip * 0.18,
            });
        }
        return;
    }

    if (archetype === CombatAudioSubtype.Nation) {
        // 2 · Nation: weightier, disciplined Tribe-style bow/hide punch + grounded leather
        playBuffer(v, {
            buffer: v.bank.bowLoose,
            rate: vary(v.rng, 0.86 * targetPitchBias + comboRatio * 0.09, 0.03),
            decay: 0.125,
            gain: 0.34 + commit * 0.11,
            filterType: "lowpass",
            filterFreq: 3600,
            pan: -flip * 0.12,
            wetSend: 0.22,
        });
        playBuffer(v, {
            buffer: v.bank.taikoDrum[0],
            delay: 0.005,
            rate: vary(v.rng, 1.02 * targetPitchBias, 0.035),
            decay: 0.088,
            gain: 0.34 + commit * 0.1,
            filterType: "bandpass",
            filterFreq: 250,
            filterQ: 0.8,
            wetSend: 0.2,
        });
        playBuffer(v, {
            buffer: v.bank.leatherSnap,
            delay: 0.01,
            rate: vary(v.rng, 0.9 * targetPitchBias, 0.03),
            decay: 0.08,
            gain: 0.24 + commit * 0.07,
            filterType: "highpass",
            filterFreq: 160,
        });
        if (attackComboStep >= 2) {
            playFilteredNoise(v, {
                color: "pink",
                delay: 0.012,
                attack: 0.005,
                decay: 0.068,
                gain: 0.09 + comboRatio * 0.05,
                filterType: "bandpass",
                filterFreq: 1350 * targetPitchBias,
                filterFreqEnd: 2700 * targetPitchBias,
                filterQ: 1.35,
                pan: flip * 0.18,
            });
        }
        return;
    }

    // 3 · Human (PvP): double-snap stereo kinetic Tribe-style volley (L → R)
    playBuffer(v, {
        buffer: v.bank.bowLoose,
        rate: vary(v.rng, 0.96 * targetPitchBias + comboRatio * 0.1, 0.035),
        decay: 0.11,
        gain: 0.34 + commit * 0.1,
        pan: -0.26 * flip,
        wetSend: 0.22,
    });
    playBuffer(v, {
        buffer: v.bank.taikoDrum[0],
        delay: 0.004,
        rate: vary(v.rng, 1.1 * targetPitchBias, 0.035),
        decay: 0.085,
        gain: 0.34 + commit * 0.1,
        filterType: "bandpass",
        filterFreq: 280,
        filterQ: 0.85,
        wetSend: 0.22,
    });
    playBuffer(v, {
        buffer: v.bank.bowLoose,
        delay: 0.018,
        rate: vary(v.rng, 1.16 * targetPitchBias + comboRatio * 0.1, 0.035),
        decay: 0.095,
        gain: 0.24 + commit * 0.08,
        pan: 0.28 * flip,
        wetSend: 0.2,
    });
    if (attackComboStep >= 1) {
        playFilteredNoise(v, {
            color: "parchment",
            delay: 0.012,
            attack: 0.004,
            decay: 0.07,
            gain: 0.11 + comboRatio * 0.06,
            filterType: "bandpass",
            filterFreq: 1900 * targetPitchBias,
            filterFreqEnd: 3600 * targetPitchBias,
            filterQ: 1.3,
            pan: flip * 0.22,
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
        freq: vary(v.rng, 220.0, 0.006), // A3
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

/** `UnderAttack` — Organic 2-beat incoming danger alert matching `AttackOrder` & `CounterAttack` (zero harsh brass/chiptune). */
export function synthUnderAttack(v: VoiceRenderCtx, t: CueTrigger): void {
    const sev = clamp(t.intensity, 0.25, 1.0);
    const base = vary(v.rng, 196.0, 0.006); // G3

    // Beat 1 (0ms): Deep war-hide heartbeat + crisp leather threat impact
    playBuffer(v, {
        buffer: v.bank.taikoDrum[1],
        rate: vary(v.rng, 0.92, 0.03),
        decay: 0.22,
        gain: 0.44 + sev * 0.12,
        filterType: "lowpass",
        filterFreq: 420,
        wetSend: 0.32,
    });
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        rate: vary(v.rng, 0.88, 0.03),
        decay: 0.11,
        gain: 0.36 + sev * 0.08,
        filterType: "highpass",
        filterFreq: 140,
        pan: -0.22,
        wetSend: 0.22,
    });

    // Inward stereo threat air sweep (opposite of CounterAttack's outward thrust)
    playStereoWhoosh(v, { direction: -1, delay: 0.01, decay: 0.18, gain: 0.24 + sev * 0.06, bright: false });

    // Twin stereo incoming kinetic snaps (directly echoes AttackOrder's bowLoose)
    playBuffer(v, {
        buffer: v.bank.bowLoose,
        delay: 0.012,
        rate: vary(v.rng, 0.92, 0.03),
        decay: 0.12,
        gain: 0.3 + sev * 0.08,
        filterType: "lowpass",
        filterFreq: 2800,
        pan: -0.32,
        wetSend: 0.24,
    });
    playBuffer(v, {
        buffer: v.bank.bowLoose,
        delay: 0.162,
        rate: vary(v.rng, 1.04, 0.03),
        decay: 0.12,
        gain: 0.32 + sev * 0.08,
        filterType: "lowpass",
        filterFreq: 2800,
        pan: 0.32,
        wetSend: 0.26,
    });

    // Beat 2 (155ms): Tight urgent war-hide follow-up
    playBuffer(v, {
        buffer: v.bank.taikoDrum[0],
        delay: 0.155,
        rate: vary(v.rng, 1.06, 0.03),
        decay: 0.16,
        gain: 0.38 + sev * 0.1,
        filterType: "bandpass",
        filterFreq: 290,
        filterQ: 0.85,
        wetSend: 0.28,
    });

    // Dark velvety minor-second warning tension (G3 -> Ab3, heavily low-passed, zero chiptune)
    playTone(v, {
        wave: v.bank.choirWave,
        type: "sine",
        freq: base,
        delay: 0.015,
        attack: 0.025,
        decay: 0.19,
        gain: 0.16 + sev * 0.06,
        filterType: "lowpass",
        filterFreq: 680,
        filterQ: 0.7,
        pan: -0.2,
        wetSend: 0.36,
    });
    playTone(v, {
        wave: v.bank.choirWave,
        type: "sine",
        freq: semitones(base, 1),
        freqEnd: base,
        delay: 0.165,
        attack: 0.022,
        decay: 0.26 + sev * 0.06,
        gain: 0.19 + sev * 0.07,
        filterType: "lowpass",
        filterFreq: 680,
        filterQ: 0.7,
        pan: 0.2,
        wetSend: 0.4,
    });
}

/**
 * `LandExpand` — Terrain-aware nature foley when claiming tiles (`subtype`: `0` = Nature leaves, `1` = Beach surf).
 * Uses `leafRustle` + ground brush inland, and rolling shoreline surf + foam wash along the coast.
 */
export function synthLandExpand(v: VoiceRenderCtx, t: CueTrigger): void {
    const scale = clamp(t.intensity, 0.25, 1.0);
    const isBeach = Math.round(t.subtype) === LandExpandSubtype.Beach;

    if (isBeach) {
        // Coastal shoreline beach wave wash + foamy surf + wet sand settle
        playBuffer(v, {
            buffer: v.bank.waterSplash,
            randomOffset: true,
            loop: true,
            attack: 0.025,
            decay: 0.42 + scale * 0.14,
            rate: vary(v.rng, 0.76, 0.06),
            gain: 0.36 + scale * 0.12,
            filterType: "bandpass",
            filterFreq: 780,
            filterFreqEnd: 340,
            filterQ: 0.65,
            wetSend: 0.34,
        });
        playFilteredNoise(v, {
            color: "pink",
            delay: 0.01,
            attack: 0.018,
            decay: 0.34,
            gain: 0.18 + scale * 0.08,
            filterType: "bandpass",
            filterFreq: 2400,
            filterFreqEnd: 1100,
            filterQ: 0.8,
            pan: v.rng() < 0.5 ? -0.22 : 0.22,
            wetSend: 0.32,
        });
        playBuffer(v, {
            buffer: v.bank.leafRustle,
            delay: 0.008,
            randomOffset: true,
            rate: vary(v.rng, 0.72, 0.05),
            decay: 0.15,
            gain: 0.14 + scale * 0.05,
            filterType: "bandpass",
            filterFreq: 1450,
            filterQ: 1.1,
        });
        return;
    }

    // Inland Nature: crisp forest leaf rustle + grounded foliage settle + gentle breeze
    playBuffer(v, {
        buffer: v.bank.leafRustle,
        randomOffset: true,
        loop: true,
        attack: 0.012,
        decay: 0.26 + scale * 0.1,
        rate: vary(v.rng, 0.96, 0.08),
        gain: 0.38 + scale * 0.14,
        filterType: "highpass",
        filterFreq: 620,
        wetSend: 0.24,
    });
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        rate: vary(v.rng, 0.86, 0.06),
        decay: 0.07,
        gain: 0.2 + scale * 0.06,
        filterType: "lowpass",
        filterFreq: 1350,
    });
    playFilteredNoise(v, {
        color: "parchment",
        delay: 0.008,
        attack: 0.015,
        decay: 0.22,
        gain: 0.12 + scale * 0.05,
        filterType: "bandpass",
        filterFreq: 720,
        filterFreqEnd: 1450,
        filterQ: 1.1,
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

/** `CounterAttack` — Tactile Wilderness-style suede/leather snap + silk air sweep + muted organic choir/bow second beat. */
export function synthCounterAttack(v: VoiceRenderCtx, _t: CueTrigger): void {
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        rate: vary(v.rng, 0.94, 0.03),
        decay: 0.11,
        gain: 0.46,
        filterType: "highpass",
        filterFreq: 150,
        wetSend: 0.22,
    });
    playBuffer(v, {
        buffer: v.bank.taikoDrum[0],
        delay: 0.004,
        rate: vary(v.rng, 1.06, 0.035),
        decay: 0.085,
        gain: 0.3,
        filterType: "bandpass",
        filterFreq: 260,
        filterQ: 0.85,
        wetSend: 0.2,
    });
    playFilteredNoise(v, {
        color: "parchment",
        delay: 0.003,
        attack: 0.005,
        decay: 0.085,
        gain: 0.2,
        filterType: "bandpass",
        filterFreq: 1050,
        filterFreqEnd: 2550,
        filterQ: 1.25,
        pan: -0.18,
    });
    playStereoWhoosh(v, { direction: 1, delay: 0.006, decay: 0.11, gain: 0.22, bright: false });
    playBuffer(v, {
        buffer: v.bank.bowLoose,
        delay: 0.02,
        rate: vary(v.rng, 1.06, 0.03),
        decay: 0.09,
        gain: 0.2,
        filterType: "lowpass",
        filterFreq: 2300,
        pan: 0.2,
        wetSend: 0.18,
    });
    playTone(v, {
        wave: v.bank.choirWave,
        type: "sine",
        freq: 293.66,
        freqEnd: 329.63,
        delay: 0.018,
        attack: 0.028,
        decay: 0.18,
        gain: 0.13,
        filterType: "lowpass",
        filterFreq: 880,
        filterQ: 0.7,
        pan: 0.14,
        wetSend: 0.32,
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
 * `KillStreak` — Dramatically escalating Multi-Kill Fanfare (`subtype`: `1..8`).
 * Builds cleanly from `×1..×3` into exaggerated blockbuster overdrive at `×4`, `×5`, and `×6+`!
 */
export function synthKillStreak(v: VoiceRenderCtx, t: CueTrigger): void {
    const tier = clamp(Math.round(t.subtype), 1, 8);
    const level = clamp((tier - 1) / 5, 0, 1.35);
    const baseIdx = clamp(tier + 2, 3, MAJOR9_D.length - 4);
    const chord =
        tier >= 4
            ? [MAJOR9_D[baseIdx], MAJOR9_D[baseIdx + 1], MAJOR9_D[baseIdx + 2], MAJOR9_D[baseIdx + 3]]
            : tier === 3
              ? [MAJOR9_D[baseIdx], MAJOR9_D[baseIdx + 1], MAJOR9_D[baseIdx + 2]]
              : [MAJOR9_D[baseIdx], MAJOR9_D[baseIdx + 2]];

    // Primary cinema drum slam (doubles up at tier >= 4)
    playTaikoHit(v, {
        heavy: tier >= 3,
        pitch: 1.06 - level * 0.12,
        gain: 0.46 + Math.min(0.22, level * 0.18),
        rimCrack: 0.55 + Math.min(0.35, level * 0.28),
        wetSend: 0.42,
    });
    if (tier >= 4) {
        playTaikoHit(v, {
            heavy: true,
            pitch: 0.88,
            delay: 0.095,
            gain: 0.52 + Math.min(0.14, level * 0.1),
            rimCrack: 0.72,
            wetSend: 0.52,
        });
    }

    // Heroic brass stab (rises a celebratory major third at tier >= 4, adds fifth harmony at tier >= 3)
    playBrassEnsemble(v, {
        freq: chord[0] * 0.5,
        freqEnd: tier >= 4 ? chord[0] * 0.625 : undefined,
        delay: 0.015,
        attack: 0.02,
        hold: 0.05 + Math.min(0.06, level * 0.05),
        decay: 0.34 + Math.min(0.36, level * 0.28),
        gain: 0.3 + Math.min(0.16, level * 0.12),
        brightness: 1.15 + Math.min(0.45, level * 0.34),
        goldenHall: true,
    });
    if (tier >= 3) {
        playBrassEnsemble(v, {
            freq: chord[0] * 0.75,
            delay: 0.045,
            attack: 0.022,
            hold: 0.06,
            decay: 0.44 + Math.min(0.24, level * 0.2),
            gain: 0.26 + Math.min(0.12, level * 0.08),
            brightness: 1.24,
            goldenHall: true,
        });
    }

    // Celesta sparkle ladder
    chord.forEach((freq, i) => {
        playCasinoChime(v, {
            freq,
            delay: 0.015 + i * 0.04,
            decay: 0.38 + i * 0.08,
            gain: 0.24 + Math.min(0.12, level * 0.08),
            sparkle: 0.55 + Math.min(0.42, level * 0.35),
            pan: -0.45 + (chord.length > 1 ? (0.9 * i) / (chord.length - 1) : 0.45),
            shimmerSend: 0.68,
        });
    });

    // Tier 4+: Hype steel slash + soaring string swell
    if (tier >= 4) {
        playSteelImpact(v, { heavy: false, pitch: 1.26, delay: 0.008, gain: 0.28, wetSend: 0.36 });
        playStringSwell(v, chord.slice(0, 3), {
            delay: 0.02,
            attack: 0.04,
            hold: 0.06,
            decay: 0.56,
            gain: 0.26,
            brightness: 1.28,
        });
    }

    // Tier 5+: Cinema braam overdrive + upward whoosh + golden harp gliss + choir halo + sub drop
    if (tier >= 5) {
        playCinemaBraam(v, {
            freq: 146.83, // D3
            delay: 0.01,
            attack: 0.024,
            hold: 0.08,
            decay: 0.62,
            gain: 0.42,
            drive: 1.15,
        });
        playStereoWhoosh(v, { direction: 1, delay: 0.01, decay: 0.24, gain: 0.26, bright: true });
        playHarpGliss(v, chord, {
            delay: 0.03,
            stepSec: 0.028,
            gain: 0.28,
            decay: 0.72,
            shimmerSend: 0.72,
        });
        playChoirPad(v, chord.slice(0, 3), {
            delay: 0.06,
            attack: 0.09,
            decay: 0.78,
            gain: 0.24,
            goldenHall: true,
        });
        playSubDrop(v, 112, 36, 0.46, 0.36, 0.01);
    }

    // Tier 6+: Full GODLIKE pyrotechnic climax (blast crack + sub braam + FM growl + coin jackpot + octave crown)
    if (tier >= 6) {
        playCinematicBlast(v, { scale: 0.48, delay: 0.005, tailSec: 0.55, gain: 0.44 });
        playCinemaBraam(v, {
            freq: 73.42, // D2 sub-octave
            delay: 0.03,
            attack: 0.03,
            hold: 0.12,
            decay: 0.82,
            gain: 0.48,
            drive: 1.25,
        });
        playFmTone(v, {
            carrierType: "sawtooth",
            modType: "triangle",
            carrierFreq: 124,
            carrierFreqEnd: 42,
            modRatio: 1.41,
            modIndex: 4.0,
            modIndexEnd: 0.6,
            delay: 0.02,
            attack: 0.035,
            decay: 0.58,
            gain: 0.24,
            wetSend: 0.34,
        });
        playCoinShower(v, {
            count: 5,
            delay: 0.08,
            spacing: 0.036,
            pitch: 1.12,
            pitchClimb: 0.06,
            gain: 0.24,
            spread: 0.64,
        });
        playCasinoChime(v, {
            freq: Math.min(2600, chord[chord.length - 1] * 2),
            delay: 0.11,
            decay: 0.72,
            gain: 0.24,
            sparkle: 0.95,
            shimmerSend: 0.82,
        });
    }
}

/**
 * `PlayerEliminated` — Composed 3-act kingdom fall differentiated by victim archetype (`0=Tribe`, `1=Nation`, `2=Human`):
 *   Act 1 (0–180ms):   Kingdom collapse impact.
 *   Act 2 (85–580ms):  Visceral organic `deathRattle` exhale.
 *   Act 3 (190–1120ms): Startled `doveFoley` wingbeats & mournful coo rising above the ruins + solemn harmony.
 */
export function synthPlayerEliminated(v: VoiceRenderCtx, t: CueTrigger): void {
    const subtype = Math.round(t.subtype);
    const kind = subtype & (EliminationAudioSubtype.Bounty - 1);
    const isHuman = kind === EliminationAudioSubtype.Human;
    const isNation = kind === EliminationAudioSubtype.Nation;

    // Act 1: Collapse impact
    if (isHuman) {
        playCinematicBlast(v, { scale: 0.7, tailSec: 0.68, gain: 0.52 });
        playSteelImpact(v, { heavy: true, pitch: 0.78, delay: 0.015, gain: 0.42, wetSend: 0.52 });
    } else if (isNation) {
        playTaikoHit(v, { heavy: true, pitch: 0.86, gain: 0.58, rimCrack: 0.55, wetSend: 0.48 });
        playBuffer(v, { buffer: v.bank.stoneClick[1], delay: 0.012, rate: 0.72, gain: 0.34, wetSend: 0.35 });
        playSteelImpact(v, { heavy: true, pitch: 0.88, delay: 0.02, gain: 0.34, wetSend: 0.44 });
    } else {
        playTaikoHit(v, { heavy: true, pitch: 0.96, gain: 0.48, rimCrack: 0.5, wetSend: 0.42 });
        playBuffer(v, { buffer: v.bank.stoneClick[1], delay: 0.012, rate: 0.78, gain: 0.32, wetSend: 0.35 });
        playFilteredNoise(v, {
            color: "crackle",
            delay: 0.015,
            attack: 0.008,
            decay: 0.28,
            gain: 0.22,
            filterType: "lowpass",
            filterFreq: 950,
            filterFreqEnd: 180,
            wetSend: 0.3,
        });
    }

    // Act 2: Primal visceral deathrattle exhale
    playBuffer(v, {
        buffer: v.bank.deathRattle,
        delay: isHuman ? 0.11 : 0.085,
        rate: vary(v.rng, isHuman ? 0.92 : isNation ? 0.98 : 1.06, 0.04),
        decay: 0.52,
        gain: isHuman ? 0.48 : isNation ? 0.42 : 0.36,
        filterType: "lowpass",
        filterFreq: 2600,
        pan: -0.14,
        wetSend: 0.44,
    });

    // Act 3: Startled dove/pigeon flight & mournful coo + solemn funeral glue
    playBuffer(v, {
        buffer: v.bank.doveFoley,
        delay: isHuman ? 0.24 : 0.19,
        rate: vary(v.rng, isHuman ? 0.98 : 1.04, 0.03),
        decay: 0.88,
        gain: isHuman ? 0.44 : isNation ? 0.38 : 0.34,
        wetSend: 0.48,
    });

    if (isHuman) {
        playBrassEnsemble(v, {
            freq: 146.83,
            freqEnd: 110.0,
            delay: 0.05,
            attack: 0.03,
            hold: 0.1,
            decay: 0.85,
            gain: 0.4,
            brightness: 0.9,
            goldenHall: false,
        });
        playOrganChord(v, [146.83, 174.61, 220.0], {
            delay: 0.16,
            attack: 0.09,
            hold: 0.08,
            decay: 0.95,
            gain: 0.26,
        });
        playChoirPad(v, [146.83, 220.0], {
            delay: 0.22,
            attack: 0.12,
            decay: 1.0,
            gain: 0.22,
            filterFreq: 1050,
            goldenHall: false,
        });
    } else if (isNation) {
        playBrassEnsemble(v, {
            freq: 164.81,
            freqEnd: 146.83,
            delay: 0.05,
            attack: 0.025,
            hold: 0.04,
            decay: 0.55,
            gain: 0.32,
            brightness: 0.88,
            goldenHall: false,
        });
        playChoirPad(v, [146.83, 174.61], {
            delay: 0.16,
            attack: 0.08,
            decay: 0.65,
            gain: 0.18,
            filterFreq: 950,
            goldenHall: false,
        });
    } else {
        playTone(v, {
            wave: v.bank.choirWave,
            type: "sine",
            freq: 146.83,
            freqEnd: 110.0,
            delay: 0.09,
            attack: 0.05,
            decay: 0.48,
            gain: 0.18,
            filterType: "lowpass",
            filterFreq: 720,
            filterQ: 0.7,
            wetSend: 0.38,
        });
    }
}

/**
 * `StreakStinger` — Tight, strictly in-tune D Major9 / D Aeolian stingers (`KillStreak`-grade harmony).
 * Bit-packed `subtype` (`(step << 4) | kind`):
 *   - `kind`: `0` Naval, `1` Nuclear, `2` Upgrade, `3` Capture, `4` Landing,
 *             `5` ComboOffense, `6` ComboDefense, `7` TerritoryAdvance.
 *   - `step`: `1..8` milestone escalation snapped strictly to `D` musical intervals (zero microtonal detune).
 */
export function synthStreakStinger(v: VoiceRenderCtx, t: CueTrigger): void {
    const rawSub = Math.max(0, Math.round(t.subtype));
    const kind = rawSub <= 7 ? rawSub : rawSub & 0x0f;
    const step = rawSub >= 16 ? clamp((rawSub >> 4) & 0x0f, 1, 8) : clamp(Math.round(t.intensity * 8), 1, 8);
    const ratio = (step - 1) / 7;

    const dMajRoots = [293.66, 329.63, 369.99, 440.0]; // D4, E4, F#4, A4
    const dFifths = [440.0, 493.88, 587.33, 659.25];   // A4, B4, D5, E5
    const dTops = [587.33, 659.25, 739.99, 880.0, 987.77, 1174.66, 1318.51, 1479.98]; // D5..F#6
    const rootIdx = clamp(Math.floor((step - 1) / 2), 0, 3);
    const root = dMajRoots[rootIdx];
    const fifth = dFifths[rootIdx];
    const topNote = dTops[step - 1];

    if (kind === StreakStingerSubtype.Naval) {
        // 0 · NavalStreak: surf splash + crisp taiko + strictly in-tune brass fourth/fifth + strings
        playLiquidSplash(v, { gain: 0.22, decay: 0.24, pitch: 1.04 });
        playTaikoHit(v, { heavy: false, pitch: 1.02, gain: 0.34, rimCrack: 0.35 });
        playBrassEnsemble(v, {
            freq: root,
            freqEnd: fifth,
            delay: 0.016,
            attack: 0.02,
            hold: 0.04,
            decay: 0.28,
            gain: 0.26 + ratio * 0.06,
            brightness: 1.12 + ratio * 0.2,
            goldenHall: true,
        });
        playStringSwell(v, [root, topNote], {
            delay: 0.025,
            attack: 0.03,
            decay: 0.32,
            gain: 0.2,
            brightness: 1.18,
        });
        return;
    }

    if (kind === StreakStingerSubtype.Nuclear) {
        // 1 · NuclearStreak: Geiger ticks + heavy steel seal + in-tune D2 braam + pure sonar octave
        playGeigerBurst(v, { delay: 0.0, decay: 0.24, gain: 0.24, hum: false });
        playSteelImpact(v, { heavy: true, pitch: 0.88, delay: 0.01, gain: 0.32, wetSend: 0.34 });
        playCinemaBraam(v, {
            freq: 146.83, // D3
            delay: 0.02,
            attack: 0.022,
            hold: 0.05,
            decay: 0.38,
            gain: 0.36,
        });
        playFmTone(v, {
            carrierFreq: 587.33,
            carrierFreqEnd: 880.0,
            modRatio: 1.0,
            modIndex: 0.14,
            modIndexEnd: 0.03,
            delay: 0.03,
            attack: 0.008,
            decay: 0.28,
            gain: 0.16,
            wetSend: 0.32,
        });
        return;
    }

    if (kind === StreakStingerSubtype.Upgrade) {
        // 2 · UpgradeStreak: steel tap + compact taiko + organized D Maj triad + 2 clean coins
        playSteelImpact(v, { heavy: false, pitch: 1.18, gain: 0.22, wetSend: 0.24 });
        playTaikoHit(v, { heavy: false, pitch: 1.1, delay: 0.006, gain: 0.3, rimCrack: 0.3 });
        playStringSwell(v, [293.66, 369.99, 440.0], {
            delay: 0.018,
            attack: 0.028,
            decay: 0.34,
            gain: 0.24,
            brightness: 1.24,
        });
        playCoinShower(v, { count: 2, delay: 0.03, spacing: 0.045, pitch: 1.08, gain: 0.18, spread: 0.42 });
        return;
    }

    if (kind === StreakStingerSubtype.Capture) {
        // 3 · StructureCaptureStreak: fortress taiko + steel lock + heroic D4->A4 brass + matching chime
        playTaikoHit(v, { heavy: step >= 4, pitch: 1.0, gain: 0.42, rimCrack: 0.48 });
        playSteelImpact(v, { heavy: false, pitch: 1.16, delay: 0.008, gain: 0.24, wetSend: 0.28 });
        playBrassEnsemble(v, {
            freq: 293.66,
            delay: 0.018,
            attack: 0.018,
            hold: 0.035,
            decay: 0.28,
            gain: 0.26,
            brightness: 1.15,
            goldenHall: true,
        });
        playBrassEnsemble(v, {
            freq: 440.0,
            delay: 0.04,
            attack: 0.02,
            hold: 0.04,
            decay: 0.34,
            gain: 0.24 + ratio * 0.06,
            brightness: 1.22,
            goldenHall: true,
        });
        playCasinoChime(v, { freq: topNote, delay: 0.042, decay: 0.34, gain: 0.18, sparkle: 0.42 });
        return;
    }

    if (kind === StreakStingerSubtype.Landing) {
        // 4 · LandingStreak: surf splash + amphibious twin drum + strictly in-tune A3 -> D4 lift
        playLiquidSplash(v, { gain: 0.24, decay: 0.26, pitch: 1.02 });
        playTaikoHit(v, { heavy: false, pitch: 1.0, delay: 0.012, gain: 0.34, rimCrack: 0.42 });
        playTaikoHit(v, { heavy: false, pitch: 1.12, delay: 0.075, gain: 0.28, rimCrack: 0.32 });
        playBrassEnsemble(v, {
            freq: 220.0, // A3
            freqEnd: 293.66, // D4
            delay: 0.028,
            attack: 0.022,
            hold: 0.04,
            decay: 0.28,
            gain: 0.26 + ratio * 0.06,
            brightness: 1.14,
            goldenHall: true,
        });
        playStringSwell(v, [293.66, 440.0], {
            delay: 0.032,
            attack: 0.032,
            decay: 0.32,
            gain: 0.2,
        });
        return;
    }

    if (kind === StreakStingerSubtype.ComboOffense) {
        // 5 · AttackCombo (Offense): whoosh + kinetic bow snap + steel slash + rising D Maj triad
        playStereoWhoosh(v, { direction: 1, decay: 0.12, gain: 0.22, bright: true });
        playBuffer(v, { buffer: v.bank.bowLoose, delay: 0.004, rate: 1.06, decay: 0.1, gain: 0.28, pan: -0.22 });
        playSteelImpact(v, { heavy: false, pitch: 1.2, delay: 0.014, gain: 0.22, pan: 0.26, wetSend: 0.24 });
        playStringSwell(v, [root, fifth, topNote], {
            delay: 0.02,
            attack: 0.024,
            decay: 0.28,
            gain: 0.22,
            brightness: 1.26,
        });
        return;
    }

    if (kind === StreakStingerSubtype.ComboDefense) {
        // 6 · AttackCombo (Defense): resolute taiko + heavy shield + solemn organ fifth + firm A3 horn
        playTaikoHit(v, { heavy: true, pitch: 0.92, gain: 0.42, rimCrack: 0.35 });
        playSteelImpact(v, { heavy: true, pitch: 0.94, delay: 0.01, gain: 0.28, wetSend: 0.3 });
        playOrganChord(v, [146.83, 220.0, 293.66], {
            delay: 0.022,
            attack: 0.025,
            decay: 0.36,
            gain: 0.24,
        });
        playBrassEnsemble(v, {
            freq: 220.0,
            delay: 0.028,
            attack: 0.02,
            hold: 0.03,
            decay: 0.28,
            gain: 0.22 + ratio * 0.05,
            brightness: 1.05,
            goldenHall: true,
        });
        return;
    }

    // 7 · TerritoryAdvance (+50 / +100 / +250... TILES): crisp breeze + leaf brush + soaring D Maj9 strings
    playStereoWhoosh(v, { direction: 1, decay: 0.14, gain: 0.2, bright: true });
    playBuffer(v, {
        buffer: v.bank.leafRustle,
        randomOffset: true,
        delay: 0.004,
        decay: 0.16,
        gain: 0.24,
        filterType: "highpass",
        filterFreq: 700,
    });
    playStringSwell(v, [293.66, 369.99, 587.33], {
        delay: 0.016,
        attack: 0.032,
        decay: 0.36,
        gain: 0.24,
        brightness: 1.22,
    });
    if (step >= 3) {
        playCasinoChime(v, { freq: topNote, delay: 0.032, decay: 0.26, gain: 0.15, sparkle: 0.35 });
    }
}
