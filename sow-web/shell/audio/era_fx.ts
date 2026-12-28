/**
 * `UiEraAdvance`, `UiEraPerk` and the alliance cues, 100% synthesized.
 *
 * Era: an object of its century moves while the air gathers, lands with weight and leaves a dark
 * tail. No melodies: every hit falls on D or A.
 * Perk: one low D/A chord, voiced differently per era. It is the note the era landed on, so picking
 * a perk sounds like the era continuing. The policies of an era only shift weight inside the chord.
 * Alliance: a knock asks, two hands clasp, a grip lets go; one low chord follows the story.
 *
 * Takes are rendered ahead of time in idle slices (`primeEraSounds`).
 */
import { clamp, createRng, type VoiceRenderCtx } from "./dsp.ts";
import { db, master, type MasterSettings, type Steps } from "./mastering.ts";
import { createStereoPair, RESYNTH_SR, type StereoLayerPair } from "./resynth_kit.ts";

const SR = RESYNTH_SR;
const TAU = Math.PI * 2;
/** Samples per slice in the long loops. */
const SLICE = 8000;

type Rng = () => number;
type Points = readonly (readonly [number, number])[];

const ERA_MASTER: MasterSettings = {
    low: [-15, 2.5, 6, 160], mid: [-20, 2.4, 3, 140], high: [-31, 3, 0.6, 70, 0.5],
    presenceDb: 1.4, softenMs: 3, warmth: 0.07, loudnessDb: -16, ceilingDb: -7.5,
};

/** Perks sit under the era: choosing is a touch, sealing is the statement. */
const PICK_DB = -7;
const SEAL_DB = -2.5;

const seconds = (sec: number): StereoLayerPair => createStereoPair(Math.max(128, Math.round(sec * SR)));
const between = (rng: Rng, a: number, b: number): number => a + rng() * (b - a);

/** Straight lines through `[time, value]` points. */
function curve(points: Points, t: number): number {
    if (t <= points[0][0]) return points[0][1];
    for (let i = 1; i < points.length; i++) {
        const [b, y] = points[i];
        if (t > b) continue;
        const [a, x] = points[i - 1];
        return x + ((y - x) * (t - a)) / (b - a);
    }
    return points[points.length - 1][1];
}

function peakOf(p: StereoLayerPair): number {
    let top = 1e-9;
    for (const ch of [p.left, p.right]) for (let i = 0; i < ch.length; i++) top = Math.max(top, Math.abs(ch[i]));
    return top;
}

/** Adds `layer` at `at` seconds, scaled so its own peak is `amp`: mixes read as plain numbers. */
function put(mix: StereoLayerPair, layer: StereoLayerPair, at: number, amp: number): void {
    const start = Math.max(0, Math.round(at * SR));
    const g = amp / peakOf(layer);
    const len = Math.min(layer.left.length, mix.left.length - start);
    for (let i = 0; i < len; i++) {
        mix.left[start + i] += layer.left[i] * g;
        mix.right[start + i] += layer.right[i] * g;
    }
}

// ── Sources ──────────────────────────────────────────────────────────

/** Weight: a pitch that falls from `hz0` to `hz1`, gently saturated. */
function mass(sec: number, hz0: number, hz1: number, drop: number, decay: number, sat = 1.6, attack = 0.004): StereoLayerPair {
    const out = seconds(sec);
    const n = out.left.length;
    const norm = Math.tanh(sat);
    let phase = 0;
    for (let i = 0; i < n; i++) {
        const t = i / SR;
        phase += (TAU * (hz1 + (hz0 - hz1) * Math.exp(-t * drop))) / SR;
        const env = Math.min(1, t / attack) * Math.exp(-t * decay) * Math.min(1, (n - i) / 2400);
        out.left[i] = out.right[i] = Math.tanh(Math.sin(phase) * env * sat) / norm;
    }
    return out;
}

/** Noise whose filter and volume are drawn with points. */
function* air(
    rng: Rng,
    sec: number,
    o: { hz: Points; vol: Points; q?: number; brown?: number; wide?: number; am?: number; amHz?: number },
): Steps<StereoLayerPair> {
    const { hz, vol, q = 0.8, brown = 0, wide = 0.7, am = 0, amHz = 10 } = o;
    const out = seconds(sec);
    const phase = rng() * TAU;
    const common = 1 - wide * 0.5;
    const feed = 1 - brown * 0.6;
    let g = 0, p = 0, k = 0, env = 0, wobble = 0;
    let lb = 0, lx1 = 0, lx2 = 0, ly1 = 0, ly2 = 0;
    let rb = 0, rx1 = 0, rx2 = 0, ry1 = 0, ry2 = 0;
    for (let i = 0; i < out.left.length; i++) {
        if ((i & 31) === 0) {
            const t = i / SR;
            const w = (TAU * clamp(curve(hz, t), 30, 12000)) / SR;
            const al = Math.sin(w) / (2 * q);
            g = al / (1 + al);
            p = (2 * Math.cos(w)) / (1 + al);
            k = (al - 1) / (1 + al);
            wobble += (rng() * 2 - 1 - wobble) * 0.02;
            env = curve(vol, t) * (1 - am + am * (0.5 + 0.5 * Math.sin(TAU * amHz * t + phase + wobble * 9)));
        }
        const m = (rng() * 2 - 1) * common;
        const s = (rng() * 2 - 1) * wide * 0.5;
        lb = lb * brown + (m + s) * feed;
        rb = rb * brown + (m - s) * feed;
        const l = g * (lb - lx2) + p * ly1 + k * ly2;
        const r = g * (rb - rx2) + p * ry1 + k * ry2;
        lx2 = lx1; lx1 = lb; ly2 = ly1; ly1 = l;
        rx2 = rx1; rx1 = rb; ry2 = ry1; ry1 = r;
        out.left[i] = l * env;
        out.right[i] = r * env;
        if (i % SLICE === SLICE - 1) yield;
    }
    return out;
}

