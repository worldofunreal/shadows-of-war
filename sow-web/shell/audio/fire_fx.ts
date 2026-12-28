/**
 * `AttackOrder` against Tribe / Nation / Human: "Fuego que respira, doble golpe" (owner-approved).
 * A deep brazier hit under a slow-burning flame plus isolated wood crackles, 100% synthesized.
 *
 * A lone order plays the double hit. Ordering again while the flame is alive plays one more hit and
 * ducks the previous flame, so a burst sounds like a single fire being fed.
 *
 * Takes are rendered ahead of time in idle slices (`primeAttackFire`), never on the tap.
 */
import { clamp, createRng, type VoiceRenderCtx } from "./dsp.ts";
import { db, finishSteps, master, type MasterSettings, type Steps } from "./mastering.ts";
import { createStereoPair, oscillateRange, RESYNTH_SR, type Range, type StereoLayerPair } from "./resynth_kit.ts";
import { CombatAudioSubtype } from "./types.ts";

const SR = RESYNTH_SR;
const TAU = Math.PI * 2;

/** An order this soon after the previous one feeds the same flame (one hit instead of two). */
export const ATTACK_FIRE_WINDOW_SEC = 0.7;
/** Spacing between the two hits; `haptics.ts` uses it too. */
export const ATTACK_FIRE_GAP_SEC = 0.17;

/** Owner-approved layer mix and its per-take oscillation. */
export const ATTACK_FIRE_MIX = { hit: 1.2, burn: 1.5, crackle: 1.2 };
export const ATTACK_FIRE_RANGES = {
    hit: { min: 0.92, max: 1.08 } as Range,
    burn: { min: 0.88, max: 1.12 } as Range,
    crackle: { min: 0.75, max: 1.25 } as Range,
    pitch: { min: 0.97, max: 1.03 } as Range,
};

/** One physical base: targets differ only by a slight pitch and weight. */
const TARGET_TONE: Record<number, { rate: number; lowDb: number; highDb: number }> = {
    [CombatAudioSubtype.Tribe]: { rate: 1.05, lowDb: -1.5, highDb: 1 },
    [CombatAudioSubtype.Nation]: { rate: 1, lowDb: 0, highDb: 0 },
    [CombatAudioSubtype.Human]: { rate: 0.95, lowDb: 1.5, highDb: -0.5 },
};

/** Flame roar `[hz, level dB]`, measured on the reference. Sparkle comes from crackles, not from hiss. */
const BURN_BANDS: readonly (readonly [number, number])[] = [
    [45, -33], [85, -26], [150, -26], [245, -26.5], [400, -30], [640, -34.5],
    [1000, -39.5], [1600, -44.5], [2600, -45.7], [4600, -47.4], [8000, -50.5],
];

/** "Pulido medio". */
const FIRE_MASTER: MasterSettings = {
    low: [-16, 3, 2.5, 100], mid: [-20, 2.6, 1.5, 100], high: [-32, 3, 0.5, 50, 1],
    presenceDb: 1.8, softenMs: 8, warmth: 0.08, loudnessDb: -15.5, ceilingDb: -8,
};

type Rng = () => number;

function gaussian(rng: Rng): number {
    return Math.sqrt(-2 * Math.log(1 - rng() * 0.999999)) * Math.cos(TAU * rng());
}

/** Fast white noise for the inner loops; the narrow bands make it Gaussian. */
function whiteNoise(rng: Rng): Rng {
    let s = (rng() * 0x7fffffff) | 1;
    return () => {
        s ^= s << 13;
        s ^= s >>> 17;
        s ^= s << 5;
        return s / 2147483648;
    };
}

// ── Layers ───────────────────────────────────────────────────────────

function addImpact(out: StereoLayerPair): void {
    const len = Math.round(0.32 * SR);
    const attack = Math.round(0.003 * SR);
    const amp = (0.85 * Math.SQRT1_2) / Math.tanh(2);
    let phase = 0;
    for (let i = 0; i < len; i++) {
        const t = i / SR;
        phase += (TAU * (42 + 108 * Math.exp(-t * 20))) / SR;
        const env = (i < attack ? Math.sin(((i / attack) * Math.PI) / 2) : 1) * Math.exp(-t * 11);
        const s = Math.tanh(Math.sin(phase) * env * 2) * amp;
        out.left[i] += s;
        out.right[i] += s;
    }
}

