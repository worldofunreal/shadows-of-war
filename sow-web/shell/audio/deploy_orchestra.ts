import { type VoiceRenderCtx } from "./dsp.ts";
import { addPartial, addSubDrop, createStereo, finalizePcm, MODAL_SR, type StereoPcm } from "./modal_kit.ts";

const TAU = Math.PI * 2;

interface ActiveDrop {
    endTime: number;
    impactTime: number;
    gainNode: GainNode;
    source: AudioBufferSourceNode;
}

const activeDrops = new WeakMap<AudioContext, ActiveDrop>();

/** Smooth quadratic descent tone mirroring `altura = 2.68R * (1 - u^2)` — zero "FFFFF" noise sweep. */
function addBeamDescent(
    left: Float32Array,
    right: Float32Array,
    length: number,
    fallSec: number,
    seed: number,
): void {
    const span = Math.min(length, Math.round(fallSec * MODAL_SR));
    if (span <= 16) return;
    const basePan = (seed - 0.5) * 0.24;
    const gL = Math.cos(((basePan + 1) * Math.PI) / 4);
    const gR = Math.sin(((basePan + 1) * Math.PI) / 4);
    let phase1 = 0;
    let phase2 = 0;
    let phaseSub = 0;
    const startHi = 360 + seed * 90;
    const endLo = 86 + seed * 18;
    for (let i = 0; i < span; i++) {
        const u = i / span;
        const accel = u * u; // mirrors VFX fall acceleration (1 - u^2)
        const f1 = startHi + (endLo - startHi) * accel;
        const f2 = f1 * 1.498; // warm fifth shimmer following the ivory beam
        const fSub = 62 + 48 * accel;
        phase1 += (TAU * f1) / MODAL_SR;
        phase2 += (TAU * f2) / MODAL_SR;
        phaseSub += (TAU * fSub) / MODAL_SR;
        // Opens gently over 65 ms (matching `docs/deploy-vfx.md`), swells into contact at T = 0.
        const open = Math.min(1, i / (0.065 * MODAL_SR));
        const swell = open * open * (0.28 + 0.72 * accel);
        const tailCut = i > span - 96 ? (span - i) / 96 : 1;
        const s =
            (Math.sin(phase1) * 0.24 + Math.sin(phase2) * 0.1 + Math.sin(phaseSub) * 0.26) * swell * tailCut;
        left[i] += s * gL;
        right[i] += s * gR;
    }
}

/** Ultra-short unpitched dry pebble/clay impact (14–28 ms) — never rings or sounds out of tune. */
function addDebrisTap(
    left: Float32Array,
    right: Float32Array,
    length: number,
    baseHz: number,
    size: number, // 0 = tiny pebble, 1 = heavier chunk
    amp: number,
    pan: number,
    delaySec: number,
): void {
    const start = Math.round(delaySec * MODAL_SR);
    const durSec = 0.015 + size * 0.015;
    const span = Math.min(length - start, Math.round(durSec * MODAL_SR));
    if (span <= 8) return;
    const gL = amp * Math.cos(((pan + 1) * Math.PI) / 4);
    const gR = amp * Math.sin(((pan + 1) * Math.PI) / 4);
    const att = Math.max(1, Math.round(0.0006 * MODAL_SR));
    const decay = 185 - size * 75;
    let phase = 0;
    for (let i = 0; i < span; i++) {
        const t = i / MODAL_SR;
        const f = baseHz * (0.58 + 0.85 * Math.exp(-t * 190));
        phase += (TAU * f) / MODAL_SR;
        const s = Math.sin(phase) * (i < att ? i / att : 1) * Math.exp(-t * decay);
        left[start + i] += s * gL;
        right[start + i] += s * gR;
    }
}

/** Soft low-pass clay settle (< 260 Hz, pure low body, ZERO "FFFFF" hiss). */
function addDustSettle(
    left: Float32Array,
    right: Float32Array,
    length: number,
    delaySec: number,
    durSec: number,
    amp: number,
    seed: number,
): void {
    const start = Math.round(delaySec * MODAL_SR);
    const span = Math.min(length - start, Math.round(durSec * MODAL_SR));
    if (span <= 32) return;
    let rng = (Math.floor(seed * 9973) + 1777) | 1;
    // Double one-pole low-pass at ~210 Hz -> ultra-smooth rumble, zero hiss.
    const a = 0.026;
    let lp1L = 0;
    let lp2L = 0;
    let lp1R = 0;
    let lp2R = 0;
    for (let i = 0; i < span; i++) {
        const u = i / span;
        rng ^= rng << 13;
        rng ^= rng >>> 17;
        rng ^= rng << 5;
        const nL = rng / 2147483648;
        rng ^= rng << 13;
        rng ^= rng >>> 17;
        rng ^= rng << 5;
        const nR = rng / 2147483648;
        lp1L += a * (nL - lp1L);
        lp2L += a * (lp1L - lp2L);
        lp1R += a * (nR - lp1R);
        lp2R += a * (lp1R - lp2R);
        const env = Math.sin(Math.min(1, u / 0.14) * (Math.PI / 2)) * (1 - u) * (1 - u);
        left[start + i] += lp2L * env * amp * 3.4;
        right[start + i] += lp2R * env * amp * 3.4;
    }
}

/**
 * Full 48 kHz stereo audio choreography synchronized 1:1 to `docs/deploy-vfx.md`:
 *  - `t = 0`: tactile ground-mark tap + accelerating ivory beam descent (`D = 0.34–0.40 s`, or `0.19–0.25 s` interrupted)
 *  - `T = 0` (`t = D`): grounded earth/stone/bronze landing impact matching the camera shake (`2.6–3.6 px`)
 *  - `T = 0.06..0.64 s`: staggered dry rock/pebble landings matching the parabolic fragments
 *  - `T = 0.02..1.05 s`: ultra-soft low-frequency clay dust settle (zero "FFFFF" hiss, zero marimba)
 */
