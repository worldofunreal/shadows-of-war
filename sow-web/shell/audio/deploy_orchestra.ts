import { type VoiceRenderCtx } from "./dsp.ts";
import { DEPLOY_WARP3_DATA } from "./deploy_data.ts";
import {
    buildMixedBuffer,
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

function buildWarp3Layers(): FourLayers {
    const N = DEPLOY_WARP3_DATA.length;
    const warp = createStereoPair(N);
    const sub = createStereoPair(N);
    const rocks = createStereoPair(N);
    const debris = createStereoPair(N);
    const impactSmp = Math.round(DEPLOY_WARP3_DATA.impactSec * RESYNTH_SR);

    for (const atom of DEPLOY_WARP3_DATA.atoms) {
        const center = atom[0] + atom[1] * 0.5;
        const hz = atom[2];
        const target =
            hz < 210 ? sub : center < impactSmp * 0.85 ? warp : hz >= 1800 ? debris : rocks;
        renderGaborAtom(target, atom);
    }

    DEPLOY_WARP3_DATA.bands.forEach((band, idx) => {
        const hz = band[0];
        const target = hz < 210 ? sub : hz >= 1800 ? debris : rocks;
        renderCalibratedNoiseBand(target, N, DEPLOY_WARP3_DATA.hop, band, 7241 + Math.imul(idx + 1, 0x9e3779b1));
    });

    // Smoothly route pre-impact mid/high build-up into `warp` so the 4 sliders stay independent.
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

    return [warp, sub, rocks, debris];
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
 * Pure-code stereo Warp #3 deploy foley with infinite per-play layer oscillation.
 * Pre-renders the 4 stereo layers once per AudioContext; every deploy mixes fresh
 * min/max layer gains + subtle playbackRate jitter in < 1 ms.
 */
export function playDeployOrchestra(v: VoiceRenderCtx, gain = 0.88): void {
    const layers = getWarp3Layers(v.ctx);
    const gains: [number, number, number, number] = [
        oscillateRange(v.rng, DEPLOY_WARP3_LAYER_RANGES[0]),
        oscillateRange(v.rng, DEPLOY_WARP3_LAYER_RANGES[1]),
        oscillateRange(v.rng, DEPLOY_WARP3_LAYER_RANGES[2]),
        oscillateRange(v.rng, DEPLOY_WARP3_LAYER_RANGES[3]),
    ];
    const buffer = buildMixedBuffer(v.ctx, layers, gains, {
        fadeInMs: 6,
        fadeOutMs: 14,
        masterScale: 0.34,
    });
    const rate = 0.96 + v.rng() * 0.08;
    playResynthBuffer(v, buffer, gain, rate);
}
