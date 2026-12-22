import { clamp, type VoiceRenderCtx } from "./dsp.ts";
import {
    UMBRAL_BLOOM,
    UMBRAL_GRAIN,
    UMBRAL_LENGTH,
    UMBRAL_MODES,
    UMBRAL_SAMPLE_RATE,
    type GrainTuple,
    type ModalTuple,
} from "./umbral_data.ts";

const TAU = Math.PI * 2;
const SR = UMBRAL_SAMPLE_RATE;

export interface StereoPcm {
    readonly left: Float32Array;
    readonly right: Float32Array;
    readonly sampleRate: number;
}

export interface EraModalProfile {
    readonly id: number;
    readonly name: string;
    readonly theme: string;
    /** Exact 1:1 Umbral reference flag (Classical). */
    readonly exactReference?: boolean;
    /** Base pitch multiplier for bass/body modes. */
    readonly pitch: number;
    /** Separate pitch multiplier for shimmer modes (> 1 kHz). */
    readonly shimmerPitch: number;
    /** Subtle frequency-dependent stiffness stretch for metallic/industrial character. */
    readonly inharmonicity: number;
    /** Decay multiplier for early modes (< 1 = longer sustain, > 1 = tighter/drier). */
    readonly bodyDecay: number;
    /** Decay multiplier for late bloom modes. */
    readonly tailDecay: number;
    /** Layer gains: [bass, body, shimmer, tail]. */
    readonly gains: readonly [number, number, number, number];
    /** Overall exponential damping (1/s) applied during final mix. */
    readonly damping: number;
    /** Multiplier on Umbral's per-band M/S stereo width. */
    readonly stereoWidth: number;
    /** Output duration in seconds (clipped smoothly to <= UMBRAL_LENGTH / SR). */
    readonly durationSec: number;
    /** Peak gain multiplier for the era's bespoke dry physical accent layer. */
    readonly accentGain: number;
    /** Base pitch (Hz) for Era Perk miniatures in this era. */
    readonly perkBaseHz: number;
    /** Layer character bias for Era Perk miniatures: [bass, body, shimmer]. */
    readonly perkBias: readonly [number, number, number];
}

/**
 * Eight distinct historical-acoustic transformations anchored on Umbral (Classical = 1:1).
 * Zero Micelio samples, zero echo/delay taps, zero chiptune waves.
 */
