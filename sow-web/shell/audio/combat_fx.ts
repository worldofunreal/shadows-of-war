import { clamp, PENTATONIC_D, type VoiceRenderCtx } from "./dsp.ts";
import {
    addCobre,
    addNoise,
    addNoiseSweep,
    addPartial,
    addSubDrop,
    createPcmPlayer,
    createStereo,
    finalizePcm,
    type StereoPcm,
} from "./modal_kit.ts";
import { CombatAudioSubtype, EliminationAudioSubtype, LandExpandSubtype, StreakStingerSubtype } from "./types.ts";

const COMBO_RATIOS: readonly number[] = [1.0, 1.122, 1.26, 1.498, 1.682, 2.0];
const COBRE_REF_HZ = 391.11; // G4 base pitch of extracted 01-Cobre-721.flac modes

/**
 * Pure warm harmonic pulse in the `Umbral` / `Defeat` / `Victory` family.
 * Zero marimba (`addCobre`), zero snare (`pitch-drop`), zero hiss (`addNoise`).
 */
function addVelvetPulse(
    left: Float32Array,
    right: Float32Array,
    length: number,
    rootHz: number,
    decay: number,
    amp: number,
    pan: number,
    richness: number,
    delaySec = 0,
    attackSec = 0.011,
): void {
    // Subtle detuned pair creates natural acoustic warmth/weight without any marimba strike or noise.
    addPartial(left, right, length, rootHz, decay, amp * 0.56, pan * 0.6, delaySec, attackSec);
    addPartial(left, right, length, rootHz * 1.004, decay * 1.08, amp * 0.34, -pan * 0.6, delaySec + 0.002, attackSec);
    addPartial(left, right, length, rootHz * 1.498, decay * 1.25, amp * 0.2 * richness, -pan * 0.5, delaySec + 0.004, attackSec * 1.1);
    addPartial(left, right, length, rootHz * 2.0, decay * 1.45, amp * 0.16 * richness, pan * 0.5, delaySec + 0.003, attackSec * 1.2);
}

/**
 * Redesigned `AttackOrder` (#1) — ZERO marimba, ZERO tarola/snare, ZERO noise hiss.
 * Warm, deep, resonant mini-`Umbral` harmonic pulses differentiated by register and weight.
 */
export function renderAttackOrderPcm(
    kindRaw: number,
    targetSlot: number,
    comboStep: number,
    intensityRaw: number,
): StereoPcm {
    const kind = clamp(Math.round(kindRaw), 0, 3);
    const slot = clamp(Math.round(targetSlot), 0, 7);
    const step = Math.max(0, Math.round(comboStep));
    const intensity = clamp(intensityRaw, 0.2, 1.0);

    const accent = step === 2 || (step > 2 && step % 3 === 2);
    const { left, right, length } = createStereo(accent ? 0.34 : 0.24);
    const ratio = COMBO_RATIOS[Math.min(step, COMBO_RATIOS.length - 1)];
    const lift = 1 + (ratio - 1) * 0.25;
    const slotShift = 1 + (slot - 3.5) * 0.022;
    const pan = step % 2 === 0 ? -0.14 : 0.14;
    const weight = 0.74 + 0.3 * intensity;

    if (kind === CombatAudioSubtype.Wilderness) {
        // Soft warm mid-low pulse (cello/glass warmth, calm and clean).
        const root = 146.83 * slotShift * lift; // D3
        addVelvetPulse(left, right, length, root, 9.8, 0.78 * weight, pan, 0.65, 0, 0.012);
        if (accent) addVelvetPulse(left, right, length, root * 1.498, 7.6, 0.34 * weight, -pan, 0.5, 0.045, 0.016);
    } else if (kind === CombatAudioSubtype.Tribe) {
        // Deeper earthy A2 pulse with warm body.
        const root = 110.0 * slotShift * lift; // A2
        addVelvetPulse(left, right, length, root, 8.8, 0.84 * weight, pan, 0.82, 0, 0.01);
        addPartial(left, right, length, root * 0.5, 7.2, 0.22 * weight, 0, 0, 0.012);
        if (accent) addVelvetPulse(left, right, length, root * 1.26, 7.2, 0.36 * weight, -pan, 0.62, 0.04, 0.014);
    } else if (kind === CombatAudioSubtype.Nation) {
        // Imperial G2 + D3 bronze-pad warmth.
        const root = 98.0 * slotShift * lift; // G2
        addVelvetPulse(left, right, length, root, 7.8, 0.82 * weight, pan, 0.95, 0, 0.011);
        addPartial(left, right, length, root * 1.498, 8.2, 0.28 * weight, -pan * 0.7, 0.008, 0.014);
        if (accent) addVelvetPulse(left, right, length, root * 2.0, 6.8, 0.38 * weight, -pan, 0.72, 0.036, 0.015);
    } else {
        // Human: deep mini-Umbral chordal command (D2 + A2 + D3 + subtle F#3).
        const root = 73.42 * slotShift * lift; // D2
        addVelvetPulse(left, right, length, root * 2.0, 7.2, 0.76 * weight, pan, 1.0, 0, 0.01);
        addPartial(left, right, length, root, 6.0, 0.42 * weight, 0, 0, 0.012);
        addPartial(left, right, length, root * 1.498, 6.8, 0.3 * weight, -pan * 0.6, 0.006, 0.012);
        if (accent) addPartial(left, right, length, root * 2.52, 6.4, 0.22 * weight, -pan, 0.038, 0.016);
    }

    return finalizePcm(left, right, accent ? 0.7 : 0.62, 0.065);
}

