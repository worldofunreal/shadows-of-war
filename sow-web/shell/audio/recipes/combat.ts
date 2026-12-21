import { clamp, play, type VoiceRenderCtx } from "../dsp.ts";
import { playDeployOrchestra } from "../deploy_orchestra.ts";
import {
    playAttackCancelled,
    playAttackOrder,
    playAttackStalled,
    playCascadeStep,
    playCounterAttack,
    playDefense,
    playLandCombat,
    playLandExpand,
    playPlayerEliminated,
    playStreakStinger,
    playUnderAttack,
} from "../combat_fx.ts";
import { trill } from "../instruments.ts";
import { EliminationAudioSubtype, LandExpandSubtype, type CueTrigger } from "../types.ts";

export function synthDeployTroops(v: VoiceRenderCtx): void {
    playDeployOrchestra(v, 0.88);
}

const ATTACK_COMBO_WINDOW_SEC = 1.25;
const attackPhrases = new WeakMap<AudioContext, { last: number; step: number }>();

export function synthAttackOrder(v: VoiceRenderCtx, t: CueTrigger): void {
    const previous = attackPhrases.get(v.ctx);
    const dt = previous ? v.now - previous.last : Infinity;
    const step = previous && dt >= 0 && dt <= ATTACK_COMBO_WINDOW_SEC ? previous.step + Number(dt > 0.01) : 0;
    attackPhrases.set(v.ctx, { last: v.now, step });
    const packed = Math.round(t.subtype);
    const kind = packed & 3;
    const target = (packed >> 2) & 7;
    playAttackOrder(v, kind, target, step, clamp(t.intensity, 0.2, 1), 0.9);
}

export function synthAttackStalled(v: VoiceRenderCtx, t: CueTrigger): void {
    playAttackStalled(v, t.intensity);
}

export function synthUnderAttack(v: VoiceRenderCtx, t: CueTrigger): void {
    playUnderAttack(v, t.intensity);
}

export function synthLandExpand(v: VoiceRenderCtx, t: CueTrigger): void {
    playLandExpand(v, t.subtype === LandExpandSubtype.Beach, t.intensity);
}

export function synthLandCombat(v: VoiceRenderCtx, t: CueTrigger): void {
    playLandCombat(v, Math.round(t.subtype), t.intensity);
}

export function synthCounterAttack(v: VoiceRenderCtx): void {
    playCounterAttack(v);
}

export function synthAttackCancelled(v: VoiceRenderCtx): void {
    playAttackCancelled(v);
}

export function synthCascadeStep(v: VoiceRenderCtx, t: CueTrigger): void {
    playCascadeStep(v, Math.round(t.subtype));
}

// Preserved as-is per user preference ("me gusta el de killstreak").
export function synthKillStreak(v: VoiceRenderCtx, t: CueTrigger): void {
    const tier = clamp(Math.round(t.subtype), 1, 8);
    const rate = 0.85 + tier * 0.067;
    play(v, "thump", 0.53, { rate });
    play(v, "call", 0.44, { rate, pan: -0.21 });
    play(v, "bloom", 0.24 + tier * 0.025, { at: 0.087, rate });
    if (tier >= 3) play(v, "chirp", 0.32, { at: 0.182, pan: 0.21, rate });
    if (tier >= 5) play(v, "canopy", 0.21, { at: 0.12, rate: 1.48, length: 0.67 });
    if (tier >= 7) trill(v, 1810, 0.24, 0.321, 0.4);
}

export function synthPlayerEliminated(v: VoiceRenderCtx, t: CueTrigger): void {
    const packed = Math.round(t.subtype);
    const kind = packed & (EliminationAudioSubtype.Bounty - 1);
    const bounty = (packed & EliminationAudioSubtype.Bounty) !== 0;
    playPlayerEliminated(v, kind, bounty, 0.9);
    // GoldFlow owns the payout, including coalesced kills.
}

export function synthStreakStinger(v: VoiceRenderCtx, t: CueTrigger): void {
    const packed = Math.round(t.subtype);
    const tier = clamp(packed >= 16 ? (packed >> 4) & 15 : Math.round(t.intensity * 8), 1, 8);
    playStreakStinger(v, packed & 15, tier);
}

/** Subtype: era (bits 0–2) | moment << 3 (0 raise, 1 volley, 2 breach) | variant << 5. */
export function synthDefense(v: VoiceRenderCtx, t: CueTrigger): void {
    const packed = Math.round(t.subtype);
    playDefense(v, packed & 7, (packed >> 3) & 3, (packed >> 5) & 3);
}
