import { clamp, type VoiceRenderCtx } from "./dsp.ts";
import { addDampedPartial, addFilteredNoiseBurst, playStereoBuffer, type StereoPcm } from "./umbral.ts";

export { addDampedPartial as addPartial, addFilteredNoiseBurst as addNoise, playStereoBuffer, type StereoPcm };

export const MODAL_SR = 48000;
const TAU = Math.PI * 2;

/**
 * Real AI-extracted modal coefficients from `01-Cobre-721.flac` (base note ≈ 391.11 Hz, G4).
 * Pure numeric data — zero PCM/WAV/base64. Provides a warm, non-drum resonant bronze/mallet
 * voice for AttackOrder, cascades, UI accents, and diplomacy.
 * Tuple: [hz, decayPerSec, cosAmp, sinAmp]
 */
const COBRE_MODES: readonly (readonly [number, number, number, number])[] = [
    [391.11, 2.7, 0.14727, 0.13214],
    [392.58, 190.0, -0.17861, -0.12543],
    [394.04, 1.3, -0.02256, 0.01],
    [1985.6, 30.0, 0.02693, 0.04241],
    [440.19, 1.3, -0.01472, -0.00164],
    [396.97, 1.3, -0.00379, -0.00793],
    [2025.88, 60.0, -0.02136, -0.02065],
    [375.73, 16.0, -0.00235, -0.0225],
    [524.41, 1.3, -0.00145, -0.00569],
    [388.18, 1.3, 0.00525, -0.00024],
    [1927.73, 110.0, -0.01543, -0.03807],
    [656.98, 60.0, -0.01087, 0.01937],
    [408.69, 4.5, -0.00322, 0.00409],
    [287.84, 190.0, 0.02709, 0.00384],
    [2000.24, 30.0, -0.00871, 0.01909],
    [553.71, 30.0, 0.00824, 0.0017],
    [1976.81, 16.0, 0.00891, 0.00349],
    [785.89, 60.0, 0.00992, -0.0005],
    [4280.27, 110.0, -0.00699, 0.01212],
    [493.65, 60.0, 0.00759, 0.00561],
    [2360.6, 190.0, 0.01168, 0.01271],
    [262.94, 2.7, 0.00172, 0.00063],
    [2645.51, 190.0, 0.00723, -0.01164],
    [1173.34, 60.0, 0.00663, 0.00139],
    [1760.01, 110.0, -0.0098, 0.00042],
    [4412.11, 110.0, 0.00807, -0.00385],
];

const COBRE_NOISE: readonly (readonly [number, number, number, number])[] = [
    [99, 125, 4.24, 0.001567],
    [262, 200, 3.62, 0.003346],
    [523, 340, 3.39, 0.003733],
    [1004, 680, 6.36, 0.002579],
    [1944, 1300, 9.04, 0.005248],
    [3818, 2700, 28.43, 0.005834],
];

export function createStereo(durationSec: number): { left: Float32Array; right: Float32Array; length: number } {
    const length = Math.max(128, Math.round(durationSec * MODAL_SR));
    return { left: new Float32Array(length), right: new Float32Array(length), length };
}

/**
 * Renders a real soft-mallet bronze/vibraphone note from extracted `01-Cobre-721.flac` modes.
 * Zero snare/tarola pitch-drop; naturally warm, musical, and fatigue-free on repeats.
 */
