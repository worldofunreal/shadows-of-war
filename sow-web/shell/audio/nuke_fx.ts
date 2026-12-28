import { clamp, createRng, type VoiceRenderCtx } from "./dsp.ts";
import { NUKE_DETONATION_DATA } from "./nuke_data.ts";
import {
    createStereoPair,
    oscillateRange,
    playResynthBuffer,
    renderCalibratedNoiseBand,
    renderGaborAtom,
    RESYNTH_SR,
    type Range,
    type StereoLayerPair,
} from "./resynth_kit.ts";
import { NukeAudioLevel } from "./types.ts";

const TAU = Math.PI * 2;

/** Safe per-play procedural oscillation (±12% — organic variety without losing weight). */
export const NUKE_LAYER_RANGES: readonly [Range, Range, Range, Range] = [
    { min: 0.88, max: 1.12 }, // sub (< 140 Hz)
    { min: 0.88, max: 1.12 }, // shock (140–550 Hz)
    { min: 0.86, max: 1.14 }, // rumble (550–1800 Hz)
    { min: 0.82, max: 1.14 }, // top (> 1800 Hz, heavily trimmed)
];

/** Hard cap on overlapping bomb tails so 100 bombs in 2 s never turn into low-end mud. */
const MAX_ACTIVE_NUKES = 3;
const NUKE_VARIANTS = 2;

type FourLayers = [StereoLayerPair, StereoLayerPair, StereoLayerPair, StereoLayerPair];

const layerCache = new WeakMap<AudioContext, FourLayers>();
const bufferCache = new WeakMap<AudioContext, Map<string, AudioBuffer>>();
const variantCountCache = new WeakMap<AudioContext, number>();
const maxActiveCache = new WeakMap<AudioContext, number>();
const activeEnds = new WeakMap<AudioContext, number[]>();

const NUKE_PREWARM_LEVELS: readonly number[] = [
    NukeAudioLevel.Atom,
    NukeAudioLevel.Hydrogen,
    NukeAudioLevel.MirvWarhead,
];

function* buildNukeLayersSteps(): Generator<void, FourLayers, void> {
    const N = NUKE_DETONATION_DATA.length;
    const sub = createStereoPair(N);
    const shock = createStereoPair(N);
    const rumble = createStereoPair(N);
    const top = createStereoPair(N);

    const atoms = NUKE_DETONATION_DATA.atoms;
    for (let i = 0; i < atoms.length; i++) {
        const atom = atoms[i];
        const hz = atom[2];
        const target = hz < 140 ? sub : hz < 550 ? shock : hz < 1800 ? rumble : top;
        renderGaborAtom(target, atom);
        if ((i + 1) % 24 === 0) yield;
    }

    const bands = NUKE_DETONATION_DATA.bands;
    for (let idx = 0; idx < bands.length; idx++) {
        const band = bands[idx];
        const hz = band[0];
        const target = hz < 140 ? sub : hz < 550 ? shock : hz < 1800 ? rumble : top;
        // envSmooth = 0.03 kills frame-edge zipper/sizzle noise.
        renderCalibratedNoiseBand(
            target,
            N,
            NUKE_DETONATION_DATA.hop,
            band,
            7411 + Math.imul(idx + 1, 0x9e3779b1),
            0.03,
        );
        if ((idx + 1) % 2 === 0) yield;
    }

    return [sub, shock, rumble, top];
}

function buildNukeLayers(): FourLayers {
    const gen = buildNukeLayersSteps();
    let step = gen.next();
    while (!step.done) step = gen.next();
    return step.value;
}

function getNukeLayers(ctx: AudioContext): FourLayers {
    let layers = layerCache.get(ctx);
    if (!layers) {
        layers = buildNukeLayers();
        layerCache.set(ctx, layers);
    }
    return layers;
}

/**
 * Incrementally bakes Atom / Hydrogen / MIRV nuke variants during idle slices,
 * caps concurrent nuke tails on mobile (`2` vs `3`), and drops raw 4-layer
 * scratch arrays (~3.37 MB) immediately once baked.
 */
