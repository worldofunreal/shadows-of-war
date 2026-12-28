import { createRng, type VoiceRenderCtx } from "./dsp.ts";
import { DEPLOY_WARP3_DATA } from "./deploy_data.ts";
import {
    buildMixedBuffer,
    buildMixedBufferSteps,
    createStereoPair,
    oscillateRange,
    playResynthBuffer,
    renderCalibratedNoiseBand,
    renderGaborAtom,
    RESYNTH_SR,
    type Range,
    type StereoLayerPair,
} from "./resynth_kit.ts";

/**
 * Procedural min/max oscillation ranges around the user's tuned Warp #3 sliders:
 *   - warp   (Llegada / Warp):   37% → 26%..48%
 *   - sub    (Golpe / Sub):     128% → 100%..150%
 *   - rocks  (Cuerpo / Rocas):   80% → 64%..96%
 *   - debris (Escombros / Aire): 46% → 32%..62%
 */
export const DEPLOY_WARP3_LAYER_RANGES: readonly [Range, Range, Range, Range] = [
    { min: 0.26, max: 0.48 },
    { min: 1.0, max: 1.5 },
    { min: 0.64, max: 0.96 },
    { min: 0.32, max: 0.62 },
];

type FourLayers = [StereoLayerPair, StereoLayerPair, StereoLayerPair, StereoLayerPair];

const layerCache = new WeakMap<AudioContext, FourLayers>();
const bufferCache = new WeakMap<AudioContext, AudioBuffer[]>();
const variantCountCache = new WeakMap<AudioContext, number>();
const DEPLOY_VARIANTS = 4;

function* buildWarp3LayersSteps(): Generator<void, FourLayers, void> {
    const N = DEPLOY_WARP3_DATA.length;
    const warp = createStereoPair(N);
    const sub = createStereoPair(N);
    const rocks = createStereoPair(N);
    const debris = createStereoPair(N);
    const impactSmp = Math.round(DEPLOY_WARP3_DATA.impactSec * RESYNTH_SR);

    const atoms = DEPLOY_WARP3_DATA.atoms;
    for (let i = 0; i < atoms.length; i++) {
        const atom = atoms[i];
        const center = atom[0] + atom[1] * 0.5;
        const hz = atom[2];
        const target =
            hz < 210 ? sub : center < impactSmp * 0.85 ? warp : hz >= 1800 ? debris : rocks;
        renderGaborAtom(target, atom);
        if ((i + 1) % 24 === 0) yield;
    }

    const bands = DEPLOY_WARP3_DATA.bands;
    for (let idx = 0; idx < bands.length; idx++) {
        const band = bands[idx];
        const hz = band[0];
        const target = hz < 210 ? sub : hz >= 1800 ? debris : rocks;
        renderCalibratedNoiseBand(target, N, DEPLOY_WARP3_DATA.hop, band, 7241 + Math.imul(idx + 1, 0x9e3779b1));
        if ((idx + 1) % 2 === 0) yield;
    }

    // Smoothly route pre-impact mid/high build-up into `warp` so the 4 sliders stay independent.
    yield;
    const cut = Math.round(DEPLOY_WARP3_DATA.impactSec * 0.78 * RESYNTH_SR);
    const fade = Math.round(0.055 * RESYNTH_SR);
    const limit = Math.min(N, cut + fade);
    for (const src of [rocks, debris]) {
        for (let i = 0; i < limit; i++) {
            const w = i <= cut ? 1 : Math.max(0, 1 - (i - cut) / fade);
            warp.left[i] += src.left[i] * w;
            warp.right[i] += src.right[i] * w;
            src.left[i] *= 1 - w;
            src.right[i] *= 1 - w;
        }
    }
    yield;

    return [warp, sub, rocks, debris];
}

function buildWarp3Layers(): FourLayers {
    const gen = buildWarp3LayersSteps();
    let step = gen.next();
    while (!step.done) step = gen.next();
    return step.value;
}

function getWarp3Layers(ctx: AudioContext): FourLayers {
    let layers = layerCache.get(ctx);
    if (!layers) {
        layers = buildWarp3Layers();
        layerCache.set(ctx, layers);
    }
    return layers;
}

/**
 * Incrementally bakes DeployTroops variants during idle slices, then drops the
 * raw 4-layer scratch arrays (~1.76 MB) immediately once baked.
 */
export function* prewarmDeploySteps(ctx: AudioContext, isMobile: boolean): Generator<void, void, void> {
    const targetVariants = isMobile ? 2 : DEPLOY_VARIANTS;
    variantCountCache.set(ctx, targetVariants);
    let buffers = bufferCache.get(ctx);
    if (!buffers) {
        buffers = [];
        bufferCache.set(ctx, buffers);
    }
    let missing = false;
    for (let slot = 0; slot < targetVariants; slot++) {
        if (!buffers[slot]) {
            missing = true;
            break;
        }
    }
    if (!missing) {
        layerCache.delete(ctx);
        return;
    }
    const layers = layerCache.get(ctx) ?? (yield* buildWarp3LayersSteps());
    for (let slot = 0; slot < targetVariants; slot++) {
        if (buffers[slot]) continue;
        const rng = createRng((0x57415250 + Math.imul(slot + 1, 0x9e3779b1)) >>> 0);
        const gains: [number, number, number, number] = [
            oscillateRange(rng, DEPLOY_WARP3_LAYER_RANGES[0]),
            oscillateRange(rng, DEPLOY_WARP3_LAYER_RANGES[1]),
            oscillateRange(rng, DEPLOY_WARP3_LAYER_RANGES[2]),
            oscillateRange(rng, DEPLOY_WARP3_LAYER_RANGES[3]),
        ];
        buffers[slot] = yield* buildMixedBufferSteps(ctx, layers, gains, {
            fadeInMs: 6,
            fadeOutMs: 14,
            masterScale: 0.34,
        });
        yield;
    }
    layerCache.delete(ctx);
}

/**
 * Pure-code stereo Warp #3 deploy foley with cached procedural variants.
 * Pre-renders the 4 stereo layers once per AudioContext and caches up to 4 min/max
 * mixed AudioBuffers lazily (0 bytes allocated & < 0.02 ms per repeat play on mobile).
 */
export function playDeployOrchestra(v: VoiceRenderCtx, gain = 0.88): void {
    let buffers = bufferCache.get(v.ctx);
    if (!buffers) {
        buffers = [];
        bufferCache.set(v.ctx, buffers);
    }
    const count = variantCountCache.get(v.ctx) ?? DEPLOY_VARIANTS;
    const slot = Math.floor(v.rng() * count);
    let buffer = buffers[slot];
    if (!buffer) {
        const layers = getWarp3Layers(v.ctx);
        const gains: [number, number, number, number] = [
            oscillateRange(v.rng, DEPLOY_WARP3_LAYER_RANGES[0]),
            oscillateRange(v.rng, DEPLOY_WARP3_LAYER_RANGES[1]),
            oscillateRange(v.rng, DEPLOY_WARP3_LAYER_RANGES[2]),
            oscillateRange(v.rng, DEPLOY_WARP3_LAYER_RANGES[3]),
        ];
        buffer = buildMixedBuffer(v.ctx, layers, gains, {
            fadeInMs: 6,
            fadeOutMs: 14,
            masterScale: 0.34,
        });
        buffers[slot] = buffer;
    }
    const rate = 0.96 + v.rng() * 0.08;
    playResynthBuffer(v, buffer, gain, rate);
}