export const ERA_MODAL_PROFILES: readonly EraModalProfile[] = [
    {
        id: 0,
        name: "Ancient",
        theme: "Tierra, piedra y membrana grave",
        pitch: 0.72,
        shimmerPitch: 0.68,
        inharmonicity: 0.0,
        bodyDecay: 1.45,
        tailDecay: 1.35,
        gains: [1.3, 0.94, 0.14, 0.72],
        damping: 2.0,
        stereoWidth: 0.75,
        durationSec: 1.38,
        accentGain: 0.42,
        perkBaseHz: 118,
        perkBias: [1.25, 0.95, 0.2],
    },
    {
        id: 1,
        name: "Classical",
        theme: "Umbral (referencia 1:1)",
        exactReference: true,
        pitch: 1.0,
        shimmerPitch: 1.0,
        inharmonicity: 0.0,
        bodyDecay: 1.0,
        tailDecay: 1.0,
        gains: [1.0, 1.0, 1.0, 1.0],
        damping: 0.0,
        stereoWidth: 1.0,
        durationSec: UMBRAL_LENGTH / SR,
        accentGain: 0.0,
        perkBaseHz: 196,
        perkBias: [0.95, 1.05, 0.75],
    },
    {
        id: 2,
        name: "Medieval",
        theme: "Bronce de catedral y escudo",
        pitch: 0.84,
        shimmerPitch: 1.06,
        inharmonicity: 0.012,
        bodyDecay: 0.76,
        tailDecay: 0.82,
        gains: [1.05, 1.24, 0.66, 1.12],
        damping: 0.35,
        stereoWidth: 1.25,
        durationSec: 1.68,
        accentGain: 0.38,
        perkBaseHz: 164.81,
        perkBias: [1.0, 1.2, 0.65],
    },
    {
        id: 3,
        name: "Renaissance",
        theme: "Brújula de latón y cuerda pulsada",
        pitch: 1.12,
        shimmerPitch: 1.22,
        inharmonicity: 0.0,
        bodyDecay: 1.12,
        tailDecay: 1.18,
        gains: [0.66, 1.14, 1.06, 0.78],
        damping: 0.95,
        stereoWidth: 1.2,
        durationSec: 1.44,
        accentGain: 0.4,
        perkBaseHz: 293.66,
        perkBias: [0.6, 1.15, 1.0],
    },
    {
        id: 4,
        name: "Industrial",
        theme: "Yunque, acero y válvula de vapor",
        pitch: 0.88,
        shimmerPitch: 1.38,
        inharmonicity: 0.045,
        bodyDecay: 1.55,
        tailDecay: 1.6,
        gains: [1.16, 1.02, 0.88, 0.38],
        damping: 2.55,
        stereoWidth: 1.1,
        durationSec: 1.28,
        accentGain: 0.44,
        perkBaseHz: 220,
        perkBias: [1.05, 1.0, 0.88],
    },
    {
        id: 5,
        name: "Atomic",
        theme: "Cámara sub-armónica y pulso de contención",
        pitch: 0.66,
        shimmerPitch: 1.5,
        inharmonicity: 0.018,
        bodyDecay: 0.88,
        tailDecay: 0.74,
        gains: [1.38, 0.74, 0.56, 1.14],
        damping: 0.55,
        stereoWidth: 1.35,
        durationSec: 1.68,
        accentGain: 0.42,
        perkBaseHz: 110,
        perkBias: [1.35, 0.72, 0.58],
    },
    {
        id: 6,
        name: "Modern",
        theme: "Arquitectura de vidrio y sub preciso",
        pitch: 1.06,
        shimmerPitch: 1.18,
        inharmonicity: 0.0,
        bodyDecay: 1.4,
        tailDecay: 1.5,
        gains: [1.12, 0.8, 1.16, 0.52],
        damping: 2.15,
        stereoWidth: 1.55,
        durationSec: 1.24,
        accentGain: 0.36,
        perkBaseHz: 261.63,
        perkBias: [0.95, 0.8, 1.1],
    },
    {
        id: 7,
        name: "Futuristic",
        theme: "Celosía cristalina (semilla evolucionada)",
        pitch: 1.26,
        shimmerPitch: 1.42,
        inharmonicity: 0.008,
        bodyDecay: 0.9,
        tailDecay: 0.92,
        gains: [0.82, 0.94, 1.36, 1.08],
        damping: 0.65,
        stereoWidth: 1.78,
        durationSec: 1.58,
        accentGain: 0.36,
        perkBaseHz: 329.63,
        perkBias: [0.68, 0.9, 1.3],
    },
];

function stereo(length: number): [Float32Array, Float32Array] {
    return [new Float32Array(length), new Float32Array(length)];
}

function nextXorShift(seed: number): number {
    seed ^= seed << 13;
    seed ^= seed >>> 17;
    seed ^= seed << 5;
    return seed;
}

function resonate(
    channels: [Float32Array, Float32Array],
    length: number,
    hz: number,
    k: number,
    a: number,
    b: number,
    c: number,
    d: number,
    late: boolean,
): void {
    if (hz <= 16 || hz >= SR * 0.45) return;
    const [left, right] = channels;
    const w = (TAU * hz) / SR;
    const decay = late ? 5 / k : k;
    const r = Math.exp(-decay / SR);
    const u = r * Math.cos(w);
    const v = r * Math.sin(w);
    let x = 1e-5;
    let y = 0;
    const scale = late ? Math.E / (k * SR) : 0;
    const end = late ? length : Math.min(length, Math.ceil((10 * SR) / decay));
    for (let i = 0; i < end; i++) {
        const t = i * scale;
        const t2 = t * t;
        const env = late ? t2 * t2 * t : 1;
        left[i] += env * (x * a + y * c);
        right[i] += env * (x * b + y * d);
        const next = x * u - y * v;
        y = x * v + y * u;
        x = next;
    }
}

