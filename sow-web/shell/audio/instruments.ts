/**
 * AAA Studio Macro-Instruments (`instruments.ts`).
 *
 * High-level musical & foley building blocks shared across all gameplay and UI
 * recipes. Every instrument combines physical-modeling micro-buffers, custom
 * Fourier wavetables, stereo width, transient shaping, and dual studio reverbs
 * (`arenaIR` + `casinoHallIR`) so cues feel Supercell / Lilith / Casino-grade
 * rather than synthetic oscillators.
 */

import {
    CELESTA_REF_HZ,
    clamp,
    GOLD_COIN_REF_HZ,
    HARP_REF_HZ,
    playBuffer,
    playFilteredNoise,
    playFmTone,
    playSubDrop,
    playTone,
    vary,
    type VoiceRenderCtx,
} from "./dsp.ts";
import { BRONZE_BELL_REF_HZ, LUTE_REF_HZ, TIMPANI_REF_HZ } from "./synth_bank.ts";

// ── 1. Tactile Wood / Ivory / Stone / Brass UI Pop ───────────────────────────

export interface TactilePopOptions {
    material: "wood" | "stone" | "brass";
    /** Base pitch multiplier (1.0 = natural, >1 brighter, <1 deeper). */
    pitch?: number;
    /** Optional upward/downward spring pitch ratio for bouncy UI pop. */
    popBend?: number;
    /** Optional subtle warm marimba note Hz blended behind the foley click. */
    noteHz?: number;
    delay?: number;
    gain: number;
    pan?: number;
    shimmerSend?: number;
}

/**
 * Signature Supercell / Lilith tactile UI sound: combines a pre-baked physical
 * mallet/stone/latch foley transient with a tight pitch-bent body pop and
 * optional woody marimba harmonic warmth. Never sounds like a raw sine beep.
 */
export function playTactilePop(v: VoiceRenderCtx, opt: TactilePopOptions): void {
    const delay = opt.delay ?? 0;
    const pitch = vary(v.rng, opt.pitch ?? 1.0, 0.035);
    const variant = Math.floor(v.rng() * 3);

    const buf =
        opt.material === "wood"
            ? v.bank.woodThock[variant % 3]
            : opt.material === "stone"
              ? v.bank.stoneClick[variant % 2]
              : v.bank.brassLatch[variant % 2];

    // Layer 1: Physical surface foley transient
    playBuffer(v, {
        buffer: buf,
        delay,
        rate: pitch,
        rateEnd: opt.popBend ? pitch * opt.popBend : undefined,
        decay: opt.material === "wood" ? 0.088 : 0.1,
        gain: opt.gain * 0.85,
        filterType: "lowpass",
        filterFreq: opt.material === "brass" ? 5200 : 4200,
        pan: opt.pan,
        shimmerSend: opt.shimmerSend ?? 0.06,
    });

    // Layer 2: Tight tactile low-mid "thock/bubble" body (22 ms, warm wood/stone weight)
    const bodyStart = opt.material === "brass" ? 215 : opt.material === "stone" ? 168 : 192;
    const bodyEnd = opt.popBend && opt.popBend > 1 ? bodyStart * 1.32 : bodyStart * 0.56;
    playTone(v, {
        wave: v.bank.marimbaWave,
        type: "triangle",
        freq: bodyStart * pitch,
        freqEnd: bodyEnd * pitch,
        delay,
        attack: 0.002,
        decay: 0.022,
        gain: opt.gain * 0.28,
        filterType: "lowpass",
        filterFreq: 720,
        pan: opt.pan,
    });

    // Layer 3: Subtle brief woody marimba sheen (42 ms, zero lingering beep)
    if (opt.noteHz) {
        playTone(v, {
            wave: v.bank.marimbaWave,
            type: "triangle",
            freq: vary(v.rng, opt.noteHz, 0.003),
            freqStart: opt.noteHz * (opt.popBend && opt.popBend < 1 ? 1.04 : 0.95),
            pitchSnapTime: 0.012,
            delay: delay + 0.002,
            attack: 0.0025,
            decay: 0.044,
            gain: opt.gain * 0.17,
            filterType: "lowpass",
            filterFreq: 1850,
            pan: opt.pan,
            shimmerSend: opt.shimmerSend ?? 0.12,
        });
    }
}

// ── 2. Luxury Casino / Supercell Celesta & Sparkle Chime ─────────────────────

export interface CasinoChimeOptions {
    freq: number;
    delay?: number;
    decay?: number;
    gain: number;
    /** Adds wide stereo octave shimmer glitter (0..1). */
    sparkle?: number;
    pan?: number;
    shimmerSend?: number;
}

/**
 * Lush glassy Celesta / Vibraphone bell pitched cleanly from `celestaBell` +
 * optional wide stereo octave shimmer blooming into the golden hall.
 */
export function playCasinoChime(v: VoiceRenderCtx, opt: CasinoChimeOptions): void {
    const delay = opt.delay ?? 0;
    const baseRate = clamp(opt.freq / CELESTA_REF_HZ, 0.25, 3.2);
    const sparkle = opt.sparkle ?? 0.45;
    const pan = opt.pan ?? 0;

    // Warm silky fundamental mallet strike
    playBuffer(v, {
        buffer: v.bank.celestaBell,
        delay,
        rate: vary(v.rng, baseRate, 0.0035),
        decay: opt.decay ?? 0.56,
        gain: opt.gain,
        filterType: "lowpass",
        filterFreq: 6800,
        pan,
        shimmerSend: opt.shimmerSend ?? 0.44,
    });

    // Wide stereo upper-octave fairy-dust shimmer (gentle LP cap prevents harsh piercing highs)
    if (sparkle > 0.05 && baseRate * 2 <= 3.35) {
        const oppPan = Math.abs(pan) > 0.15 ? -pan * 0.9 : (v.rng() > 0.5 ? 0.42 : -0.42);
        playBuffer(v, {
            buffer: v.bank.celestaBell,
            delay: delay + 0.011,
            rate: baseRate * 2.003,
            decay: (opt.decay ?? 0.48) * 0.52,
            gain: opt.gain * 0.2 * sparkle,
            filterType: "bandpass",
            filterFreq: 3200,
            filterQ: 0.7,
            pan: clamp(oppPan, -0.85, 0.85),
            shimmerSend: 0.6,
        });
    }
}

// ── 3. Karplus-Strong Concert Harp Pluck & Glissando ─────────────────────────