/** `[hz, decay per second, level]`. */
type Mode = readonly [number, number, number];

/** Generator the materials were tuned with; another sequence would be another set of objects. */
function materialRng(seed: number): Rng {
    let s = (seed * 7919 + 13) | 0;
    const next = (): number => {
        s ^= s << 13;
        s ^= s >>> 17;
        s ^= s << 5;
        return (s >>> 0) / 4294967296;
    };
    for (let i = 0; i < 24; i++) next();
    return next;
}

/** Fixed irregular modes of a dense solid; high ones die first, like the real thing. */
function solid(seed: number, count: number, lowHz: number, highHz: number, decay: number, decayPerHz: number, tilt: number): Mode[] {
    const rng = materialRng(seed);
    return Array.from({ length: count }, (_, i): Mode => {
        const hz = lowHz * Math.pow(highHz / lowHz, (i + (i ? between(rng, -0.35, 0.35) : 0)) / (count - 1));
        return [hz, decay + hz * decayPerHz, Math.pow(hz / lowHz, tilt) * (i ? between(rng, 0.45, 1.1) : 1)];
    });
}

const MATERIALS = {
    hide: [1, 1.594, 2.136, 2.296, 2.653, 2.918, 3.156, 3.5, 3.6, 4.06, 4.6, 5.13, 5.98, 7.2, 9.1]
        .map((k): Mode => [84 * k, 8 + 3.78 * k, Math.pow(k, -0.7)]),
    marble: solid(12, 28, 230, 8200, 13, 0.014, -0.3),
    oak: solid(13, 26, 92, 3800, 12, 0.045, -0.35),
    iron: solid(14, 34, 180, 8000, 7, 0.0075, -0.3),
    steel: solid(15, 34, 105, 7000, 6, 0.0105, -0.35),
    bronze: [[73.4, 1.7, 0.5], [146.8, 1.9, 1], [220.2, 2.4, 0.8], [293.7, 3, 0.7], [440.5, 4.2, 0.45], [587.3, 6, 0.3], [881, 9, 0.16], [1175, 13, 0.1]],
    glass: [[293.7, 3.2, 1], [440.5, 3.8, 0.8], [587.3, 4.6, 0.6], [881, 6, 0.4], [1174.7, 8, 0.28], [1762, 11, 0.16], [2349, 15, 0.08]],
    log: [[146.8, 15, 1], [220.2, 19, 0.7], [440.5, 34, 0.35], [893, 60, 0.2], [1650, 95, 0.1]],
    chamber: [[73.416, 5, 1], [146.83, 6, 0.8], [220.2, 8, 0.6], [440.5, 12, 0.4], [587.3, 17, 0.28], [881, 28, 0.18], [1468, 45, 0.1]],
    hollow: [[82, 5, 1], [164, 6, 0.8], [247, 8, 0.6], [411, 12, 0.4], [575, 17, 0.28], [905, 28, 0.18], [1480, 45, 0.1]],
} satisfies Record<string, readonly Mode[]>;
type Material = keyof typeof MATERIALS;

/** A material ringing under `touch` (a strike, a scrape, many small contacts). */
function* ring(rng: Rng, sec: number, material: Material, touch: Float32Array, tune = 1, damp = 1, loose = 0.02): Steps<StereoLayerPair> {
    const out = seconds(sec);
    const { left, right } = out;
    const n = left.length;
    const modes: readonly Mode[] = MATERIALS[material];
    for (let m = 0; m < modes.length; m++) {
        const [hz, decay, level] = modes[m];
        const w = (TAU * hz * tune * (1 + (rng() - 0.5) * loose)) / SR;
        const radius = Math.exp((-decay * damp) / SR);
        const a = 2 * radius * Math.cos(w);
        const b = radius * radius;
        const g = Math.sin(w) * level;
        const pan = ((0.5 + (m % 2 ? 1 : -1) * Math.min(0.28, m * 0.06)) * Math.PI) / 2;
        const gL = Math.cos(pan);
        const gR = Math.sin(pan);
        // Stop once the mode has rung out (-120 dB) after the last contact.
        const end = Math.min(n, touch.length + Math.ceil((13.8 * SR) / (decay * damp)));
        let y1 = 0, y2 = 0;
        for (let i = 0; i < end; i++) {
            const y = (i < touch.length ? touch[i] * g : 0) + a * y1 - b * y2;
            y2 = y1;
            y1 = y;
            left[i] += y * gL;
            right[i] += y * gR;
        }
        if (m % 2) yield;
    }
    const fade = Math.min(2400, n >> 2);
    for (let i = 0; i < fade; i++) {
        left[n - 1 - i] *= i / fade;
        right[n - 1 - i] *= i / fade;
    }
    yield;
    return out;
}

/** One real contact: a short push plus ~10 ms of rough texture, never a bare click. */
function strike(rng: Rng, size: number, grit: number): Float32Array {
    const n = Math.max(8, Math.round(size * 11));
    const out = new Float32Array(n + 720);
    for (let i = 0; i < n; i++) out[i] = Math.sin((Math.PI * i) / n) ** 2;
    let z = 0;
    for (let i = 0; i < out.length; i++) {
        z += (rng() * 2 - 1 - z) * 0.6;
        out[i] += z * grit * 0.55 * Math.exp(-i / 190);
    }
    return out;
}

/** Many small contacts: chain links, splinters, seeds, a counter. */
function contacts(rng: Rng, sec: number, perSecond: Points, level: Points): Float32Array {
    const out = new Float32Array(Math.round(sec * SR));
    let t = 0;
    while ((t += -Math.log(1 - rng() * 0.999) / Math.max(0.5, curve(perSecond, t))) < sec) {
        const start = Math.round(t * SR);
        const a = curve(level, t) * Math.exp(0.7 * (rng() * 2 - 1));
        const n = 24 + ((rng() * 90) | 0);
        for (let i = 0; i < n && start + i < out.length; i++) out[start + i] += a * Math.sin((Math.PI * i) / n) * (rng() * 1.6 - 0.4);
    }
    return out;
}

