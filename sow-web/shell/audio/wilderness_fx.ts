import { clamp, createRng, type VoiceRenderCtx } from "./dsp.ts";
import { oscillateRange, playResynthBuffer, RESYNTH_SR, type Range } from "./resynth_kit.ts";

const TAU = Math.PI * 2;

/**
 * Procedural min/max oscillation ranges for the two approved Wilderness families
 * (from `Wilderness-8-Procedural.html`):
 *   - AttackOrder (Wilderness) → `4 · Estaca + banderín` (wooden stake in soil + linen flick)
 *   - LandExpand  (Nature)     → `2 · Pisada en musgo y tierra` (cushioned step + round leaf pops)
 */
export const BANNER_STAKE_RANGES = {
    body: { min: 0.82, max: 1.18 } as Range,
    soil: { min: 0.75, max: 1.25 } as Range,
    cloth: { min: 0.7, max: 1.3 } as Range,
    hzMul: { min: 0.92, max: 1.08 } as Range,
    clothDur: { min: 0.1, max: 0.19 } as Range,
};

export const MOSS_STEP_RANGES = {
    thud: { min: 0.8, max: 1.2 } as Range,
    soil: { min: 0.75, max: 1.25 } as Range,
    leaf: { min: 0.65, max: 1.25 } as Range,
    hzMul: { min: 0.92, max: 1.08 } as Range,
};

function addBodyTone(
    l: Float32Array,
    r: Float32Array,
    n: number,
    opts: {
        startSec?: number;
        durSec: number;
        hz0: number;
        hz1: number;
        drop: number;
        decay: number;
        amp: number;
        pan?: number;
        attackMs?: number;
        harm?: number;
    },
): void {
    const s0 = Math.round((opts.startSec ?? 0) * RESYNTH_SR);
    const len = Math.min(n - s0, Math.round(opts.durSec * RESYNTH_SR));
    if (len <= 8) return;
    const att = Math.max(1, Math.round(((opts.attackMs ?? 3) * RESYNTH_SR) / 1000));
    const pan = clamp(opts.pan ?? 0, -0.95, 0.95);
    const pL = Math.cos(((pan + 1) * Math.PI) / 4);
    const pR = Math.sin(((pan + 1) * Math.PI) / 4);
    const harm = opts.harm ?? 0;
    let ph = 0;
    for (let i = 0; i < len; i++) {
        const t = i / RESYNTH_SR;
        const f = opts.hz1 + (opts.hz0 - opts.hz1) * Math.exp(-t * opts.drop);
        ph += (TAU * f) / RESYNTH_SR;
        const env = (i < att ? i / att : 1) * Math.exp(-t * opts.decay);
        const s = (Math.sin(ph) + harm * Math.sin(ph * 1.98) * Math.exp(-t * opts.decay * 1.3)) * env * opts.amp;
        l[s0 + i] += s * pL;
        r[s0 + i] += s * pR;
    }
}

