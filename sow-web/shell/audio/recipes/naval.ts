/**
 * Naval Warfare, Amphibious Transport & Maritime Trade Recipes (`naval.ts`).
 *
 * Acoustic Identity (Age of Empires II / Age of Mythology / Civ Maritime):
 *   - Real 54-bubble Minnaert `waterSplash` surf & plumes.
 *   - Smooth black-powder wooden-deck cannons (sub punch + lowpassed powder boom + oak recoil).
 *   - Galleons & warships announce with deep warm `playWarHorn` & forged anchor steel.
 *   - Maritime deliveries chime with cast ship's `playBronzeBell`, wooden lute, and dry sovereigns.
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
    playBronzeBell,
    playHarpPluck,
    playLiquidSplash,
    playLutePluck,
    playLuteStrum,
    playSteelImpact,
    playTactilePop,
    playTaikoHit,
    playTimpani,
    playWarHorn,
} from "../instruments.ts";
import { FleetOrderSubtype, TradeDeliveryAudioSubtype, type CueTrigger } from "../types.ts";

/** `TransportLaunch` — Oak hull splash + canvas sail & rope snap + warm bronze dock bell (no rubber-duck whistle). */
export function synthTransportLaunch(v: VoiceRenderCtx, _t: CueTrigger): void {
    playBuffer(v, {
        buffer: v.bank.woodThock[1],
        rate: vary(v.rng, 0.88, 0.06),
        gain: 0.34,
        wetSend: 0.24,
    });
    playLiquidSplash(v, { delay: 0.01, decay: 0.36, pitch: 1.04, gain: 0.36, heavy: false });

    // Canvas sail unfurl & rigging leather snap
    playBuffer(v, {
        buffer: v.bank.leatherSnap,
        delay: 0.014,
        rate: vary(v.rng, 0.94, 0.04),
        decay: 0.09,
        gain: 0.24,
        filterType: "lowpass",
        filterFreq: 2400,
    });
    playFilteredNoise(v, {
        color: "parchment",
        delay: 0.018,
        attack: 0.014,
        decay: 0.16,
        gain: 0.15,
        filterType: "bandpass",
        filterFreq: 540,
        filterFreqEnd: 920,
        filterQ: 1.4,
    });
    playBronzeBell(v, {
        freq: 392.0,
        delay: 0.02,
        decay: 0.38,
        gain: 0.13,
        hall: true,
        bright: 0.78,
    });
}

/** `TransportLanded` — Heavy wooden keel beaching on wet sand + receding surf wash. */
export function synthTransportLanded(v: VoiceRenderCtx, _t: CueTrigger): void {
    playTaikoHit(v, { heavy: false, pitch: 0.94, gain: 0.38, rimCrack: 0.35 });
    playBuffer(v, {
        buffer: v.bank.woodThock[1],
        delay: 0.005,
        rate: vary(v.rng, 0.76, 0.06),
        gain: 0.42,
        wetSend: 0.24,
    });
    playLiquidSplash(v, { delay: 0.015, decay: 0.32, pitch: 0.92, gain: 0.28, heavy: false });
}

/**
 * `FleetOrder` — Machined brass ship-engine telegraph latch + crisp maritime bell.
 * `subtype`: 0 = Move, 1 = Patrol (dual telegraph confirmation).
 */
export function synthFleetOrder(v: VoiceRenderCtx, t: CueTrigger): void {
    const patrol = Math.round(t.subtype) === FleetOrderSubtype.Patrol;
    playTactilePop(v, {
        material: "brass",
        pitch: 1.02,
        gain: 0.3,
        shimmerSend: 0.14,
    });
    playBuffer(v, {
        buffer: v.bank.brassLatch[0],
        delay: 0.008,
        rate: vary(v.rng, 1.08, 0.03),
        decay: 0.045,
        gain: 0.18,
    });
    playBuffer(v, {
        buffer: v.bank.woodThock[2],
        delay: 0.012,
        rate: vary(v.rng, 1.12, 0.04),
        decay: 0.06,
        gain: 0.22,
        pan: patrol ? -0.18 : 0,
    });
    playLiquidSplash(v, { delay: 0.016, decay: 0.18, pitch: 1.08, gain: 0.14, heavy: false });
    if (patrol) {
        playBuffer(v, {
            buffer: v.bank.brassLatch[0],
            delay: 0.092,
            rate: 1.18,
            gain: 0.24,
            pan: 0.2,
        });
        playHarpPluck(v, {
            freq: 587.33,
            delay: 0.102,
            decay: 0.28,
            gain: 0.16,
            pan: 0.22,
            shimmerSend: 0.24,
        });
    }
}