export interface HarpPluckOptions {
    freq: number;
    delay?: number;
    decay?: number;
    gain: number;
    pan?: number;
    shimmerSend?: number;
}

/** Plays a single Karplus-Strong physical plucked harp string at exact pitch. */
export function playHarpPluck(v: VoiceRenderCtx, opt: HarpPluckOptions): void {
    const rate = clamp(opt.freq / HARP_REF_HZ, 0.35, 3.8);
    playBuffer(v, {
        buffer: v.bank.harpPluck,
        delay: opt.delay ?? 0,
        rate: vary(v.rng, rate, 0.004),
        decay: opt.decay ?? 0.72,
        gain: opt.gain,
        pan: opt.pan,
        shimmerSend: opt.shimmerSend ?? 0.44,
    });
}

/**
 * Rapid sweeping stereo orchestral harp glissando (`L → R` or `R → L`).
 * Signature flourish for building completions, alliances, purchases, and victories.
 */
export function playHarpGliss(
    v: VoiceRenderCtx,
    notes: readonly number[],
    opt: {
        delay?: number;
        stepSec?: number;
        gain: number;
        decay?: number;
        panStart?: number;
        panEnd?: number;
        shimmerSend?: number;
    },
): void {
    const baseDelay = opt.delay ?? 0;
    const step = opt.stepSec ?? 0.036;
    const panStart = opt.panStart ?? -0.45;
    const panEnd = opt.panEnd ?? 0.45;
    const lastIdx = Math.max(1, notes.length - 1);

    for (let i = 0; i < notes.length; i++) {
        const u = i / lastIdx;
        // Subtle human timing rubato & crescendo toward the top sparkle note
        const jitter = (v.rng() - 0.5) * 0.004;
        const vel = 0.78 + 0.32 * u;
        playHarpPluck(v, {
            freq: notes[i],
            delay: baseDelay + i * step + Math.max(0, jitter),
            decay: (opt.decay ?? 0.65) + u * 0.25,
            gain: opt.gain * vel,
            pan: panStart + (panEnd - panStart) * u,
            shimmerSend: opt.shimmerSend ?? 0.52,
        });
    }
}

// ── 4. Casino Gold Coin Shower ───────────────────────────────────────────────

export interface CoinShowerOptions {
    /** Number of individual physical coins (1..7). */
    count: number;
    delay?: number;
    /** Base interval between coin clinks in seconds (default 0.038). */
    spacing?: number;
    /** Pitch center (1.0 = sovereign gold, 1.15 = bright sparkling coins). */
    pitch?: number;
    /** Progressive ascending pitch climb per coin for slot-machine excitement. */
    pitchClimb?: number;
    gain: number;
    spread?: number;
}

const COIN_SCALE_HZ = [1760.0, 1975.53, 2349.32, 2637.02, 2959.96, 3520.0, 3951.07, 4698.64];

/**
 * Cascading physical gold coin clinks strictly quantized to `D Major9` (`A6..D8`).
 * Delivers Supercell / casino sparkle without microtonal pitch clashes against chords.
 */
export function playCoinShower(v: VoiceRenderCtx, opt: CoinShowerOptions): void {
    const count = clamp(Math.round(opt.count), 1, 8);
    const baseDelay = opt.delay ?? 0;
    const spacing = opt.spacing ?? 0.038;
    const climb = opt.pitchClimb ?? 0.035;
    const spread = opt.spread ?? 0.52;
    const baseIdx = (opt.pitch ?? 1.0) >= 1.11 ? 2 : (opt.pitch ?? 1.0) >= 1.05 ? 1 : 0;

    let t = baseDelay;
    for (let i = 0; i < count; i++) {
        const noteIdx = climb === 0
            ? clamp(baseIdx + (i % 3), 0, COIN_SCALE_HZ.length - 1)
            : clamp(baseIdx + i, 0, COIN_SCALE_HZ.length - 1);
        const targetHz = COIN_SCALE_HZ[noteIdx];
        const pan = (v.rng() * 2 - 1) * spread;
        const rate = clamp(vary(v.rng, targetHz / GOLD_COIN_REF_HZ, 0.0035), 0.5, 3.2);
        const accent = i === count - 1 ? 1.12 : 0.8 + v.rng() * 0.3;

        playBuffer(v, {
            buffer: v.bank.goldCoin[0],
            delay: t,
            rate,
            decay: 0.28 + v.rng() * 0.14,
            gain: opt.gain * accent,
            filterType: "bandpass",
            filterFreq: 3100,
            filterQ: 0.55,
            pan,
            shimmerSend: 0.42,
        });

        // Natural gravity/bounce spacing jitter
        t += spacing * (0.72 + v.rng() * 0.55);
    }
}



/**
 * Bright D Major9 gold-earn stem for composable pairing with kills, bounties, captures, and trades.
 */
export function playGoldEarn(
    v: VoiceRenderCtx,
    opt: { delay?: number; count?: number; gain?: number; chimeFreq?: number } = {},
): void {
    const delay = opt.delay ?? 0.04;
    const count = opt.count ?? 3;
    const gain = opt.gain ?? 0.25;
    playCoinShower(v, {
        count,
        delay,
        spacing: 0.042,
        pitch: 1.08,
        pitchClimb: 0.05,
        gain,
        spread: 0.46,
    });
    if (opt.chimeFreq) {
        playCasinoChime(v, {
            freq: opt.chimeFreq,
            delay: delay + 0.018,
            decay: 0.34,
            gain: gain * 0.72,
            sparkle: 0.55,
            shimmerSend: 0.5,
        });
    }
}

// ── 5. Stereo Orchestral Brass / War Horn Ensemble ───────────────────────────

export interface BrassEnsembleOptions {
    freq: number;
    freqEnd?: number;
    delay?: number;
    attack?: number;
    hold?: number;
    decay: number;
    gain: number;
    /** Brightness multiplier for the brass bell sweep (0.6 = dark horn, 1.4 = heroic trumpet). */
    brightness?: number;
    /** Stereo width of the 3-voice unison ensemble (default 0.38). */
    width?: number;
    /** Use lush hall shimmer (true for Victory/Alliance) vs arena reverb (false for War Horns). */
    goldenHall?: boolean;
}

/**
 * 3-voice stereo-detuned orchestral brass section using custom Fourier `brassWave`,
 * natural lip-embouchure upward pitch scoop (-22 cents -> 0 in 34 ms), brass breath
 * chiff transient, and sweeping resonant bell filter. Replaces raw NES sawtooths.
 */
