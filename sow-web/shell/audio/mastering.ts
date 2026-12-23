/**
 * Offline mastering shared by the pre-rendered cues (`fire_fx.ts`, `era_fx.ts`).
 * Everything heavy is a generator, so callers can spread one take over many idle slices.
 */
import { RESYNTH_SR, type StereoLayerPair } from "./resynth_kit.ts";

const SR = RESYNTH_SR;
const TAU = Math.PI * 2;

export const db = (value: number): number => Math.pow(10, value / 20);

export type Steps<T> = Generator<void, T, void>;

/** Runs a stepped render to the end, blocking. */
export function finishSteps<T>(steps: Steps<T>): T {
    for (;;) {
        const r = steps.next();
        if (r.done) return r.value;
    }
}

/** `[threshold dB, ratio, attack ms, release ms, makeup dB]`. */
type Band = readonly [number, number, number, number, number?];

export interface MasterSettings {
    /** Below 160 Hz, up to 2.4 kHz, and above. */
    readonly low: Band;
    readonly mid: Band;
    readonly high: Band;
    readonly presenceDb: number;
    readonly softenMs: number;
    readonly warmth: number;
    readonly loudnessDb: number;
    readonly ceilingDb: number;
}

function biquad(x: Float32Array, type: "lp" | "hp" | "pk", hz: number, q = Math.SQRT1_2, gainDb = 0): Float32Array {
    const w = (TAU * hz) / SR;
    const c = Math.cos(w);
    const al = Math.sin(w) / (2 * q);
    const A = Math.pow(10, gainDb / 40);
    const peak = type === "pk";
    const a0 = peak ? 1 + al / A : 1 + al;
    const a1 = (-2 * c) / a0;
    const a2 = (peak ? 1 - al / A : 1 - al) / a0;
    const b1 = peak ? a1 : (type === "lp" ? 1 - c : -(1 + c)) / a0;
    const b0 = peak ? (1 + al * A) / a0 : Math.abs(b1) / 2;
    const b2 = peak ? (1 - al * A) / a0 : b0;
    const y = new Float32Array(x.length);
    let x1 = 0, x2 = 0, y1 = 0, y2 = 0;
    for (let i = 0; i < x.length; i++) {
        const v = b0 * x[i] + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        x2 = x1; x1 = x[i]; y2 = y1; y1 = v;
        y[i] = v;
    }
    return y;
}

const mapPair = (p: StereoLayerPair, fn: (ch: Float32Array) => Float32Array): StereoLayerPair => ({
    left: fn(p.left),
    right: fn(p.right),
});
/** 4th-order crossover slope. */
function* split(p: StereoLayerPair, type: "lp" | "hp", hz: number): Steps<StereoLayerPair> {
    const once = mapPair(p, (ch) => biquad(ch, type, hz));
    yield;
    const twice = mapPair(once, (ch) => biquad(ch, type, hz));
    yield;
    return twice;
}

/** Linked stereo compressor with 3 ms lookahead: gain drops before the peak arrives. */
function* compress(p: StereoLayerPair, thr: number, ratio: number, attackMs: number, releaseMs: number, makeupDb = 0): Steps<void> {
    const { left, right } = p;
    const n = left.length;
    const look = 3 * 48;
    const ka = Math.exp(-1 / (attackMs * 48));
    const kr = Math.exp(-1 / (releaseMs * 48));
    const hold = Math.exp(-1 / (6 * 48));
    const kneeStart = db(thr - 3);
    const slope = 1 - 1 / ratio;
    const makeup = db(makeupDb);
    let env = 0;
    let reduction = 0;
    for (let i = 0; i < n + look; i++) {
        const peak = i < n ? Math.max(Math.abs(left[i]), Math.abs(right[i])) : 0;
        env = Math.max(peak, env * hold);
        let want = 0;
        if (env > kneeStart) {
            const over = 20 * Math.log10(env) - thr;
            want = (over < 3 ? (over + 3) ** 2 / 12 : over) * slope;
        }
        reduction = want + (reduction - want) * (want > reduction ? ka : kr);
        if (i >= look) {
            const g = reduction > 0.005 ? makeup * Math.exp(reduction * -0.115129) : makeup;
            left[i - look] *= g;
            right[i - look] *= g;
        }
        if (i % 24000 === 23999) yield;
    }
}