/**
 * `FleetRecallOrScuttle` — Twin cast bronze ship's bells (`0`) vs. hull-breach scuttle (`1`).
 */
export function synthFleetRecallOrScuttle(v: VoiceRenderCtx, t: CueTrigger): void {
    const scuttle = Math.round(t.subtype) === FleetOrderSubtype.Scuttle;
    if (!scuttle) {
        // Authentic twin ship's bronze bells
        playBuffer(v, { buffer: v.bank.brassLatch[0], rate: 0.95, gain: 0.2 });
        playBronzeBell(v, { freq: 440.0, delay: 0.006, decay: 0.72, gain: 0.24, pan: -0.18, hall: true, bright: 0.92 });
        playBronzeBell(v, { freq: 293.66, delay: 0.11, decay: 0.88, gain: 0.24, pan: 0.18, hall: true, bright: 0.92 });
        return;
    }
    // Scuttle: deep muffled hull breach + tearing steel + foaming underwater bubbles
    playTaikoHit(v, { heavy: true, pitch: 0.78, gain: 0.46, wetSend: 0.38 });
    playBuffer(v, {
        buffer: v.bank.steelClash[1],
        delay: 0.02,
        rate: 0.82,
        rateEnd: 0.46,
        gain: 0.34,
        wetSend: 0.36,
    });
    playLiquidSplash(v, { delay: 0.03, decay: 0.52, pitch: 0.76, gain: 0.44, heavy: true });
}

/** `WarshipSpawned` — Colossal dry-dock war horn + anchor steel + heavy hull launch splash. */
export function synthWarshipSpawned(v: VoiceRenderCtx, _t: CueTrigger): void {
    // Deep stereo dry-dock naval horn (D3 + A3 fifth)
    playWarHorn(v, {
        freq: 146.83, // D3
        attack: 0.048,
        hold: 0.12,
        decay: 0.65,
        gain: 0.44,
        warmth: 0.78,
        width: 0.34,
        hall: false,
    });
    playWarHorn(v, {
        freq: 220.0, // A3 harmonic fifth
        delay: 0.045,
        attack: 0.044,
        hold: 0.08,
        decay: 0.54,
        gain: 0.24,
        warmth: 0.86,
        hall: false,
    });
    // Heavy anchor chain & steel hull clank
    playSteelImpact(v, { heavy: true, pitch: 0.86, delay: 0.015, gain: 0.26, wetSend: 0.36 });
    // Massive dry-dock hull launch splash
    playLiquidSplash(v, { delay: 0.025, decay: 0.48, pitch: 0.84, gain: 0.42, heavy: true });
}

/** `NavalShot` — Smooth black-powder deck cannon: sub chest punch + warm powder boom + oak carriage recoil. */
export function synthNavalShot(v: VoiceRenderCtx, _t: CueTrigger): void {
    const drive = v.createWarmDrive();
    drive.connect(v.out);

    playSubDrop(v, vary(v.rng, 130, 0.08), 36, 0.22, 0.48, 0.0, drive);
    playFilteredNoise(v, {
        color: "brown",
        delay: 0.002,
        attack: 0.004,
        decay: 0.28,
        gain: 0.42,
        filterType: "lowpass",
        filterFreq: 860,
        filterFreqEnd: 140,
        wetSend: 0.28,
    });
    playFilteredNoise(v, {
        color: "pink",
        attack: 0.002,
        decay: 0.052,
        gain: 0.22,
        filterType: "bandpass",
        filterFreq: vary(v.rng, 1150, 0.1),
        filterFreqEnd: 260,
        filterQ: 0.9,
    });
    // Crisp wooden gun-carriage deck recoil
    playBuffer(v, {
        buffer: v.bank.woodThock[1],
        delay: 0.008,
        rate: vary(v.rng, 0.86, 0.08),
        gain: 0.28,
    });
}

/** `NavalImpact` — Cannonball crunching forged steel hull + sea-spray plume. */
export function synthNavalImpact(v: VoiceRenderCtx, _t: CueTrigger): void {
    playSteelImpact(v, {
        heavy: true,
        pitch: vary(v.rng, 0.98, 0.14),
        gain: 0.44,
        wetSend: 0.34,
    });
    playBuffer(v, {
        buffer: v.bank.woodThock[1],
        delay: 0.006,
        rate: vary(v.rng, 0.78, 0.1),
        gain: 0.28,
    });
    playLiquidSplash(v, {
        delay: 0.014,
        decay: 0.32,
        pitch: vary(v.rng, 1.02, 0.1),
        gain: 0.34,
        heavy: false,
    });
}