export function playBrassEnsemble(v: VoiceRenderCtx, opt: BrassEnsembleOptions): void {
    const delay = opt.delay ?? 0;
    const attack = Math.max(0.016, opt.attack ?? 0.032);
    const hold = opt.hold ?? 0.04;
    const decay = Math.max(0.12, opt.decay);
    const bright = clamp(opt.brightness ?? 1.0, 0.5, 1.7);
    const width = opt.width ?? 0.36;

    // 3 detuned unison brass players across L / C / R (zero comb-filtering stagger)
    const voices = [
        { cents: 0, pan: 0, gainScale: 0.44 },
        { cents: -5.5, pan: -width, gainScale: 0.29 },
        { cents: 6.0, pan: width, gainScale: 0.29 },
    ];

    const startCutoff = clamp(opt.freq * 1.9 * bright, 220, 1400);
    const peakCutoff = clamp(opt.freq * 3.8 * bright, 540, 2400);
    const endCutoff = clamp(opt.freq * 2.1 * bright, 260, 1300);

    for (const voice of voices) {
        const f = opt.freq * Math.pow(2, voice.cents / 1200);
        // Embouchure scoop: real brass players lip slightly into the note over ~32 ms
        const fScoop = f * 0.988;

        playTone(v, {
            wave: v.bank.brassWave,
            type: "sawtooth",
            freq: f,
            freqStart: fScoop,
            pitchSnapTime: 0.032,
            freqEnd: opt.freqEnd ? opt.freqEnd * Math.pow(2, voice.cents / 1200) : undefined,
            delay,
            attack,
            hold,
            decay,
            gain: opt.gain * voice.gainScale,
            filterType: "lowpass",
            filterFreq: peakCutoff,
            filterFreqEnd: endCutoff,
            filterQ: 0.85,
            pan: voice.pan,
            wetSend: opt.goldenHall ? 0.12 : 0.36,
            shimmerSend: opt.goldenHall ? 0.42 : 0.06,
        });
    }

    // Subtle brass mouthpiece breath "chiff" at attack
    playFilteredNoise(v, {
        color: "pink",
        delay,
        attack: 0.009,
        decay: Math.min(0.08, attack * 2.1),
        gain: opt.gain * 0.12,
        filterType: "bandpass",
        filterFreq: clamp(startCutoff * 1.25, 420, 2100),
        filterFreqEnd: clamp(peakCutoff * 0.55, 340, 1450),
        filterQ: 1.4,
        wetSend: opt.goldenHall ? 0.08 : 0.22,
    });
}

// ── 6. Velvet Stereo Choir / Harmonic Pad ────────────────────────────────────

/** Lush stereo detuned pad (`choirWave`) for Victory, Alliance, Defeat, and Celebration tails. */
export function playChoirPad(
    v: VoiceRenderCtx,
    freqs: readonly number[],
    opt: {
        delay?: number;
        attack?: number;
        decay: number;
        gain: number;
        filterFreq?: number;
        goldenHall?: boolean;
    },
): void {
    const delay = opt.delay ?? 0;
    const attack = opt.attack ?? 0.075;
    const perNoteGain = opt.gain / Math.max(1, Math.sqrt(freqs.length));

    for (let i = 0; i < freqs.length; i++) {
        const pan = freqs.length > 1 ? -0.42 + (0.84 * i) / (freqs.length - 1) : 0;
        const f = freqs[i];
        playTone(v, {
            wave: v.bank.choirWave,
            type: "triangle",
            freq: f,
            detuneCents: (i % 2 === 0 ? -5.5 : 5.5),
            delay: delay + i * 0.012,
            attack,
            decay: opt.decay,
            gain: perNoteGain,
            filterType: "lowpass",
            filterFreq: opt.filterFreq ?? 1350,
            filterFreqEnd: (opt.filterFreq ?? 1350) * 0.45,
            filterQ: 0.7,
            pan,
            wetSend: opt.goldenHall ? 0.1 : 0.45,
            shimmerSend: opt.goldenHall ? 0.62 : 0.12,
        });
    }
}

// ── 7. Cinema War-Taiko Drum Impact ──────────────────────────────────────────

export interface TaikoHitOptions {
    /** `0` = punchy tactical war drum, `1` = monumental deep odaiko slam. */
    heavy?: boolean;
    pitch?: number;
    delay?: number;
    gain: number;
    /** Optional bright wooden rim crack for decisive commands (0..1). */
    rimCrack?: number;
    wetSend?: number;
    pan?: number;
}

/**
 * Monumental AAA war-drum hit: layers the physical `taikoDrum` membrane buffer
 * with an asymmetric tube-driven chest punch so bass hits hard on every speaker.
 */
export function playTaikoHit(v: VoiceRenderCtx, opt: TaikoHitOptions): void {
    const delay = opt.delay ?? 0;
    const heavy = Boolean(opt.heavy);
    const rate = vary(v.rng, opt.pitch ?? 1.0, 0.05);
    const dest = opt.pan ? v.createPanNode(opt.pan) : v.out;

    // Layer 1: Clean nonlinear Bessel taiko membrane + calfskin slap (no double-clipping)
    playBuffer(v, {
        buffer: v.bank.taikoDrum[heavy ? 1 : 0],
        delay,
        rate,
        gain: opt.gain * 0.88,
        wetSend: opt.wetSend ?? (heavy ? 0.36 : 0.2),
        dest,
    });

    // Layer 2: Focused warm sub-chest weight through gentle tube curve
    const subDrive = v.createWarmDrive();
    subDrive.connect(dest);
    playSubDrop(
        v,
        (heavy ? 108 : 132) * rate,
        (heavy ? 36 : 48) * rate,
        heavy ? 0.32 : 0.18,
        opt.gain * (heavy ? 0.48 : 0.34),
        delay,
        subDrive,
    );

    // Layer 3: Optional crisp wooden rim/stick crack
    if (opt.rimCrack && opt.rimCrack > 0.05) {
        playBuffer(v, {
            buffer: v.bank.woodThock[2],
            delay,
            rate: vary(v.rng, 1.3 * rate, 0.07),
            decay: 0.05,
            gain: opt.gain * 0.32 * opt.rimCrack,
            filterType: "bandpass",
            filterFreq: 1450,
            filterQ: 0.7,
            pan: opt.pan,
            wetSend: 0.16,
        });
    }
}

// ── 8. Forged Steel / Armor Clash ────────────────────────────────────────────