function addWarmNoise(
    l: Float32Array,
    r: Float32Array,
    n: number,
    rng: () => number,
    opts: {
        startSec?: number;
        durSec: number;
        hz: number;
        endHz?: number;
        q?: number;
        amp: number;
        pan?: number;
        attackFrac?: number;
        expDecay?: boolean;
    },
): void {
    const s0 = Math.round((opts.startSec ?? 0) * RESYNTH_SR);
    const len = Math.min(n - s0, Math.round(opts.durSec * RESYNTH_SR));
    if (len <= 8) return;
    const endHz = opts.endHz ?? opts.hz;
    const q = Math.max(0.35, opts.q ?? 1.2);
    const attFrac = clamp(opts.attackFrac ?? 0.2, 0.02, 0.9);
    const pan = clamp(opts.pan ?? 0, -0.95, 0.95);
    const pL = Math.cos(((pan + 1) * Math.PI) / 4);
    const pR = Math.sin(((pan + 1) * Math.PI) / 4);

    let b1 = 0, b2 = 0, y1 = 0, y2 = 0;
    let b1r = 0, b2r = 0, y1r = 0, y2r = 0;
    let g = 0, pc = 0, rc = 0;
    for (let i = 0; i < len; i++) {
        const u = i / Math.max(1, len - 1);
        if ((i & 31) === 0) {
            const f = clamp(opts.hz + (endHz - opts.hz) * u, 45, RESYNTH_SR * 0.42);
            const w = (TAU * f) / RESYNTH_SR;
            const a = Math.sin(w) / (2 * q);
            g = a / (1 + a);
            pc = (2 * Math.cos(w)) / (1 + a);
            rc = (a - 1) / (a + 1);
        }
        const nL = rng() * 2 - 1;
        const nR = rng() * 2 - 1;
        const outL = g * (nL - b2) + pc * y1 + rc * y2;
        b2 = b1; b1 = nL; y2 = y1; y1 = outL;
        const outR = g * (nR - b2r) + pc * y1r + rc * y2r;
        b2r = b1r; b1r = nR; y2r = y1r; y1r = outR;

        let env: number;
        if (u < attFrac) {
            env = Math.sin((u / attFrac) * (Math.PI / 2));
        } else {
            const d = (u - attFrac) / Math.max(0.01, 1 - attFrac);
            env = opts.expDecay ? Math.exp(-d * 4.5) : Math.cos(d * (Math.PI / 2));
        }
        l[s0 + i] += outL * env * opts.amp * pL;
        r[s0 + i] += outR * env * opts.amp * pR;
    }
}

/** Gentle 3.2 kHz low-pass + RMS target normalization so foley never spikes or sounds sharp. */
function finalizeWarmFoley(l: Float32Array, r: Float32Array, targetRmsDb: number): { left: Float32Array; right: Float32Array } {
    const n = l.length;
    const w = (TAU * 3200) / RESYNTH_SR;
    const alpha = Math.sin(w) / (2 * 0.707);
    const cosw = Math.cos(w);
    const b0 = (1 - cosw) / 2;
    const b1 = 1 - cosw;
    const a0 = 1 + alpha;
    const c0 = b0 / a0;
    const c1 = b1 / a0;
    const d1 = (-2 * cosw) / a0;
    const d2 = (1 - alpha) / a0;
    for (const ch of [l, r]) {
        let x1 = 0, x2 = 0, y1 = 0, y2 = 0;
        for (let i = 0; i < n; i++) {
            const x = ch[i];
            const y = c0 * x + c1 * x1 + c0 * x2 - d1 * y1 - d2 * y2;
            x2 = x1; x1 = x; y2 = y1; y1 = y;
            ch[i] = y;
        }
    }
    const fade = Math.min(Math.round(0.03 * RESYNTH_SR), Math.floor(n * 0.2));
    let sumSq = 0;
    let peak = 0;
    for (let i = 0; i < n; i++) {
        const f = i > n - fade ? (n - 1 - i) / Math.max(1, fade) : 1;
        l[i] *= f;
        r[i] *= f;
        sumSq += 0.5 * (l[i] * l[i] + r[i] * r[i]);
        peak = Math.max(peak, Math.abs(l[i]), Math.abs(r[i]));
    }
    const rms = Math.sqrt(sumSq / Math.max(1, n));
    const target = Math.pow(10, targetRmsDb / 20);
    const scale = Math.min(0.42 / Math.max(peak, 1e-6), target / Math.max(rms, 1e-6));
    for (let i = 0; i < n; i++) {
        l[i] *= scale;
        r[i] *= scale;
    }
    return { left: l, right: r };
}