/** `NavalSink` — Magazine boom (smooth lowpass thunder) + groaning twisted hull + towering sea plume. */
export function synthNavalSink(v: VoiceRenderCtx, _t: CueTrigger): void {
    const drive = v.createWarmDrive();
    drive.connect(v.out);

    playSubDrop(v, 115, 26, 0.42, 0.52, 0.0, drive);
    playTimpani(v, { freq: 110.0, heavy: true, decay: 0.9, gain: 0.48, wetSend: 0.42 });
    playFilteredNoise(v, {
        color: "brown",
        delay: 0.008,
        attack: 0.012,
        decay: 0.62,
        gain: 0.44,
        filterType: "lowpass",
        filterFreq: 720,
        filterFreqEnd: 95,
        wetSend: 0.46,
    });
    // Groaning collapsing iron hull bending downward
    playBuffer(v, {
        buffer: v.bank.steelClash[1],
        delay: 0.045,
        rate: vary(v.rng, 0.84, 0.07),
        rateEnd: 0.42,
        gain: 0.42,
        wetSend: 0.48,
    });
    // Towering sea plume & bubbles
    playLiquidSplash(v, { delay: 0.055, decay: 0.62, pitch: 0.78, gain: 0.48, heavy: true });
}

/** `TradeDelivered` — Harbor pier knock + dry gold coin clinks + lute trade triad + ship's bell. */
export function synthTradeDelivered(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === TradeDeliveryAudioSubtype.Cart) {
        // Cart stops use the same coin timbre with one short, quiet transient.
        playBuffer(v, {
            buffer: v.bank.goldCoin[0],
            rate: vary(v.rng, 1.0, 0.004),
            decay: 0.13,
            gain: 0.22,
            filterType: "highpass",
            filterFreq: 1250,
        });
        return;
    }
    const richness = clamp(t.intensity, 0.2, 1.0);
    // Warm timber dock arrival tap
    playTactilePop(v, { material: "wood", pitch: 1.04, popBend: 1.14, gain: 0.24 });

    // 2–3 restrained dry sovereign coin taps
    const coins = richness > 0.65 ? 3 : 2;
    for (let i = 0; i < coins; i++) {
        playBuffer(v, {
            buffer: v.bank.goldCoin[i % 3],
            delay: 0.014 + i * 0.052,
            rate: vary(v.rng, 0.92 + i * 0.06, 0.004),
            decay: 0.15,
            gain: 0.18 + richness * 0.04,
            filterType: "bandpass",
            filterFreq: 2300,
            filterQ: 0.9,
            pan: (i - (coins - 1) * 0.5) * 0.28,
            shimmerSend: 0.28,
        });
    }

    playLuteStrum(v, [293.66, 440.0, 587.33], {
        delay: 0.018,
        stepSec: 0.048,
        gain: 0.22 + richness * 0.04,
        decay: 0.58,
        hall: true,
    });
    if (richness > 0.45) {
        playBronzeBell(v, {
            freq: 587.33,
            delay: 0.08,
            decay: 0.85,
            gain: 0.16 + richness * 0.04,
            hall: true,
            bright: 0.9,
        });
    }
}

/** `TradeCaptured` — Boarding clash. Subtypes: 0 raided, 1 won with a new receipt, 2 won with a grouped receipt. */
export function synthTradeCaptured(v: VoiceRenderCtx, t: CueTrigger): void {
    const wonPrize = t.subtype >= 1;
    playSteelImpact(v, { heavy: false, pitch: wonPrize ? 1.16 : 0.88, gain: 0.32, wetSend: 0.3 });
    playLiquidSplash(v, { delay: 0.01, decay: 0.24, pitch: 1.06, gain: 0.24, heavy: false });

    if (wonPrize) {
        playLutePluck(v, { freq: 587.33, delay: 0.018, decay: 0.45, gain: 0.22, pan: -0.18, hall: true });
        playBuffer(v, {
            buffer: v.bank.goldCoin[0],
            delay: 0.032,
            rate: vary(v.rng, 0.96, 0.004),
            decay: 0.15,
            gain: 0.18,
            filterType: "bandpass",
            filterFreq: 2300,
            filterQ: 0.9,
            pan: 0.2,
            shimmerSend: 0.26,
        });
        return;
    }

    // Tense raided articulated descending horn call (A3 -> E3)
    playWarHorn(v, {
        freq: 220.0,
        delay: 0.02,
        attack: 0.02,
        hold: 0.02,
        decay: 0.12,
        gain: 0.22,
        warmth: 0.72,
        hall: false,
    });
    playWarHorn(v, {
        freq: 164.81,
        delay: 0.12,
        attack: 0.022,
        hold: 0.03,
        decay: 0.26,
        gain: 0.24,
        warmth: 0.68,
        hall: false,
    });
}