function texture(
    channels: [Float32Array, Float32Array],
    length: number,
    hz: number,
    width: number,
    decay: number,
    attack: number,
    level: number,
    seed: number,
): void {
    if (hz <= 20 || hz >= SR * 0.45) return;
    const w = (TAU * hz) / SR;
    const safeWidth = Math.max(8, Math.min(width, hz * 1.4));
    const a = (Math.sin(w) * safeWidth) / (2 * hz);
    const g = a / (1 + a);
    const p = (2 * Math.cos(w)) / (1 + a);
    const q = (a - 1) / (a + 1);
    const slope = Math.exp(-decay / SR);
    const rise = attack ? Math.exp(-1 / (attack * SR)) : 0;
    const gain = Math.sqrt(6 / g) * 10 ** (level / 20);
    const warm = Math.ceil((3 * SR) / safeWidth);
    const end = Math.min(length, Math.ceil((10 * SR) / decay));
    for (const channel of channels) {
        let n1 = 0;
        let n2 = 0;
        let x1 = 0;
        let x2 = 0;
        let y1 = 0;
        let y2 = 0;
        let amp = gain;
        let lag = attack ? 1 : 0;
        for (let i = -warm; i < end; i++) {
            seed = nextXorShift(seed);
            const n = seed / 2147483648;
            const x = g * (n - n2) + p * x1 + q * x2;
            const y = g * (x - x2) + p * y1 + q * y2;
            n2 = n1;
            n1 = n;
            x2 = x1;
            x1 = x;
            y2 = y1;
            y1 = y;
            if (i >= 0) {
                channel[i] += y * amp * (1 - lag);
                amp *= slope;
                lag *= rise;
            }
        }
    }
}

function warpFreq(hz: number, profile: EraModalProfile): number {
    if (profile.exactReference) return hz;
    const base = hz < 1000 ? profile.pitch : profile.shimmerPitch;
    const norm = Math.max(0, hz / 1000 - 0.5);
    return hz * base * (1 + profile.inharmonicity * Math.min(norm, 3.0));
}

export function addDampedPartial(
    left: Float32Array,
    right: Float32Array,
    length: number,
    hz: number,
    decay: number,
    amp: number,
    pan: number,
    delaySec = 0,
    attackSec = 0.002,
): void {
    if (hz <= 18 || hz >= SR * 0.45) return;
    const start = Math.round(delaySec * SR);
    if (start >= length) return;
    const end = Math.min(length, start + Math.ceil((9 * SR) / Math.max(0.5, decay)));
    const w = (TAU * hz) / SR;
    const r = Math.exp(-decay / SR);
    const u = r * Math.cos(w);
    const v = r * Math.sin(w);
    const gL = amp * Math.cos(((pan + 1) * Math.PI) / 4);
    const gR = amp * Math.sin(((pan + 1) * Math.PI) / 4);
    const attSamples = Math.max(1, Math.round(attackSec * SR));
    let x = 0;
    let y = 1;
    for (let i = start; i < end; i++) {
        const local = i - start;
        const att = local < attSamples ? local / attSamples : 1;
        const s = y * att;
        left[i] += s * gL;
        right[i] += s * gR;
        const next = x * u - y * v;
        y = x * v + y * u;
        x = next;
    }
}

export function addFilteredNoiseBurst(
    left: Float32Array,
    right: Float32Array,
    length: number,
    centerHz: number,
    widthHz: number,
    decay: number,
    amp: number,
    pan: number,
    seed: number,
    delaySec = 0,
    attackSec = 0.003,
): void {
    const start = Math.round(delaySec * SR);
    if (start >= length) return;
    const w = (TAU * clamp(centerHz, 40, SR * 0.42)) / SR;
    const bw = clamp(widthHz, 20, centerHz * 1.4);
    const a = (Math.sin(w) * bw) / (2 * clamp(centerHz, 40, SR * 0.42));
    const g = a / (1 + a);
    const p = (2 * Math.cos(w)) / (1 + a);
    const q = (a - 1) / (a + 1);
    const slope = Math.exp(-decay / SR);
    const attSamples = Math.max(1, Math.round(attackSec * SR));
    const end = Math.min(length, start + Math.ceil((8 * SR) / Math.max(1, decay)));
    const gL = amp * Math.cos(((pan + 1) * Math.PI) / 4);
    const gR = amp * Math.sin(((pan + 1) * Math.PI) / 4);
    let n1 = 0;
    let n2 = 0;
    let x1 = 0;
    let x2 = 0;
    let y1 = 0;
    let y2 = 0;
    let env = 1;
    for (let i = start; i < end; i++) {
        seed = nextXorShift(seed);
        const n = seed / 2147483648;
        const x = g * (n - n2) + p * x1 + q * x2;
        const y = g * (x - x2) + p * y1 + q * y2;
        n2 = n1;
        n1 = n;
        x2 = x1;
        x1 = x;
        y2 = y1;
        y1 = y;
        const local = i - start;
        const att = local < attSamples ? local / attSamples : 1;
        const s = y * env * att;
        left[i] += s * gL;
        right[i] += s * gR;
        env *= slope;
    }
}