/** Friction that sticks and lets go. */
function scrape(rng: Rng, sec: number, level: Points, sticksPerSecond: number): Float32Array {
    const out = new Float32Array(Math.round(sec * SR));
    let g = 0, low = 0, target = 1;
    for (let i = 0; i < out.length; i++) {
        if (i % Math.round(SR / sticksPerSecond / (0.6 + 0.8 * rng())) === 0) target = 0.15 + rng() ** 2;
        g += (target - g) * 0.004;
        low += (rng() * 2 - 1 - low) * 0.35;
        out[i] = low * g * curve(level, i / SR);
    }
    return out;
}

/** Loaded wood: small tugs that speed up or slow down. */
function creak(rng: Rng, sec: number, rate0: number, rate1: number, level: Points): Float32Array {
    const out = new Float32Array(Math.round(sec * SR));
    let t = 0;
    while ((t += between(rng, 0.7, 1.3) / (rate0 + ((rate1 - rate0) * t) / sec)) < sec) {
        const start = Math.round(t * SR);
        const a = curve(level, t) * between(rng, 0.4, 1);
        const n = 30 + ((rng() * 60) | 0);
        for (let i = 0; i < n && start + i < out.length; i++) out[start + i] += a * Math.sin((Math.PI * i) / n) * (1 - 0.5 * rng());
    }
    return out;
}

/** Tuned weight plus a dull low-mid thump, so it is also felt on small speakers. */
function* thump(rng: Rng, sec: number, hz0: number, hz1: 36.708 | 55, drop: number, decay: number, sat = 1.6, attack = 0.004): Steps<StereoLayerPair> {
    const out = seconds(sec);
    put(out, mass(sec, hz0, hz1, drop, decay, sat, attack), 0, 0.62);
    put(out, yield* air(rng, 0.2, { hz: [[0, 420], [0.2, 150]], vol: [[0, 0], [0.004, 1], [0.05, 0.4], [0.2, 0]], q: 0.55, brown: 0.6, wide: 0.3 }), 0, 0.5);
    return out;
}

/** Hide drum tuned to D (`tune` 1) or A (1.5). */
function* drum(mix: StereoLayerPair, rng: Rng, at: number, amp: number, tune: number, mallet = 5): Steps<void> {
    const hz = 73.416 * tune;
    put(mix, mass(0.5, hz * 1.5, hz, 30, 7 + 3 * tune, 1.5, 0.003), at, amp * 0.6);
    put(mix, yield* ring(rng, 0.6, "hide", strike(rng, mallet, 0.45), tune * 0.874, 0.85), at, amp * 0.8);
    put(mix, yield* air(rng, 0.09, { hz: [[0, 1500], [0.09, 500]], vol: [[0, 1], [0.012, 0.5], [0.09, 0]], q: 0.6, brown: 0.3, wide: 0.4 }), at, amp * 0.32);
}

/** Formants `[hz, width, level]` of a short "¡hu!". */
const HU: readonly Mode[] = [[330, 130, 1], [720, 170, 0.5], [2300, 400, 0.06]];

/** A group pushing air together: a shout of effort, not a sung note. */
function* shout(rng: Rng, sec: number, hz: number, people: number): Steps<StereoLayerPair> {
    const HARMONICS = 26;
    const out = seconds(sec + 0.06);
    for (let v = 0; v < people; v++) {
        const start = Math.round(rng() * 0.035 * SR);
        const f0 = hz * between(rng, 0.93, 1.07);
        const pan = (between(rng, 0.15, 0.85) * Math.PI) / 2;
        const gL = Math.cos(pan);
        const gR = Math.sin(pan);
        const len = Math.round(sec * between(rng, 0.85, 1) * SR);
        const mouth = between(rng, 0.95, 1.06);
        let phase = rng() * TAU;
        let jitter = 0;
        const levels = Array.from({ length: HARMONICS }, (_, h) => {
            const f = f0 * (h + 1);
            return Math.pow(h + 1, -0.9) * HU.reduce((sum, [c, w, a]) => sum + a * Math.exp(-(((f - c * mouth) / w) ** 2)), 0.03);
        });
        for (let i = 0; i < len && start + i < out.left.length; i++) {
            const u = i / len;
            if (i % 64 === 0) jitter += (rng() - 0.5 - jitter) * 0.12;
            phase += (TAU * f0 * (1.1 - 0.26 * u + jitter * 0.09)) / SR;
            let x = 0;
            for (let h = 0; h < HARMONICS; h++) x += levels[h] * Math.sin(phase * (h + 1));
            x *= Math.min(1, i / 700) * Math.pow(1 - u, 1.4);
            out.left[start + i] += x * gL;
            out.right[start + i] += x * gR;
            if (i % 2000 === 1999) yield;
        }
        yield;
    }
    const breath = yield* air(rng, sec, { hz: [[0, HU[0][0] * 1.5], [sec, HU[0][0]]], vol: [[0, 0], [0.012, 1], [sec * 0.5, 0.35], [sec, 0]], q: 0.8, brown: 0.3 });
    put(out, breath, 0, 0.35 * peakOf(out));
    return out;
}

/** Energy climbing exactly one octave, D to D, opening up without buzzing. */
function* charge(sec: number): Steps<StereoLayerPair> {
    const HARMONICS = 9;
    const out = seconds(sec + 0.05);
    const n = out.left.length;
    const open = new Float32Array(HARMONICS + 1);
    let phase = 0;
    let fifth = 0;
    for (let i = 0; i < n; i++) {
        const u = Math.min(1, i / SR / sec);
        const f = 36.708 * Math.pow(2, u * u * (3 - 2 * u));
        phase += (TAU * f) / SR;
        fifth += (TAU * f * 1.5) / SR;
        if (i % 16 === 0) {
            for (let h = 1; h <= HARMONICS; h++) open[h] = Math.exp(-Math.max(0, h - 1 - HARMONICS * u * u) * 0.9) / Math.pow(h, 1.35);
        }
        let a = 0;
        let b = 0;
        for (let h = 1; h <= HARMONICS; h++) {
            a += Math.sin(phase * h) * open[h];
            b += Math.sin(phase * h + 0.5 * h * (1 - u)) * open[h];
        }
        const top = 0.35 * Math.sin(fifth * 2) * u;
        const env = u * u * Math.min(1, (n - i) / 2400);
        out.left[i] = (a + top) * env;
        out.right[i] = (b + top) * env;
        if (i % 3000 === 2999) yield;
    }
    return out;
}