/** Normalized `PlayerEliminated` (#10) in the same warm bronze/steel modal language. */
export function renderPlayerEliminatedPcm(kindRaw: number, bounty: boolean): StereoPcm {
    const kind = clamp(Math.round(kindRaw), 0, 2);
    const { left, right, length } = createStereo([0.66, 0.92, 1.2][kind]);

    if (kind === EliminationAudioSubtype.Tribe) {
        addSubDrop(left, right, length, 140, 68, 18, 9.5, 0.44, 1.5, 0.12);
        addCobre(left, right, length, 0.562, 1.55, 0.72, -0.18, 0.0, 0.25, 0.45);
        addCobre(left, right, length, 0.75, 1.45, 0.78, 0.18, 0.068, 0.22, 0.55);
    } else if (kind === EliminationAudioSubtype.Nation) {
        addSubDrop(left, right, length, 118, 56, 15, 7.2, 0.5, 1.5, 0.12);
        addCobre(left, right, length, 0.375, 1.35, 0.74, -0.2, 0.0, 0.25, 0.62);
        addCobre(left, right, length, 0.562, 1.35, 0.68, 0.2, 0.055, 0.2, 0.65);
        addCobre(left, right, length, 0.75, 1.3, 0.72, -0.1, 0.125, 0.2, 0.7);
    } else {
        addSubDrop(left, right, length, 102, 48, 14, 5.8, 0.56, 1.5, 0.12);
        addPartial(left, right, length, 73.42, 2.8, 0.3, 0, 0.0, 0.006);
        addCobre(left, right, length, 0.375, 1.2, 0.74, -0.22, 0.0, 0.25, 0.65);
        addCobre(left, right, length, 0.562, 1.25, 0.66, 0.22, 0.065, 0.2, 0.68);
        addSubDrop(left, right, length, 146.83, 73.42, 18, 8.2, 0.34, 1.5, 0.1, 0.155, 0.08);
        addCobre(left, right, length, 0.75, 1.15, 0.78, -0.14, 0.155, 0.25, 0.78);
        addCobre(left, right, length, 0.945, 1.25, 0.58, 0.18, 0.175, 0.15, 0.72);
        addCobre(left, right, length, 1.125, 1.35, 0.44, 0.0, 0.22, 0.12, 0.65);
    }

    if (bounty) {
        addPartial(left, right, length, 587.33, 6.8, 0.2, -0.16, 0.19, 0.003);
        addPartial(left, right, length, 880.0, 8.5, 0.13, 0.2, 0.255, 0.003);
    }

    return finalizePcm(left, right, kind === EliminationAudioSubtype.Human ? 0.8 : 0.74, 0.07);
}