export interface SteelImpactOptions {
    /** `0` = bright sword/anvil clash, `1` = heavy battleship/armor hull strike. */
    heavy?: boolean;
    pitch?: number;
    delay?: number;
    gain: number;
    pan?: number;
    wetSend?: number;
}

/** Multi-layer forged steel clash (`steelClash` buffer + subtle high crystalline glint, zero FM pot-clang). */
export function playSteelImpact(v: VoiceRenderCtx, opt: SteelImpactOptions): void {
    const delay = opt.delay ?? 0;
    const heavy = Boolean(opt.heavy);
    const rate = vary(v.rng, opt.pitch ?? 1.0, 0.08);

    playBuffer(v, {
        buffer: v.bank.steelClash[heavy ? 1 : 0],
        delay,
        rate,
        gain: opt.gain * 0.88,
        filterType: "lowpass",
        filterFreq: heavy ? 4600 : 6800,
        pan: opt.pan,
        wetSend: opt.wetSend ?? 0.22,
    });

    // Whisper-soft high blade glint (>2.3 kHz harmonic shimmer, fast 65 ms fade)
    if (!heavy) {
        playFmTone(v, {
            carrierFreq: vary(v.rng, 2240, 0.08) * rate,
            carrierFreqEnd: 1860 * rate,
            modRatio: 2.0,
            modIndex: 0.38,
            modIndexEnd: 0.05,
            delay: delay + 0.002,
            attack: 0.0025,
            decay: 0.068,
            gain: opt.gain * 0.11,
            pan: opt.pan,
            wetSend: opt.wetSend ?? 0.18,
        });
    }
}

// ── 9. Hollywood 4-Stage Cinematic Explosion / Cannon Blast ────────────────────

export interface CinematicBlastOptions {
    /** Overall scale: 0.45 = deck cannon, 0.75 = ship sink/MIRV, 1.0 = Atom, 1.35 = Hydrogen. */
    scale: number;
    delay?: number;
    /** Duration of roaring fireball tail in seconds. */
    tailSec: number;
    /** Add secondary atmospheric pressure slapback (iconic Hydrogen double-shock). */
    doubleShock?: boolean;
    gain: number;
}

/**
 * 4-stage time-aligned Hollywood blast:
 *   1. 0 ms:   Tight gunpowder/EMP crack transient
 *   2. 4 ms:   Tube-saturated concussive chest shockwave
 *   3. 14 ms:  Wide stereo crackling fireball (`explosionCrackle`) sweeping down cleanly
 *   4. 45 ms:  Rolling canyon/arena reverb thunder tail
 */
export function playCinematicBlast(v: VoiceRenderCtx, opt: CinematicBlastOptions): void {
    const delay = opt.delay ?? 0;
    const s = clamp(opt.scale, 0.3, 1.5);
    const subDrive = v.createWarmDrive();
    subDrive.connect(v.out);

    // Stage 1: Crisp transient snap/crack (bandlimited so it cuts without hiss)
    playFilteredNoise(v, {
        color: "pink",
        delay,
        attack: 0.002,
        decay: 0.042 + s * 0.05,
        gain: opt.gain * (0.42 + s * 0.14),
        filterType: "bandpass",
        filterFreq: vary(v.rng, 1850 - s * 360, 0.12),
        filterFreqEnd: 340,
        filterQ: 0.85,
    });

    // Stage 2: Tube-saturated concussive shockwave punch (isolated on its own drive)
    const fStart = vary(v.rng, 155 - s * 34, 0.08);
    const fEnd = Math.max(22, 44 - s * 14);
    playSubDrop(v, fStart, fEnd, 0.16 + s * 0.42, opt.gain * (0.62 + s * 0.14), delay + 0.004, subDrive);

    // Warm chest-punch harmonic body
    playBuffer(v, {
        buffer: v.bank.taikoDrum[s >= 0.85 ? 1 : 0],
        delay: delay + 0.003,
        rate: vary(v.rng, clamp(1.15 - s * 0.32, 0.55, 1.22), 0.06),
        decay: 0.25 + s * 0.25,
        gain: opt.gain * 0.5,
    });

    // Stage 3: Wide stereo crackling fireball & masonry debris roar (clean headroom, no intermod fuzz)
    playFilteredNoise(v, {
        color: "crackle",
        delay: delay + 0.012,
        attack: 0.014,
        decay: opt.tailSec,
        gain: opt.gain * (0.52 + s * 0.12),
        filterType: "lowpass",
        filterFreq: clamp(2350 - s * 580, 820, 2600),
        filterFreqEnd: clamp(165 - s * 45, 80, 210),
        filterQ: 0.75,
        playbackRate: vary(v.rng, clamp(1.12 - s * 0.2, 0.65, 1.18), 0.07),
        wetSend: 0.36 + s * 0.14,
    });

    // Optional Stage 3b: Secondary pressure-wave shock slapback (Hydrogen Bomb)
    if (opt.doubleShock) {
        playSubDrop(v, 84, 24, 0.7, opt.gain * 0.52, delay + 0.165, subDrive);
        playFilteredNoise(v, {
            color: "crackle",
            delay: delay + 0.17,
            attack: 0.025,
            decay: opt.tailSec * 0.85,
            gain: opt.gain * 0.34,
            filterType: "lowpass",
            filterFreq: 760,
            filterFreqEnd: 95,
            wetSend: 0.52,
        });
    }

    // Stage 4: Rolling distant canyon thunder into arena space
    if (v.wet) {
        playFilteredNoise(v, {
            color: "brown",
            delay: delay + 0.04,
            attack: 0.035,
            decay: opt.tailSec * 0.92,
            gain: opt.gain * (0.3 + s * 0.12),
            filterType: "lowpass",
            filterFreq: 480,
            filterFreqEnd: 105,
            dest: v.wet,
        });
    }
}

// ── 10. Multi-Bubble Liquid Water Splash ─────────────────────────────────────

export function playLiquidSplash(
    v: VoiceRenderCtx,
    opt: {
        delay?: number;
        decay?: number;
        pitch?: number;
        gain: number;
        heavy?: boolean;
        wetSend?: number;
    },
): void {
    const delay = opt.delay ?? 0;
    playFilteredNoise(v, {
        color: "splash",
        delay,
        attack: 0.008,
        decay: opt.decay ?? 0.34,
        gain: opt.gain,
        filterType: "bandpass",
        filterFreq: vary(v.rng, opt.heavy ? 1150 : 1580, 0.14),
        filterFreqEnd: opt.heavy ? 360 : 540,
        filterQ: 0.85,
        playbackRate: vary(v.rng, opt.pitch ?? (opt.heavy ? 0.85 : 1.05), 0.08),
        wetSend: opt.wetSend ?? 0.26,
    });
    if (opt.heavy) {
        playSubDrop(v, vary(v.rng, 128, 0.08), 46, 0.18, opt.gain * 0.45, delay);
    }
}