/** Dry close-mic physical gesture layered subtly under each era's transformed Umbral core. */
function addEraAccent(left: Float32Array, right: Float32Array, length: number, profile: EraModalProfile): void {
    const g = profile.accentGain;
    if (g <= 0) return;
    switch (profile.id) {
        case 0: {
            // Ancient: tensioned hide frame drum thump + dry stone/clay rub.
            let phase = 0;
            const end = Math.min(length, Math.round(0.46 * SR));
            for (let i = 0; i < end; i++) {
                const t = i / SR;
                const f = 54 + 66 * Math.exp(-t * 17);
                phase += (TAU * f) / SR;
                const att = Math.min(1, i / 48);
                const env = Math.exp(-t * 7.2) * att;
                const s = (Math.sin(phase) + 0.22 * Math.sin(phase * 1.59) * Math.exp(-t * 14)) * env * g * 0.62;
                left[i] += s;
                right[i] += s * 0.96;
            }
            addFilteredNoiseBurst(left, right, length, 420, 260, 14, g * 0.52, -0.12, 1007, 0.0, 0.008);
            addFilteredNoiseBurst(left, right, length, 920, 380, 19, g * 0.26, 0.14, 1019, 0.015, 0.01);
            break;
        }
        case 2: {
            // Medieval: consonant cathedral bronze bell (1 : 1.5 : 2 : 3) + leather strike.
            addDampedPartial(left, right, length, 196.0, 1.55, g * 0.36, -0.18, 0, 0.004);
            addDampedPartial(left, right, length, 197.1, 1.7, g * 0.18, 0.18, 0, 0.005);
            addDampedPartial(left, right, length, 293.66, 2.1, g * 0.24, 0.12, 0.012, 0.004);
            addDampedPartial(left, right, length, 392.0, 2.9, g * 0.18, -0.12, 0.018, 0.003);
            addDampedPartial(left, right, length, 587.33, 4.4, g * 0.08, 0.2, 0.02, 0.002);
            addFilteredNoiseBurst(left, right, length, 640, 280, 22, g * 0.24, 0, 2027, 0, 0.002);
            break;
        }
        case 3: {
            // Renaissance: warm plucked brass-strung lute triad + crisp compass needle catch.
            addDampedPartial(left, right, length, 293.66, 3.1, g * 0.28, -0.22, 0, 0.002);
            addDampedPartial(left, right, length, 587.33, 4.8, g * 0.12, -0.16, 0, 0.002);
            addDampedPartial(left, right, length, 440.0, 3.4, g * 0.24, 0.12, 0.055, 0.002);
            addDampedPartial(left, right, length, 659.25, 3.9, g * 0.18, 0.26, 0.115, 0.002);
            // Compass magnetic catch at 210 ms
            addDampedPartial(left, right, length, 1174.66, 22.0, g * 0.11, 0.05, 0.21, 0.001);
            addFilteredNoiseBurst(left, right, length, 1950, 620, 36, g * 0.28, 0.04, 3037, 0.208, 0.001);
            break;
        }
        case 4: {
            // Industrial: forged steel anvil strike + short dry steam valve release.
            addDampedPartial(left, right, length, 220.0, 5.4, g * 0.3, -0.14, 0, 0.001);
            addDampedPartial(left, right, length, 587.33, 7.6, g * 0.22, 0.15, 0, 0.001);
            addDampedPartial(left, right, length, 868.0, 9.8, g * 0.15, -0.2, 0, 0.001);
            addDampedPartial(left, right, length, 1345.0, 12.2, g * 0.1, 0.22, 0.004, 0.001);
            addFilteredNoiseBurst(left, right, length, 2400, 1100, 8.8, g * 0.56, 0.18, 4049, 0.075, 0.018);
            addFilteredNoiseBurst(left, right, length, 1100, 460, 10.5, g * 0.32, -0.18, 4057, 0.08, 0.02);
            break;
        }
        case 5: {
            // Atomic: deep sub-harmonic containment pulse (beating pure pair) + dry micro-crackles.
            addDampedPartial(left, right, length, 55.0, 1.3, g * 0.42, -0.06, 0, 0.022);
            addDampedPartial(left, right, length, 56.1, 1.45, g * 0.32, 0.06, 0.008, 0.024);
            addDampedPartial(left, right, length, 165.0, 2.2, g * 0.14, -0.2, 0.05, 0.018);
            addDampedPartial(left, right, length, 329.63, 3.8, g * 0.09, 0.22, 0.11, 0.012);
            for (let k = 0; k < 5; k++) {
                addFilteredNoiseBurst(
                    left,
                    right,
                    length,
                    2200 + k * 520,
                    680,
                    48,
                    g * (0.12 + k * 0.022),
                    (k % 2 === 0 ? -1 : 1) * (0.15 + k * 0.09),
                    5077 + k * 31,
                    0.02 + k * 0.048,
                    0.001,
                );
            }
            break;
        }
        case 6: {
            // Modern: crisp architectural glass/sub snap, wide dry chord.
            addDampedPartial(left, right, length, 73.42, 4.2, g * 0.34, 0, 0, 0.003);
            addDampedPartial(left, right, length, 293.66, 3.5, g * 0.16, -0.34, 0.014, 0.005);
            addDampedPartial(left, right, length, 440.0, 3.8, g * 0.14, 0.34, 0.02, 0.005);
            addDampedPartial(left, right, length, 659.25, 4.6, g * 0.11, 0.18, 0.028, 0.004);
            addFilteredNoiseBurst(left, right, length, 3200, 1200, 32, g * 0.26, 0, 6089, 0, 0.001);
            break;
        }
        case 7: {
            // Futuristic: evolving hexagonal crystalline bloom + subtle deep seed recalling Ancient.
            addDampedPartial(left, right, length, 65.41, 2.3, g * 0.24, 0, 0, 0.014);
            const lattice: readonly [number, number, number][] = [
                [392.0, -0.45, 0.01],
                [587.33, 0.45, 0.055],
                [783.99, -0.32, 0.105],
                [1046.5, 0.32, 0.155],
                [1318.51, 0.0, 0.21],
            ];
            for (const [hz, pan, delay] of lattice) {
                addDampedPartial(left, right, length, hz, 2.8, g * 0.13, pan, delay, 0.01);
            }
            addFilteredNoiseBurst(left, right, length, 5400, 2100, 11.5, g * 0.24, 0.25, 7103, 0.04, 0.016);
            break;
        }
    }
}

