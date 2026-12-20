import { clamp, play, PENTATONIC_D, type VoiceRenderCtx } from "../dsp.ts";
import { fold, pod, sprout, trill } from "../instruments.ts";
import {
    CombatAudioSubtype,
    EliminationAudioSubtype,
    LandExpandSubtype,
    StreakStingerSubtype,
    type CueTrigger,
} from "../types.ts";

export function synthDeployTroops(v: VoiceRenderCtx): void {
    play(v, "thump", 0.52, { rate: 1.19 });
    play(v, "soil", 0.28, { length: 0.36 });
    sprout(v, 182, 0.35, 0.011, 0.136, 3);
}

const ATTACK_COMBO_WINDOW_SEC = 1.25;
const attackPhrases = new WeakMap<AudioContext, { last: number; step: number }>();

export function synthAttackOrder(v: VoiceRenderCtx, t: CueTrigger): void {
    // Use the audio clock and only admitted orders. Once the third order
    // scatters the colony, keep alternating short calls until the next pause.
    const previous = attackPhrases.get(v.ctx);
    const dt = previous ? v.now - previous.last : Infinity;
    const step = previous && dt >= 0 && dt <= ATTACK_COMBO_WINDOW_SEC ? previous.step + Number(dt > 0.01) : 0;
    attackPhrases.set(v.ctx, { last: v.now, step });
    const packed = Math.round(t.subtype);
    const kind = packed & 3;
    const target = (packed >> 2) & 7;
    const rate = [1.23, 1.1, 1, 0.87][kind] * (1 + 0.018 * (target - 1));
    const strength = 0.74 + 0.39 * clamp(t.intensity, 0.15, 1);
    const pan = step % 2 === 0 ? -0.23 : 0.24;
    if (step === 2) {
        pod(v, 167 * rate, 0.64 * strength);
        play(v, "thump", 0.72 * strength, { rate });
        play(v, "croak", 0.55 * strength, { at: 0.011, rate });
        play(v, "bloom", 0.42 * strength, { at: 0.046, pan: -0.17, rate });
        trill(v, 1730 * rate, 0.19, 0.17, -0.56);
        return;
    }
    const first = step % 2 === 0;
    pod(v, (first ? 194 : 236) * rate, (first ? 0.68 : 0.6) * strength, 0, pan);
    play(v, first ? "call" : "answer", 0.57 * strength, { at: first ? 0.006 : 0.011, rate, pan });
    if (step < 2) {
        if (first) play(v, "cicada", 0.23, { at: 0.048, rate: 1.5, pan: -0.46 });
        else trill(v, 1290 * rate, 0.22, 0.049, 0.6);
    }
    switch (kind) {
        case CombatAudioSubtype.Wilderness:
            play(v, "pollen", 0.14, { pan });
            break;
        case CombatAudioSubtype.Tribe:
            play(v, "soil", 0.2, { rate: 1.47, length: 0.13 });
            break;
        case CombatAudioSubtype.Human:
            play(v, "rupture", 0.25, { at: 0.019, rate: 1.62, length: 0.134, pan: -pan });
            break;
    }
}

export function synthAttackStalled(v: VoiceRenderCtx, t: CueTrigger): void {
    play(v, "inward", 0.33);
    play(v, "croak", 0.36 + 0.2 * t.intensity, { at: 0.069, rate: 0.86 });
    play(v, "soil", 0.25, { at: 0.133, length: 0.17 });
}

export function synthUnderAttack(v: VoiceRenderCtx, t: CueTrigger): void {
    const severity = clamp(t.intensity, 0.25, 1);
    play(v, "rupture", 0.31, { rate: 1.55, length: 0.133 });
    play(v, "answer", 0.59, { pan: -0.19, rate: 1.17 });
    play(v, "thump", 0.5 + 0.3 * severity, { at: 0.138 });
    play(v, "croak", 0.45 + 0.19 * severity, { at: 0.143, pan: 0.19, rate: 0.86 });
    play(v, "cicada", 0.16 + 0.13 * severity, { at: 0.16, rate: 1.36 });
}

export function synthLandExpand(v: VoiceRenderCtx, t: CueTrigger): void {
    const beach = t.subtype === LandExpandSubtype.Beach;
    const level = 0.18 + 0.14 * t.intensity;
    if (beach) {
        play(v, "surf", level, { rate: 1.33, spread: 0.12 });
        play(v, "spray", level * 0.6, { spread: 0.14 });
    } else {
        play(v, "soil", level, { length: 0.22, rate: 1.23, spread: 0.12 });
        play(v, "cicada", level * 0.39, { rate: 0.89, spread: 0.1, length: 0.13 });
    }
}

