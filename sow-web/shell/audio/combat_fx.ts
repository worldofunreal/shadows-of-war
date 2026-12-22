import { clamp, type VoiceRenderCtx } from "./dsp.ts";
import {
    addFoleyTap,
    addNoise,
    addNoiseSweep,
    addPartial,
    addSubDrop,
    createPcmPlayer,
    createStereo,
    finalizePcm,
    type StereoPcm,
} from "./modal_kit.ts";
import { CombatAudioSubtype, EliminationAudioSubtype } from "./types.ts";
import { playWildernessExpand } from "./wilderness_fx.ts";

/**
 * `AttackOrder` (#1) — Civilization-style quiet, unpitched board-piece foley.
 * Zero musical notes, zero chords, zero marimba, zero snare, zero rising tunes.
 * Rapid repeated taps feel like softly moving wood/stone/clay tokens on a felt war map.
 */
export function renderAttackOrderPcm(
    kindRaw: number,
    targetSlot: number,
    comboStep: number,
    intensityRaw: number,
): StereoPcm {
    const kind = clamp(Math.round(kindRaw), 0, 3);
    const slot = clamp(Math.round(targetSlot), 0, 7);
    const intensity = clamp(intensityRaw, 0.2, 1.0);
    const { left, right, length } = createStereo(0.085);

    const baseByKind = [210, 172, 148, 128]; // Wilderness light clay -> Human dense stone
    const hardByKind = [0.22, 0.34, 0.48, 0.58];
    const slotJitter = 0.92 + (slot / 7) * 0.16;
    const hz = baseByKind[kind] * slotJitter;
    const pan = comboStep % 2 === 0 ? -0.1 : 0.1;
    const amp = 0.42 + 0.18 * intensity;

    addFoleyTap(left, right, length, hz, hardByKind[kind], amp, pan, 0, 1500 + kind * 97 + slot * 13);
    if (kind >= CombatAudioSubtype.Nation && intensity > 0.65) {
        // Barely perceptible second low weight settle for heavy committed orders.
        addFoleyTap(left, right, length, hz * 0.72, 0.14, amp * 0.32, -pan * 0.5, 0.018, 1700 + slot * 19);
    }
    return finalizePcm(left, right, 0.36 + 0.1 * intensity, 0.025);
}

/** `PlayerEliminated` (#10) — grounded monumental impact (kept rare and dramatic). */
export function renderPlayerEliminatedPcm(kindRaw: number, bounty: boolean): StereoPcm {
    const kind = clamp(Math.round(kindRaw), 0, 2);
    const { left, right, length } = createStereo([0.52, 0.82, 1.08][kind]);
    if (kind === EliminationAudioSubtype.Tribe) {
        addSubDrop(left, right, length, 118, 52, 16, 7.5, 0.52, 1.5, 0.1);
        addFoleyTap(left, right, length, 210, 0.45, 0.36, 0, 0.0, 2101);
    } else if (kind === EliminationAudioSubtype.Nation) {
        addSubDrop(left, right, length, 102, 46, 14, 5.8, 0.58, 1.5, 0.12);
        addFoleyTap(left, right, length, 165, 0.5, 0.34, -0.12, 0.0, 2203);
        addPartial(left, right, length, 146.83, 3.8, 0.22, 0, 0.02, 0.012);
    } else {
        addSubDrop(left, right, length, 94, 40, 12, 4.4, 0.66, 1.5, 0.12);
        addPartial(left, right, length, 73.42, 2.4, 0.34, 0, 0.01, 0.014);
        addPartial(left, right, length, 146.83, 3.0, 0.2, -0.14, 0.02, 0.016);
        addFoleyTap(left, right, length, 150, 0.52, 0.34, 0.1, 0.0, 2309);
        addFoleyTap(left, right, length, 240, 0.48, 0.2, -0.18, 0.085, 2333);
    }
    if (bounty) {
        addFoleyTap(left, right, length, 640, 0.78, 0.22, 0.18, 0.15, 2399);
    }
    return finalizePcm(left, right, kind === EliminationAudioSubtype.Human ? 0.7 : 0.56, 0.075);
}

function renderAttackStalled(): StereoPcm {
    const { left, right, length } = createStereo(0.11);
    addFoleyTap(left, right, length, 138, 0.16, 0.4, 0, 0, 2401);
    return finalizePcm(left, right, 0.3, 0.03);
}