function mixAndNormalize(
    bass: [Float32Array, Float32Array],
    body: [Float32Array, Float32Array],
    shimmer: [Float32Array, Float32Array],
    tail: [Float32Array, Float32Array],
    length: number,
    profile: EraModalProfile,
): StereoPcm {
    const [gBass, gBody, gShimmer, gTail] = profile.gains;
    for (const [pair, amount] of [
        [bass, 0.017 * profile.stereoWidth],
        [body, 0.024 * profile.stereoWidth],
        [shimmer, 0.049 * profile.stereoWidth],
        [tail, 0.017 * profile.stereoWidth],
    ] as const) {
        for (let i = 0; i < length; i++) {
            const side = (pair[0][i] - pair[1][i]) * amount;
            pair[0][i] += side;
            pair[1][i] -= side;
        }
    }

    const left = new Float32Array(length);
    const right = new Float32Array(length);
    const channels = [left, right] as const;
    const layers = [bass, body, shimmer, tail] as const;
    const releaseSamples = Math.min(3900, Math.round(length * 0.18));
    const slope = Math.exp(-profile.damping / SR);
    let peak = 0;

    const attackSamples = Math.round(0.045 * SR); // smooth 45 ms fade-in — no jump-scare transient
    for (let ch = 0; ch < 2; ch++) {
        const a = layers[0][ch];
        const b = layers[1][ch];
        const c = layers[2][ch];
        const d = layers[3][ch];
        let decay = 1;
        for (let i = 0; i < length; i++) {
            const attack = Math.min(1, i / attackSamples);
            const release = Math.min(1, (length - 1 - i) / releaseSamples);
            const time = i / SR;
            const sustain = Math.max(0, 1 - Math.abs(time - 0.845) / 0.38);
            const end = Math.min(1, Math.max(0, (time - 1.08) / 0.24));
            const fade = attack * attack * (3 - 2 * attack) * release * (0.98 + 0.17 * sustain - 0.38 * end);
            const v = (a[i] * gBass + 0.988 * b[i] * gBody + 0.902 * c[i] * gShimmer + d[i] * gTail) * fade * decay;
            channels[ch][i] = v;
            peak = Math.max(peak, Math.abs(v));
            decay *= slope;
        }
    }

    if (!profile.exactReference) {
        // Gentle non-startling physical accents (halved from 0.36–0.44)
        addEraAccent(left, right, length, { ...profile, accentGain: profile.accentGain * 0.48 });
        for (let i = 0; i < length; i++) {
            peak = Math.max(peak, Math.abs(left[i]), Math.abs(right[i]));
        }
        let sumSq = 0;
        for (let i = 0; i < length; i++) {
            sumSq += left[i] * left[i] + right[i] * right[i];
        }
        const rms = Math.sqrt(sumSq / (length * 2));
        const targetRms = 0.068;
        const scale = rms > 1e-5 ? Math.min(targetRms / rms, 0.52 / Math.max(peak, 1e-5)) : 1;
        for (let i = 0; i < length; i++) {
            left[i] *= scale;
            right[i] *= scale;
        }
    } else if (peak > 0.56) {
        const scale = 0.56 / peak;
        for (let i = 0; i < length; i++) {
            left[i] *= scale;
            right[i] *= scale;
        }
    }

    return { left, right, sampleRate: SR };
}

