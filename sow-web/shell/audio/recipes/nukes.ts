/**
 * Nuclear Arsenal & SAM Air-Defense Procedural Recipes (`nukes.ts`).
 *
 * Acoustic Identity (Blockbuster Cinema / Modern Tactical Warfare):
 *   - `NukeArmed`:    Guarded master-arm brass toggle + ominous subterranean brass
 *                     power hum + escalating targeting lock pulses per warhead class.
 *   - `NukeLaunch`:   Silo blast-door release + tube-driven rocket ignition punch +
 *                     wide stereo crackling afterburner roar + air-raid brass swell.
 *   - `MirvSplit`:    Stratospheric pyrotechnic bolt crack + 4 stereo-scattered
 *                     atmospheric reentry warhead trails (`L → R`).
 *   - `SamIntercept`: Crisp high-altitude flak crack + metallic shrapnel spray.
 *   - `NukeImpact`:   5-stage Hollywood shockwave (`playCinematicBlast`) scaling from
 *                     tight MIRV strike to earth-shaking double-shock Hydrogen detonation.
 */

import {
    playBuffer,
    playFilteredNoise,
    playFmTone,
    playSubDrop,
    playTone,
    vary,
    type VoiceRenderCtx,
} from "../dsp.ts";
import {
    playBronzeBell,
    playSteelImpact,
    playTaikoHit,
    playTimpani,
    playWarHorn,
} from "../instruments.ts";
import { NukeAudioLevel, type CueTrigger } from "../types.ts";

/** `NukeArmed` — Master-arm safety switch flip + subterranean hum (`subtype`: 1=Atom, 2=Hydrogen, 3=MIRV). */
export function synthNukeArmed(v: VoiceRenderCtx, t: CueTrigger): void {
    const level = Math.round(t.subtype) || NukeAudioLevel.Atom;
    const isHydro = level === NukeAudioLevel.Hydrogen;
    const isMirv = level === NukeAudioLevel.MirvCarrier;

    // Guarded nuclear toggle flip + heavy bunker latch
    playBuffer(v, { buffer: v.bank.brassLatch[1], rate: 1.05, gain: 0.44, wetSend: 0.22 });
    playBuffer(v, { buffer: v.bank.brassLatch[0], delay: 0.032, rate: 1.32, gain: 0.28 });

    // Ominous subterranean silo war horn swell
    playWarHorn(v, {
        freq: isMirv ? 110.0 : isHydro ? 130.81 : 146.83,
        delay: 0.015,
        attack: 0.04,
        hold: 0.08,
        decay: 0.38,
        gain: 0.34,
        warmth: 0.72,
        hall: false,
    });

    // Modern tactical radar/targeting FM lock pulses over mechanical bunker toggle
    const pulses = isMirv ? 3 : isHydro ? 2 : 1;
    const lockFreqs = [880.0, 1174.66, 1479.98];
    for (let i = 0; i < pulses; i++) {
        playFmTone(v, {
            carrierFreq: lockFreqs[i],
            modRatio: 2.0,
            modIndex: 0.4,
            delay: 0.026 + i * 0.064,
            decay: 0.072,
            gain: 0.17,
            pan: pulses > 1 ? -0.28 + (0.56 * i) / (pulses - 1) : 0,
            shimmerSend: 0.28,
        });
    }
}