export function addCobre(
    left: Float32Array,
    right: Float32Array,
    length: number,
    rate: number,
    decayMul: number,
    amp: number,
    pan: number,
    delaySec = 0,
    noiseScale = 0.6,
    warmthCutoff = 1.0,
): void {
    const start = Math.round(delaySec * MODAL_SR);
    if (start >= length) return;
    const gL = amp * Math.cos(((clamp(pan, -1, 1) + 1) * Math.PI) / 4);
    const gR = amp * Math.sin(((clamp(pan, -1, 1) + 1) * Math.PI) / 4);
    const attSamples = Math.max(1, Math.round(0.0028 * MODAL_SR));
    for (let m = 0; m < COBRE_MODES.length; m++) {
        const [baseHz, baseDecay, c, s] = COBRE_MODES[m];
        const hz = baseHz * rate;
        if (hz <= 20 || hz >= MODAL_SR * 0.44) continue;
        // `warmthCutoff` gently scales upper partials (> 900 Hz) to shape material weight without harshness.
        const hiAtten = baseHz > 900 ? warmthCutoff : 1.0;
        if (hiAtten <= 0.01) continue;
        const decay = Math.max(0.8, baseDecay * decayMul);
        const end = Math.min(length, start + Math.ceil((8 * MODAL_SR) / decay));
        const w = (TAU * hz) / MODAL_SR;
        const r = Math.exp(-decay / MODAL_SR);
        const u = r * Math.cos(w);
        const v = r * Math.sin(w);
        let x = 1;
        let y = 0;
        const ca = c * hiAtten;
        const sa = s * hiAtten;
        for (let i = start; i < end; i++) {
            const local = i - start;
            const att = local < attSamples ? local / attSamples : 1;
            const val = (x * ca + y * sa) * att;
            left[i] += val * gL;
            right[i] += val * gR;
            const next = x * u - y * v;
            y = x * v + y * u;
            x = next;
        }
    }
    if (noiseScale > 0.01) {
        for (let n = 0; n < COBRE_NOISE.length; n++) {
            const [hz, width, decay, level] = COBRE_NOISE[n];
            const scaledHz = hz * Math.max(0.55, Math.min(1.6, rate));
            if (scaledHz >= MODAL_SR * 0.42) continue;
            addFilteredNoiseBurst(
                left,
                right,
                length,
                scaledHz,
                width * 0.85,
                decay * decayMul,
                level * amp * 4.5 * noiseScale * (hz > 1500 ? warmthCutoff : 1),
                pan,
                5101 + n * 73 + Math.round(rate * 100),
                delaySec,
                0.002,
            );
        }
    }
}

/** Pitch-dropping sub body — reserved for heavy impacts, cannons, nukes, and ship hulls (NOT AttackOrder). */
export function addSubDrop(
    left: Float32Array,
    right: Float32Array,
    length: number,
    startHz: number,
    endHz: number,
    dropRate: number,
    decay: number,
    amp: number,
    overtoneRatio = 1.5,
    overtoneAmp = 0.14,
    delaySec = 0,
    pan = 0,
): void {
    const start = Math.round(delaySec * MODAL_SR);
    if (start >= length) return;
    const end = Math.min(length, start + Math.ceil((8 * MODAL_SR) / Math.max(0.6, decay)));
    const attSamples = Math.max(1, Math.round(0.004 * MODAL_SR));
    const gL = amp * Math.cos(((clamp(pan, -1, 1) + 1) * Math.PI) / 4);
    const gR = amp * Math.sin(((clamp(pan, -1, 1) + 1) * Math.PI) / 4);
    let phase = 0;
    for (let i = start; i < end; i++) {
        const t = (i - start) / MODAL_SR;
        const f = endHz + (startHz - endHz) * Math.exp(-t * dropRate);
        phase += (TAU * f) / MODAL_SR;
        const att = i - start < attSamples ? (i - start) / attSamples : 1;
        const env = Math.exp(-t * decay) * att;
        const s =
            (Math.sin(phase) + overtoneAmp * Math.sin(phase * overtoneRatio) * Math.exp(-t * decay * 1.4)) * env;
        left[i] += s * gL;
        right[i] += s * gR;
    }
}

/** Smooth broadband filtered noise sweep (ocean wash, steam, leaves, reentry air). */
export function addNoiseSweep(
    left: Float32Array,
    right: Float32Array,
    length: number,
    startHz: number,
    endHz: number,
    q: number,
    durationSec: number,
    amp: number,
    panStart: number,
    panEnd: number,
    seed: number,
    delaySec = 0,
    attackFrac = 0.18,
): void {
    const start = Math.round(delaySec * MODAL_SR);
    const span = Math.min(length - start, Math.round(durationSec * MODAL_SR));
    if (span <= 8) return;
    let b1 = 0;
    let b2 = 0;
    let l1 = 0;
    let l2 = 0;
    let rng = seed | 1;
    let g = 0;
    let p = 0;
    let r = 0;
    for (let k = 0; k < span; k++) {
        const u = k / span;
        if (k % 32 === 0) {
            const hz = clamp(startHz * (endHz / Math.max(20, startHz)) ** u, 40, MODAL_SR * 0.42);
            const w = (TAU * hz) / MODAL_SR;
            const alpha = Math.sin(w) / (2 * Math.max(0.35, q));
            g = alpha / (1 + alpha);
            p = (2 * Math.cos(w)) / (1 + alpha);
            r = (alpha - 1) / (alpha + 1);
        }
        rng ^= rng << 13;
        rng ^= rng >>> 17;
        rng ^= rng << 5;
        const n = rng / 2147483648;
        const bp = g * (n - b2) + p * b1 + r * b2;
        b2 = b1;
        b1 = n;
        const out = bp + 0.0 * l1;
        l2 = l1;
        l1 = out;
        void l2;
        const env =
            u < attackFrac
                ? Math.sin((u / Math.max(0.01, attackFrac)) * (Math.PI / 2))
                : Math.cos(((u - attackFrac) / Math.max(0.01, 1 - attackFrac)) * (Math.PI / 2));
        const pan = clamp(panStart + (panEnd - panStart) * u, -0.95, 0.95);
        const s = out * env * amp;
        left[start + k] += s * Math.cos(((pan + 1) * Math.PI) / 4);
        right[start + k] += s * Math.sin(((pan + 1) * Math.PI) / 4);
    }
}