function renderDeployTroops(): StereoPcm {
    const { left, right, length } = createStereo(0.36);
    addPartial(left, right, length, 146.83, 7.5, 0.26, -0.12, 0, 0.005);
    addCobre(left, right, length, 0.5, 1.7, 0.68, -0.16, 0.0, 0.2, 0.5);
    addCobre(left, right, length, 0.625, 1.65, 0.56, 0.16, 0.055, 0.18, 0.55);
    addNoise(left, right, length, 520, 260, 22, 0.12, 0, 6101, 0.0, 0.004);
    return finalizePcm(left, right, 0.66);
}

function renderAttackStalled(intensity: number): StereoPcm {
    const { left, right, length } = createStereo(0.42);
    const w = 0.7 + 0.3 * clamp(intensity, 0.2, 1);
    addCobre(left, right, length, 0.562, 1.8, 0.64 * w, -0.12, 0.0, 0.18, 0.38);
    addCobre(left, right, length, 0.422, 1.6, 0.6 * w, 0.12, 0.085, 0.15, 0.32);
    addNoise(left, right, length, 420, 210, 18, 0.14 * w, 0, 6203, 0.04, 0.008);
    return finalizePcm(left, right, 0.62);
}

function renderUnderAttack(severity: number): StereoPcm {
    // Urgent yet dignified double bronze warning pulse (no siren, no cicada, no croak).
    const sev = clamp(severity, 0.25, 1.0);
    const { left, right, length } = createStereo(0.58);
    addSubDrop(left, right, length, 110, 58, 12, 6.4, 0.4 + 0.22 * sev, 1.5, 0.14, 0.0, -0.12);
    addCobre(left, right, length, 0.375, 1.4, 0.68 + 0.16 * sev, -0.22, 0.0, 0.3, 0.65);
    addPartial(left, right, length, 155.56, 5.2, 0.24 * sev, 0.22, 0.012, 0.004); // Eb3 subtle tension
    addSubDrop(left, right, length, 98, 52, 12, 5.4, 0.44 + 0.24 * sev, 1.5, 0.14, 0.175, 0.12);
    addCobre(left, right, length, 0.354, 1.3, 0.72 + 0.18 * sev, 0.22, 0.175, 0.28, 0.68);
    addPartial(left, right, length, 220.0, 4.6, 0.18 * sev, -0.18, 0.18, 0.004);
    return finalizePcm(left, right, 0.72 + 0.14 * sev, 0.06);
}

function renderLandExpand(beach: boolean, intensity: number): StereoPcm {
    const { left, right, length } = createStereo(beach ? 0.36 : 0.28);
    const w = 0.5 + 0.5 * clamp(intensity, 0.1, 1);
    if (beach) {
        addNoiseSweep(left, right, length, 380, 1250, 1.3, 0.32, 0.36 * w, -0.25, 0.25, 6311, 0, 0.32);
        addNoiseSweep(left, right, length, 1100, 420, 1.6, 0.26, 0.22 * w, 0.15, -0.15, 6317, 0.06, 0.24);
    } else {
        addNoiseSweep(left, right, length, 720, 1480, 1.9, 0.22, 0.24 * w, -0.2, 0.2, 6329, 0, 0.22);
        addNoise(left, right, length, 1850, 760, 26, 0.14 * w, 0.1, 6337, 0.02, 0.008);
    }
    return finalizePcm(left, right, 0.36 * w + 0.1);
}

function renderLandCombat(kind: number, intensity: number): StereoPcm {
    const w = 0.6 + 0.4 * clamp(intensity, 0.1, 1);
    const { left, right, length } = createStereo(0.24);
    const rates = [0.68, 0.58, 0.5, 0.45, 0.62];
    const rate = rates[clamp(Math.round(kind), 0, rates.length - 1)];
    addCobre(left, right, length, rate, 2.2, 0.72 * w, (kind % 2 ? 1 : -1) * 0.2, 0, 0.34, 0.55);
    addNoise(left, right, length, 640 + kind * 120, 310, 32, 0.18 * w, 0, 6401 + kind * 17, 0, 0.003);
    return finalizePcm(left, right, 0.54);
}