/** Pure procedural render of `4 · Estaca + banderín` (for tests, loudness checks, and runtime). */
export function renderBannerStakePcm(rng: () => number, intensity = 0.65): { left: Float32Array; right: Float32Array } {
    const n = Math.round(0.32 * RESYNTH_SR);
    const l = new Float32Array(n);
    const r = new Float32Array(n);
    const body = oscillateRange(rng, BANNER_STAKE_RANGES.body);
    const soil = oscillateRange(rng, BANNER_STAKE_RANGES.soil);
    const cloth = oscillateRange(rng, BANNER_STAKE_RANGES.cloth);
    const hzMul = oscillateRange(rng, BANNER_STAKE_RANGES.hzMul);
    const clothDur = oscillateRange(rng, BANNER_STAKE_RANGES.clothDur);
    const pan = (rng() - 0.5) * 0.16;

    addBodyTone(l, r, n, {
        durSec: 0.11,
        hz0: 205 * hzMul,
        hz1: 94 * hzMul,
        drop: 65,
        decay: 42,
        amp: 0.48 * body,
        attackMs: 2.5,
        harm: 0.14,
        pan,
    });
    addWarmNoise(l, r, n, rng, {
        durSec: 0.055,
        hz: 420 * hzMul,
        endHz: 240 * hzMul,
        q: 1.1,
        amp: 0.24 * soil,
        attackFrac: 0.12,
        expDecay: true,
        pan: -pan,
    });
    addWarmNoise(l, r, n, rng, {
        startSec: 0.032 + rng() * 0.012,
        durSec: clothDur,
        hz: 560 * hzMul,
        endHz: 940 * hzMul,
        q: 1.3,
        amp: 0.24 * cloth,
        attackFrac: 0.35,
        pan: 0.18 + (rng() - 0.5) * 0.14,
    });
    return finalizeWarmFoley(l, r, -23.5 + (clamp(intensity, 0.2, 1) - 0.65) * 3.0);
}

/** Pure procedural render of `2 · Pisada en musgo y tierra` (for tests, loudness checks, and runtime). */
export function renderMossStepPcm(rng: () => number, intensity = 0.65): { left: Float32Array; right: Float32Array } {
    const n = Math.round(0.32 * RESYNTH_SR);
    const l = new Float32Array(n);
    const r = new Float32Array(n);
    const thud = oscillateRange(rng, MOSS_STEP_RANGES.thud);
    const soil = oscillateRange(rng, MOSS_STEP_RANGES.soil);
    const leaf = oscillateRange(rng, MOSS_STEP_RANGES.leaf);
    const hzMul = oscillateRange(rng, MOSS_STEP_RANGES.hzMul);

    addBodyTone(l, r, n, {
        durSec: 0.12,
        hz0: 142 * hzMul,
        hz1: 62 * hzMul,
        drop: 38,
        decay: 30,
        amp: 0.42 * thud,
        attackMs: 5,
        pan: (rng() - 0.5) * 0.14,
    });
    addWarmNoise(l, r, n, rng, {
        durSec: 0.11,
        hz: 360 * hzMul,
        endHz: 185 * hzMul,
        q: 0.9,
        amp: 0.34 * soil,
        attackFrac: 0.2,
        expDecay: true,
    });
    const taps = rng() < 0.35 ? 3 : 2;
    for (let k = 0; k < taps; k++) {
        addWarmNoise(l, r, n, rng, {
            startSec: 0.025 + k * 0.055 + rng() * 0.02,
            durSec: 0.055,
            hz: (780 + rng() * 500) * hzMul,
            endHz: 520 * hzMul,
            q: 1.8,
            amp: 0.14 * leaf,
            attackFrac: 0.15,
            expDecay: true,
            pan: k % 2 ? 0.26 : -0.26,
        });
    }
    return finalizeWarmFoley(l, r, -27.5 + (clamp(intensity, 0.2, 1) - 0.65) * 3.0);
}

const wildAttackCache = new WeakMap<AudioContext, Map<string, AudioBuffer>>();
const wildExpandCache = new WeakMap<AudioContext, Map<string, AudioBuffer>>();
const variantCountCache = new WeakMap<AudioContext, number>();
const WILD_VARIANTS = 4;