export function finalizePcm(left: Float32Array, right: Float32Array, targetPeak: number, fadeSec = 0.04): StereoPcm {
    const length = left.length;
    const fadeOut = Math.min(Math.round(fadeSec * MODAL_SR), Math.round(length * 0.25));
    let peak = 0;
    for (let i = 0; i < length; i++) {
        if (i >= length - fadeOut) {
            const tail = (length - 1 - i) / Math.max(1, fadeOut);
            const smooth = tail * tail;
            left[i] *= smooth;
            right[i] *= smooth;
        }
        peak = Math.max(peak, Math.abs(left[i]), Math.abs(right[i]));
    }
    if (peak > 1e-5) {
        const scale = targetPeak / peak;
        for (let i = 0; i < length; i++) {
            left[i] *= scale;
            right[i] *= scale;
        }
    }
    return { left, right, sampleRate: MODAL_SR };
}

export function createPcmPlayer(render: (key: string) => StereoPcm) {
    const cache = new WeakMap<AudioContext, Map<string, AudioBuffer>>();
    return (v: VoiceRenderCtx, key: string, gain: number): void => {
        if (gain <= 0.001) return;
        let map = cache.get(v.ctx);
        if (!map) {
            map = new Map();
            cache.set(v.ctx, map);
        }
        let buf = map.get(key);
        if (!buf) {
            const pcm = render(key);
            buf = v.ctx.createBuffer(2, pcm.left.length, pcm.sampleRate);
            buf.getChannelData(0).set(pcm.left);
            buf.getChannelData(1).set(pcm.right);
            map.set(key, buf);
        }
        playStereoBuffer(v, buf, gain);
    };
}

/**
 * Unpitched physical foley primitive — soft felt/wood/stone/paper tap.
 * Rapidly damped (< 60 ms) so the ear feels material texture instead of a musical note.
 */
export function addFoleyTap(
    left: Float32Array,
    right: Float32Array,
    length: number,
    centerHz: number,
    hardness: number, // 0 = soft felt/clay, 1 = crisp stone/wood
    amp: number,
    pan: number,
    delaySec = 0,
    seed = 1013,
): void {
    const start = Math.round(delaySec * MODAL_SR);
    const durSec = 0.022 + (1 - hardness) * 0.036; // 22..58 ms
    const span = Math.min(length - start, Math.round(durSec * MODAL_SR));
    if (span <= 8) return;
    const gL = amp * Math.cos(((clamp(pan, -1, 1) + 1) * Math.PI) / 4);
    const gR = amp * Math.sin(((clamp(pan, -1, 1) + 1) * Math.PI) / 4);
    const att = Math.max(1, Math.round((0.0012 + (1 - hardness) * 0.004) * MODAL_SR));
    const decay = 95 + hardness * 95;
    let phase = 0;
    for (let i = 0; i < span; i++) {
        const t = i / MODAL_SR;
        // Brief unpitched body impulse (dies before a musical pitch forms).
        const f = centerHz * (0.58 + 0.62 * Math.exp(-t * 140));
        phase += (TAU * f) / MODAL_SR;
        const env = (i < att ? i / att : 1) * Math.exp(-t * decay);
        const s = Math.sin(phase) * env;
        left[start + i] += s * gL;
        right[start + i] += s * gR;
    }
    // Tiny matched material-grain contact (short low-Q burst, no hiss sweep).
    addFilteredNoiseBurst(
        left,
        right,
        length,
        clamp(centerHz * (1.8 + hardness * 1.4), 180, 2600),
        160 + hardness * 260,
        130 + hardness * 80,
        amp * (0.14 + hardness * 0.16),
        pan,
        seed,
        delaySec,
        0.0015,
    );
}