/** `NukeLaunch` — Silo hydraulic release + pneumatic vent hiss + booster ignition + crackling thrust roar. */
export function synthNukeLaunch(v: VoiceRenderCtx, t: CueTrigger): void {
    const level = Math.round(t.subtype) || NukeAudioLevel.Atom;
    const heavy = level === NukeAudioLevel.Hydrogen || level === NukeAudioLevel.MirvCarrier;
    const drive = v.createWarmDrive();
    drive.connect(v.out);

    // Hydraulic silo door release & pneumatic vent hiss
    playBuffer(v, { buffer: v.bank.brassLatch[1], rate: 0.82, gain: 0.34, wetSend: 0.26 });
    playFilteredNoise(v, {
        color: "pink",
        delay: 0.004,
        attack: 0.004,
        decay: 0.11,
        gain: 0.24,
        filterType: "bandpass",
        filterFreq: 2800,
        filterFreqEnd: 900,
        filterQ: 1.6,
    });
    // Blast door unlock + silo ignition kick
    playSteelImpact(v, { heavy: true, pitch: 0.72, delay: 0.006, gain: 0.36, wetSend: 0.4 });
    playTaikoHit(v, { heavy: true, pitch: heavy ? 0.76 : 0.88, delay: 0.012, gain: heavy ? 0.66 : 0.54, wetSend: 0.5 });

    // Crackling stereo rocket engine roar sweeping skyward
    playFilteredNoise(v, {
        color: "crackle",
        delay: 0.015,
        attack: 0.028,
        decay: heavy ? 0.88 : 0.65,
        gain: heavy ? 0.54 : 0.44,
        filterType: "bandpass",
        filterFreq: 340,
        filterFreqEnd: heavy ? 2450 : 1850,
        filterQ: 0.9,
        wetSend: 0.52,
        dest: drive,
    });

    // Dramatic rising air-raid horn tension swell
    playWarHorn(v, {
        freq: heavy ? 174.61 : 220.0,
        freqEnd: heavy ? 261.63 : 329.63,
        delay: 0.05,
        attack: 0.06,
        hold: 0.08,
        decay: heavy ? 0.62 : 0.46,
        gain: 0.32,
        warmth: 0.9,
        hall: false,
    });
}

/** `MirvSplit` — High-altitude pyrotechnic bolt crack + steel fairing + 4 diving warhead trails. */
export function synthMirvSplit(v: VoiceRenderCtx, _t: CueTrigger): void {
    // High-altitude pyrotechnic bolt crack + metallic fairing shed (smooth, zero fuzz)
    playSubDrop(v, 140, 44, 0.16, 0.34, 0.0);
    playFilteredNoise(v, {
        color: "pink",
        attack: 0.002,
        decay: 0.14,
        gain: 0.28,
        filterType: "bandpass",
        filterFreq: 1650,
        filterFreqEnd: 420,
        filterQ: 0.9,
        wetSend: 0.32,
    });
    playTimpani(v, { freq: 146.83, decay: 0.45, gain: 0.32 });
    playSteelImpact(v, { heavy: false, pitch: 1.38, delay: 0.008, gain: 0.32, wetSend: 0.4 });

    // 4 diverging atmospheric reentry trails fanning across L -> R
    const pans = [-0.68, -0.24, 0.24, 0.68];
    for (let i = 0; i < 4; i++) {
        const delay = 0.03 + i * 0.044;
        const startHz = vary(v.rng, 1680 - i * 130, 0.07);
        // Atmospheric drag air-whistle (high-Q resonant noise + subtle harmonic glide — never raw NES blip!)
        playFilteredNoise(v, {
            color: "parchment",
            delay,
            attack: 0.012,
            decay: 0.28,
            gain: 0.24,
            filterType: "bandpass",
            filterFreq: startHz * 1.4,
            filterFreqEnd: startHz * 0.42,
            filterQ: 4.2,
            pan: pans[i],
            wetSend: 0.44,
        });
        playTone(v, {
            wave: v.bank.choirWave,
            type: "sine",
            freq: startHz,
            freqEnd: startHz * 0.38,
            delay,
            attack: 0.01,
            decay: 0.24,
            gain: 0.08,
            pan: pans[i],
            wetSend: 0.38,
        });
    }
}