const ROOM_LINES = [1433, 1787, 1979, 2099, 2557, 2971, 3433, 4027] as const;
const ROOM_DIFFUSERS = [347, 557, 887, 241] as const;

/** Dark diffuse hall: one continuous tail, no echo that repeats the gesture. */
function* hall(p: StereoLayerPair, decay: number, dark: number): Steps<StereoLayerPair> {
    const n = p.left.length;
    const out = createStereoPair(n);
    const pre = Math.round(0.012 * SR);
    const lines = ROOM_LINES.map((d) => new Float32Array(d));
    const gains = ROOM_LINES.map((d) => Math.pow(10, (-3 * d) / SR / decay));
    const diffusers = ROOM_DIFFUSERS.map((d) => new Float32Array(d));
    const at = new Int32Array(8);
    const diffAt = new Int32Array(4);
    const o = new Float64Array(8);
    for (let i = 0; i < n; i++) {
        let l = i >= pre ? p.left[i - pre] : 0;
        let r = i >= pre ? p.right[i - pre] : 0;
        for (let k = 0; k < 4; k++) {
            const buf = diffusers[k];
            const d = buf[diffAt[k]];
            const v = (k % 2 ? r : l) + 0.62 * d;
            buf[diffAt[k]] = v;
            if (++diffAt[k] === buf.length) diffAt[k] = 0;
            if (k % 2) r = d - 0.62 * v;
            else l = d - 0.62 * v;
        }
        let sum = 0;
        for (let k = 0; k < 8; k++) {
            o[k] += (lines[k][at[k]] - o[k]) * (1 - dark);
            sum += o[k];
        }
        for (let k = 0; k < 8; k++) {
            lines[k][at[k]] = (k % 2 ? r : l) * 0.35 + (o[k] - sum * 0.25) * gains[k];
            if (++at[k] === lines[k].length) at[k] = 0;
        }
        out.left[i] = o[0] - o[2] + o[4] - o[6];
        out.right[i] = o[1] - o[3] + o[5] - o[7];
        if (i % SLICE === SLICE - 1) yield;
    }
    return out;
}

function* addHall(mix: StereoLayerPair, amount: number, decay: number, dark: number): Steps<void> {
    const wet = yield* hall(mix, decay, dark);
    put(mix, wet, 0, amount * peakOf(mix));
}

// ── Eras ─────────────────────────────────────────────────────────────

interface EraGesture {
    /** Seconds until the object lands. */
    readonly hit: number;
    /** Hall amount and length, relative to the family. */
    readonly hall?: number;
    readonly tail?: number;
    /** Draws the object into `m`, landing at `t`. `k` = level of what happens before; 0 = only the hit. */
    readonly draw: (m: StereoLayerPair, g: Rng, t: number, k: number) => Steps<void>;
}

