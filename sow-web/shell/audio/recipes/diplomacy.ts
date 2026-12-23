import {
    playBuffer,
    type VoiceRenderCtx,
} from "../dsp.ts";
import {
    playCasinoChime,
    playHarpPluck,
    playStereoWhoosh,
    playStringSwell,
    playTactilePop,
} from "../instruments.ts";
import { type CueTrigger } from "../types.ts";
import {
    playBetrayal,
    playEmote,
    playHeroAbility,
    playResourceTransfer,
} from "../world_fx.ts";

export function synthAllianceRequest(v: VoiceRenderCtx, _t: CueTrigger): void {
    playStereoWhoosh(v, { direction: 1, decay: 0.13, gain: 0.2, bright: true });
    playHarpPluck(v, { freq: 587.33, delay: 0.01, decay: 0.52, gain: 0.3, pan: -0.24 });
    playHarpPluck(v, { freq: 880.0, delay: 0.088, decay: 0.62, gain: 0.3, pan: 0.24 });
    playCasinoChime(v, { freq: 880.0, delay: 0.092, decay: 0.48, gain: 0.22, sparkle: 0.65, pan: 0.24 });
}

/**
 * `AllianceFormed` — answer to `AllianceRequest`: same harp + celesta family, now resolving.
 * Request leaves D5→A5 open (a fifth); Formed closes it into a D-major arpeggio over a soft bowed
 * string bed and one clean bell. No drums, brass, choir or gliss (those read as noisy/annoying).
 */
export function synthAllianceFormed(v: VoiceRenderCtx, _t: CueTrigger): void {
    // Soft wax-seal press (low, rounded — not a click)
    playTactilePop(v, { material: "stone", pitch: 0.86, gain: 0.2, shimmerSend: 0.12 });

    // Resolving arpeggio D5 → F#5 → A5 → D6, unhurried, alternating pan
    const notes = [587.33, 739.99, 880.0, 1174.66];
    notes.forEach((freq, i) => {
        playHarpPluck(v, {
            freq,
            delay: 0.02 + i * 0.075,
            decay: 0.55 + i * 0.1,
            gain: 0.28,
            pan: i % 2 === 0 ? -0.24 : 0.24,
            shimmerSend: 0.3,
        });
    });

    // Warm bowed bed that blooms under the arpeggio and holds the D-major triad
    playStringSwell(v, [293.66, 440.0, 587.33, 739.99], {
        delay: 0.06,
        attack: 0.12,
        hold: 0.12,
        decay: 0.7,
        gain: 0.2,
        brightness: 0.9,
        goldenHall: true,
    });

    // Single clean celesta bell on the resolution (same chime voice as the request)
    playCasinoChime(v, { freq: 1174.66, delay: 0.3, decay: 0.7, gain: 0.2, sparkle: 0.55, pan: 0.1 });
}

/** `AllianceEnded` — Dignified parchment fold + brass seal release + descending harp cadence. */
export function synthAllianceEnded(v: VoiceRenderCtx, _t: CueTrigger): void {
    playStereoWhoosh(v, { direction: -1, decay: 0.14, gain: 0.2, bright: false });
    playBuffer(v, { buffer: v.bank.brassLatch[1], delay: 0.008, rate: 0.84, gain: 0.16 });
    playHarpPluck(v, { freq: 440.0, delay: 0.01, decay: 0.36, gain: 0.28, pan: 0.2, shimmerSend: 0.3 });
    playHarpPluck(v, { freq: 349.23, delay: 0.085, decay: 0.38, gain: 0.26, pan: 0, shimmerSend: 0.3 });
    playHarpPluck(v, { freq: 293.66, delay: 0.17, decay: 0.52, gain: 0.28, pan: -0.2, shimmerSend: 0.36 });
}

/**
 * `Betrayal` — Clean, razor-sharp cinema betrayal cue in a dark D-Phrygian / tritone palette.
 * Avoids muddy stacked brass/choir buzz; uses crisp steel + tight sub-drop + organ/string tension.
 * `subtype`: `0` = `Inflicted` (cold, surgical betrayal by you), `1` = `Victim` (sudden backstab + urgent sting).
 */

export function synthBetrayal(v: VoiceRenderCtx, t: CueTrigger): void {
    playBetrayal(v, Math.round(t.subtype));
}
export function synthResourceTransfer(v: VoiceRenderCtx, t: CueTrigger): void {
    playResourceTransfer(v, Math.round(t.subtype));
}
export function synthHeroAbility(v: VoiceRenderCtx, t: CueTrigger): void {
    playHeroAbility(v, Math.round(t.subtype));
}
export function synthEmote(v: VoiceRenderCtx, t: CueTrigger): void {
    playEmote(v, Math.round(t.subtype));
}