export function* prewarmNukeSteps(ctx: AudioContext, isMobile: boolean): Generator<void, void, void> {
    const targetVariants = isMobile ? 1 : NUKE_VARIANTS;
    variantCountCache.set(ctx, targetVariants);
    maxActiveCache.set(ctx, isMobile ? 2 : MAX_ACTIVE_NUKES);
    let map = bufferCache.get(ctx);
    if (!map) {
        map = new Map();
        bufferCache.set(ctx, map);
    }
    let missing = false;
    for (const level of NUKE_PREWARM_LEVELS) {
        for (let slot = 0; slot < targetVariants; slot++) {
            if (!map.has(`${level}:${slot}`)) {
                missing = true;
                break;
            }
        }
        if (missing) break;
    }
    if (!missing) {
        layerCache.delete(ctx);
        return;
    }
    const layers = layerCache.get(ctx) ?? (yield* buildNukeLayersSteps());
    for (const level of NUKE_PREWARM_LEVELS) {
        for (let slot = 0; slot < targetVariants; slot++) {
            const key = `${level}:${slot}`;
            if (map.has(key)) continue;
            const rng = createRng((0x4e554b45 + Math.imul(level * 16 + slot + 1, 0x9e3779b1)) >>> 0);
            const { left, right } = yield* renderNukeImpactPcmSteps(level, rng, layers, 1.0);
            const buffer = ctx.createBuffer(2, left.length, RESYNTH_SR);
            buffer.getChannelData(0).set(left);
            buffer.getChannelData(1).set(right);
            map.set(key, buffer);
            yield;
        }
    }
    layerCache.delete(ctx);
}

function admitConcurrentNuke(ctx: AudioContext, now: number, durSec: number): boolean {
    let ends = activeEnds.get(ctx);
    if (!ends) {
        ends = [];
        activeEnds.set(ctx, ends);
    }
    // Prune expired tails
    let write = 0;
    for (let i = 0; i < ends.length; i++) {
        if (ends[i] > now) ends[write++] = ends[i];
    }
    ends.length = write;
    const cap = maxActiveCache.get(ctx) ?? MAX_ACTIVE_NUKES;
    if (ends.length >= cap) {
        return false;
    }
    ends.push(now + Math.min(durSec, 1.8));
    return true;
}

function resampleAdd(dstL: Float32Array, dstR: Float32Array, src: StereoLayerPair, gain: number, rate: number, delaySec: number): void {
    const d = Math.round(delaySec * RESYNTH_SR);
    const srcLen = src.left.length;
    const outSpan = Math.min(dstL.length - d, Math.floor((srcLen - 1) / rate));
    for (let i = 0; i < outSpan; i++) {
        const pos = i * rate;
        const i0 = pos | 0;
        const frac = pos - i0;
        dstL[d + i] += (src.left[i0] + (src.left[i0 + 1] - src.left[i0]) * frac) * gain;
        dstR[d + i] += (src.right[i0] + (src.right[i0 + 1] - src.right[i0]) * frac) * gain;
    }
}

function lowpassInPlace(arr: Float32Array, cutoffHz: number, passes = 2): void {
    const w = (TAU * cutoffHz) / RESYNTH_SR;
    const a = Math.sin(w) / (2 * 0.707);
    const c = Math.cos(w);
    const b0 = (1 - c) / 2;
    const b1 = 1 - c;
    const a0 = 1 + a;
    const c0 = b0 / a0;
    const c1 = b1 / a0;
    const d1 = (-2 * c) / a0;
    const d2 = (1 - a) / a0;
    for (let p = 0; p < passes; p++) {
        let x1 = 0, x2 = 0, y1 = 0, y2 = 0;
        for (let i = 0; i < arr.length; i++) {
            const x = arr[i];
            const y = c0 * x + c1 * x1 + c0 * x2 - d1 * y1 - d2 * y2;
            x2 = x1; x1 = x; y2 = y1; y1 = y;
            arr[i] = y;
        }
    }
}