/** Deterministic pure-code stereo synthesis for `UiEraAdvance` (era 0..7). */
export function renderEraAdvancePcm(eraIndex: number, seed = 7241): StereoPcm {
    const profile = ERA_MODAL_PROFILES[clamp(Math.round(eraIndex), 0, ERA_MODAL_PROFILES.length - 1)];
    const length = Math.min(UMBRAL_LENGTH, Math.round(profile.durationSec * SR));
    const bass = stereo(length);
    const body = stereo(length);
    const shimmer = stereo(length);
    const tail = stereo(length);

    for (const m of UMBRAL_MODES as readonly ModalTuple[]) {
        const target = m[0] < 230 ? bass : m[0] < 1000 ? body : shimmer;
        resonate(target, length, warpFreq(m[0], profile), m[1] * profile.bodyDecay, m[2], m[3], m[4], m[5], false);
    }
    for (const b of UMBRAL_BLOOM as readonly ModalTuple[]) {
        resonate(tail, length, warpFreq(b[0], profile), b[1] / profile.tailDecay, b[2], b[3], b[4], b[5], true);
    }
    for (let i = 0; i < UMBRAL_GRAIN.length; i++) {
        const g: GrainTuple = UMBRAL_GRAIN[i];
        const target = g[0] < 230 ? tail : g[0] < 1000 ? body : shimmer;
        const hz = warpFreq(g[0], profile);
        const width = g[1] * (profile.exactReference ? 1 : profile.pitch * 0.5 + 0.5);
        texture(target, length, hz, width, g[2] * profile.bodyDecay, g[3], g[4], seed + Math.imul(i + 1, 0x9e3779b1));
    }

    return mixAndNormalize(bass, body, shimmer, tail, length, profile);
}

/**
 * Compact pure-code miniature for `UiEraPerk` (25 policies).
 * Inherits each era's physical voice, with a unique register and layer balance per policy.
 */