function renderCounterAttack(): StereoPcm {
    // Decisive upward bronze response — energizing without snare slap.
    const { left, right, length } = createStereo(0.4);
    addCobre(left, right, length, 0.5, 1.75, 0.72, -0.2, 0.0, 0.25, 0.62);
    addCobre(left, right, length, 0.75, 1.5, 0.8, 0.2, 0.062, 0.26, 0.72);
    addPartial(left, right, length, 587.33, 6.2, 0.18, 0.0, 0.115, 0.005);
    return finalizePcm(left, right, 0.7);
}

function renderAttackCancelled(): StereoPcm {
    // Clean, quiet descending settle — zero noise sweep ("FFFFF"), zero marimba.
    const { left, right, length } = createStereo(0.18);
    addPartial(left, right, length, 220.0, 22, 0.34, 0.08, 0.0, 0.005); // A3
    addPartial(left, right, length, 164.81, 18, 0.3, -0.08, 0.042, 0.006); // E3
    return finalizePcm(left, right, 0.36, 0.04);
}

function renderCascadeStep(stepRaw: number): StereoPcm {
    const step = clamp(Math.round(stepRaw), 1, 8);
    const { left, right, length } = createStereo(0.32);
    const hz = PENTATONIC_D[step - 1];
    const pan = step % 2 ? -0.2 : 0.2;
    addCobre(left, right, length, hz / COBRE_REF_HZ, 1.55, 0.84, pan, 0, 0.18, 0.62 + step * 0.03);
    if (step >= 5) {
        addPartial(left, right, length, hz * 1.5, 5.6, 0.18, -pan, 0.032, 0.004);
    }
    return finalizePcm(left, right, 0.64 + step * 0.018);
}

function renderStreakStinger(kindRaw: number, tierRaw: number): StereoPcm {
    const kind = kindRaw & 15;
    const tier = clamp(tierRaw, 1, 8);
    const lift = 0.88 + tier * 0.055;
    const { left, right, length } = createStereo(0.68);
    switch (kind) {
        case StreakStingerSubtype.Naval:
            addNoiseSweep(left, right, length, 260, 820, 1.3, 0.42, 0.28, -0.3, 0.3, 6607, 0, 0.28);
            addCobre(left, right, length, 0.562 * lift, 1.4, 0.72, -0.18, 0.03, 0.2, 0.62);
            addCobre(left, right, length, 0.75 * lift, 1.35, 0.68, 0.18, 0.11, 0.18, 0.66);
            break;
        case StreakStingerSubtype.Nuclear:
            addSubDrop(left, right, length, 92, 42, 10, 4.4, 0.62, 1.5, 0.12);
            addPartial(left, right, length, 146.83 * lift * 0.8, 3.2, 0.28, -0.2, 0.02, 0.008);
            addPartial(left, right, length, 220.0 * lift * 0.8, 3.5, 0.22, 0.2, 0.08, 0.008);
            break;
        case StreakStingerSubtype.Upgrade:
            addCobre(left, right, length, 0.562 * lift, 1.6, 0.66, -0.2, 0.0, 0.18, 0.62);
            addCobre(left, right, length, 0.75 * lift, 1.5, 0.68, 0.0, 0.065, 0.18, 0.68);
            addCobre(left, right, length, 1.0 * lift, 1.45, 0.66, 0.2, 0.13, 0.18, 0.72);
            break;
        case StreakStingerSubtype.Capture:
            addSubDrop(left, right, length, 128, 58, 16, 7.0, 0.5, 1.5, 0.1);
            addCobre(left, right, length, 0.5 * lift, 1.35, 0.74, -0.16, 0.0, 0.22, 0.65);
            addCobre(left, right, length, 0.75 * lift, 1.3, 0.72, 0.16, 0.08, 0.2, 0.72);
            break;
        case StreakStingerSubtype.Landing:
            addNoiseSweep(left, right, length, 480, 1180, 1.5, 0.34, 0.26, -0.25, 0.25, 6619, 0, 0.2);
            addCobre(left, right, length, 0.625 * lift, 1.45, 0.72, 0, 0.04, 0.2, 0.6);
            break;
        case StreakStingerSubtype.ComboDefense:
            addCobre(left, right, length, 0.5 * lift, 1.45, 0.74, -0.2, 0.0, 0.2, 0.5);
            addCobre(left, right, length, 0.375 * lift, 1.35, 0.74, 0.2, 0.085, 0.2, 0.45);
            break;
        case StreakStingerSubtype.TerritoryAdvance:
            // Soft background accompaniment — warm quiet pulse, zero marimba, never foreground-stealing.
            addPartial(left, right, length, 146.83 * lift * 0.85, 4.6, 0.28, -0.18, 0.0, 0.025);
            addPartial(left, right, length, 220.0 * lift * 0.85, 5.2, 0.2, 0.18, 0.06, 0.028);
            addPartial(left, right, length, 293.66 * lift * 0.85, 6.4, 0.12, 0.0, 0.11, 0.032);
            return finalizePcm(left, right, 0.34, 0.09);
        default:
            // ComboOffense
            addCobre(left, right, length, 0.562 * lift, 1.5, 0.7, -0.2, 0.0, 0.2, 0.65);
            addCobre(left, right, length, 0.844 * lift, 1.4, 0.72, 0.2, 0.075, 0.2, 0.72);
            break;
    }
    return finalizePcm(left, right, 0.74, 0.06);
}

