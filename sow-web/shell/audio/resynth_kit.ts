/**
 * Shared pure-code stereo resynthesis primitives (48 kHz).
 * Renders Hann-Gabor stereo atoms and calibrated double-biquad stereo noise bands
 * strictly from numeric tables — zero WAV/MP3/Opus/PCM/base64 assets shipped.
 */

import type { VoiceRenderCtx } from "./dsp.ts";

export const RESYNTH_SR = 48000;
const TAU = Math.PI * 2;

/** `[startSmp, lenSmp, hz, cL, cR, sL, sR]` (gains scaled by 1e5). */
export type GaborAtom = readonly [number, number, number, number, number, number, number];

/** `[centerHz, widthHz, peakRms*1e5, norm*100, corr*100, startFrame, qL[], qR[]]`. */
export type CalibratedNoiseBand = readonly [
    number,
    number,
    number,
    number,
    number,
    number,
    readonly number[],
    readonly number[],
];

export interface StereoLayerPair {
    readonly left: Float32Array;
    readonly right: Float32Array;
}

export interface Range {
    readonly min: number;
    readonly max: number;
}

export function createStereoPair(length: number): StereoLayerPair {
    return {
        left: new Float32Array(length),
        right: new Float32Array(length),
    };
}

/** Deterministic uniform oscillation within `[range.min, range.max]`. */
export function oscillateRange(rng: () => number, range: Range): number {
    return range.min + rng() * (range.max - range.min);
}

/** Render one Hann-windowed stereo sinusoid atom directly into `target`. */
export function renderGaborAtom(target: StereoLayerPair, atom: GaborAtom): void {
    const [start, len, hz, cL, cR, sL, sR] = atom;
    if (len < 2) return;
    const w = (TAU * hz) / RESYNTH_SR;
    const cw = Math.cos(w);
    const sw = Math.sin(w);
    let x = 1;
    let y = 0;
    const scale = 1e-5;
    const aL = cL * scale;
    const aR = cR * scale;
    const bL = sL * scale;
    const bR = sR * scale;
    const step = TAU / (len - 1);
    const cwEnv = Math.cos(step);
    const swEnv = Math.sin(step);
    let wx = 1;
    let wy = 0;
    const { left, right } = target;
    for (let i = 0; i < len; i++) {
        const env = 0.5 * (1 - wx);
        left[start + i] += env * (aL * x + bL * y);
        right[start + i] += env * (aR * x + bR * y);
        const nx = x * cw - y * sw;
        y = x * sw + y * cw;
        x = nx;
        const nwx = wx * cwEnv - wy * swEnv;
        wy = wx * swEnv + wy * cwEnv;
        wx = nwx;
    }
}