function renderUnderAttack(severity: number): StereoPcm {
    // Muted low double-thud warning — felt, urgent, zero siren/tune.
    const sev = clamp(severity, 0.25, 1.0);
    const { left, right, length } = createStereo(0.38);
    addSubDrop(left, right, length, 98, 52, 13, 7.6, 0.44 + 0.18 * sev, 1.5, 0.08, 0.0, -0.1);
    addFoleyTap(left, right, length, 175, 0.34, 0.32, -0.12, 0.0, 2503);
    addSubDrop(left, right, length, 90, 48, 13, 6.8, 0.48 + 0.2 * sev, 1.5, 0.08, 0.155, 0.1);
    addFoleyTap(left, right, length, 160, 0.36, 0.34, 0.12, 0.155, 2521);
    return finalizePcm(left, right, 0.58 + 0.1 * sev, 0.055);
}

function renderLandExpand(beach: boolean, intensity: number): StereoPcm {
    const { left, right, length } = createStereo(beach ? 0.28 : 0.2);
    const w = 0.4 + 0.4 * clamp(intensity, 0.1, 1);
    if (beach) {
        addNoiseSweep(left, right, length, 340, 920, 1.2, 0.24, 0.18 * w, -0.2, 0.2, 6311, 0, 0.35);
    } else {
        addNoise(left, right, length, 920, 420, 32, 0.12 * w, 0, 6329, 0, 0.008);
    }
    return finalizePcm(left, right, 0.2, 0.05);
}

function renderLandCombat(kind: number, intensity: number): StereoPcm {
    const { left, right, length } = createStereo(0.09);
    const w = 0.5 + 0.4 * clamp(intensity, 0.1, 1);
    addFoleyTap(left, right, length, 155 + (kind & 3) * 18, 0.28, 0.3 * w, 0, 0, 6401 + kind * 17);
    return finalizePcm(left, right, 0.24, 0.025);
}

function renderCounterAttack(): StereoPcm {
    const { left, right, length } = createStereo(0.18);
    addFoleyTap(left, right, length, 168, 0.42, 0.46, -0.1, 0, 6451);
    addFoleyTap(left, right, length, 232, 0.52, 0.38, 0.1, 0.052, 6469);
    return finalizePcm(left, right, 0.42, 0.035);
}

function renderAttackCancelled(): StereoPcm {
    const { left, right, length } = createStereo(0.09);
    addFoleyTap(left, right, length, 148, 0.14, 0.34, 0, 0, 6509);
    return finalizePcm(left, right, 0.24, 0.025);
}

const playAtk = createPcmPlayer((k) => {
    const [a, b, c, d] = k.split(":").map(Number);
    return renderAttackOrderPcm(a, b, c, d);
});
const playElim = createPcmPlayer((k) => {
    const [a, b] = k.split(":").map(Number);
    return renderPlayerEliminatedPcm(a, b === 1);
});
const playStalled = createPcmPlayer(() => renderAttackStalled());
const playUnder = createPcmPlayer((k) => renderUnderAttack(Number(k)));
const playExpand = createPcmPlayer((k) => {
    const [b, i] = k.split(":").map(Number);
    return renderLandExpand(b === 1, i);
});
const playLand = createPcmPlayer((k) => {
    const [a, i] = k.split(":").map(Number);
    return renderLandCombat(a, i);
});
const playCounter = createPcmPlayer(() => renderCounterAttack());
const playCancel = createPcmPlayer(() => renderAttackCancelled());

export function playAttackOrder(
    v: VoiceRenderCtx,
    kind: number,
    targetSlot: number,
    comboStep: number,
    intensity: number,
    gain = 0.72,
): void {
    const qInt = Math.round(clamp(intensity, 0.2, 1.0) * 2) / 2;
    playAtk(v, `${kind & 3}:${targetSlot & 7}:${comboStep & 1}:${qInt}`, gain);
}

export function playPlayerEliminated(v: VoiceRenderCtx, kind: number, bounty: boolean, gain = 0.88): void {
    playElim(v, `${clamp(Math.round(kind), 0, 2)}:${bounty ? 1 : 0}`, gain);
}

export const playDeployTroops = (_v: VoiceRenderCtx): void => {};
export const playAttackStalled = (v: VoiceRenderCtx, _intensity: number): void => playStalled(v, "0", 0.56);
export const playUnderAttack = (v: VoiceRenderCtx, severity: number): void =>
    playUnder(v, String(Math.round(clamp(severity, 0.25, 1) * 2) / 2), 0.78);