function addFlame(
    out: StereoLayerPair,
    rng: Rng,
    o: {
        start: number; dur: number; hz: readonly [number, number, number]; q: number; brown: number;
        amp: number; attack: number; decay: number; lfoHz: number; pan: number;
    },
): void {
    const s0 = Math.round(o.start * SR);
    const len = Math.min(out.left.length - s0, Math.round(o.dur * SR));
    const lfo = rng() * TAU;
    [out.left, out.right].forEach((ch, side) => {
        const noise = whiteNoise(rng);
        const pan = (side ? Math.sin : Math.cos)(((o.pan + 1) * Math.PI) / 4);
        let br = 0, x1 = 0, x2 = 0, y1 = 0, y2 = 0, g = 0, p = 0, q = 0;
        for (let i = 0; i < len; i++) {
            const u = i / (len - 1);
            br = br * o.brown + noise() * (1 - o.brown * 0.65);
            if ((i & 31) === 0) {
                const [a, peak, b] = o.hz;
                const hz = u < 0.35 ? a + ((peak - a) * u) / 0.35 : peak + ((b - peak) * (u - 0.35)) / 0.65;
                const w = (TAU * hz) / SR;
                const al = Math.sin(w) / (2 * o.q);
                g = al / (1 + al);
                p = (2 * Math.cos(w)) / (1 + al);
                q = (al - 1) / (al + 1);
            }
            const y = g * (br - x2) + p * y1 + q * y2;
            x2 = x1; x1 = br; y2 = y1; y1 = y;
            const env = u < o.attack
                ? Math.sin(((u / o.attack) * Math.PI) / 2)
                : Math.exp((-(u - o.attack) / (1 - o.attack)) * o.decay);
            ch[s0 + i] += y * env * (0.7 + 0.3 * Math.sin((TAU * o.lfoHz * i) / SR + lfo)) * o.amp * pan;
        }
    });
}

/** Damped resonant pop: `noise` 0 = pure ring, 1 = pure grit. */
function addPop(out: StereoLayerPair, rng: Rng, at: number, hz: number, decaySec: number, amp: number, noise: number, pan: number): void {
    const s0 = Math.round(at * SR);
    const len = Math.min(out.left.length - s0, Math.round(decaySec * 7 * SR));
    const phase = rng() * TAU;
    const gL = amp * Math.cos((pan * Math.PI) / 2) * Math.SQRT2;
    const gR = amp * Math.sin((pan * Math.PI) / 2) * Math.SQRT2;
    let grit = 0;
    for (let i = 0; i < len; i++) {
        grit += (rng() * 2 - 1 - grit) * 0.55;
        const ring = Math.sin((TAU * hz * i) / SR + phase);
        const v = (ring * (1 - noise) + grit * noise * 1.6) * Math.min(1, i / 8) * Math.exp(-i / (decaySec * SR));
        out.left[s0 + i] += v * gL;
        out.right[s0 + i] += v * gR;
    }
}

function* renderHit(rng: Rng): Steps<StereoLayerPair> {
    const out = createStereoPair(Math.round(0.62 * SR));
    addImpact(out);
    yield;
    addFlame(out, rng, { start: 0, dur: 0.54, hz: [190, 620, 220], q: 0.8, brown: 0.93, amp: 1.05, attack: 0.14, decay: 3.6, lfoHz: 6.5, pan: -0.22 });
    yield;
    addFlame(out, rng, { start: 0.02, dur: 0.48, hz: [380, 1150, 380], q: 1, brown: 0.84, amp: 0.42, attack: 0.2, decay: 4.4, lfoHz: 9.5, pan: 0.24 });
    for (let k = 0; k < 4; k++) {
        addPop(out, rng, 0.04 + rng() * 0.32, 1000 + rng() * 1900, 0.0022 + rng() * 0.005, 0.05 + rng() * 0.05, 0.7, 0.5 + (rng() - 0.5) * 0.45);
    }
    // -20.5 dB RMS, the level the owner mixed against.
    let sq = 0;
    for (let i = 0; i < out.left.length; i++) sq += (out.left[i] ** 2 + out.right[i] ** 2) / 2;
    const scale = db(-20.5) / Math.sqrt(sq / out.left.length);
    const fade = Math.round(0.045 * SR);
    for (const ch of [out.left, out.right]) {
        for (let i = 0; i < ch.length; i++) ch[i] *= scale * Math.min(1, (ch.length - 1 - i) / fade);
    }
    yield;
    return out;
}