const playAtk = createPcmPlayer((k) => {
    const [a, b, c, d] = k.split(":").map(Number);
    return renderAttackOrderPcm(a, b, c, d);
});
const playElim = createPcmPlayer((k) => {
    const [a, b] = k.split(":").map(Number);
    return renderPlayerEliminatedPcm(a, b === 1);
});
const playDeploy = createPcmPlayer(() => renderDeployTroops());
const playStalled = createPcmPlayer((k) => renderAttackStalled(Number(k)));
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
const playCascade = createPcmPlayer((k) => renderCascadeStep(Number(k)));
const playStreak = createPcmPlayer((k) => {
    const [a, b] = k.split(":").map(Number);
    return renderStreakStinger(a, b);
});

export function playAttackOrder(
    v: VoiceRenderCtx,
    kind: number,
    targetSlot: number,
    comboStep: number,
    intensity: number,
    gain = 0.88,
): void {
    const qInt = Math.round(clamp(intensity, 0.2, 1.0) * 4) / 4;
    playAtk(v, `${kind & 3}:${targetSlot & 7}:${Math.min(comboStep, 5)}:${qInt}`, gain);
}

export function playPlayerEliminated(v: VoiceRenderCtx, kind: number, bounty: boolean, gain = 0.9): void {
    playElim(v, `${clamp(Math.round(kind), 0, 2)}:${bounty ? 1 : 0}`, gain);
}

export function playDeployTroops(v: VoiceRenderCtx): void {
    playDeploy(v, "0", 0.84);
}
export function playAttackStalled(v: VoiceRenderCtx, intensity: number): void {
    playStalled(v, String(Math.round(clamp(intensity, 0.2, 1) * 2) / 2), 0.78);
}
export function playUnderAttack(v: VoiceRenderCtx, severity: number): void {
    playUnder(v, String(Math.round(clamp(severity, 0.25, 1) * 3) / 3), 0.9);
}
export function playLandExpand(v: VoiceRenderCtx, beach: boolean, intensity: number): void {
    playExpand(v, `${beach ? 1 : 0}:${Math.round(clamp(intensity, 0.1, 1) * 2) / 2}`, 0.56);
}
export function playLandCombat(v: VoiceRenderCtx, kind: number, intensity: number): void {
    playLand(v, `${kind & 7}:${Math.round(clamp(intensity, 0.1, 1) * 2) / 2}`, 0.66);
}
export function playCounterAttack(v: VoiceRenderCtx): void {
    playCounter(v, "0", 0.86);
}
export function playAttackCancelled(v: VoiceRenderCtx): void {
    playCancel(v, "0", 0.72);
}
export function playCascadeStep(v: VoiceRenderCtx, step: number): void {
    playCascade(v, String(clamp(Math.round(step), 1, 8)), 0.78);
}
export function playStreakStinger(v: VoiceRenderCtx, kind: number, tier: number): void {
    const masked = kind & 15;
    const gain = masked === StreakStingerSubtype.TerritoryAdvance ? 0.52 : 0.86;
    playStreak(v, `${masked}:${clamp(Math.round(tier), 1, 8)}`, gain);
}
