/** Fast 32-bit deterministic PRNG (`mulberry32`) for reproducible organic variation. */
export type SeededRng = () => number;

export function createRng(seed: number): SeededRng {
    let a = (seed >>> 0) ^ 0x6d2b79f5;
    if (a === 0) a = 0x9e3779b9;
    return () => {
        a = (a + 0x6d2b79f5) | 0;
        let t = Math.imul(a ^ (a >>> 15), 1 | a);
        t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
        return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
}

export function clamp(value: number, min: number, max: number): number {
    return value < min ? min : value > max ? max : value;
}

// Micelio. Generate the source material once, independent of the hardware
// sample rate. Web Audio resamples it at playback. No PCM loops or delay taps.
const SR = 24000;
const TAU = Math.PI * 2;
const hz = (note: number) => 440 * 2 ** ((note - 69) / 12);
const pcm = (seconds: number) => new Float32Array(Math.round(SR * seconds));

/** State-variable filter for the moving resonances in the calls and foliage. */
class Resonator {
    private a = 0;
    private b = 0;
    private g = 0;
    private inv = 0;
    private readonly damping: number;
    constructor(damping: number) {
        this.damping = damping;
    }

    tune(freq: number): void {
        this.g = Math.tan((Math.PI / SR) * Math.min(9500, freq));
        this.inv = 1 / (1 + this.g * (this.g + this.damping));
    }

    process(x: number, low = false): number {
        const band = (this.a + this.g * (x - this.b)) * this.inv;
        const lp = this.b + this.g * band;
        this.a = 2 * band - this.a;
        this.b = 2 * lp - this.b;
        return low ? lp : band * this.damping;
    }
}

function noise(rng: SeededRng): number {
    return (rng() + rng() + rng() - 1.5) * 2;
}

// Balance the loudest 22 ms, preserving the contrast between grains and
// sustained notes. Leave headroom for several simultaneous layers.
function balance(x: Float32Array): void {
    let peak = 0,
        energy = 0,
        loudest = 0;
    const window = Math.min(x.length, Math.round(SR * 0.022));
    const edge = Math.min(120, Math.floor(x.length / 5));
    for (let i = 0; i < x.length; i++) {
        x[i] *= Math.min(1, i / 12, (x.length - 1 - i) / edge);
        peak = Math.max(peak, Math.abs(x[i]));
        energy += x[i] * x[i];
        if (i >= window) energy -= x[i - window] * x[i - window];
        loudest = Math.max(loudest, energy);
    }
    const scale = 0.32 / Math.max(0.32 * peak, 0.75 * Math.sqrt(loudest / window) + 0.088 * peak, 0.0001);
    for (let i = 0; i < x.length; i++) x[i] *= scale;
}

/** Two coupled cavities. A rising bubble and a lower, slower pressure mode. */
function pod(freq: number, seconds: number): Float32Array {
    const x = pcm(seconds);
    const rng = createRng(freq);
    const step = (TAU * freq) / SR;
    let main = 0,
        sub = 0;
    for (let i = 0; i < x.length; i++) {
        const u = i / x.length;
        main += step * (1 - 0.48 * Math.exp(-8 * u) + 0.33 * u * u);
        sub += step * 0.69 * (1 + 0.12 * Math.sin(u * 6));
        const body = 0.69 * Math.sin(main + 1.32 * Math.exp(-5 * u) * Math.sin(sub)) + 0.37 * Math.sin(sub);
        x[i] = Math.tanh(1.76 * (body + 0.28 * noise(rng) * Math.exp(-32 * u))) * Math.exp(-5.7 * u);
    }
    return x;
}

/** A cloud of tiny chirps. Each grain bends independently and only occurs once. */
function spores(seconds: number, lo: number, hi: number, count: number): Float32Array[] {
    const pair = [pcm(seconds), pcm(seconds)];
    const rng = createRng(lo * 41 + count);
    for (let k = 0; k < count; k++) {
        const pos = rng() ** 1.51;
        const freq = lo * (hi / lo) ** pos * (0.52 + 1.07 * rng());
        const start = Math.floor(pos * pair[0].length * 0.83);
        const length = Math.min(pair[0].length - start, Math.floor(SR * (0.009 + rng() * 0.036)));
        const bend = 0.09 + 0.5 * rng();
        const gain = (0.15 + 0.85 * rng()) ** 1.5 * Math.min(1, (1 - pos) * 2);
        const decay = Math.exp(-(90 + 130 * rng()) / SR);
        const angle = (clamp(0.105 + 0.79 * pos + 0.5 * (rng() - 0.5), 0.02, 0.98) * Math.PI) / 2;
        const left = Math.cos(angle),
            right = Math.sin(angle);
        let phase = 0,
            env = gain;
        for (let i = 0; i < length; i++) {
            phase += (TAU / SR) * freq * (1 + (bend * i) / length);
            const sample =
                Math.sin(phase + 0.34 * Math.sin(1.7 * phase)) *
                env *
                Math.min(1, i / 9, (length - 1 - i) / 72);
            pair[0][start + i] += sample * left;
            pair[1][start + i] += sample * right;
            env *= decay;
        }
    }
    return pair;
}

/** Sliding reed with independent mouth and throat resonances. */
function call(from: number, to: number, seconds: number, vowel: number): Float32Array {
    const x = pcm(seconds);
    const mouth = new Resonator(1 / 3.6),
        throat = new Resonator(0.2),
        body = new Resonator(1 / 0.87);
    const rng = createRng(487 * from + to);
    let phase = 0;
    for (let i = 0; i < x.length; i++) {
        const u = i / x.length;
        if (i % 12 === 0) {
            const f =
                vowel *
                (u < 0.065
                    ? 460 * (2090 / 460) ** (u / 0.065)
                    : u < 0.27
                      ? 2090 * (752 / 2090) ** ((u - 0.065) / 0.205)
                      : 752 * (196 / 752) ** ((u - 0.27) / 0.73));
            mouth.tune(f);
            body.tune(0.59 * f);
            throat.tune(
                u < 0.19
                    ? 2500 * (530 / 2500) ** (u / 0.19)
                    : u < 0.49
                      ? 530 * (1010 / 530) ** ((u - 0.19) / 0.3)
                      : 1010 * (320 / 1010) ** ((u - 0.49) / 0.51),
            );
        }
        phase += hz(from + (to - from) * (1 - Math.exp(-6 * u)) ** 3 + 0.13 * Math.sin((21 * i) / SR)) / SR;
        phase -= Math.floor(phase);
        const input = 2 * phase - 1 + 0.33 * Math.sign(Math.sin(2 * TAU * phase) + 0.1) + 0.14 * noise(rng);
        const tone = mouth.process(input) + 0.46 * throat.process(input) + 0.28 * body.process(input, true);
        x[i] =
            (0.8 * Math.tanh(1.86 * tone) + 0.51 * Math.sin(TAU * phase)) *
            Math.exp(-3.6 * u) *
            Math.min(1, i / 48, (x.length - i) / 540);
    }
    return x;
}

function root(note: number, bend: number, seconds: number): Float32Array {
    const x = pcm(seconds);
    const filter = new Resonator(1 / 1.46);
    let phase = 0;
    for (let i = 0; i < x.length; i++) {
        const u = i / x.length;
        if (i % 16 === 0) filter.tune(240 + 560 * Math.exp(-8 * u));
        phase +=
            (hz(note + clamp((u - 0.51) * 8, 0, 1) * bend + 0.16 * Math.sin((21 * i) / SR)) *
                (1 + 0.81 * Math.exp(-i / (0.012 * SR)))) /
            SR;
        const v = TAU * phase;
        const bass = Math.sin(v + 0.45 * Math.sin(2 * v + 0.66) + 0.84 * Math.sin(v) * Math.sin(5 * u));
        const rasp = filter.process(2 * (phase % 1) - 1, true);
        x[i] = (bass + 0.71 * Math.tanh(2 * rasp)) * Math.exp(-1.4 * u) * Math.min(1, i / 55, (1 - u) / 0.65);
    }
    return x;
}

function trill(): Float32Array {
    const x = pcm(0.217);
    let phase = 0;
    const rng = createRng(1730);
    for (let i = 0; i < x.length; i++) {
        const u = i / x.length;
        const f =
            u < 0.27
                ? 0.64 + 1.78 * u
                : u < 0.46
                  ? 1.12 - 0.95 * (u - 0.27)
                  : u < 0.56
                    ? 0.94 + 2.2 * (u - 0.46)
                    : 1.16 - 0.98 * (u - 0.56);
        phase += ((TAU * 1730) / SR) * f * (1 + 0.025 * Math.sin((140 * i) / SR));
        const env = 0.09 + 0.91 * (0.5 + 0.5 * Math.cos(10 * Math.PI * u ** 1.32)) ** 0.66;
        x[i] =
            (Math.sin(phase + 0.73 * Math.sin(phase * 2.02)) + 0.087 * noise(rng)) *
            env *
            Math.min(1, u / 0.21, (1 - u) / 0.5);
    }
    return x;
}

/** Two independent noise excitations through a bank of narrow resonances. */
function canopy(seed: number): Float32Array {
    const rng = createRng(seed);
    const x = pcm(1.38);
    const input = x.map(() => noise(rng));
    const intervals = [0, 7, 14, 15, 22, 26, 31, 34, 38];
    for (const [j, step] of intervals.entries()) {
        const filter = new Resonator(1 / (44 + 11 * j));
        const freq = hz(38 + step);
        const weight = 1 / ((1 + 0.19 * j) * Math.sqrt(freq));
        let level = 0;
        for (let i = 0; i < x.length; i++) {
            if (i % 256 === 0) {
                filter.tune(freq * (1 + (rng() - 0.5) * 0.009));
                level = weight * (0.42 + 0.58 * rng());
            }
            x[i] += level * filter.process(input[i]);
        }
    }
    for (let i = 0; i < x.length; i++) {
        const u = i / x.length;
        x[i] *= Math.sin((Math.PI / 2) * Math.min(1, u / 0.23, (1 - u) / 0.69)) ** 2;
    }
    return x;
}

function texture(kind: "cicada" | "surf" | "rupture"): Float32Array {
    const x = pcm(kind === "cicada" ? 0.27 : kind === "surf" ? 0.54 : 0.83);
    const rng = createRng(x.length);
    const filter = new Resonator(kind === "cicada" ? 1 / 6 : 1.18);
    for (let i = 0; i < x.length; i++) {
        const u = i / x.length;
        if (kind === "cicada") {
            if (i % 16 === 0) filter.tune(2800 + 1700 * Math.sin(u * 4));
            const pulse = Math.max(0, Math.sin(((TAU * 48 * i) / SR) * (1 - 0.25 * u))) ** 3;
            x[i] = filter.process(noise(rng)) * pulse * Math.min(1, u / 0.03, (1 - u) / 0.6);
        } else if (kind === "surf") {
            if (i % 16 === 0) filter.tune(320 + 1290 * Math.sin(Math.PI * u));
            x[i] = filter.process(noise(rng)) * Math.sin(Math.PI * u ** 0.58) ** 2;
        } else {
            if (i % 16 === 0) filter.tune(137 + 1820 * Math.exp(-u * 12));
            const crack = rng() < 0.008 ? noise(rng) * 0.38 : 0;
            x[i] = Math.tanh(3 * filter.process(noise(rng)) + crack) * Math.exp(-5 * u);
        }
    }
    return x;
}

function createSounds(ctx: AudioContext) {
    function buffer(...channels: Float32Array[]): AudioBuffer {
        const b = ctx.createBuffer(channels.length, channels[0].length, SR);
        channels.forEach((x, c) => {
            balance(x);
            b.getChannelData(c).set(x);
        });
        return b;
    }
    return {
        pod: buffer(pod(238, 0.105)),
        drop: buffer(pod(485, 0.157)),
        inward: buffer(pod(322, 0.114).reverse()),
        pollen: buffer(...spores(0.11, 1700, 3400, 16)),
        spray: buffer(...spores(0.215, 1150, 3700, 34)),
        bloom: buffer(...spores(0.466, 520, 3650, 154)),
        fall: buffer(...spores(0.38, 2540, 690, 119)),
        soil: buffer(...spores(0.63, 280, 1370, 156)),
        call: buffer(call(45, 57, 0.23, 0.87)),
        answer: buffer(call(50, 43, 0.219, 1.17)),
        croak: buffer(call(43, 31, 0.31, 1)),
        rise: buffer(call(33, 38, 0.573, 0.78)),
        chirp: buffer(call(55, 62, 0.274, 1.9)),
        trill: buffer(trill()),
        root: buffer(root(26, 7, 0.69)),
        sink: buffer(root(33, -7, 0.74)),
        thump: buffer(root(31, -5, 0.4)),
        canopy: buffer(canopy(7163), canopy(9341)),
        cicada: buffer(texture("cicada")),
        surf: buffer(texture("surf")),
        rupture: buffer(texture("rupture")),
    };
}

export class AudioResourceBank {
    readonly softLimiterCurve: Float32Array<ArrayBuffer>;
    readonly sounds: ReturnType<typeof createSounds>;

    constructor(ctx: AudioContext) {
        this.sounds = createSounds(ctx);
        const curveLen = 1024;
        this.softLimiterCurve = new Float32Array(new ArrayBuffer(curveLen * 4));
        for (let i = 0; i < curveLen; i++) {
            const x = (i / (curveLen - 1)) * 2 - 1;
            const ax = Math.abs(x);
            if (ax <= 0.72) {
                this.softLimiterCurve[i] = x;
            } else {
                const excess = (ax - 0.72) / 0.28;
                const shaped = 0.72 + 0.24 * Math.tanh(excess * 1.45);
                this.softLimiterCurve[i] = x < 0 ? -shaped : shaped;
            }
        }
    }
}