const ERAS: readonly EraGesture[] = [
    { // Ancient: seed rattle, a drum heartbeat and the tribe's "¡hu!"
        hit: 0.66,
        *draw(m, g, t, k) {
            if (k) {
                put(m, yield* ring(g, t, "log", contacts(g, t, [[0, 60], [t, 190]], [[0, 0.15], [t * 0.85, 1], [t, 0]]), 5.2, 3), 0, 0.09 * k);
                yield* drum(m, g, t * 0.3, 0.36 * k, 1);
                yield* drum(m, g, t * 0.3 + 0.17, 0.26 * k, 1);
            }
            yield* drum(m, g, t, 0.85, 1, 6);
            yield* drum(m, g, t + 0.012, 0.35, 1.5);
            put(m, yield* shout(g, 0.34, 116, 7), t - 0.012, 0.44);
            put(m, yield* ring(g, 0.5, "log", contacts(g, 0.4, [[0, 170], [0.4, 15]], [[0, 0.7], [0.4, 0.05]]), 5.2, 3), t + 0.03, 0.07);
        },
    },
    { // Classical: a marble column seating on bronze
        hit: 0.3,
        *draw(m, g, t, k) {
            put(m, yield* ring(g, t + 0.05, "marble", scrape(g, t, [[0, 0], [t * 0.8, 0.9], [t, 0]], 55), 1, 1.6), 0, 0.17 * k);
            put(m, yield* thump(g, 0.7, 88, 55, 22, 6.5), t, 0.43);
            put(m, yield* ring(g, 0.6, "marble", strike(g, 2.4, 0.35)), t, 0.6);
            put(m, yield* ring(g, 2, "bronze", strike(g, 9, 0.1), 1, 1, 0), t + 0.012, 0.42);
        },
    },
    { // Medieval: battering ram, a warning blow and the gate bursting
        hit: 0.62, hall: 1.15,
        *draw(m, g, t, k) {
            if (k) {
                put(m, yield* ring(g, t * 0.9, "oak", creak(g, t * 0.85, 34, 78, [[0, 0.1], [t * 0.6, 1], [t * 0.85, 0.2]]), 2.1, 1.3), 0, 0.2 * k);
                put(m, yield* ring(g, 0.6, "oak", strike(g, 6, 0.5)), t * 0.42, 0.2 * k);
                put(m, mass(0.4, 100, 55, 25, 9), t * 0.42, 0.13 * k);
            }
            put(m, yield* thump(g, 0.8, 110, 36.708, 18, 5.5), t, 0.5);
            put(m, yield* ring(g, 0.9, "oak", strike(g, 5, 0.8), 0.8, 0.8), t, 0.8);
            put(m, yield* ring(g, 0.7, "oak", contacts(g, 0.55, [[0, 210], [0.55, 14]], [[0, 1], [0.55, 0.08]]), 2.6, 1.8), t + 0.015, 0.3);
            put(m, yield* ring(g, 0.7, "iron", strike(g, 2.4, 0.5), 0.8, 1.7), t + 0.07, 0.2);
        },
    },
    { // Renaissance: ropes, a sail filling and a close cannon
        hit: 0.56, hall: 1.1,
        *draw(m, g, t, k) {
            if (k) {
                put(m, yield* ring(g, t * 0.8, "oak", creak(g, t * 0.75, 62, 30, [[0, 0.2], [t * 0.3, 1], [t * 0.75, 0.1]]), 2.8, 1.4), 0, 0.15 * k);
                put(m, yield* air(g, 0.26, { hz: [[0, 320], [0.1, 900], [0.26, 380]], vol: [[0, 0], [0.09, 1], [0.12, 0.3], [0.26, 0]], q: 0.7, brown: 0.6 }), t * 0.42, 0.3 * k);
            }
            put(m, mass(1.2, 120, 36.708, 15, 4, 2.8, 0.003), t, 0.55);
            put(m, yield* air(g, 1.6, { hz: [[0, 1500], [0.05, 620], [0.25, 260], [1.6, 90]], vol: [[0, 0], [0.004, 1], [0.05, 0.6], [0.22, 0.34], [0.6, 0.2], [1.6, 0]], q: 0.45, brown: 0.8, am: 0.25, amHz: 7 }), t, 0.75);
            put(m, yield* ring(g, 0.6, "iron", strike(g, 4, 0.4), 0.7, 2), t, 0.16);
            put(m, yield* ring(g, 0.7, "oak", contacts(g, 0.5, [[0, 60], [0.5, 8]], [[0, 0.8], [0.5, 0.05]]), 2, 1.6), t + 0.06, 0.12);
        },
    },
    { // Industrial: steam and a steel press
        hit: 0.28,
        *draw(m, g, t, k) {
            put(m, yield* air(g, t + 0.05, { hz: [[0, 700], [t, 1900]], vol: [[0, 0], [t * 0.85, 1], [t, 0.1], [t + 0.05, 0]], q: 0.9, brown: 0.35 }), 0, 0.15 * k);
            put(m, yield* thump(g, 0.6, 116, 55, 26, 7.5, 2.4), t, 0.5);
            put(m, yield* ring(g, 0.9, "steel", strike(g, 3, 0.45)), t, 0.55);
            put(m, yield* ring(g, 0.5, "iron", strike(g, 2.4, 0.4), 1, 2), t + 0.13, 0.2);
            put(m, yield* air(g, 0.8, { hz: [[0, 1700], [0.8, 520]], vol: [[0, 0], [0.05, 1], [0.8, 0]], q: 0.7, brown: 0.55 }), t + 0.15, 0.12);
        },
    },
    { // Atomic: a counter racing into the reactor wave
        hit: 0.42,
        *draw(m, g, t, k) {
            put(m, yield* ring(g, t + 0.05, "marble", contacts(g, t, [[0, 9], [t, 85]], [[0, 0.5], [t, 1]]), 1.5, 4), 0, 0.12 * k);
            put(m, yield* thump(g, 1.6, 64, 36.708, 13, 2.1, 2.4, 0.035), t, 0.53);
            put(m, yield* ring(g, 1.6, "chamber", strike(g, 6, 0.3)), t, 0.55);
            put(m, yield* air(g, 1.7, { hz: [[0, 130], [0.25, 340], [1.7, 80]], vol: [[0, 0], [0.12, 1], [0.6, 0.45], [1.7, 0]], q: 0.55, brown: 0.94 }), t, 0.4);
        },
    },
    { // Modern: a jet pass and a dry pressure hit
        hit: 0.46,
        *draw(m, g, t, k) {
            put(m, yield* air(g, 1.5, { hz: [[0, 240], [t * 0.9, 1250], [t + 0.12, 620], [1.5, 170]], vol: [[0, 0], [t * 0.6, 0.35], [t, 1], [t + 0.25, 0.5], [1.5, 0]], q: 0.65, brown: 0.6 }), 0, 0.34 * k);
            put(m, yield* thump(g, 0.55, 124, 36.708, 24, 7, 2.6), t, 0.53);
            put(m, yield* ring(g, 0.3, "steel", strike(g, 1.6, 0.5), 1, 3), t, 0.24);
        },
    },
    { // Future: a core that charges and discharges into glass
        hit: 0.5,
        *draw(m, g, t, k) {
            if (k) {
                put(m, yield* charge(t), 0, 0.3 * k);
                put(m, yield* air(g, t + 0.04, { hz: [[0, 280], [t, 1700]], vol: [[0, 0], [t * 0.6, 0.3], [t, 1], [t + 0.04, 0]], q: 1.1, brown: 0.3 }), 0, 0.09 * k);
            }
            put(m, mass(1.3, 146.832, 36.708, 13, 3.4, 1.8, 0.006), t, 0.72);
            put(m, yield* ring(g, 1.8, "glass", strike(g, 5, 0.1), 1, 1, 0.001), t + 0.004, 0.22);
            put(m, yield* air(g, 0.9, { hz: [[0, 1300], [0.25, 600], [0.9, 220]], vol: [[0, 0], [0.012, 1], [0.2, 0.3], [0.9, 0]], q: 0.8, brown: 0.5 }), t, 0.16);
        },
    },
];