// ── 11. Silky Stereo Directional Whoosh ──────────────────────────────────────

/** Wide silky air/cloth/card swipe with L/R staggered motion for tactile UX & banners. */
export function playStereoWhoosh(
    v: VoiceRenderCtx,
    opt: {
        /** `1` = ascending/opening (L→R), `-1` = descending/closing (R→L). */
        direction: 1 | -1;
        delay?: number;
        decay?: number;
        gain: number;
        /** Brighter silky shimmer for cards/magic vs warm cloth for banners. */
        bright?: boolean;
    },
): void {
    const delay = opt.delay ?? 0;
    const decay = opt.decay ?? 0.14;
    const dir = opt.direction;
    const startHz = dir === 1 ? (opt.bright ? 950 : 620) : (opt.bright ? 2900 : 1950);
    const endHz = dir === 1 ? (opt.bright ? 3400 : 2150) : (opt.bright ? 780 : 480);

    // Lead ear
    playFilteredNoise(v, {
        color: "parchment",
        delay,
        attack: Math.max(0.006, decay * 0.18),
        decay,
        gain: opt.gain * 0.62,
        filterType: "bandpass",
        filterFreq: startHz,
        filterFreqEnd: endHz,
        filterQ: 1.4,
        pan: dir === 1 ? -0.45 : 0.45,
        shimmerSend: opt.bright ? 0.22 : 0.08,
    });

    // Trailing ear (11 ms Haas motion creates vivid luxury stereo sweep!)
    playFilteredNoise(v, {
        color: "parchment",
        delay: delay + 0.011,
        attack: Math.max(0.006, decay * 0.2),
        decay: decay * 0.95,
        gain: opt.gain * 0.56,
        filterType: "bandpass",
        filterFreq: startHz * 1.12,
        filterFreqEnd: endHz * 1.08,
        filterQ: 1.4,
        pan: dir === 1 ? 0.45 : -0.45,
        shimmerSend: opt.bright ? 0.26 : 0.08,
    });
}

// ── 12. Bowed Orchestral String Swell (Zero Pluck) ───────────────────────────

/**
 * Lush detuned bowed string section (`stringWave`) with slow expressive bow
 * onset and smooth harmonic filter bloom — zero plucked transients.
 */
export function playStringSwell(
    v: VoiceRenderCtx,
    freqs: readonly number[],
    opt: {
        delay?: number;
        attack?: number;
        hold?: number;
        decay?: number;
        gain: number;
        brightness?: number;
        panSpread?: number;
        goldenHall?: boolean;
    },
): void {
    if (freqs.length === 0) return;
    const delay = opt.delay ?? 0;
    const attack = Math.max(0.016, opt.attack ?? 0.055);
    const hold = Math.max(0, opt.hold ?? 0.04);
    const decay = Math.max(0.08, opt.decay ?? 0.42);
    const bright = clamp(opt.brightness ?? 1.0, 0.5, 1.8);
    const spread = clamp(opt.panSpread ?? 0.46, 0, 0.85);
    const shimmer = opt.goldenHall !== false;
    const doublePair = freqs.length <= 3;
    const perVoiceGain = opt.gain / Math.max(1, Math.sqrt(freqs.length * (doublePair ? 1.7 : 1.0)));

    for (let i = 0; i < freqs.length; i++) {
        const basePan = freqs.length > 1 ? -spread + (2 * spread * i) / (freqs.length - 1) : 0;
        const f = Math.max(40, freqs[i]);
        const cutStart = clamp(f * 1.65 * bright, 280, 1450);
        const cutPeak = clamp(f * 2.75 * bright, 460, 2600);
        const cutEnd = clamp(f * 1.9 * bright, 320, 1750);
        const pairs = doublePair ? [-4.5, 4.5] : [i % 2 === 0 ? -4.0 : 4.0];

        for (let p = 0; p < pairs.length; p++) {
            const cents = pairs[p];
            const pan = doublePair ? clamp(basePan + (p === 0 ? -0.18 : 0.18), -0.85, 0.85) : basePan;
            playTone(v, {
                wave: v.bank.stringWave,
                type: "sawtooth",
                freq: f,
                detuneCents: cents,
                delay: delay + i * 0.008 + p * 0.004,
                attack,
                hold,
                decay,
                gain: perVoiceGain,
                filterType: "lowpass",
                filterFreqStart: cutStart,
                filterFreq: cutPeak,
                filterFreqEnd: cutEnd,
                filterQ: 0.72,
                vibratoHz: 5.0,
                vibratoCents: 5.5,
                vibratoDelay: 0.11,
                pan,
                wetSend: shimmer ? 0.14 : 0.38,
                shimmerSend: shimmer ? 0.56 : 0.1,
            });
        }
    }

    // Subtle bow-rosin onset texture so sustained notes breathe like acoustic strings
    playFilteredNoise(v, {
        color: "pink",
        delay,
        attack: 0.012,
        decay: Math.min(0.11, attack * 1.6),
        gain: opt.gain * 0.045,
        filterType: "bandpass",
        filterFreq: 1500,
        filterFreqEnd: 950,
        filterQ: 1.4,
        wetSend: shimmer ? 0.12 : 0.28,
    });
}

// ── 13. Cathedral Pipe Organ Chord ───────────────────────────────────────────

