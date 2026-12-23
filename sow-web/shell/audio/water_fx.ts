import { type VoiceRenderCtx } from "./dsp.ts";
import { WATER_SPLASH_DATA } from "./water_data.ts";
import {
    buildMixedBuffer,
    createStereoPair,
    oscillateRange,
    playResynthBuffer,
    renderCalibratedNoiseBand,
    renderGaborAtom,
    type Range,
    type StereoLayerPair,
} from "./resynth_kit.ts";

/** Safe ±14% procedural oscillation around balanced 4-layer water splash base. */
export const WATER_LAYER_RANGES: readonly [Range, Range, Range, Range] = [
    { min: 0.88, max: 1.14 }, // plunge (< 240 Hz)
    { min: 0.86, max: 1.14 }, // cavity (240–900 Hz)
    { min: 0.84, max: 1.12 }, // foam (900–3200 Hz)
    { min: 0.56, max: 0.82 }, // spray (> 3200 Hz, trimmed gently to prevent sizzle)
];

type FourLayers = [StereoLayerPair, StereoLayerPair, StereoLayerPair, StereoLayerPair];

const layerCache = new WeakMap<AudioContext, FourLayers>();

function buildWaterLayers(): FourLayers {
    const N = WATER_SPLASH_DATA.length;
    const plunge = createStereoPair(N);
    const cavity = createStereoPair(N);
    const foam = createStereoPair(N);
    const spray = createStereoPair(N);

    for (const atom of WATER_SPLASH_DATA.atoms) {
        const hz = atom[2];
        const target = hz < 240 ? plunge : hz < 900 ? cavity : hz < 3200 ? foam : spray;
        renderGaborAtom(target, atom);
    }

    WATER_SPLASH_DATA.bands.forEach((band, idx) => {
        const hz = band[0];
        const target = hz < 240 ? plunge : hz < 900 ? cavity : hz < 3200 ? foam : spray;
        // envSmooth = 0.04 removes staircase sizzle on water droplets/foam.
        renderCalibratedNoiseBand(
            target,
            N,
            WATER_SPLASH_DATA.hop,
            band,
            2026 + Math.imul(idx + 1, 0x9e3779b1),
            0.04,
        );
    });

    return [plunge, cavity, foam, spray];
}

function getWaterLayers(ctx: AudioContext): FourLayers {
    let layers = layerCache.get(ctx);
    if (!layers) {
        layers = buildWaterLayers();
        layerCache.set(ctx, layers);
    }
    return layers;
}

function rollWaterGains(rng: () => number, plungeMul = 1, sprayMul = 1): [number, number, number, number] {
    return [
        oscillateRange(rng, WATER_LAYER_RANGES[0]) * plungeMul,
        oscillateRange(rng, WATER_LAYER_RANGES[1]),
        oscillateRange(rng, WATER_LAYER_RANGES[2]),
        oscillateRange(rng, WATER_LAYER_RANGES[3]) * sprayMul,
    ];
}

/** Shared de-sizzled short water base for naval launch / landing / warship spawn. */
export function playWaterSplash(
    v: VoiceRenderCtx,
    opts: {
        durSec: number;
        gain: number;
        plungeMul?: number;
        sprayMul?: number;
        lpHz?: number;
    },
): void {
    const layers = getWaterLayers(v.ctx);
    const buffer = buildMixedBuffer(v.ctx, layers, rollWaterGains(v.rng, opts.plungeMul, opts.sprayMul), {
        durSec: opts.durSec,
        fadeInMs: 4,
        fadeOutMs: 140,
        masterScale: 0.42, // sits softly in the game's -28..-34 dBFS SFX pocket
    });
    const rate = 0.94 + v.rng() * 0.12;
    playResynthBuffer(v, buffer, opts.gain, rate, opts.lpHz ?? 4600);
}