/** One finished era take, in small steps so the caller can spread the work. */
export function* renderEraAdvance(rng: Rng, era: number): Steps<StereoLayerPair> {
    const z = ERAS[era];
    const t = Math.max(z.hit, 0.38) * between(rng, 0.95, 1.05);
    const mix = seconds(2.9);

    // The air that gathers is the object's own hall, reversed.
    const object = seconds(0.9);
    yield* z.draw(object, rng, 0.02, 0);
    const wet = yield* hall(object, 1.5, 0.4);
    const inhale = seconds(t);
    const n = inhale.left.length;
    const last = Math.round(0.03 * SR) + n - 1;
    for (let i = 0; i < n; i++) {
        const g = Math.pow(i / n, 1.7);
        inhale.left[i] = wet.left[last - i] * g;
        inhale.right[i] = wet.right[last - i] * g;
    }
    put(mix, inhale, 0, 0.25);
    yield;

    const gesture = seconds(2.8);
    yield* z.draw(gesture, rng, t, 0.85);
    yield;
    put(mix, gesture, 0, 0.85);
    yield;
    put(mix, mass(1.7, 73.416, 36.708, 13, 2.65, 2.4, 0.006), t, 0.19);
    yield;
    yield* addHall(mix, 0.29 * (z.hall ?? 1), 1.675 * (z.tail ?? 1), 0.5);
    return yield* master(mix, ERA_MASTER);
}

// ── Perks ────────────────────────────────────────────────────────────

/** Same D/A chord for every era: only the voice changes, never the note. */
const CHORD = [[36.708, 0.55], [73.416, 1], [110, 0.62], [146.832, 0.6], [220, 0.26]] as const;
/** Weight per chord note; each policy of an era takes one. */
const VOICINGS = [[1, 1, 1, 1, 1], [0.8, 0.75, 1.5, 0.9, 1.5], [1.1, 0.8, 0.7, 1.5, 1.2]] as const;

interface ChordVoice {
    /** Harmonic roll-off and formants `[hz, width, level]`. */
    readonly tilt: number;
    readonly formants: readonly Mode[];
}

interface PerkVoice extends ChordVoice {
    /** What the hand touches. */
    readonly material: Material;
    readonly tune: number;
}

const PERK_VOICES: readonly PerkVoice[] = [
    { tilt: 1.5, formants: [[430, 90, 5], [820, 130, 3]], material: "hide", tune: 1.5 }, // deep throat
    { tilt: 1.25, formants: [[300, 200, 2], [1100, 400, 1.2]], material: "marble", tune: 1 }, // low strings
    { tilt: 1.6, formants: [[400, 80, 6], [760, 100, 4], [2500, 300, 0.8]], material: "oak", tune: 1.25 }, // men's choir
    { tilt: 1.15, formants: [[520, 260, 2], [1500, 500, 1.1]], material: "oak", tune: 1.7 }, // warm strings
    { tilt: 1.05, formants: [[600, 300, 2.4]], material: "steel", tune: 1.3 }, // low brass
    { tilt: 1.35, formants: [[120, 60, 3], [240, 80, 2]], material: "hollow", tune: 1.6 }, // turbine hum
    { tilt: 0.95, formants: [[700, 500, 1.6]], material: "steel", tune: 1.7 }, // dark saw wall
    { tilt: 2.1, formants: [[880, 160, 4], [1760, 260, 2]], material: "hollow", tune: 2 }, // deep glass
];

/** `notes` = `[hz, level]`. */
function* chord(rng: Rng, voice: ChordVoice, notes: Points, sec: number, attack: number, hold: number, release: number): Steps<StereoLayerPair> {
    const out = seconds(sec);
    const { left, right } = out;
    const n = left.length;
    for (const [f0, level] of notes) {
        for (const cents of [-3, 0, 3]) {
            const pan = ((0.5 + cents * 0.1) * Math.PI) / 2;
            const gL = Math.cos(pan);
            const gR = Math.sin(pan);
            for (let h = 1; h * f0 < 5200; h++) {
                const f = f0 * h;
                const amp = level * Math.pow(h, -voice.tilt) * Math.exp(-f / 2300)
                    * (0.5 + voice.formants.reduce((sum, [c, w, a]) => sum + a * Math.exp(-(((f - c) / w) ** 2)), 0));
                if (amp < 0.004) continue;
                const w = (TAU * f * Math.pow(2, cents / 1200)) / SR;
                const c = Math.cos(w);
                const s = Math.sin(w);
                const phase = rng() * TAU;
                // Upper partials bloom later and leave first.
                const open = Math.min(1.6, 0.25 + f / 1100);
                let x = Math.cos(phase);
                let y = Math.sin(phase);
                let env = 0;
                for (let i = 0; i < n; i++) {
                    if (i % 48 === 0) {
                        const t = i / SR;
                        env = amp * (t < attack
                            ? Math.sin(((t / attack) * Math.PI) / 2) ** (1.5 + open)
                            : t < attack + hold ? 1 : Math.exp((-(t - attack - hold) * (1 + open)) / release));
                    }
                    left[i] += x * env * gL;
                    right[i] += x * env * gR;
                    const next = x * c - y * s;
                    y = x * s + y * c;
                    x = next;
                }
                if (h % 8 === 0) yield;
            }
            yield;
        }
    }
    for (let i = 0; i < 2400; i++) {
        left[n - 1 - i] *= i / 2400;
        right[n - 1 - i] *= i / 2400;
    }
    return out;
}

/** `seal` = the perk landing on the HUD; otherwise the card being picked. */
export function* renderEraPerk(rng: Rng, era: number, voicing: number, seal: boolean): Steps<StereoLayerPair> {
    const voice = PERK_VOICES[era];
    const notes = CHORD.map(([hz, level], i) => [hz, level * VOICINGS[voicing][i]] as const);
    const sec = seal ? 0.95 : 0.36;
    const mix = seconds(sec);
    const tune = voice.tune * between(rng, 0.95, 1.05);
    put(mix, seal ? yield* chord(rng, voice, notes, sec, 0.02, 0.06, 0.4) : yield* chord(rng, voice, notes, sec, 0.012, 0.01, 0.16), 0, 0.5);
    put(mix, yield* ring(rng, sec, voice.material, strike(rng, seal ? 4 : 2.2, 0.35), tune, seal ? 0.85 : 2.2), 0, 0.14);
    yield* addHall(mix, 0.14, 0.6, 0.45);
    const out = yield* master(mix, ERA_MASTER);
    const gain = db(seal ? SEAL_DB : PICK_DB);
    for (let i = 0; i < out.left.length; i++) {
        out.left[i] *= gain;
        out.right[i] *= gain;
    }
    return out;
}