/** `SamIntercept` — Razor-sharp high-altitude flak airburst + shattering metallic shrapnel spray. */
export function synthSamIntercept(v: VoiceRenderCtx, _t: CueTrigger): void {
    const drive = v.createWarmDrive();
    drive.connect(v.out);

    // Razor-sharp 2-pulse SAM radar lock chirp feeding the interception airburst
    playFmTone(v, {
        carrierFreq: 1560,
        carrierFreqEnd: 2093,
        modRatio: 2.0,
        modIndex: 0.45,
        decay: 0.045,
        gain: 0.14,
        pan: -0.18,
    });
    playFmTone(v, {
        carrierFreq: 1760,
        carrierFreqEnd: 2349,
        modRatio: 2.0,
        modIndex: 0.45,
        delay: 0.016,
        decay: 0.045,
        gain: 0.14,
        pan: 0.18,
    });

    // Blinding crisp high-altitude flak crack (clean sky punch, zero muddy sub-boom)
    playFilteredNoise(v, {
        color: "crackle",
        delay: 0.018,
        attack: 0.0015,
        decay: 0.16,
        gain: 0.52,
        filterType: "highpass",
        filterFreq: 520,
        filterFreqEnd: 240,
        wetSend: 0.42,
        dest: drive,
    });
    playTaikoHit(v, { heavy: false, pitch: 1.38, delay: 0.018, gain: 0.38, rimCrack: 0.85, wetSend: 0.35 });

    // Shattering missile casing shrapnel across stereo
    playSteelImpact(v, { heavy: false, pitch: 1.32, delay: 0.006, gain: 0.38, pan: -0.32, wetSend: 0.46 });
    playSteelImpact(v, { heavy: false, pitch: 1.54, delay: 0.022, gain: 0.26, pan: 0.36, wetSend: 0.48 });

    // Crisp defensive bronze bell confirmation so intercepting feels rewarding
    playBronzeBell(v, {
        freq: 587.33,
        delay: 0.03,
        decay: 0.48,
        gain: 0.16,
        hall: true,
        bright: 0.95,
    });
}

/**
 * `NukeImpact` — smooth 4-stage cinema shockwave (Oppenheimer / Dune feel),
 * headroom-calibrated so Atom, Hydrogen, and MIRV warheads hit deep without clipping or buzz.
 * `subtype`: 1 = AtomBomb, 2 = HydrogenBomb (double fusion shock), 3/4 = MIRV warhead (tight surgical thump).
 */