function normalizeGentle(left: Float32Array, right: Float32Array, targetRmsDb: number, maxPeak: number): void {
    const n = left.length;
    let sq = 0;
    let pk = 0;
    for (let i = 0; i < n; i++) {
        sq += 0.5 * (left[i] * left[i] + right[i] * right[i]);
        pk = Math.max(pk, Math.abs(left[i]), Math.abs(right[i]));
    }
    const rms = Math.sqrt(sq / Math.max(1, n));
    const scale = Math.min(maxPeak / Math.max(pk, 1e-6), Math.pow(10, targetRmsDb / 20) / Math.max(rms, 1e-6));
    for (let i = 0; i < n; i++) {
        left[i] *= scale;
        right[i] *= scale;
    }
}

function* renderNukeImpactPcmSteps(
    level: number,
    rng: () => number,
    layers: FourLayers,
    proximity = 1.0,
): Generator<void, { left: Float32Array; right: Float32Array; durSec: number; zoomLpHz: number }, void> {
    const hydrogen = level === NukeAudioLevel.Hydrogen;
    const mirv = level === NukeAudioLevel.MirvWarhead;
    const gSub = oscillateRange(rng, NUKE_LAYER_RANGES[0]);
    const gShock = oscillateRange(rng, NUKE_LAYER_RANGES[1]);
    const gRumble = oscillateRange(rng, NUKE_LAYER_RANGES[2]);
    const gTop = oscillateRange(rng, NUKE_LAYER_RANGES[3]);

    const baseN = layers[0].left.length;
    const comb = createStereoPair(baseN);
    const rumbleTrim = hydrogen ? 0.45 : mirv ? 0.85 : 0.65;
    const topTrim = hydrogen ? 0.1 : mirv ? 0.35 : 0.24;
    for (let i = 0; i < baseN; i++) {
        comb.left[i] =
            layers[0].left[i] * gSub +
            layers[1].left[i] * gShock +
            layers[2].left[i] * gRumble * rumbleTrim +
            layers[3].left[i] * gTop * topTrim;
        comb.right[i] =
            layers[0].right[i] * gSub +
            layers[1].right[i] * gShock +
            layers[2].right[i] * gRumble * rumbleTrim +
            layers[3].right[i] * gTop * topTrim;
    }
    yield;

    const durSec = hydrogen ? 3.85 : mirv ? 1.05 : 2.75;
    const N = Math.round(durSec * RESYNTH_SR);
    const left = new Float32Array(N);
    const right = new Float32Array(N);
    const attMs = hydrogen ? 68 : mirv ? 20 : 38;
    const tailFadeSec = hydrogen ? 0.95 : mirv ? 0.25 : 0.55;
    const bakedLpHz = hydrogen ? 460 : mirv ? 1150 : 880;

    if (hydrogen) {
        resampleAdd(left, right, comb, 0.95, 0.58, 0.0);
        yield;
        resampleAdd(left, right, layers[0], 0.72 * gSub, 0.46, 0.34);
        resampleAdd(left, right, layers[1], 0.32 * gShock, 0.52, 0.42);
        yield;
        // Slow descending sub-floor under the tail
        let ph = 0;
        for (let i = 0; i < N; i++) {
            const t = i / RESYNTH_SR;
            const f = 26 + 44 * Math.exp(-t * 1.15);
            ph += (TAU * f) / RESYNTH_SR;
            const env = Math.sin(Math.min(1, t / 0.14) * (Math.PI / 2)) * Math.exp(-t * 0.95) * 0.16 * gSub;
            left[i] += Math.sin(ph) * env;
            right[i] += Math.sin(ph) * env;
            if ((i & 32767) === 32767) yield;
        }
    } else if (mirv) {
        resampleAdd(left, right, comb, 0.9, 1.05, 0.0);
    } else {
        resampleAdd(left, right, comb, 1.0, 0.82, 0.0);
    }
    yield;

    const att = Math.round((attMs * RESYNTH_SR) / 1000);
    const fo = Math.min(Math.round(tailFadeSec * RESYNTH_SR), Math.floor(N * 0.42));
    for (let i = 0; i < N; i++) {
        const fi = i < att ? Math.sin((i / att) * (Math.PI / 2)) : 1;
        const f = i > N - fo ? Math.cos(((i - (N - fo)) / fo) * (Math.PI / 2)) : 1;
        const env = fi * f;
        left[i] *= env;
        right[i] *= env;
    }
    yield;

    lowpassInPlace(left, bakedLpHz, 1);
    yield;
    lowpassInPlace(left, bakedLpHz, 1);
    yield;
    lowpassInPlace(right, bakedLpHz, 1);
    yield;
    lowpassInPlace(right, bakedLpHz, 1);
    yield;
    normalizeGentle(left, right, hydrogen ? -24.5 : -25.0, 0.28);

    // Dynamic camera zoom/distance filter: far = muffled/relaxed, close = full body.
    const prox = clamp(proximity, 0, 1);
    const zoomLpHz = hydrogen
        ? 390 + prox * 330   // 390 Hz far -> 720 Hz close
        : mirv
          ? 700 + prox * 750 // 700 Hz far -> 1450 Hz close
          : 480 + prox * 700; // 480 Hz far -> 1180 Hz close

    return { left, right, durSec, zoomLpHz };
}