/** Solemn cathedral pipe organ (`organWave`) with gentle pipe-chiff breath in `arenaIR`. */
export function playOrganChord(
    v: VoiceRenderCtx,
    freqs: readonly number[],
    opt: {
        delay?: number;
        attack?: number;
        hold?: number;
        decay?: number;
        gain: number;
        brightness?: number;
    },
): void {
    if (freqs.length === 0) return;
    const delay = opt.delay ?? 0;
    const attack = Math.max(0.015, opt.attack ?? 0.036);
    const hold = Math.max(0, opt.hold ?? 0.08);
    const decay = Math.max(0.12, opt.decay ?? 0.58);
    const bright = clamp(opt.brightness ?? 1.0, 0.5, 1.6);
    const perNoteGain = opt.gain / Math.max(1, Math.sqrt(freqs.length));

    for (let i = 0; i < freqs.length; i++) {
        const f = Math.max(40, freqs[i]);
        const pan = freqs.length > 1 ? -0.34 + (0.68 * i) / (freqs.length - 1) : 0;
        playTone(v, {
            wave: v.bank.organWave,
            type: "sawtooth",
            freq: f,
            detuneCents: i % 2 === 0 ? -3.5 : 3.5,
            delay: delay + i * 0.01,
            attack,
            hold,
            decay,
            gain: perNoteGain,
            filterType: "lowpass",
            filterFreq: clamp(f * 2.8 * bright, 360, 2100),
            filterFreqEnd: clamp(f * 1.7 * bright, 240, 1250),
            filterQ: 0.75,
            pan,
            wetSend: 0.58,
            shimmerSend: 0.1,
        });
    }

    // Subtle wooden organ pipe chiff at wind-chest onset
    playFilteredNoise(v, {
        color: "pink",
        delay,
        attack: 0.014,
        decay: 0.055,
        gain: opt.gain * 0.16,
        filterType: "bandpass",
        filterFreq: 1800,
        filterFreqEnd: 1100,
        filterQ: 1.8,
        wetSend: 0.42,
    });
}

// ── 14. Primal Bone / Bamboo Breath Flute ────────────────────────────────────

/** Warm primal bone/bamboo flute with natural embouchure scoop and airy breath (Ancient). */
export function playBreathFlute(
    v: VoiceRenderCtx,
    opt: {
        freq: number;
        freqEnd?: number;
        delay?: number;
        attack?: number;
        decay?: number;
        gain: number;
        pan?: number;
        breath?: number;
    },
): void {
    const f = Math.max(110, opt.freq);
    const delay = opt.delay ?? 0;
    const attack = Math.max(0.016, opt.attack ?? 0.036);
    const decay = Math.max(0.08, opt.decay ?? 0.34);
    const breathMix = clamp(opt.breath ?? 0.28, 0.05, 0.65);

    playTone(v, {
        wave: v.bank.fluteWave,
        type: "sine",
        freq: f,
        freqStart: f * 0.988,
        pitchSnapTime: Math.min(0.032, attack * 0.8),
        freqEnd: opt.freqEnd,
        delay,
        attack,
        hold: 0.03,
        decay,
        gain: opt.gain * 0.88,
        filterType: "lowpass",
        filterFreq: clamp(f * 2.1, 240, 2200),
        filterQ: 0.7,
        vibratoHz: 5.2,
        vibratoCents: 9,
        vibratoDelay: 0.08,
        pan: opt.pan,
        wetSend: 0.32,
    });

    // Organic wind-hole breath noise tracking flute embouchure
    playFilteredNoise(v, {
        color: "pink",
        delay,
        attack: Math.max(0.01, attack * 0.7),
        decay: attack + decay * 0.78,
        gain: opt.gain * breathMix,
        filterType: "bandpass",
        filterFreq: clamp(f * 2.1, 420, 4800),
        filterFreqEnd: opt.freqEnd ? clamp(opt.freqEnd * 2.1, 420, 4800) : undefined,
        filterQ: 4.5,
        pan: opt.pan,
        wetSend: 0.28,
    });
}

// ── 15. Future Crystalline Supersynth / Glass Pad ────────────────────────────

/** Lush detuned sci-fi harmonic pad (`synthPadWave`) + upward crystalline shimmer sweep. */
export function playSciFiPad(
    v: VoiceRenderCtx,
    freqs: readonly number[],
    opt: {
        delay?: number;
        attack?: number;
        decay?: number;
        gain: number;
        sweepUp?: boolean;
    },
): void {
    if (freqs.length === 0) return;
    const delay = opt.delay ?? 0;
    const attack = Math.max(0.02, opt.attack ?? 0.085);
    const decay = Math.max(0.18, opt.decay ?? 0.72);
    const sweepUp = opt.sweepUp !== false;
    const perNoteGain = opt.gain / Math.max(1, Math.sqrt(freqs.length));

    for (let i = 0; i < freqs.length; i++) {
        const f = Math.max(55, freqs[i]);
        const pan = freqs.length > 1 ? -0.58 + (1.16 * i) / (freqs.length - 1) : 0;
        playTone(v, {
            wave: v.bank.synthPadWave,
            type: "sawtooth",
            freq: f,
            detuneCents: i % 2 === 0 ? -7 : 7,
            delay: delay + i * 0.014,
            attack,
            hold: 0.06,
            decay,
            gain: perNoteGain,
            filterType: "lowpass",
            filterFreq: sweepUp ? 620 : 2400,
            filterFreqEnd: sweepUp ? 2400 : 760,
            filterQ: 1.05,
            vibratoHz: 4.2,
            vibratoCents: 4.5,
            vibratoDelay: 0.12,
            pan,
            wetSend: 0.16,
            shimmerSend: 0.72,
        });
    }
}

// ── 16. Modern Tactical Cinema Braam ─────────────────────────────────────────

/** Modern hybrid sub-brass braam with controlled tube saturation and tight punch. */
export function playCinemaBraam(
    v: VoiceRenderCtx,
    opt: {
        freq: number;
        delay?: number;
        attack?: number;
        hold?: number;
        decay?: number;
        gain: number;
        drive?: number;
    },
): void {
    const f = clamp(opt.freq, 45, 260);
    const delay = opt.delay ?? 0;
    const attack = Math.max(0.014, opt.attack ?? 0.032);
    const hold = Math.max(0, opt.hold ?? 0.055);
    const decay = Math.max(0.16, opt.decay ?? 0.44);
    const driveGain = clamp(opt.drive ?? 1.0, 0.5, 1.4);

    const braamDrive = v.createWarmDrive();
    braamDrive.connect(v.out);

    const voices = [
        { mult: 1.0, cents: -6, gainScale: 0.52 },
        { mult: 1.0, cents: 6, gainScale: 0.44 },
        { mult: 2.0, cents: 0, gainScale: 0.34 },
    ];
    for (const voice of voices) {
        const hz = f * voice.mult;
        playTone(v, {
            wave: v.bank.brassWave,
            type: "sawtooth",
            freq: hz,
            detuneCents: voice.cents,
            delay,
            attack,
            hold,
            decay,
            gain: opt.gain * voice.gainScale * driveGain,
            filterType: "lowpass",
            filterFreq: clamp(f * 2.5, 180, 900),
            filterFreqEnd: clamp(f * 7.2, 420, 2600),
            filterQ: 1.1,
            dest: braamDrive,
            wetSend: 0.38,
        });
    }

    // Tight modern sub chest anchor
    playSubDrop(v, f, Math.max(32, f * 0.92), attack + hold + decay * 0.72, opt.gain * 0.48, delay, braamDrive);
}