export function synthLandCombat(v: VoiceRenderCtx, t: CueTrigger): void {
    const gain = 0.28 + 0.18 * t.intensity;
    pod(v, 158 + 24 * t.subtype, gain);
    if (t.subtype === CombatAudioSubtype.Tribe) {
        play(v, "soil", gain * 0.76, { rate: 1.61, length: 0.16 });
    } else {
        play(v, "rupture", gain * 0.81, { length: 0.15, rate: 1.25, spread: 0.16 });
        if (t.subtype === CombatAudioSubtype.Human)
            play(v, "answer", gain * 0.64, { at: 0.038, pan: 0.34, rate: 1.42 });
        if (t.subtype === CombatAudioSubtype.Counter) play(v, "call", gain * 0.66, { pan: -0.32 });
    }
}

export function synthCounterAttack(v: VoiceRenderCtx): void {
    play(v, "inward", 0.47, { pan: -0.26, rate: 1.38 });
    play(v, "call", 0.56, { at: 0.064, pan: 0.26 });
    play(v, "thump", 0.47, { at: 0.064, rate: 1.35 });
}

export function synthAttackCancelled(v: VoiceRenderCtx): void {
    fold(v, 0.36, 1.19);
}

export function synthCascadeStep(v: VoiceRenderCtx, t: CueTrigger): void {
    const step = clamp(Math.round(t.subtype), 1, 8);
    pod(v, PENTATONIC_D[step - 1], 0.44, 0, step % 2 ? 0.23 : -0.23);
    play(v, "pollen", 0.14 + step * 0.02, { rate: 0.78 + 0.085 * step });
    if (step >= 5) play(v, "chirp", 0.18, { rate: 1.34, at: 0.032 });
}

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
    const kind = t.subtype & (EliminationAudioSubtype.Bounty - 1);
    const rate = [1.33, 1, 0.79][kind] ?? 1;
    play(v, "rupture", 0.35, { rate, length: 0.35 });
    play(v, "sink", 0.65, { rate });
    play(v, "fall", 0.34, { at: 0.063, rate });
    play(v, "croak", 0.41, { at: 0.16, rate });
    if (kind === EliminationAudioSubtype.Human)
        play(v, "canopy", 0.19, { at: 0.069, rate: 0.87, length: 1.04 });
    // GoldFlow owns the payout, including coalesced kills.
}

export function synthStreakStinger(v: VoiceRenderCtx, t: CueTrigger): void {
    const packed = Math.round(t.subtype);
    const step = clamp(packed >= 16 ? (packed >> 4) & 15 : Math.round(t.intensity * 8), 1, 8);
    const rate = 0.81 + 0.064 * step;
    switch (packed & 15) {
        case StreakStingerSubtype.Naval:
            play(v, "surf", 0.4, { rate });
            play(v, "chirp", 0.27, { at: 0.094 });
            break;
        case StreakStingerSubtype.Nuclear:
            play(v, "rupture", 0.49, { rate });
            play(v, "sink", 0.64);
            break;
        case StreakStingerSubtype.Upgrade:
            sprout(v, 221, 0.32, 0, 0.2, 4);
            break;
        case StreakStingerSubtype.Capture:
            play(v, "thump", 0.62);
            play(v, "bloom", 0.33, { at: 0.077, rate });
            break;
        case StreakStingerSubtype.Landing:
            play(v, "spray", 0.42);
            play(v, "soil", 0.36, { at: 0.112, length: 0.32 });
            break;
        case StreakStingerSubtype.ComboOffense:
            play(v, "call", 0.5, { pan: -0.26, rate });
            play(v, "rise", 0.36, { at: 0.082, pan: 0.26 });
            break;
        case StreakStingerSubtype.ComboDefense:
            play(v, "inward", 0.38);
            play(v, "answer", 0.44, { at: 0.093, rate });
            break;
        case StreakStingerSubtype.TerritoryAdvance:
            play(v, "soil", 0.32, { rate });
            trill(v, 1360 * rate, 0.24, 0.116);
            break;
    }
    pod(v, PENTATONIC_D[step - 1], 0.39, 0.027);
    if (step >= 5) play(v, "canopy", 0.22, { at: 0.05, rate: 1.34, length: 0.57 });
}