export function renderNukeImpactPcm(
    level: number,
    rng: () => number,
    layers: FourLayers,
    proximity = 1.0,
): { left: Float32Array; right: Float32Array; durSec: number; zoomLpHz: number } {
    const gen = renderNukeImpactPcmSteps(level, rng, layers, proximity);
    let r = gen.next();
    while (!r.done) r = gen.next();
    return r.value;
}

/**
 * Pure-code stereo NukeImpact (`Atom` / `Hydrogen` / `MIRV`) with:
 *   - 4 pre-rendered stereo layers + ±12% procedural oscillation per bomb
 *   - Zoom/distance-coupled LPF (relaxed/bofo from far away, fuller up close)
 *   - Hard concurrent cap (MAX_ACTIVE_NUKES = 3) for mass bombardments
 */
export function playNukeImpactFx(v: VoiceRenderCtx, level: number, intensity: number): void {
    const hydrogen = level === NukeAudioLevel.Hydrogen;
    const mirv = level === NukeAudioLevel.MirvWarhead;
    const durGuess = hydrogen ? 3.85 : mirv ? 1.05 : 2.75;
    if (!admitConcurrentNuke(v.ctx, v.now, durGuess)) {
        v.registerDuration(0.02);
        return;
    }
    let map = bufferCache.get(v.ctx);
    if (!map) {
        map = new Map();
        bufferCache.set(v.ctx, map);
    }
    const count = variantCountCache.get(v.ctx) ?? NUKE_VARIANTS;
    const slot = Math.floor(v.rng() * count);
    const key = `${level}:${slot}`;
    let buffer = map.get(key);
    if (!buffer) {
        const layers = getNukeLayers(v.ctx);
        const { left, right } = renderNukeImpactPcm(level, v.rng, layers, 1.0);
        buffer = v.ctx.createBuffer(2, left.length, RESYNTH_SR);
        buffer.getChannelData(0).set(left);
        buffer.getChannelData(1).set(right);
        map.set(key, buffer);
    }
    // Dynamic camera zoom/distance filter computed at playback time (zero buffer reallocation!).
    const prox = clamp(v.perspective.dryGain, 0, 1);
    const zoomLpHz = hydrogen
        ? 390 + prox * 330
        : mirv
          ? 700 + prox * 750
          : 480 + prox * 700;
    const rate = 0.96 + v.rng() * 0.08;
    const gain = 0.72 + 0.28 * clamp(intensity, 0.2, 1);
    playResynthBuffer(v, buffer, gain, rate, zoomLpHz);
}
