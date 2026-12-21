import { clamp, type VoiceRenderCtx } from "./dsp.ts";
import { addDampedPartial, addFilteredNoiseBurst, playStereoBuffer, type StereoPcm } from "./umbral.ts";

const SR = 48000;
const TAU = Math.PI * 2;

function addPitchDrop(
    left: Float32Array,
    right: Float32Array,
    length: number,
    startHz: number,
    endHz: number,
    dropRate: number,
    decay: number,
    amp: number,
    overtoneRatio = 1.5,
    overtoneAmp = 0.16,
    delaySec = 0,
): void {
    const start = Math.round(delaySec * SR);
    if (start >= length) return;
    const end = Math.min(length, start + Math.ceil((8 * SR) / Math.max(0.8, decay)));
    const attSamples = Math.max(1, Math.round(0.004 * SR));
    let phase = 0;
    for (let i = start; i < end; i++) {
        const t = (i - start) / SR;
        const f = endHz + (startHz - endHz) * Math.exp(-t * dropRate);
        phase += (TAU * f) / SR;
        const att = i - start < attSamples ? (i - start) / attSamples : 1;
        const env = Math.exp(-t * decay) * att;
        const s =
            (Math.sin(phase) + overtoneAmp * Math.sin(phase * overtoneRatio) * Math.exp(-t * decay * 1.4)) *
            env *
            amp;
        left[i] += s;
        right[i] += s * 0.985;
    }
}

/** Gentle dry double-gust evoking departure/wings without reverb wash or hiss. */
function addDepartureBreath(
    left: Float32Array,
    right: Float32Array,
    length: number,
    delaySec: number,
    amp: number,
    seed: number,
): void {
    addFilteredNoiseBurst(left, right, length, 540, 260, 7.2, amp * 0.85, -0.34, seed, delaySec, 0.032);
    addFilteredNoiseBurst(left, right, length, 760, 320, 6.4, amp * 0.62, 0.28, seed + 17, delaySec + 0.11, 0.038);
}

