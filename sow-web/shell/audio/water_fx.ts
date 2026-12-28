import { createRng, type VoiceRenderCtx } from "./dsp.ts";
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
const bufferCache = new WeakMap<AudioContext, Map<string, AudioBuffer>>();
const variantCountCache = new WeakMap<AudioContext, number>();
const WATER_VARIANTS = 3;

const WATER_PREWARM_ROLES: readonly { durSec: number; plungeMul: number; sprayMul: number }[] = [
    { durSec: 0.85, plungeMul: 0.95, sprayMul: 0.85 }, // TransportLaunch
    { durSec: 0.72, plungeMul: 1.12, sprayMul: 0.68 }, // TransportLanded
    { durSec: 1.05, plungeMul: 1.2, sprayMul: 0.8 },   // WarshipSpawned
];

function* buildWaterLayersSteps(): Generator<void, FourLayers, void> {
    const N = WATER_SPLASH_DATA.length;
    const plunge = createStereoPair(N);
    const cavity = createStereoPair(N);
    const foam = createStereoPair(N);
    const spray = createStereoPair(N);

    const atoms = WATER_SPLASH_DATA.atoms;
    for (let i = 0; i < atoms.length; i++) {
        const atom = atoms[i];
        const hz = atom[2];
        const target = hz < 240 ? plunge : hz < 900 ? cavity : hz < 3200 ? foam : spray;
        renderGaborAtom(target, atom);
        if ((i + 1) % 20 === 0) yield;
    }

    const bands = WATER_SPLASH_DATA.bands;
    for (let idx = 0; idx < bands.length; idx++) {
        const band = bands[idx];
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
        if ((idx + 1) % 2 === 0) yield;
    }

    return [plunge, cavity, foam, spray];
}

function buildWaterLayers(): FourLayers {
    const gen = buildWaterLayersSteps();
    let step = gen.next();
    while (!step.done) step = gen.next();
    return step.value;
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

/**
 * Incrementally bakes all 3 naval water roles during idle slices, then drops the
 * raw 4-layer scratch arrays (~2.86 MB) immediately once baked.
 */
export function* prewarmWaterSteps(ctx: AudioContext, isMobile: boolean): Generator<void, void, void> {
    const targetVariants = isMobile ? 2 : WATER_VARIANTS;
    variantCountCache.set(ctx, targetVariants);
    let map = bufferCache.get(ctx);
    if (!map) {
        map = new Map();
        bufferCache.set(ctx, map);
    }
    let missing = false;
    for (const role of WATER_PREWARM_ROLES) {
        for (let slot = 0; slot < targetVariants; slot++) {
            if (!map.has(`${role.durSec}:${role.plungeMul}:${role.sprayMul}:${slot}`)) {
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
    const layers = layerCache.get(ctx) ?? (yield* buildWaterLayersSteps());
    for (let rIdx = 0; rIdx < WATER_PREWARM_ROLES.length; rIdx++) {
        const role = WATER_PREWARM_ROLES[rIdx];
        for (let slot = 0; slot < targetVariants; slot++) {
            const key = `${role.durSec}:${role.plungeMul}:${role.sprayMul}:${slot}`;
            if (map.has(key)) continue;
            const rng = createRng((0x57415452 + Math.imul(rIdx * 16 + slot + 1, 0x9e3779b1)) >>> 0);
            const buffer = buildMixedBuffer(ctx, layers, rollWaterGains(rng, role.plungeMul, role.sprayMul), {
                durSec: role.durSec,
                fadeInMs: 4,
                fadeOutMs: 140,
                masterScale: 0.42,
            });
            map.set(key, buffer);
            yield;
        }
    }
    layerCache.delete(ctx);
}

/** Shared de-sizzled short water base for naval launch / landing / warship spawn (cached variants for mobile). */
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
    let map = bufferCache.get(v.ctx);
    if (!map) {
        map = new Map();
        bufferCache.set(v.ctx, map);
    }
    const count = variantCountCache.get(v.ctx) ?? WATER_VARIANTS;
    const slot = Math.floor(v.rng() * count);
    const key = `${opts.durSec}:${opts.plungeMul ?? 1}:${opts.sprayMul ?? 1}:${slot}`;
    let buffer = map.get(key);
    if (!buffer) {
        const layers = getWaterLayers(v.ctx);
        buffer = buildMixedBuffer(v.ctx, layers, rollWaterGains(v.rng, opts.plungeMul, opts.sprayMul), {
            durSec: opts.durSec,
            fadeInMs: 4,
            fadeOutMs: 140,
            masterScale: 0.42, // sits softly in the game's -28..-34 dBFS SFX pocket
        });
        map.set(key, buffer);
    }
    const rate = 0.94 + v.rng() * 0.12;
    playResynthBuffer(v, buffer, opts.gain, rate, opts.lpHz ?? 4600);
}