export function renderEraPerkPcm(eraIndex: number, policySlot: number, impact: boolean): StereoPcm {
    const profile = ERA_MODAL_PROFILES[clamp(Math.round(eraIndex), 0, ERA_MODAL_PROFILES.length - 1)];
    const dur = impact ? 0.42 : 0.24;
    const length = Math.round(dur * SR);
    const left = new Float32Array(length);
    const right = new Float32Array(length);
    const intervals = [1, 1.125, 1.25, 1.5, 1.667, 2.0];
    const ratio = intervals[((policySlot % intervals.length) + intervals.length) % intervals.length];
    const root = profile.perkBaseHz * (impact ? 1.0 : 1.12) * ratio * 0.85;
    const [bBias, mBias, sBias] = profile.perkBias;
    const stiff = 1 + profile.inharmonicity * 1.4;
    const pan = ((policySlot % 3) - 1) * 0.16;

    // Bass anchor + body + shimmer harmonic tuned cleanly to the era's material.
    addDampedPartial(left, right, length, root * 0.5, impact ? 6.5 : 12, 0.34 * bBias, pan * 0.4, 0, 0.002);
    addDampedPartial(left, right, length, root, impact ? 5.2 : 10, 0.42 * mBias, pan, 0, 0.002);
    addDampedPartial(left, right, length, root * 1.5 * stiff, impact ? 6.8 : 13, 0.26 * mBias, -pan * 0.7, 0.008, 0.002);
    addDampedPartial(left, right, length, root * 2.0 * stiff, impact ? 8.2 : 16, 0.18 * sBias, pan * 0.8, 0.014, 0.002);
    if (impact) {
        addDampedPartial(left, right, length, root * 3.0 * stiff, 11.5, 0.09 * sBias, -pan * 0.5, 0.022, 0.001);
    }

    // Dry material contact transient matching the era.
    const transHz =
        profile.id === 0
            ? 380
            : profile.id === 4
              ? 1850
              : profile.id === 7
                ? 4200
                : profile.id === 5
                  ? 1300
                  : 1050;
    addFilteredNoiseBurst(
        left,
        right,
        length,
        transHz * (0.9 + (policySlot % 4) * 0.1),
        transHz * 0.42,
        impact ? 24 : 38,
        impact ? 0.22 : 0.16,
        pan,
        8111 + profile.id * 97 + policySlot * 17,
        0,
        0.001,
    );

    const fadeOut = Math.round(0.03 * SR);
    let peak = 0;
    for (let i = 0; i < length; i++) {
        const tail = i > length - fadeOut ? (length - i) / fadeOut : 1;
        left[i] *= tail;
        right[i] *= tail;
        peak = Math.max(peak, Math.abs(left[i]), Math.abs(right[i]));
    }
    const targetPeak = impact ? 0.34 : 0.24;
    if (peak > 1e-5) {
        const scale = targetPeak / peak;
        for (let i = 0; i < length; i++) {
            left[i] *= scale;
            right[i] *= scale;
        }
    }
    return { left, right, sampleRate: SR };
}

const advanceCache = new WeakMap<AudioContext, Map<number, AudioBuffer>>();
const perkCache = new WeakMap<AudioContext, Map<string, AudioBuffer>>();

function toAudioBuffer(ctx: AudioContext, pcm: StereoPcm): AudioBuffer {
    const buffer = ctx.createBuffer(2, pcm.left.length, pcm.sampleRate);
    buffer.getChannelData(0).set(pcm.left);
    buffer.getChannelData(1).set(pcm.right);
    return buffer;
}

export function getEraAdvanceBuffer(ctx: AudioContext, eraIndex: number): AudioBuffer {
    const id = clamp(Math.round(eraIndex), 0, ERA_MODAL_PROFILES.length - 1);
    let map = advanceCache.get(ctx);
    if (!map) {
        map = new Map();
        advanceCache.set(ctx, map);
    }
    let buf = map.get(id);
    if (!buf) {
        buf = toAudioBuffer(ctx, renderEraAdvancePcm(id));
        map.set(id, buf);
    }
    return buf;
}

export function getEraPerkBuffer(ctx: AudioContext, eraIndex: number, policySlot: number, impact: boolean): AudioBuffer {
    const id = clamp(Math.round(eraIndex), 0, ERA_MODAL_PROFILES.length - 1);
    const key = `${id}:${policySlot}:${impact ? 1 : 0}`;
    let map = perkCache.get(ctx);
    if (!map) {
        map = new Map();
        perkCache.set(ctx, map);
    }
    let buf = map.get(key);
    if (!buf) {
        buf = toAudioBuffer(ctx, renderEraPerkPcm(id, policySlot, impact));
        map.set(key, buf);
    }
    return buf;
}

export function playStereoBuffer(v: VoiceRenderCtx, buffer: AudioBuffer, gain: number): void {
    const src = v.ctx.createBufferSource();
    src.buffer = buffer;
    const env = v.ctx.createGain();
    env.gain.setValueAtTime(gain, v.now);
    src.connect(env);
    env.connect(v.out);
    src.start(v.now);
    v.registerDuration(buffer.duration);
}