// ── 17. Atomic Geiger-Müller Counter Burst ───────────────────────────────────

/** Authentic stochastic Geiger electrostatic clicks + optional 60 Hz reactor turbine hum. */
export function playGeigerBurst(
    v: VoiceRenderCtx,
    opt: {
        delay?: number;
        decay?: number;
        rate?: number;
        gain: number;
        hum?: boolean;
        pan?: number;
    },
): void {
    const delay = opt.delay ?? 0;
    const decay = Math.max(0.1, opt.decay ?? 0.55);

    playBuffer(v, {
        buffer: v.bank.geigerClicks,
        delay,
        rate: clamp(opt.rate ?? 1.0, 0.65, 1.6),
        randomOffset: true,
        loop: true,
        attack: 0.008,
        decay,
        gain: opt.gain,
        filterType: "highpass",
        filterFreq: 1400,
        pan: opt.pan,
        wetSend: 0.24,
    });

    if (opt.hum !== false) {
        playTone(v, {
            type: "sine",
            freq: 60.0,
            delay,
            attack: 0.03,
            decay: Math.max(0.18, decay * 0.9),
            gain: opt.gain * 0.22,
            wetSend: 0.16,
        });
        playTone(v, {
            type: "triangle",
            freq: 120.0,
            delay,
            attack: 0.035,
            decay: Math.max(0.16, decay * 0.8),
            gain: opt.gain * 0.12,
            filterType: "lowpass",
            filterFreq: 320,
        });
    }
}

// ── 18. Industrial Locomotive Steam & Hydraulic Piston ───────────────────────

/** Heavy pressurized steam valve release + optional cast-iron hydraulic anvil strike. */
export function playSteamPiston(
    v: VoiceRenderCtx,
    opt: {
        delay?: number;
        decay?: number;
        pitch?: number;
        gain: number;
        anvil?: boolean;
        pan?: number;
    },
): void {
    const delay = opt.delay ?? 0;
    const decay = Math.max(0.14, opt.decay ?? 0.68);
    const pitch = clamp(opt.pitch ?? 1.0, 0.65, 1.5);

    playBuffer(v, {
        buffer: v.bank.steamPress,
        delay,
        rate: vary(v.rng, pitch, 0.04),
        attack: 0.008,
        decay,
        gain: opt.gain * 0.9,
        filterType: "highpass",
        filterFreq: 260,
        pan: opt.pan,
        wetSend: 0.38,
    });

    if (opt.anvil !== false) {
        playSteelImpact(v, {
            heavy: true,
            pitch: 0.84 * pitch,
            delay: delay + 0.012,
            gain: opt.gain * 0.72,
            pan: opt.pan,
            wetSend: 0.34,
        });
        playSubDrop(v, 118 * pitch, Math.max(38, 54 * pitch), 0.14, opt.gain * 0.42, delay + 0.01);
    }
}

// ── 19. AoE / Civ Historical War Horn / Oliphant ─────────────────────────────

export interface WarHornOptions {
    freq: number;
    freqEnd?: number;
    delay?: number;
    attack?: number;
    hold?: number;
    decay: number;
    gain: number;
    warmth?: number;
    width?: number;
    pan?: number;
    hall?: boolean;
}

/**
 * 2-voice warm French Horn / Battle Oliphant (`hornWave`) with natural lip-scoop
 * onset, restrained lowpass bell bloom (<1950 Hz), and subtle mouthpiece air breath.
 */
export function playWarHorn(v: VoiceRenderCtx, opt: WarHornOptions): void {
    const delay = Math.max(0, opt.delay ?? 0);
    const attack = Math.max(0.02, opt.attack ?? 0.036);
    const hold = Math.max(0, opt.hold ?? 0.05);
    const decay = Math.max(0.14, opt.decay);
    const warmth = clamp(opt.warmth ?? 1.0, 0.5, 1.5);
    const width = clamp(opt.width ?? 0.24, 0, 0.65);
    const centerPan = opt.pan ?? 0;

    const voices = [
        { cents: -3.5, pan: clamp(centerPan - width, -0.88, 0.88), gainScale: 0.54 },
        { cents: 3.5, pan: clamp(centerPan + width, -0.88, 0.88), gainScale: 0.5 },
    ];

    const startCutoff = clamp(opt.freq * 1.25, 220, 720);
    const peakCutoff = clamp(opt.freq * 2.55 * warmth, 380, 1550);
    const endCutoff = clamp(opt.freq * 1.4 * warmth, 220, 880);

    for (const voice of voices) {
        const f = opt.freq * Math.pow(2, voice.cents / 1200);
        playTone(v, {
            wave: v.bank.hornWave,
            type: "sawtooth",
            freq: f,
            freqStart: f * 0.992,
            pitchSnapTime: 0.028,
            freqEnd: opt.freqEnd ? opt.freqEnd * Math.pow(2, voice.cents / 1200) : undefined,
            delay,
            attack,
            hold,
            decay,
            gain: opt.gain * voice.gainScale,
            filterType: "lowpass",
            filterFreqStart: startCutoff,
            filterFreq: peakCutoff,
            filterFreqEnd: endCutoff,
            filterQ: 0.78,
            vibratoHz: 4.6,
            vibratoCents: 6,
            vibratoDelay: 0.12,
            pan: voice.pan,
            wetSend: opt.hall ? 0.14 : 0.34,
            shimmerSend: opt.hall ? 0.36 : 0.08,
        });
    }

    // Gentle mouthpiece air puff
    playFilteredNoise(v, {
        color: "pink",
        delay,
        attack: 0.01,
        decay: Math.min(0.055, attack * 1.8),
        gain: opt.gain * 0.08,
        filterType: "bandpass",
        filterFreq: clamp(opt.freq * 2.1 * warmth, 340, 1350),
        filterFreqEnd: clamp(opt.freq * 1.15 * warmth, 240, 900),
        filterQ: 1.2,
        pan: centerPan,
        wetSend: opt.hall ? 0.1 : 0.22,
    });
}

// ── 20. Orchestral Pitched Timpani / Kettle Drum ─────────────────────────────

export interface TimpaniOptions {
    freq?: number;
    heavy?: boolean;
    delay?: number;
    decay?: number;
    gain: number;
    roll?: boolean;
    pan?: number;
    wetSend?: number;
}