/** Shared turbulence at 1 kHz: a slow breath plus an irregular ~8.5 Hz flame flap. */
function gustCurve(rng: Rng, count: number): Float32Array {
    const k = 1 - Math.exp((-TAU * 3) / 1000);
    const r = Math.exp((-Math.PI * 7) / 1000);
    const c = 2 * r * Math.cos((TAU * 8.5) / 1000);
    const slow = new Float32Array(count);
    const flap = new Float32Array(count);
    let s1 = 0, s2 = 0, y1 = 0, y2 = 0, slowSq = 0, flapSq = 0;
    for (let i = -900; i < count; i++) {
        s1 += (gaussian(rng) - s1) * k;
        s2 += (s1 - s2) * k;
        const y = gaussian(rng) + c * y1 - r * r * y2;
        y2 = y1;
        y1 = y;
        if (i < 0) continue;
        slow[i] = s2;
        flap[i] = y;
        slowSq += s2 * s2;
        flapSq += y * y;
    }
    const slowRms = Math.sqrt(slowSq / count);
    const flapRms = Math.sqrt(flapSq / count);
    return slow.map((s, i) => 0.62 * clamp((0.55 * s) / slowRms + (0.75 * flap[i]) / flapRms, -2, 2));
}

function* renderBurn(rng: Rng): Steps<StereoLayerPair> {
    const N = Math.round(0.95 * SR);
    const ATTACK = 0.26;
    const HOLD = 0.1;
    const RELEASE = 0.2;
    const CTRL = 48; // envelopes run at 1 kHz
    const points = Math.ceil(N / CTRL) + 1;
    const gust = gustCurve(rng, points);
    const mid = new Float32Array(N);
    const side = new Float32Array(N);
    const tmp = new Float32Array(N);
    const env = new Float32Array(points);

    for (let b = 0; b < BURN_BANDS.length; b++) {
        const [hz, level] = BURN_BANDS[b];
        const x = b / (BURN_BANDS.length - 1);
        const w = (TAU * hz) / SR;
        const al = Math.sin(w) / 3.4;
        const g = al / (1 + al);
        const p = (2 * Math.cos(w)) / (1 + al);
        const q = (al - 1) / (1 + al);
        // High bands follow the gusts more, and cool down first.
        for (let i = 0; i < points; i++) {
            const t = (i * CTRL) / SR;
            const shape = t < ATTACK
                ? Math.sin(((t / ATTACK) * Math.PI) / 2) ** 2
                : Math.exp(-Math.pow(Math.max(0, t - ATTACK - HOLD) / RELEASE, 1.35));
            env[i] = shape * Math.exp(gust[i] * (0.55 + 0.75 * x) - (0.5 * x * Math.max(0, t - ATTACK)) / (ATTACK + HOLD));
        }
        const width = b > 2 ? 0.3 * Math.min(1, (b - 2) / 4) : 0;
        for (const [target, amount] of [[mid, 1], [side, width]] as const) {
            if (amount === 0) continue;
            const noise = whiteNoise(rng);
            let a1 = 0, a2 = 0, c1 = 0, c2 = 0, d1 = 0, d2 = 0, sq = 0;
            for (let i = -2400; i < N; i++) {
                const v = noise();
                const c = g * (v - a2) + p * c1 + q * c2;
                const d = g * (c - c2) + p * d1 + q * d2;
                a2 = a1; a1 = v; c2 = c1; c1 = c; d2 = d1; d1 = d;
                if (i >= 0) {
                    tmp[i] = d;
                    sq += d * d;
                }
            }
            const scale = (amount * db(level)) / Math.sqrt(sq / N);
            for (let i = 0; i < N; i++) {
                const j = (i / CTRL) | 0;
                target[i] += tmp[i] * scale * (env[j] + ((env[j + 1] - env[j]) * (i - j * CTRL)) / CTRL);
            }
        }
        yield;
    }
    for (let i = 0; i < N; i++) {
        const m = mid[i];
        mid[i] = m + side[i];
        side[i] = m - side[i];
    }
    return { left: mid, right: side };
}