export const playLandExpand = (v: VoiceRenderCtx, beach: boolean, intensity: number): void => {
    if (!beach) {
        playWildernessExpand(v, intensity, 0.48);
        return;
    }
    playExpand(v, `1:${Math.round(clamp(intensity, 0.1, 1) * 2) / 2}`, 0.36);
};
export const playLandCombat = (v: VoiceRenderCtx, kind: number, intensity: number): void =>
    playLand(v, `${kind & 3}:${Math.round(clamp(intensity, 0.1, 1) * 2) / 2}`, 0.42);
export const playCounterAttack = (v: VoiceRenderCtx): void => playCounter(v, "0", 0.64);
export const playAttackCancelled = (v: VoiceRenderCtx): void => playCancel(v, "0", 0.48);

// Intentionally silent per Civilization restraint pass — removes nagging continuous tunes.
export const playCascadeStep = (v: VoiceRenderCtx, _step: number): void => v.registerDuration(0.02);
export const playStreakStinger = (v: VoiceRenderCtx, _kind: number, _tier: number): void => v.registerDuration(0.02);

/**
 * `KillStreak` / `MultiKill` / `RAMPAGE!` (#9) — last Micelio cue replaced!
 * Restrained, deep, dignified bronze/stone strike scaled subtly by tier (zero call/bloom/chirp/trill shriek).
 */
function renderKillStreak(tierRaw: number): StereoPcm {
    const tier = clamp(Math.round(tierRaw), 1, 8);
    const high = tier >= 5;
    const { left, right, length } = createStereo(high ? 0.68 : 0.44);
    const rootHz = 98 - Math.min(tier, 6) * 4; // stays grounded (94..74 Hz), never jumps up into shrill highs
    addSubDrop(left, right, length, rootHz * 1.15, rootHz * 0.48, 12, high ? 4.2 : 6.0, 0.56, 1.5, 0.1);
    addFoleyTap(left, right, length, 165, 0.46, 0.36, -0.06, 0.0, 8101 + tier * 17);
    if (tier >= 3) {
        addPartial(left, right, length, 146.83, 3.6, 0.22, 0.08, 0.02, 0.016); // warm D3 anchor
    }
    if (high) {
        // Dignified second low hit for RAMPAGE / high streaks (no loud jumping chime).
        addFoleyTap(left, right, length, 148, 0.5, 0.3, 0.08, 0.135, 8209 + tier * 13);
        addPartial(left, right, length, 73.42, 2.5, 0.32, 0, 0.02, 0.02);
        addPartial(left, right, length, 220.0, 4.0, 0.16, -0.1, 0.14, 0.02);
    }
    return finalizePcm(left, right, high ? 0.6 : 0.48, 0.075);
}
const playKs = createPcmPlayer((k) => renderKillStreak(Number(k)));
export const playKillStreak = (v: VoiceRenderCtx, tier: number): void =>
    playKs(v, String(clamp(Math.round(tier), 1, 8)), 0.78);

function renderDefense(era: number, moment: number, variant: number): StereoPcm {
    const hard = clamp(0.28 + era * 0.06 + (variant & 3) * 0.03, 0.25, 0.85);
    const { left, right, length } = createStereo(moment === 2 ? 0.34 : 0.18);
    if (moment === 0) {
        // Shield raise — solid low-mid wooden/iron thump.
        addFoleyTap(left, right, length, 148 + era * 8, hard, 0.38, -0.05, 0, 7701 + era * 13 + variant);
    } else if (moment === 1) {
        // Volley — crisp short double contact.
        addFoleyTap(left, right, length, 210 + era * 10, hard, 0.34, -0.1, 0, 7801 + era * 13 + variant);
        addFoleyTap(left, right, length, 240 + era * 10, hard, 0.28, 0.1, 0.042, 7823 + variant);
    } else {
        // Breach — heavy low thud.
        addSubDrop(left, right, length, 102, 42, 13, 6.2, 0.56, 1.5, 0.12);
        addFoleyTap(left, right, length, 140, hard, 0.38, 0, 0.01, 7907 + variant);
    }
    return finalizePcm(left, right, moment === 2 ? 0.54 : 0.36, 0.04);
}
const playDef = createPcmPlayer((k) => {
    const [e, m, v] = k.split(":").map(Number);
    return renderDefense(e, m, v);
});
export const playDefense = (v: VoiceRenderCtx, era: number, moment: number, variant: number): void =>
    playDef(v, `${era & 7}:${moment & 3}:${variant & 3}`, 0.72);