/** Incrementally bakes Wilderness attack & expand variants for default quantized intensity (0.5). */
export function* prewarmWildernessSteps(ctx: AudioContext, isMobile: boolean): Generator<void, void, void> {
    const targetVariants = isMobile ? 2 : WILD_VARIANTS;
    variantCountCache.set(ctx, targetVariants);
    let atkMap = wildAttackCache.get(ctx);
    if (!atkMap) {
        atkMap = new Map();
        wildAttackCache.set(ctx, atkMap);
    }
    let expMap = wildExpandCache.get(ctx);
    if (!expMap) {
        expMap = new Map();
        wildExpandCache.set(ctx, expMap);
    }
    const qInt = 0.5;
    for (let slot = 0; slot < targetVariants; slot++) {
        const key = `${qInt}:${slot}`;
        if (!atkMap.has(key)) {
            const rng = createRng((0x57494c41 + Math.imul(slot + 1, 0x9e3779b1)) >>> 0);
            const { left, right } = renderBannerStakePcm(rng, qInt);
            const buffer = ctx.createBuffer(2, left.length, RESYNTH_SR);
            buffer.getChannelData(0).set(left);
            buffer.getChannelData(1).set(right);
            atkMap.set(key, buffer);
            yield;
        }
    }
    for (let slot = 0; slot < targetVariants; slot++) {
        const key = `${qInt}:${slot}`;
        if (!expMap.has(key)) {
            const rng = createRng((0x57494c45 + Math.imul(slot + 1, 0x9e3779b1)) >>> 0);
            const { left, right } = renderMossStepPcm(rng, qInt);
            const buffer = ctx.createBuffer(2, left.length, RESYNTH_SR);
            buffer.getChannelData(0).set(left);
            buffer.getChannelData(1).set(right);
            expMap.set(key, buffer);
            yield;
        }
    }
}

/** `AttackOrder` (Wilderness): wooden stake planted in earth + linen banner flick (cached variants for mobile). */
export function playWildernessAttack(v: VoiceRenderCtx, intensity: number, gain = 0.9): void {
    let map = wildAttackCache.get(v.ctx);
    if (!map) {
        map = new Map();
        wildAttackCache.set(v.ctx, map);
    }
    const qInt = Math.round(clamp(intensity, 0.2, 1) * 2) / 2;
    const count = variantCountCache.get(v.ctx) ?? WILD_VARIANTS;
    const slot = Math.floor(v.rng() * count);
    const key = `${qInt}:${slot}`;
    let buffer = map.get(key);
    if (!buffer) {
        const { left, right } = renderBannerStakePcm(v.rng, qInt);
        buffer = v.ctx.createBuffer(2, left.length, RESYNTH_SR);
        buffer.getChannelData(0).set(left);
        buffer.getChannelData(1).set(right);
        map.set(key, buffer);
    }
    const rate = 0.94 + v.rng() * 0.12;
    playResynthBuffer(v, buffer, gain, rate);
}

/** `LandExpand` (Nature): soft moss/soil step with tiny rounded dry-leaf pops (cached variants for mobile). */
export function playWildernessExpand(v: VoiceRenderCtx, intensity: number, gain = 0.48): void {
    let map = wildExpandCache.get(v.ctx);
    if (!map) {
        map = new Map();
        wildExpandCache.set(v.ctx, map);
    }
    const qInt = Math.round(clamp(intensity, 0.2, 1) * 2) / 2;
    const count = variantCountCache.get(v.ctx) ?? WILD_VARIANTS;
    const slot = Math.floor(v.rng() * count);
    const key = `${qInt}:${slot}`;
    let buffer = map.get(key);
    if (!buffer) {
        const { left, right } = renderMossStepPcm(v.rng, qInt);
        buffer = v.ctx.createBuffer(2, left.length, RESYNTH_SR);
        buffer.getChannelData(0).set(left);
        buffer.getChannelData(1).set(right);
        map.set(key, buffer);
    }
    const rate = 0.94 + v.rng() * 0.12;
    playResynthBuffer(v, buffer, gain, rate);
}