/** Render one calibrated double-biquad stereo bandpass noise band into `target`. */
export function renderCalibratedNoiseBand(
    target: StereoLayerPair,
    length: number,
    hop: number,
    band: CalibratedNoiseBand,
    seedBase: number,
    envSmooth = 1,
): void {
    const [hz, width, peakInt, normInt, corrInt, startFr, qL, qR] = band;
    const nFr = qL.length;
    if (nFr === 0) return;
    const w = (TAU * hz) / RESYNTH_SR;
    const a = (Math.sin(w) * width) / (2 * hz);
    const g = a / (1 + a);
    const p = (2 * Math.cos(w)) / (1 + a);
    const q = (a - 1) / (a + 1);
    const norm = normInt * 0.01;
    const peak = peakInt * 1e-5;
    const corr = Math.max(-0.99, Math.min(0.99, corrInt * 0.01));
    const indep = Math.sqrt(Math.max(0, 1 - corr * corr));

    const warm = Math.min(2400, Math.ceil((3 * RESYNTH_SR) / Math.max(width, 25)));
    const startSmp = startFr * hop;
    const endSmp = Math.min(length, (startFr + nFr) * hop);
    const totalOut = endSmp - startSmp;
    if (totalOut <= 0) return;

    const scale = (peak * norm) / 255;
    const invHop = 1 / hop;
    const inv2p31 = 1 / 2147483648;

    let s0 = (seedBase | 0) || 1337;
    let s1 = ((Math.imul(seedBase, 0x9e3779b1) ^ 0x5bd1e995) | 0) || 7919;
    let Ln1 = 0, Ln2 = 0, Lx1 = 0, Lx2 = 0, Ly1 = 0, Ly2 = 0, smL = 0;
    let Rn1 = 0, Rn2 = 0, Rx1 = 0, Rx2 = 0, Ry1 = 0, Ry2 = 0, smR = 0;
    const { left, right } = target;

    // Warm-up pass (no envelope math, no output writes)
    for (let i = 0; i < warm; i++) {
        s0 ^= s0 << 13;
        s0 ^= s0 >>> 17;
        s0 ^= s0 << 5;
        s1 ^= s1 << 13;
        s1 ^= s1 >>> 17;
        s1 ^= s1 << 5;
        const nM = s0 * inv2p31;
        const nS = s1 * inv2p31;
        const nL = nM;
        const nR = corr * nM + indep * nS;

        const Lx = g * (nL - Ln2) + p * Lx1 + q * Lx2;
        const Ly = g * (Lx - Lx2) + p * Ly1 + q * Ly2;
        Ln2 = Ln1; Ln1 = nL; Lx2 = Lx1; Lx1 = Lx; Ly2 = Ly1; Ly1 = Ly;

        const Rx = g * (nR - Rn2) + p * Rx1 + q * Rx2;
        const Ry = g * (Rx - Rx2) + p * Ry1 + q * Ry2;
        Rn2 = Rn1; Rn1 = nR; Rx2 = Rx1; Rx1 = Rx; Ry2 = Ry1; Ry1 = Ry;
    }

    // Frame-by-frame output pass with hoisted envSmooth branch
    if (envSmooth < 1) {
        for (let fr = 0; fr < nFr; fr++) {
            const frameBase = fr * hop;
            if (frameBase >= totalOut) break;
            const frameEnd = Math.min(totalOut, frameBase + hop);
            const nextFr = fr + 1 < nFr ? fr + 1 : fr;
            let eL = qL[fr] * scale;
            const deL = (qL[nextFr] * scale - eL) * invHop;
            let eR = qR[fr] * scale;
            const deR = (qR[nextFr] * scale - eR) * invHop;
            const outStart = startSmp + frameBase;
            const outEnd = startSmp + frameEnd;
            for (let idx = outStart; idx < outEnd; idx++) {
                s0 ^= s0 << 13;
                s0 ^= s0 >>> 17;
                s0 ^= s0 << 5;
                s1 ^= s1 << 13;
                s1 ^= s1 >>> 17;
                s1 ^= s1 << 5;
                const nM = s0 * inv2p31;
                const nS = s1 * inv2p31;
                const nL = nM;
                const nR = corr * nM + indep * nS;

                const Lx = g * (nL - Ln2) + p * Lx1 + q * Lx2;
                const Ly = g * (Lx - Lx2) + p * Ly1 + q * Ly2;
                Ln2 = Ln1; Ln1 = nL; Lx2 = Lx1; Lx1 = Lx; Ly2 = Ly1; Ly1 = Ly;

                const Rx = g * (nR - Rn2) + p * Rx1 + q * Rx2;
                const Ry = g * (Rx - Rx2) + p * Ry1 + q * Ry2;
                Rn2 = Rn1; Rn1 = nR; Rx2 = Rx1; Rx1 = Rx; Ry2 = Ry1; Ry1 = Ry;

                smL += (eL - smL) * envSmooth;
                smR += (eR - smR) * envSmooth;
                left[idx] += Ly * smL;
                right[idx] += Ry * smR;
                eL += deL;
                eR += deR;
            }
        }
    } else {
        for (let fr = 0; fr < nFr; fr++) {
            const frameBase = fr * hop;
            if (frameBase >= totalOut) break;
            const frameEnd = Math.min(totalOut, frameBase + hop);
            const nextFr = fr + 1 < nFr ? fr + 1 : fr;
            let eL = qL[fr] * scale;
            const deL = (qL[nextFr] * scale - eL) * invHop;
            let eR = qR[fr] * scale;
            const deR = (qR[nextFr] * scale - eR) * invHop;
            const outStart = startSmp + frameBase;
            const outEnd = startSmp + frameEnd;
            for (let idx = outStart; idx < outEnd; idx++) {
                s0 ^= s0 << 13;
                s0 ^= s0 >>> 17;
                s0 ^= s0 << 5;
                s1 ^= s1 << 13;
                s1 ^= s1 >>> 17;
                s1 ^= s1 << 5;
                const nM = s0 * inv2p31;
                const nS = s1 * inv2p31;
                const nL = nM;
                const nR = corr * nM + indep * nS;

                const Lx = g * (nL - Ln2) + p * Lx1 + q * Lx2;
                const Ly = g * (Lx - Lx2) + p * Ly1 + q * Ly2;
                Ln2 = Ln1; Ln1 = nL; Lx2 = Lx1; Lx1 = Lx; Ly2 = Ly1; Ly1 = Ly;

                const Rx = g * (nR - Rn2) + p * Rx1 + q * Rx2;
                const Ry = g * (Rx - Rx2) + p * Ry1 + q * Ry2;
                Rn2 = Rn1; Rn1 = nR; Rx2 = Rx1; Rx1 = Rx; Ry2 = Ry1; Ry1 = Ry;

                left[idx] += Ly * eL;
                right[idx] += Ry * eR;
                eL += deL;
                eR += deR;
            }
        }
    }
}