// ── Alliance ─────────────────────────────────────────────────────────

/** Low strings and men's voices, closed on top. */
const PACT_VOICE: ChordVoice = { tilt: 1.15, formants: [[430, 200, 2.2], [850, 260, 1.8], [1500, 400, 0.9]] };
/** One story on the root of eras and perks: D/A asks, the major third accepts, the minor third parts. */
const ASK_CHORD: Points = [[73.416, 0.5], [110, 0.6], [146.832, 1], [220, 0.8], [293.665, 0.45]];
const PACT_CHORD: Points = [[73.416, 0.8], [110, 0.75], [146.832, 1], [184.997, 0.6], [220, 0.4], [293.665, 0.3]];
const PART_CHORD: Points = [[73.416, 1], [110, 0.7], [146.832, 0.8], [174.614, 0.5]];

function* finishPact(mix: StereoLayerPair, gainDb: number, room: number, decay: number): Steps<StereoLayerPair> {
    yield* addHall(mix, room, decay, 0.5);
    const out = yield* master(mix, ERA_MASTER);
    const gain = db(gainDb);
    for (const ch of [out.left, out.right]) for (let i = 0; i < ch.length; i++) ch[i] *= gain;
    return out;
}

/** Two knocks on a wooden door and an open chord left waiting for the answer. */
export function* renderAllianceRequest(rng: Rng): Steps<StereoLayerPair> {
    const mix = seconds(1.2);
    const second = between(rng, 0.15, 0.17);
    for (const [at, amp, tune] of [[0.01, 0.6, 2.3], [second, 0.8, 2.5]] as const) {
        put(mix, yield* ring(rng, 0.4, "oak", strike(rng, 1.3, 0.9), tune, 1.1), at, amp);
        put(mix, mass(0.25, 165, 110, 35, 16, 1.4, 0.003), at, amp * 0.3);
    }
    put(mix, yield* chord(rng, PACT_VOICE, ASK_CHORD, 0.95, 0.09, 0.1, 0.26), second, 0.24);
    return yield* finishPact(mix, -3.5, 0.18, 0.8);
}

/** Two hands clasping (one per side), a dull bronze seal under them and the chord opening. */
export function* renderAllianceFormed(rng: Rng): Steps<StereoLayerPair> {
    const mix = seconds(1.7);
    const reach = 0.09;
    const second = reach + between(rng, 0.075, 0.095);
    put(mix, yield* air(rng, 0.2, { hz: [[0, 420], [reach, 950], [0.2, 350]], vol: [[0, 0], [reach, 1], [0.2, 0]], q: 0.7, brown: 0.5 }), 0, 0.09);
    yield* drum(mix, rng, reach, 0.5, 1.5, 4);
    yield* drum(mix, rng, second, 0.72, 1, 4.5);
    put(mix, yield* ring(rng, 0.5, "oak", strike(rng, 3, 0.6), 1.6, 1.3), second, 0.42);
    // Leather gripping leather.
    put(mix, yield* ring(rng, 0.3, "oak", contacts(rng, 0.16, [[0, 260], [0.16, 40]], [[0, 1], [0.16, 0.05]]), 3.4, 2.4), second + 0.008, 0.16);
    put(mix, yield* ring(rng, 1.2, "bronze", strike(rng, 14, 0.05), 1, 1.8, 0), second + 0.006, 0.13);
    put(mix, yield* chord(rng, PACT_VOICE, PACT_CHORD, 1.4, 0.13, 0.14, 0.42), second, 0.32);
    return yield* finishPact(mix, -2, 0.2, 1);
}

/** The grip slides loose, a dull settle and the chord going dark. */
export function* renderAllianceEnded(rng: Rng): Steps<StereoLayerPair> {
    const mix = seconds(1.3);
    const drop = between(rng, 0.17, 0.2);
    put(mix, yield* ring(rng, 0.35, "oak", scrape(rng, drop, [[0, 0.2], [drop * 0.5, 1], [drop, 0]], 70), 3, 2.2), 0, 0.2);
    put(mix, yield* air(rng, 0.3, { hz: [[0, 1100], [0.3, 320]], vol: [[0, 0], [0.05, 1], [0.3, 0]], q: 0.7, brown: 0.5 }), 0, 0.12);
    yield* drum(mix, rng, drop, 0.55, 1, 7);
    put(mix, yield* ring(rng, 0.5, "oak", strike(rng, 5, 0.5), 0.9, 1.5), drop, 0.4);
    put(mix, yield* chord(rng, PACT_VOICE, PART_CHORD, 1, 0.05, 0.05, 0.32), drop, 0.3);
    return yield* finishPact(mix, -4.5, 0.18, 0.9);
}

// ── Takes ────────────────────────────────────────────────────────────

/** Historical era (0..7) owning each of the 25 `ERA_PERK_KEYS`. */
const PERK_OWNER_ERA: readonly number[] = [
    0, 0, 0, // terra_nullius, good_fences, squatters_rights
    1, 1, 1, // civilizing_mission, spoils_of_war, bread_and_circuses
    2, 2, 2, // divine_right, feudal_obligations, royal_treasury
    3, 3, 3, // tactical_withdrawal, hold_the_line, maritime_economy
    4, 4, 4, // mass_mobilization, perimeter_doctrine, coal_and_steel
    5, 5, 5, // peaceful_atom, mechanized_advance, impenetrable_terrain
    6, 7, 6, // shock_and_awe, trade_corridors, military_industrial_complex
    7, 6, 7, // end_of_history, mission_accomplished, overpressure
    3,       // proudly_landlocked
];