export function renderDeployVfxPcm(seedRaw: number, interrupted: boolean): { pcm: StereoPcm; fallSec: number } {
    const seed = seedRaw - Math.floor(seedRaw); // [0, 1)
    const fallSec = (interrupted ? 0.19 : 0.34) + 0.06 * seed;
    const totalSec = fallSec + 1.05;
    const { left, right, length } = createStereo(totalSec);

    // 1. Immediate tap marker confirmation (`t = 0`): subtle crisp ground contact.
    addDebrisTap(left, right, length, 320 + seed * 90, 0.45, 0.32, (seed - 0.5) * 0.18, 0.0);
    addPartial(left, right, length, 196.0 + seed * 24, 34, 0.16, 0, 0.0, 0.004);

    // 2. Beam & cloaked figure accelerating descent (`0 -> D`).
    addBeamDescent(left, right, length, fallSec, seed);

    // 3. Landing impact (`T = 0`, synced exactly to `fallSec` & camera shake!).
    const punch = interrupted ? 0.88 : 1.0;
    // Deep gravity thump matching the 2.6–3.6 px vertical camera shake (zero snare slap).
    addSubDrop(left, right, length, 118, 36, 13.5, 4.4, 0.82 * punch, 1.5, 0.12, fallSec, 0);
    // Warm monumental bronze/stone core in the Umbral / Defeat / Victory family.
    const rootHz = 73.42 * (0.97 + 0.06 * seed); // D2 anchored
    addPartial(left, right, length, rootHz, 2.3, 0.48 * punch, 0, fallSec, 0.006);
    addPartial(left, right, length, rootHz * 2.0, 3.4, 0.32 * punch, -0.18, fallSec + 0.002, 0.006);
    addPartial(left, right, length, rootHz * 2.006, 3.6, 0.22 * punch, 0.18, fallSec + 0.004, 0.007);
    addPartial(left, right, length, rootHz * 2.996, 4.5, 0.2 * punch, 0.12, fallSec + 0.006, 0.008);
    // Short dry ivory-flash flare / ground ring slap (< 110 ms, dark warm low-mid thud).
    addDebrisTap(left, right, length, 210 + seed * 40, 1.0, 0.46 * punch, 0, fallSec);

    // 4. Staggered parabolic rock/fragment landings (`T = 0.06..0.64 s`).
    const rockCount = interrupted ? 5 : 8;
    let rSeed = (Math.floor(seed * 48271) + 12347) | 1;
    const nextRand = () => {
        rSeed ^= rSeed << 13;
        rSeed ^= rSeed >>> 17;
        rSeed ^= rSeed << 5;
        return ((rSeed >>> 0) % 10000) / 10000;
    };
    for (let i = 0; i < rockCount; i++) {
        const size = Math.max(0.08, 1.0 - (i / rockCount) * 0.72 + (nextRand() - 0.5) * 0.25);
        const tLand = fallSec + 0.09 + (i / rockCount) * 0.46 + nextRand() * 0.08;
        const hz = 420 - size * 170 + (nextRand() - 0.5) * 120;
        const pan = (i % 2 === 0 ? -1 : 1) * (0.14 + nextRand() * 0.52);
        const amp = (0.14 + size * 0.16) * (0.78 + 0.25 * nextRand()) * punch;
        addDebrisTap(left, right, length, hz, size, amp, pan, tLand);
    }

    // 5. Clay dust crown settling smoothly (`T = 0.02..1.0 s`, strictly low-pass < 260 Hz, ZERO hiss).
    addDustSettle(left, right, length, fallSec + 0.02, 0.88, 0.34 * punch, seed);

    return { pcm: finalizePcm(left, right, interrupted ? 0.78 : 0.86, 0.11), fallSec };
}

/**
 * Plays a VFX-synchronized deploy drop. Interrupting before `D` fades the previous
 * drop smoothly over `0.10 s` (matching `DeployFx::pack` — never queues double booms).
 */
export function playDeployOrchestra(v: VoiceRenderCtx, gain = 0.94): void {
    const prev = activeDrops.get(v.ctx);
    const interrupted = prev !== undefined && v.now < prev.impactTime;
    if (prev && v.now < prev.endTime) {
        try {
            prev.gainNode.gain.cancelScheduledValues(v.now);
            prev.gainNode.gain.setValueAtTime(prev.gainNode.gain.value, v.now);
            // Fade interrupted pre-contact drop in 0.10 s, or let landed debris tail exit over 0.22 s.
            prev.gainNode.gain.linearRampToValueAtTime(0, v.now + (interrupted ? 0.1 : 0.22));
            prev.source.stop(v.now + (interrupted ? 0.11 : 0.23));
        } catch {
            // Safe if already stopped.
        }
    }

    const seed = v.rng();
    const { pcm, fallSec } = renderDeployVfxPcm(seed, interrupted);
    const buffer = v.ctx.createBuffer(2, pcm.left.length, pcm.sampleRate);
    buffer.getChannelData(0).set(pcm.left);
    buffer.getChannelData(1).set(pcm.right);

    const source = v.ctx.createBufferSource();
    source.buffer = buffer;
    const gainNode = v.ctx.createGain();
    gainNode.gain.setValueAtTime(gain, v.now);
    source.connect(gainNode);
    gainNode.connect(v.out);
    source.start(v.now);

    activeDrops.set(v.ctx, {
        endTime: v.now + buffer.duration,
        impactTime: v.now + fallSec,
        gainNode,
        source,
    });
    v.registerDuration(buffer.duration);
}