export function synthNukeImpact(v: VoiceRenderCtx, t: CueTrigger): void {
    const level = Math.round(t.subtype) || NukeAudioLevel.Atom;
    const isHydro = level === NukeAudioLevel.Hydrogen;
    const isMirv = level === NukeAudioLevel.MirvWarhead || level === NukeAudioLevel.MirvCarrier;

    // 1. Pre-shock atmospheric intake & clean thermal flash (no clipped crackle)
    playFilteredNoise(v, {
        color: "pink",
        attack: isMirv ? 0.014 : 0.036,
        decay: isMirv ? 0.025 : 0.055,
        filterType: "bandpass",
        filterFreq: isMirv ? 420 : 280,
        filterFreqEnd: isMirv ? 1400 : 1100,
        filterQ: 0.7,
        gain: isMirv ? 0.14 : 0.18,
        wetSend: 0.2,
    });
    playTone(v, {
        type: "sine",
        freq: isHydro ? 2400 : 2800,
        freqEnd: 780,
        attack: 0.004,
        decay: isMirv ? 0.08 : 0.14,
        gain: 0.055,
        wetSend: 0.35,
        shimmerSend: 0.22,
    });

    // 2. Detonation core: chest-thump sub-bass & lowpassed physical membrane
    const impactAt = isMirv ? 0.024 : isHydro ? 0.055 : 0.048;
    playSubDrop(
        v,
        isHydro ? 105 : isMirv ? 115 : 92,
        isHydro ? 22 : isMirv ? 34 : 27,
        isHydro ? 1.55 : isMirv ? 0.68 : 1.05,
        isHydro ? 0.68 : isMirv ? 0.52 : 0.58,
        impactAt,
    );
    playBuffer(v, {
        buffer: v.bank.taikoDrum[isMirv ? 0 : 1],
        delay: impactAt,
        rate: vary(v.rng, isHydro ? 0.54 : isMirv ? 0.88 : 0.68, 0.03),
        rateEnd: isHydro ? 0.42 : isMirv ? 0.72 : 0.52,
        attack: 0.006,
        decay: isHydro ? 0.95 : isMirv ? 0.48 : 0.72,
        filterType: "lowpass",
        filterFreq: isHydro ? 210 : isMirv ? 320 : 240,
        filterFreqEnd: 75,
        filterQ: 0.65,
        gain: isHydro ? 0.44 : isMirv ? 0.38 : 0.4,
        wetSend: 0.25,
    });
    playTone(v, {
        type: "triangle",
        freq: isHydro ? 55 : isMirv ? 73.42 : 65.41,
        freqEnd: isHydro ? 29 : isMirv ? 41.2 : 34.65,
        delay: impactAt,
        attack: 0.012,
        hold: isHydro ? 0.14 : 0.06,
        decay: isHydro ? 1.15 : isMirv ? 0.45 : 0.78,
        filterType: "lowpass",
        filterFreq: 180,
        filterFreqEnd: 62,
        filterQ: 0.7,
        gain: isHydro ? 0.26 : 0.2,
        wetSend: 0.28,
    });

    // 3. Rolling blast overpressure wave & Hydrogen secondary fusion shock
    playFilteredNoise(v, {
        color: "brown",
        delay: impactAt + 0.01,
        attack: isHydro ? 0.055 : 0.035,
        decay: isHydro ? 1.95 : isMirv ? 0.72 : 1.35,
        filterType: "lowpass",
        filterFreq: isHydro ? 420 : isMirv ? 520 : 460,
        filterFreqEnd: 65,
        filterQ: 0.6,
        gain: isHydro ? 0.48 : isMirv ? 0.34 : 0.42,
        wetSend: 0.42,
    });
    playFilteredNoise(v, {
        color: "pink",
        delay: impactAt + 0.025,
        attack: 0.045,
        decay: isHydro ? 1.45 : isMirv ? 0.52 : 0.95,
        filterType: "bandpass",
        filterFreq: isHydro ? 360 : 440,
        filterFreqEnd: 110,
        filterQ: 0.65,
        gain: isHydro ? 0.18 : 0.14,
        wetSend: 0.45,
    });

    if (isHydro) {
        const secondShockAt = impactAt + 0.285;
        playSubDrop(v, 76, 20, 1.45, 0.52, secondShockAt);
        playFilteredNoise(v, {
            color: "brown",
            delay: secondShockAt + 0.01,
            attack: 0.08,
            decay: 1.85,
            filterType: "lowpass",
            filterFreq: 310,
            filterFreqEnd: 55,
            filterQ: 0.6,
            gain: 0.34,
            wetSend: 0.52,
        });
    }

    // 4. Atmospheric fallout wind & delicate high-band Geiger dust (Atom & Hydrogen)
    if (!isMirv) {
        playFilteredNoise(v, {
            color: "pink",
            delay: 0.36,
            attack: 0.22,
            decay: isHydro ? 1.65 : 1.15,
            filterType: "lowpass",
            filterFreq: 340,
            filterFreqEnd: 95,
            filterQ: 0.55,
            gain: isHydro ? 0.14 : 0.11,
            wetSend: 0.55,
        });
        playBuffer(v, {
            buffer: v.bank.geigerClicks,
            delay: 0.44,
            rate: isHydro ? 0.92 : 1.0,
            attack: 0.12,
            decay: isHydro ? 1.35 : 0.92,
            filterType: "highpass",
            filterFreq: 2200,
            filterQ: 0.7,
            gain: isHydro ? 0.09 : 0.065,
            pan: 0.24,
            wetSend: 0.3,
        });
    }
}