/** Era of a take that is useful during the whole match. */
const ANY_ERA = -1;

interface TakeSpec {
    readonly key: string;
    readonly era: number;
    readonly render: (rng: Rng) => Steps<StereoLayerPair>;
}

const eraSpec = (era: number): TakeSpec => ({ key: `era:${era}`, era, render: (rng) => renderEraAdvance(rng, era) });
const perkSpec = (era: number, voicing: number, seal: boolean): TakeSpec => ({
    key: `${seal ? "seal" : "pick"}:${era}:${voicing}`,
    era,
    render: (rng) => renderEraPerk(rng, era, voicing, seal),
});

const ALLIANCE_SPECS = {
    request: { key: "alliance:request", era: ANY_ERA, render: renderAllianceRequest },
    formed: { key: "alliance:formed", era: ANY_ERA, render: renderAllianceFormed },
    ended: { key: "alliance:ended", era: ANY_ERA, render: renderAllianceEnded },
} satisfies Record<string, TakeSpec>;

/** A cue that could not start within this time is dropped: late is worse than silent. */
const MAX_LATE_SEC = 1.5;

const ready = new Map<string, StereoLayerPair>();
let queue: TakeSpec[] = [];
let job: { spec: TakeSpec; steps: Steps<StereoLayerPair> } | null = null;
let waiting: { key: string; play: (take: StereoLayerPair) => void }[] = [];
let scheduled = false;
let takeSeed = (Math.random() * 0xffffffff) >>> 0;

function want(spec: TakeSpec, first = false): void {
    if (ready.has(spec.key) || job?.spec.key === spec.key) return;
    queue = queue.filter((q) => q.key !== spec.key);
    if (!first) {
        queue.push(spec);
        return;
    }
    // Something is waiting to be heard: whatever nobody waits for goes back to the queue.
    if (job && !waiting.some((w) => w.key === job?.spec.key)) {
        queue.push(job.spec);
        job = null;
    }
    queue.unshift(spec);
}

function pump(deadline?: IdleDeadline): void {
    scheduled = false;
    // Safari has no idle callback: it gets a short slice per tick instead.
    const sliceEnd = performance.now() + (waiting.length > 0 ? 8 : 3);
    do {
        if (!job) {
            const spec = queue.shift();
            if (!spec) return;
            takeSeed = (takeSeed + 0x9e3779b9) >>> 0;
            job = { spec, steps: spec.render(createRng(takeSeed)) };
        }
        const r = job.steps.next();
        if (r.done) {
            const { key } = job.spec;
            job = null;
            const plays = waiting.filter((w) => w.key === key);
            waiting = waiting.filter((w) => w.key !== key);
            if (plays.length === 0) ready.set(key, r.value);
            for (const w of plays) w.play(r.value);
        }
    } while (deadline && waiting.length === 0 ? deadline.timeRemaining() > 4 : performance.now() < sliceEnd);
    schedule();
}

function schedule(): void {
    if (scheduled || (!job && queue.length === 0)) return;
    scheduled = true;
    if (waiting.length > 0) setTimeout(pump, 0);
    else if (typeof requestIdleCallback === "function") requestIdleCallback(pump, { timeout: 120 });
    else setTimeout(pump, 16);
}

/** Renders the alliance cues, one era and its perks during idle time. Call it as soon as the next era is known. */
export function primeEraSounds(era: number): void {
    if (!ERAS[era]) return;
    // Eras never go back within a match, so only the coming one stays in memory.
    for (const key of ready.keys()) if (!key.startsWith("alliance:") && Number(key.split(":")[1]) !== era) ready.delete(key);
    queue = queue.filter((q) => q.era === era || q.era === ANY_ERA);
    for (const spec of Object.values(ALLIANCE_SPECS)) want(spec);
    want(eraSpec(era));
    for (const seal of [false, true]) for (let v = 0; v < VOICINGS.length; v++) want(perkSpec(era, v, seal));
    schedule();
}

function playTake(v: VoiceRenderCtx, spec: TakeSpec, durationSec: number): void {
    const start = (take: StereoLayerPair): void => {
        const at = Math.max(v.now, v.ctx.currentTime);
        if (at - v.now > MAX_LATE_SEC) return;
        const buffer = v.ctx.createBuffer(2, take.left.length, SR);
        buffer.getChannelData(0).set(take.left);
        buffer.getChannelData(1).set(take.right);
        const src = v.ctx.createBufferSource();
        src.buffer = buffer;
        src.connect(v.out);
        src.onended = () => {
            try { src.disconnect(); } catch { /* ignore */ }
        };
        src.start(at);
    };
    v.registerDuration(durationSec);
    const take = ready.get(spec.key);
    if (take) {
        ready.delete(spec.key);
        start(take);
        want(spec); // the next one is always a different take
    } else {
        want(spec, true);
        waiting.push({ key: spec.key, play: start });
    }
    schedule();
}

export function playEraAdvance(v: VoiceRenderCtx, era: number): void {
    const e = clamp(Math.round(era), 0, ERAS.length - 1);
    playTake(v, eraSpec(e), 1.6);
    for (const seal of [false, true]) for (let i = 0; i < VOICINGS.length; i++) want(perkSpec(e, i, seal));
}

export function playEraPerk(v: VoiceRenderCtx, perk: number, seal: boolean): void {
    const id = clamp(Math.round(perk), 0, PERK_OWNER_ERA.length - 1);
    const era = PERK_OWNER_ERA[id];
    const slot = PERK_OWNER_ERA.slice(0, id).filter((owner) => owner === era).length;
    playTake(v, perkSpec(era, slot % VOICINGS.length, seal), seal ? 0.7 : 0.3);
}

export function playAlliance(v: VoiceRenderCtx, moment: keyof typeof ALLIANCE_SPECS): void {
    playTake(v, ALLIANCE_SPECS[moment], 0.9);
}