/** Soft-knee limiter above `knee` up to `knee + headroom` (default 0.88 → 0.96). */
export function softKnee(v: number, knee = 0.88, headroom = 0.08): number {
    const av = Math.abs(v);
    if (av <= knee) return v;
    return Math.sign(v) * (knee + headroom * Math.tanh((av - knee) / headroom));
}

/**
 * Incremental generator version of `buildMixedBuffer` that yields every 16,384 samples
 * so idle prewarming stays well within <= 4 ms frame slices.
 */
export function* buildMixedBufferSteps(
    ctx: AudioContext,
    layers: readonly [StereoLayerPair, StereoLayerPair, StereoLayerPair, StereoLayerPair],
    gains: readonly [number, number, number, number],
    options: {
        startSec?: number;
        durSec?: number;
        fadeInMs?: number;
        fadeOutMs?: number;
        masterScale?: number;
    } = {},
): Generator<void, AudioBuffer, void> {
    const fullLen = layers[0].left.length;
    const start = Math.max(0, Math.min(fullLen - 1, Math.round((options.startSec ?? 0) * RESYNTH_SR)));
    const len = options.durSec
        ? Math.max(64, Math.min(fullLen - start, Math.round(options.durSec * RESYNTH_SR)))
        : fullLen - start;
    const fadeIn = Math.max(1, Math.round(((options.fadeInMs ?? 2) * RESYNTH_SR) / 1000));
    const fadeOut = Math.max(1, Math.round(((options.fadeOutMs ?? 12) * RESYNTH_SR) / 1000));
    const scale = options.masterScale ?? 1;

    const buffer = ctx.createBuffer(2, len, RESYNTH_SR);
    const outL = buffer.getChannelData(0);
    const outR = buffer.getChannelData(1);
    const [g0, g1, g2, g3] = gains;
    const [l0, l1, l2, l3] = layers;

    for (let i = 0; i < len; i++) {
        const s = start + i;
        const fi = i < fadeIn ? i / fadeIn : 1;
        const fo = i > len - fadeOut ? (len - 1 - i) / fadeOut : 1;
        const env = fi * fo * scale;
        const vL = (l0.left[s] * g0 + l1.left[s] * g1 + l2.left[s] * g2 + l3.left[s] * g3) * env;
        const vR = (l0.right[s] * g0 + l1.right[s] * g1 + l2.right[s] * g2 + l3.right[s] * g3) * env;
        outL[i] = softKnee(vL);
        outR[i] = softKnee(vR);
        if ((i & 16383) === 16383) yield;
    }
    return buffer;
}

/**
 * Mix 4 pre-rendered stereo layers into a fresh `AudioBuffer` with per-play min/max
 * gains, optional slice window (`startSec`, `durSec`), and clean edge fades.
 */
export function buildMixedBuffer(
    ctx: AudioContext,
    layers: readonly [StereoLayerPair, StereoLayerPair, StereoLayerPair, StereoLayerPair],
    gains: readonly [number, number, number, number],
    options: {
        startSec?: number;
        durSec?: number;
        fadeInMs?: number;
        fadeOutMs?: number;
        masterScale?: number;
    } = {},
): AudioBuffer {
    const gen = buildMixedBufferSteps(ctx, layers, gains, options);
    let r = gen.next();
    while (!r.done) r = gen.next();
    return r.value;
}

/** Play a mixed stereo `AudioBuffer` into `v.out` with optional micro `playbackRate` jitter, low-pass cutoff, and automatic node disconnect. */
export function playResynthBuffer(
    v: VoiceRenderCtx,
    buffer: AudioBuffer,
    gain: number,
    playbackRate = 1,
    lowpassHz?: number,
): void {
    const rate = Math.max(0.5, Math.min(2.0, playbackRate));
    const src = v.ctx.createBufferSource();
    src.buffer = buffer;
    src.playbackRate.setValueAtTime(rate, v.now);
    const env = v.ctx.createGain();
    env.gain.setValueAtTime(gain, v.now);
    let lp: BiquadFilterNode | null = null;
    if (lowpassHz != null && lowpassHz < 16000) {
        lp = v.ctx.createBiquadFilter();
        lp.type = "lowpass";
        lp.frequency.setValueAtTime(Math.max(180, lowpassHz), v.now);
        lp.Q.setValueAtTime(0.65, v.now);
        src.connect(lp);
        lp.connect(env);
    } else {
        src.connect(env);
    }
    env.connect(v.out);
    src.onended = () => {
        try { src.disconnect(); } catch { /* ignore */ }
        if (lp) {
            try { lp.disconnect(); } catch { /* ignore */ }
        }
        try { env.disconnect(); } catch { /* ignore */ }
    };
    src.start(v.now);
    v.registerDuration(buffer.duration / rate);
}