/**
 * Pitched orchestral kettle drum (`timpaniHit`) with optional 3-tap crescendo roll
 * leading into the main accented felt-mallet strike.
 */
export function playTimpani(v: VoiceRenderCtx, opt: TimpaniOptions): void {
    const baseDelay = Math.max(0, opt.delay ?? 0);
    const rate = clamp((opt.freq ?? TIMPANI_REF_HZ) / TIMPANI_REF_HZ, 0.5, 2.2);
    const heavy = Boolean(opt.heavy);
    const mainDelay = opt.roll ? baseDelay + 0.13 : baseDelay;

    if (opt.roll) {
        const rollTaps = [
            { dt: 0.0, scale: 0.28, rateMul: 0.99 },
            { dt: 0.045, scale: 0.42, rateMul: 1.0 },
            { dt: 0.088, scale: 0.58, rateMul: 1.01 },
        ];
        for (const tap of rollTaps) {
            playBuffer(v, {
                buffer: v.bank.timpaniHit[0],
                delay: baseDelay + tap.dt,
                rate: rate * tap.rateMul,
                decay: 0.22,
                gain: opt.gain * tap.scale,
                filterType: "lowpass",
                filterFreq: 1200,
                pan: opt.pan,
                wetSend: opt.wetSend ?? 0.22,
            });
        }
    }

    playBuffer(v, {
        buffer: v.bank.timpaniHit[heavy ? 1 : 0],
        delay: mainDelay,
        rate: vary(v.rng, rate, 0.015),
        decay: opt.decay ?? (heavy ? 1.1 : 0.85),
        gain: opt.gain,
        filterType: "lowpass",
        filterFreq: 1400,
        pan: opt.pan,
        wetSend: opt.wetSend ?? (heavy ? 0.36 : 0.24),
    });
}

// ── 21. Cast Bronze Citadel / Abbey Bell ─────────────────────────────────────

export interface BronzeBellOptions {
    freq: number;
    delay?: number;
    decay?: number;
    gain: number;
    pan?: number;
    hall?: boolean;
    bright?: number;
}

/** Authentic cast bronze abbey / siege bell (`bronzeBell`) with stone-room decay. */
export function playBronzeBell(v: VoiceRenderCtx, opt: BronzeBellOptions): void {
    const rate = clamp(opt.freq / BRONZE_BELL_REF_HZ, 0.4, 3.2);
    const lp = clamp(3200 * (opt.bright ?? 1.0), 900, 5200);
    playBuffer(v, {
        buffer: v.bank.bronzeBell,
        delay: Math.max(0, opt.delay ?? 0),
        rate: vary(v.rng, rate, 0.003),
        decay: opt.decay ?? 1.45,
        gain: opt.gain,
        filterType: "lowpass",
        filterFreq: lp,
        pan: opt.pan,
        wetSend: opt.hall ? 0.14 : 0.32,
        shimmerSend: opt.hall !== false ? 0.45 : 0.14,
    });
}

// ── 22. Historical Wooden Lute Pluck & Strum ─────────────────────────────────

export interface LutePluckOptions {
    freq: number;
    delay?: number;
    decay?: number;
    gain: number;
    pan?: number;
    hall?: boolean;
}

/** Single acoustic pear-wood lute/lyre note (`lutePluck`) for AoM / Civ textures. */
export function playLutePluck(v: VoiceRenderCtx, opt: LutePluckOptions): void {
    const rate = clamp(opt.freq / LUTE_REF_HZ, 0.4, 3.5);
    playBuffer(v, {
        buffer: v.bank.lutePluck,
        delay: Math.max(0, opt.delay ?? 0),
        rate: vary(v.rng, rate, 0.004),
        decay: opt.decay ?? 0.65,
        gain: opt.gain,
        filterType: "lowpass",
        filterFreq: 4600,
        pan: opt.pan,
        wetSend: opt.hall ? 0.14 : 0.24,
        shimmerSend: opt.hall !== false ? 0.38 : 0.12,
    });
}

/** Expressive historical lute/lyre strum across modal notes with gentle rubato. */
export function playLuteStrum(
    v: VoiceRenderCtx,
    notes: readonly number[],
    opt: {
        delay?: number;
        stepSec?: number;
        gain: number;
        decay?: number;
        panStart?: number;
        panEnd?: number;
        hall?: boolean;
    },
): void {
    if (notes.length === 0) return;
    const baseDelay = Math.max(0, opt.delay ?? 0);
    const step = opt.stepSec ?? 0.048;
    const panStart = opt.panStart ?? -0.36;
    const panEnd = opt.panEnd ?? 0.36;
    const lastIdx = Math.max(1, notes.length - 1);

    for (let i = 0; i < notes.length; i++) {
        const u = i / lastIdx;
        const jitter = Math.max(0, (v.rng() - 0.5) * 0.004);
        const vel = 0.8 + 0.28 * u;
        playLutePluck(v, {
            freq: notes[i],
            delay: baseDelay + i * step + jitter,
            decay: (opt.decay ?? 0.62) + u * 0.22,
            gain: opt.gain * vel,
            pan: panStart + (panEnd - panStart) * u,
            hall: opt.hall,
        });
    }
}

// ── 23. Medieval Blacksmith Anvil & Oak Craft ────────────────────────────────

export interface AnvilCraftOptions {
    pitch?: number;
    delay?: number;
    gain: number;
    woodTap?: boolean;
    pan?: number;
    wetSend?: number;
}

/** Forged blacksmith anvil strike (`anvilStrike`) with optional leading oak carpenter tap. */
export function playAnvilCraft(v: VoiceRenderCtx, opt: AnvilCraftOptions): void {
    const baseDelay = Math.max(0, opt.delay ?? 0);
    const rate = clamp(vary(v.rng, opt.pitch ?? 1.0, 0.05), 0.65, 1.45);
    const anvilDelay = opt.woodTap ? baseDelay + 0.018 : baseDelay;

    if (opt.woodTap) {
        playBuffer(v, {
            buffer: v.bank.woodThock[1],
            delay: baseDelay,
            rate: vary(v.rng, 0.96 * rate, 0.04),
            decay: 0.08,
            gain: opt.gain * 0.52,
            pan: opt.pan,
            wetSend: 0.16,
        });
    }

    playBuffer(v, {
        buffer: v.bank.anvilStrike,
        delay: anvilDelay,
        rate,
        gain: opt.gain,
        filterType: "lowpass",
        filterFreq: 4400,
        pan: opt.pan,
        wetSend: opt.wetSend ?? 0.26,
    });
}