/** Lookahead ceiling (moving minimum, then average): peaks are turned down, never clipped. */
function* limit(p: StereoLayerPair, ceiling: number): Steps<void> {
    const { left, right } = p;
    const n = left.length;
    const W = 4 * 48;
    const need = new Float32Array(n + 2 * W).fill(1);
    for (let i = 0; i < n; i++) need[i + W] = Math.min(1, ceiling / Math.max(1e-9, Math.abs(left[i]), Math.abs(right[i])));
    yield;
    const min = new Float32Array(need.length);
    const queue: number[] = [];
    let head = 0;
    for (let i = 0; i < need.length; i++) {
        while (queue.length > head && need[queue[queue.length - 1]] >= need[i]) queue.pop();
        queue.push(i);
        if (queue[head] <= i - W) head++;
        min[i] = need[queue[head]];
        if (i % 48000 === 47999) yield;
    }
    yield;
    let sum = 0;
    for (let j = 0; j < W; j++) sum += min[W + j];
    for (let i = 0; i < n; i++) {
        if (i > 0) sum += min[i + 2 * W - 1] - min[i + W - 1];
        left[i] *= sum / W;
        right[i] *= sum / W;
    }
}

/** Perceived loudness (K curve) of the loudest 100 ms, in dB. */
export function peakLoudnessDb(p: StereoLayerPair): number {
    const { left, right } = mapPair(p, (ch) => biquad(biquad(ch, "hp", 38, 0.5), "pk", 3200, 0.5, 3.5));
    const W = 4800;
    let sum = 0;
    let top = 0;
    for (let i = 0; i < left.length; i++) {
        sum += left[i] ** 2 + right[i] ** 2;
        if (i >= W) sum -= left[i - W] ** 2 + right[i - W] ** 2;
        top = Math.max(top, sum);
    }
    return 10 * Math.log10(top / (2 * W) + 1e-12);
}

/** Per-band control, equal loudness between takes, soft edges, hard peak ceiling. */
export function* master(mix: StereoLayerPair, s: MasterSettings): Steps<StereoLayerPair> {
    const n = mix.left.length;
    const input = mapPair(mix, (ch) => biquad(ch, "hp", 34));
    const low = yield* split(input, "lp", 160);
    const rest = yield* split(input, "hp", 160);
    yield;
    yield* compress(low, ...s.low);
    const mids = yield* split(rest, "lp", 2400);
    yield;
    yield* compress(mids, ...s.mid);
    const highs = yield* split(rest, "hp", 2400);
    yield;
    yield* compress(highs, ...s.high);
    yield;
    const soften = Math.round(s.softenMs * 48);
    const fade = Math.round(0.12 * SR);
    const finishChannel = function* (lo: Float32Array, mi: Float32Array, hi: Float32Array): Steps<Float32Array> {
        // Low-end harmonics keep the hit readable on phone speakers without raising its peak.
        const drive = lo.map((v) => Math.tanh(v * 5 + 0.35) - 0.336);
        yield;
        const warm = biquad(biquad(drive, "hp", 150), "lp", 520);
        yield;
        const y = warm.map((v, i) => lo[i] + mi[i] + hi[i] + v * s.warmth);
        yield;
        const out = biquad(biquad(y, "pk", 1300, 0.7, s.presenceDb), "pk", 3300, 1, -1);
        for (let i = 0; i < soften; i++) out[i] *= Math.sin(((i / soften) * Math.PI) / 2) ** 2;
        for (let i = 0; i < fade; i++) out[n - 1 - i] *= Math.sin(((i / fade) * Math.PI) / 2) ** 2;
        return out;
    };
    const left = yield* finishChannel(low.left, mids.left, highs.left);
    yield;
    const out = { left, right: yield* finishChannel(low.right, mids.right, highs.right) };
    yield;
    const gain = db(Math.min(5, s.loudnessDb - peakLoudnessDb(out)));
    for (let i = 0; i < n; i++) {
        out.left[i] *= gain;
        out.right[i] *= gain;
    }
    yield;
    yield* limit(out, db(s.ceilingDb));
    return out;
}