/** Wood crackles in small clusters; the big ones carry a woody body. */
function renderCrackle(rng: Rng): StereoLayerPair {
    const out = createStereoPair(Math.round(0.95 * SR));
    const from = 0.12;
    const to = 0.6;
    for (let t = from; (t -= (Math.log(rng() + 1e-6) / 19) * 1.6) < to; ) {
        const cluster = rng() < 0.35 ? 2 + ((rng() * 3) | 0) : 1;
        for (let c = 0, at = t; c < cluster; c++, at += 0.005 + rng() * 0.02) {
            const size = Math.exp(0.6 * clamp(gaussian(rng), -2, 1.8));
            const amp = 0.085 * size * (1 - (0.45 * (at - from)) / (to - from));
            const pan = 0.5 + (rng() - 0.5) * 0.6;
            addPop(out, rng, at, 2000 * Math.pow(3.8, rng()), 0.0007 + rng() * 0.0016, amp, 0.55, pan);
            if (size > 1.1) addPop(out, rng, at, 520 + rng() * 620, 0.003 + rng() * 0.004, amp * 0.5, 0.25, pan);
        }
    }
    return out;
}

/** One finished take, in small steps so the caller can spread the work. */
export function* renderAttackFire(rng: Rng, hits: 1 | 2): Steps<StereoLayerPair> {
    const hitGain = ATTACK_FIRE_MIX.hit * oscillateRange(rng, ATTACK_FIRE_RANGES.hit);
    const burnGain = ATTACK_FIRE_MIX.burn * oscillateRange(rng, ATTACK_FIRE_RANGES.burn);
    const crackleGain = ATTACK_FIRE_MIX.crackle * oscillateRange(rng, ATTACK_FIRE_RANGES.crackle);
    const gap = Math.round(ATTACK_FIRE_GAP_SEC * (0.9 + rng() * 0.2) * SR);
    const mix = createStereoPair(Math.ceil((0.95 * SR) / ATTACK_FIRE_RANGES.pitch.min) + (hits - 1) * gap);
    for (let h = 0; h < hits; h++) {
        const layers = [
            [yield* renderHit(rng), hitGain],
            [yield* renderBurn(rng), burnGain],
            [renderCrackle(rng), crackleGain],
        ] as const;
        yield;
        const rate = oscillateRange(rng, ATTACK_FIRE_RANGES.pitch);
        const accent = h === 0 ? 1 : 0.88;
        const start = h * gap;
        for (const [src, gain] of layers) {
            const len = Math.min(mix.left.length - start, Math.floor((src.left.length - 2) / rate));
            for (let i = 0; i < len; i++) {
                // The second hit pushes the first flame down to 30%.
                const over = h + 1 < hits ? i - gap : -1;
                const g = gain * accent * (over < 0 ? 1 : 0.3 + 0.7 * Math.exp(-over / (0.05 * SR)));
                const pos = i * rate;
                const j = pos | 0;
                const f = pos - j;
                mix.left[start + i] += (src.left[j] + (src.left[j + 1] - src.left[j]) * f) * g;
                mix.right[start + i] += (src.right[j] + (src.right[j + 1] - src.right[j]) * f) * g;
            }
        }
        yield;
    }
    return yield* master(mix, FIRE_MASTER);
}

// ── Take pool ────────────────────────────────────────────────────────

/** Fresh takes kept ready, by hit count. */
const READY_TARGET = { 1: 4, 2: 3 };
const ready: Record<1 | 2, StereoLayerPair[]> = { 1: [], 2: [] };
/** Already-heard takes, reused (oldest first) only when a fast burst outruns the renderer. */
const heard: Record<1 | 2, StereoLayerPair[]> = { 1: [], 2: [] };
let job: { hits: 1 | 2; steps: Steps<StereoLayerPair> } | null = null;
let scheduled = false;
let takeSeed = (Math.random() * 0xffffffff) >>> 0;

function startTake(hits: 1 | 2): Steps<StereoLayerPair> {
    takeSeed = (takeSeed + 0x9e3779b9) >>> 0;
    return renderAttackFire(createRng(takeSeed), hits);
}

function pump(deadline?: IdleDeadline): void {
    scheduled = false;
    do {
        if (!job) {
            const hits = ready[2].length < READY_TARGET[2] && ready[2].length <= ready[1].length ? 2
                : ready[1].length < READY_TARGET[1] ? 1 : null;
            if (!hits) return;
            job = { hits, steps: startTake(hits) };
        }
        const r = job.steps.next();
        if (r.done) {
            ready[job.hits].push(r.value);
            job = null;
        }
    } while (deadline && deadline.timeRemaining() > 4);
    primeAttackFire();
}