function finalize(left: Float32Array, right: Float32Array, targetPeak: number): StereoPcm {
    const length = left.length;
    const fadeOut = Math.min(Math.round(0.08 * SR), Math.round(length * 0.18));
    let peak = 0;
    for (let i = 0; i < length; i++) {
        if (i >= length - fadeOut) {
            const tail = (length - 1 - i) / fadeOut;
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
    return { left, right, sampleRate: SR };
}

/**
 * Pure-code 48 kHz stereo synthesis for `Defeat` (#41).
 * Subtypes: 0 = Defeat, 1 = FFA Podium, 2 = FFA Ranked finish.
 */
export function renderDefeatPcm(subtypeRaw: number): StereoPcm {
    const mode = clamp(Math.round(subtypeRaw), 0, 2);
    const dur = mode === 0 ? 1.66 : mode === 1 ? 1.22 : 0.88;
    const length = Math.round(dur * SR);
    const left = new Float32Array(length);
    const right = new Float32Array(length);

    if (mode === 1) {
        // FFA Podium: dignified warm bronze chord (honorable finish, not goofy victory).
        addPitchDrop(left, right, length, 146.83, 73.42, 7, 2.8, 0.36, 2.0, 0.12);
        addDampedPartial(left, right, length, 220.0, 2.3, 0.24, -0.22, 0.0, 0.008); // A3
        addDampedPartial(left, right, length, 293.66, 2.6, 0.26, 0.18, 0.075, 0.008); // D4
        addDampedPartial(left, right, length, 369.99, 2.9, 0.18, -0.16, 0.155, 0.01); // F#4
        addDampedPartial(left, right, length, 440.0, 3.2, 0.14, 0.24, 0.22, 0.012); // A4
        addFilteredNoiseBurst(left, right, length, 1200, 520, 18, 0.12, 0, 6101, 0.01, 0.006);
        return finalize(left, right, 0.72);
    }

    if (mode === 2) {
        // FFA Ranked finish: calm two-step brass/wood seal closing the match.
        addPitchDrop(left, right, length, 130, 65.41, 10, 4.2, 0.34, 1.5, 0.1);
        addDampedPartial(left, right, length, 220.0, 4.2, 0.26, -0.16, 0.0, 0.004); // A3
        addDampedPartial(left, right, length, 146.83, 3.1, 0.28, 0.14, 0.115, 0.006); // D3
        addDampedPartial(left, right, length, 293.66, 5.4, 0.11, 0.2, 0.12, 0.004);
        addFilteredNoiseBurst(left, right, length, 640, 260, 24, 0.18, 0, 6203, 0.0, 0.003);
        addDepartureBreath(left, right, length, 0.09, 0.09, 6211);
        return finalize(left, right, 0.68);
    }

    // Mode 0: Defeat — deep bronze bell & sub descending cleanly D3 -> A2 -> D2.
    addPitchDrop(left, right, length, 94, 36.71, 6.8, 2.2, 0.56, 1.5, 0.12);
    addDampedPartial(left, right, length, 73.42, 1.45, 0.36, 0, 0.0, 0.012); // D2
    addDampedPartial(left, right, length, 146.83, 1.9, 0.26, -0.24, 0.0, 0.01); // D3
    addDampedPartial(left, right, length, 174.61, 2.4, 0.15, 0.22, 0.045, 0.016); // F3 restrained sorrow
    addDampedPartial(left, right, length, 110.0, 1.6, 0.3, 0.14, 0.22, 0.02); // A2
    addDampedPartial(left, right, length, 109.2, 1.8, 0.14, -0.18, 0.23, 0.02); // gentle warm beating
    addDampedPartial(left, right, length, 73.42, 1.25, 0.24, 0, 0.44, 0.036); // final low settle
    addFilteredNoiseBurst(left, right, length, 320, 170, 14, 0.22, -0.1, 6301, 0.0, 0.006);
    addDepartureBreath(left, right, length, 0.14, 0.16, 6317);
    return finalize(left, right, 0.8);
}

const defeatCache = new WeakMap<AudioContext, Map<number, AudioBuffer>>();
const victoryCache = new WeakMap<AudioContext, Map<number, AudioBuffer>>();

function toBuffer(ctx: AudioContext, pcm: StereoPcm): AudioBuffer {
    const buffer = ctx.createBuffer(2, pcm.left.length, pcm.sampleRate);
    buffer.getChannelData(0).set(pcm.left);
    buffer.getChannelData(1).set(pcm.right);
    return buffer;
}

/**
 * Pure-code 48 kHz stereo synthesis for `Victory` (#40), paired directly with `Defeat`.
 * Styles: 1 = Corona imperial, 2 = Crónica y bronce, 3 = Amanecer.
 */
export function renderVictoryPcm(styleRaw: number): StereoPcm {
    const style = clamp(Math.round(styleRaw), 1, 3);
    const dur = style === 1 ? 2.05 : style === 2 ? 1.92 : 2.15;
    const length = Math.round(dur * SR);
    const left = new Float32Array(length);
    const right = new Float32Array(length);

    if (style === 1) {
        // Corona imperial: monumental major mirror of Defeat (D2 -> A2 -> D3 -> F#3 -> A3 -> D4).
        addPitchDrop(left, right, length, 98, 73.42, 7.5, 2.0, 0.42, 1.5, 0.12);
        addDampedPartial(left, right, length, 73.42, 1.35, 0.34, 0, 0.0, 0.014); // D2
        addDampedPartial(left, right, length, 146.83, 1.75, 0.24, -0.22, 0.0, 0.012); // D3
        addDampedPartial(left, right, length, 220.0, 2.1, 0.2, 0.22, 0.055, 0.014); // A3
        addDampedPartial(left, right, length, 185.0, 1.95, 0.17, -0.16, 0.19, 0.018); // F#3 warm lift
        addDampedPartial(left, right, length, 293.66, 1.7, 0.26, 0.14, 0.26, 0.02); // D4
        addDampedPartial(left, right, length, 294.7, 1.9, 0.12, -0.18, 0.265, 0.02); // warm bronze chorus
        addDampedPartial(left, right, length, 369.99, 2.0, 0.16, -0.28, 0.44, 0.024); // F#4
        addDampedPartial(left, right, length, 440.0, 1.85, 0.2, 0.28, 0.48, 0.024); // A4
        addDampedPartial(left, right, length, 587.33, 2.4, 0.11, 0, 0.56, 0.03); // D5 crown
        addFilteredNoiseBurst(left, right, length, 420, 210, 12, 0.18, -0.08, 7103, 0.0, 0.008);
        addDepartureBreath(left, right, length, 0.22, 0.12, 7121);
        return finalize(left, right, 0.8);
    }

    if (style === 2) {
        // Crónica y bronce: stately two-pulse cadence answered by warm bronze fifths.
        addPitchDrop(left, right, length, 108, 73.42, 9.0, 3.0, 0.4, 1.5, 0.12, 0.0);
        addPitchDrop(left, right, length, 118, 73.42, 8.5, 2.1, 0.44, 1.5, 0.14, 0.24);
        addDampedPartial(left, right, length, 146.83, 2.6, 0.22, -0.2, 0.0, 0.006); // D3
        addDampedPartial(left, right, length, 220.0, 2.8, 0.2, 0.2, 0.11, 0.008); // A3
        addDampedPartial(left, right, length, 246.94, 2.5, 0.17, -0.18, 0.24, 0.012); // B3 (noble Dorian lift)
        addDampedPartial(left, right, length, 293.66, 1.85, 0.28, 0.12, 0.38, 0.016); // D4 resolve
        addDampedPartial(left, right, length, 369.99, 2.0, 0.16, -0.26, 0.42, 0.02); // F#4
        addDampedPartial(left, right, length, 440.0, 1.9, 0.18, 0.26, 0.46, 0.022); // A4
        addDampedPartial(left, right, length, 73.42, 1.5, 0.28, 0, 0.24, 0.018); // D2 anchor
        addFilteredNoiseBurst(left, right, length, 580, 240, 20, 0.18, -0.1, 7207, 0.0, 0.004);
        addFilteredNoiseBurst(left, right, length, 640, 260, 18, 0.19, 0.1, 7213, 0.24, 0.004);
        addDepartureBreath(left, right, length, 0.34, 0.11, 7229);
        return finalize(left, right, 0.78);
    }

    // Style 3: Amanecer — luminous peaceful wide-stereo bloom (zero casino sparkle).
    addDampedPartial(left, right, length, 73.42, 1.25, 0.32, 0, 0.0, 0.06); // D2 pedal
    addDampedPartial(left, right, length, 110.0, 1.4, 0.22, -0.18, 0.04, 0.065); // A2
    addDampedPartial(left, right, length, 109.3, 1.55, 0.12, 0.18, 0.05, 0.07); // gentle beating
    addDampedPartial(left, right, length, 293.66, 1.55, 0.22, -0.32, 0.12, 0.055); // D4
    addDampedPartial(left, right, length, 440.0, 1.7, 0.18, 0.32, 0.24, 0.055); // A4
    addDampedPartial(left, right, length, 587.33, 1.9, 0.14, -0.22, 0.38, 0.06); // D5
    addDampedPartial(left, right, length, 659.25, 2.2, 0.09, 0.26, 0.5, 0.065); // E5 warm add9
    addDampedPartial(left, right, length, 739.99, 2.35, 0.08, 0, 0.62, 0.07); // F#5 soft dawn
    addDepartureBreath(left, right, length, 0.08, 0.14, 7309);
    return finalize(left, right, 0.76);
}

export function playVictory(v: VoiceRenderCtx, style: number, gain = 0.92): void {
    const mode = clamp(Math.round(style), 1, 3);
    let map = victoryCache.get(v.ctx);
    if (!map) {
        map = new Map();
        victoryCache.set(v.ctx, map);
    }
    let buf = map.get(mode);
    if (!buf) {
        buf = toBuffer(v.ctx, renderVictoryPcm(mode));
        map.set(mode, buf);
    }
    playStereoBuffer(v, buf, gain);
}

export function playDefeat(v: VoiceRenderCtx, subtype: number, gain = 0.9): void {
    const mode = clamp(Math.round(subtype), 0, 2);
    let map = defeatCache.get(v.ctx);
    if (!map) {
        map = new Map();
        defeatCache.set(v.ctx, map);
    }
    let buf = map.get(mode);
    if (!buf) {
        buf = toBuffer(v.ctx, renderDefeatPcm(mode));
        map.set(mode, buf);
    }
    playStereoBuffer(v, buf, gain);
}