/** Tops up the take pool during idle time. Safe to call often. */
export function primeAttackFire(): void {
    if (scheduled) return;
    scheduled = true;
    if (typeof requestIdleCallback === "function") requestIdleCallback(pump, { timeout: 60 });
    else setTimeout(pump, 16);
}

function nextTake(hits: 1 | 2): StereoLayerPair {
    const other: 1 | 2 = hits === 1 ? 2 : 1;
    let take =
        ready[hits].shift() ??
        heard[hits].shift() ??
        ready[other][0] ??
        heard[other][0];
    if (!take) {
        const steps = job?.hits === hits ? job.steps : startTake(hits);
        if (steps === job?.steps) job = null;
        take = finishSteps(steps);
    }
    heard[hits].push(take);
    if (heard[hits].length > 4) heard[hits].shift();
    return take;
}

// ── Playback ─────────────────────────────────────────────────────────

interface FireState {
    last: number;
    run: number;
    live: { gain: AudioParam; level: number; endsAt: number }[];
}
const states = new WeakMap<AudioContext, FireState>();
const fireBuffers = new WeakMap<AudioContext, WeakMap<StereoLayerPair, AudioBuffer>>();

export function playAttackFire(v: VoiceRenderCtx, kind: number, intensity: number): void {
    const { ctx, now } = v;
    let state = states.get(ctx);
    if (!state) states.set(ctx, (state = { last: -Infinity, run: 0, live: [] }));
    const feeding = now - state.last < ATTACK_FIRE_WINDOW_SEC;
    state.last = now;
    state.run = feeding ? state.run + 1 : 0;

    const take = nextTake(feeding ? 1 : 2);
    primeAttackFire();
    let byTake = fireBuffers.get(ctx);
    if (!byTake) fireBuffers.set(ctx, (byTake = new WeakMap()));
    let buffer = byTake.get(take);
    if (!buffer) {
        buffer = ctx.createBuffer(2, take.left.length, SR);
        buffer.getChannelData(0).set(take.left);
        buffer.getChannelData(1).set(take.right);
        byTake.set(take, buffer);
    }

    const tone = TARGET_TONE[kind] ?? TARGET_TONE[CombatAudioSubtype.Nation];
    const src = ctx.createBufferSource();
    src.buffer = buffer;
    const rate = tone.rate * oscillateRange(v.rng, ATTACK_FIRE_RANGES.pitch);
    src.playbackRate.setValueAtTime(rate, now);
    const cleanup: AudioNode[] = [src];
    let tail: AudioNode = src;
    if (tone.lowDb !== 0) {
        for (const [type, hz, gainDb] of [["lowshelf", 220, tone.lowDb], ["highshelf", 2600, tone.highDb]] as const) {
            const shelf = ctx.createBiquadFilter();
            shelf.type = type;
            shelf.frequency.setValueAtTime(hz, now);
            shelf.gain.setValueAtTime(gainDb, now);
            tail.connect(shelf);
            tail = shelf;
            cleanup.push(shelf);
        }
    }
    // Each repeat settles a little lower, so spamming orders never tires the ear.
    // Base sits ~2 dB above the Wilderness stake: present, never on top of the battle.
    const level = (0.62 + 0.08 * clamp(intensity, 0, 1)) * Math.max(0.7, 0.92 ** state.run);
    const env = ctx.createGain();
    env.gain.setValueAtTime(level, now);
    tail.connect(env);
    env.connect(v.out);
    cleanup.push(env);
    src.onended = () => {
        for (let i = 0; i < cleanup.length; i++) {
            try { cleanup[i].disconnect(); } catch { /* ignore */ }
        }
    };
    src.start(now);

    state.live = state.live.filter((voice) => voice.endsAt > now);
    while (state.live.length >= 3) {
        const oldest = state.live.shift()!;
        oldest.gain.setTargetAtTime(0.0001, now, 0.006);
    }
    for (const voice of state.live) voice.gain.setTargetAtTime(voice.level * 0.3, now, 0.05);
    state.live.push({ gain: env.gain, level, endsAt: now + buffer.duration / rate });
    // Only the hit counts against the voice budget: the flame after it is a ducked background tail.
    v.registerDuration(0.3);
}
