/**
 * Sample-Accurate Physical Modeling & Studio IR Bank (`synth_bank.ts`).
 *
 * WHY THIS EXISTS (Avoiding the "NES Oscillator" Trap)
 * ====================================================
 * Raw Web Audio oscillators (`sine`, `triangle`, `sawtooth`) lack the microscopic
 * physical transients, inharmonic material modes, acoustic waveguide damping, and
 * stereo reverberant spaces that make AAA games (Supercell, Lilith Games, luxury
 * casino UX) feel tactile, organic, and expensive.
 *
 * Instead of shipping megabytes of `.wav` files, this module synthesizes a compact
 * library of sample-accurate PCM `AudioBuffer`s and Fourier `PeriodicWave`s ONCE
 * when the `AudioContext` boots (~20–35 ms total via recursive phasor math, ~2.8 MB RAM):
 *
 *   1. Tactile Foley Micro-Buffers (pitch-shiftable at runtime via `playbackRate`):
 *        - `woodThock[3]`   Carved rosewood / oak / marimba mallet strikes (UI clicks, ports, military_camps)
 *        - `stoneClick[2]`  Polished marble / granite latches (confirm buttons, towers, masonry)
 *        - `brassLatch[2]`  Multi-bounce machined brass switches (radials, SAM, silo arming)
 *        - `goldCoin[3]`    Measured metal-disc eigenmodes with beating doublets + tumble bounce
 *        - `celestaBell`    Felt-hammer glassy celesta/vibraphone tuned to C5 (523.25 Hz)
 *        - `harpPluck`      Karplus-Strong physical waveguide plucked harp tuned to D4 (293.66 Hz)
 *        - `taikoDrum[2]`   Nonlinear tension-dropped war drum + Bessel membrane modes
 *        - `steelClash[2]`  11-mode inharmonic forged steel blade & armor impacts
 *
 *   2. True Stereo Procedural Textures:
 *        - `pinkNoise` / `brownNoise` (decorrelated stereo loops, DC-blocked)
 *        - `explosionCrackle`         (impulsive gunpowder/fireball crackle + sub-roar)
 *        - `waterSplash`              (54 Minnaert rising-pitch liquid bubbles + stereo surf spray)
 *        - `parchmentWhoosh`          (silky air & fluttering cloth/card turbulence)
 *
 *   3. Dual Stereo Convolution Spaces:
 *        - `arenaIR`       (0.85 s outdoor/stone fortress early reflections + warm valley tail)
 *        - `casinoHallIR`  (1.65 s golden shimmer hall with 14 ms pre-delay + airy top sheen)
 *
 *   4. Acoustic Fourier `PeriodicWave`s & Analog Shaping Curves:
 *        - `brassWave`, `choirWave`, `marimbaWave`
 *        - `warmTubeCurve` (asymmetric even+odd tube warmth), `softLimiterCurve`
 */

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

/** Reference tuning pitches for pre-baked pitched physical instruments. */
export const CELESTA_REF_HZ = 523.2511; // C5
export const HARP_REF_HZ = 293.6648; // D4
export const GOLD_COIN_REF_HZ = 1760.0; // A6
export const LUTE_REF_HZ = 293.6648; // D4
export const BRONZE_BELL_REF_HZ = 293.6648; // D4
export const TIMPANI_REF_HZ = 146.8324; // D3

// ── Fast Phasor & PCM Post-Processing Utilities ──────────────────────────────

/**
 * Adds a damped sinusoidal partial (`amp * sin(2πft + phase0) * exp(-t/tau)`)
 * into `out[startIdx..]` using a 2-multiply complex phasor rotation — ~10x faster
 * than calling `Math.sin` + `Math.exp` per sample, with identical precision.
 */
function addDampedPartial(
    out: Float32Array,
    sr: number,
    freqHz: number,
    amp: number,
    tauSec: number,
    startIdx = 0,
    phase0 = 0,
    attackSamples = 0,
): void {
    if (freqHz >= sr * 0.46 || startIdx >= out.length || amp === 0) return;
    const w = (2 * Math.PI * freqHz) / sr;
    const decay = Math.exp(-1 / Math.max(1, tauSec * sr));
    const dr = Math.cos(w) * decay;
    const di = Math.sin(w) * decay;

    let re = Math.cos(phase0) * amp;
    let im = Math.sin(phase0) * amp;
    // Stop early once amplitude falls below -96 dB (~1.5e-5)
    const minAmp = Math.abs(amp) * 1.5e-5;
    const n = out.length;

    for (let i = startIdx; i < n; i++) {
        let sample = im;
        const k = i - startIdx;
        if (attackSamples > 0 && k < attackSamples) {
            sample *= k / attackSamples;
        }
        out[i] += sample;

        const nextRe = re * dr - im * di;
        const nextIm = re * di + im * dr;
        re = nextRe;
        im = nextIm;
        if (k > 64 && re * re + im * im < minAmp * minAmp) break;
    }
}

/** Removes DC drift with a crisp 1-pole high-pass (~18 Hz) and peak-normalizes. */
function cleanAndNormalize(buf: Float32Array, targetPeak = 0.92, fadeOutSamples = 160): Float32Array {
    const n = buf.length;
    if (n === 0) return buf;

    let prevX = 0;
    let prevY = 0;
    let maxAbs = 0;
    for (let i = 0; i < n; i++) {
        const x = buf[i];
        const y = x - prevX + 0.996 * prevY;
        prevX = x;
        prevY = y;
        buf[i] = y;
        const a = Math.abs(y);
        if (a > maxAbs) maxAbs = a;
    }

    const fade = Math.min(fadeOutSamples, Math.floor(n * 0.2));
    if (fade > 1) {
        const start = n - fade;
        for (let i = 0; i < fade; i++) {
            const w = 0.5 * (1 + Math.cos((Math.PI * i) / (fade - 1)));
            buf[start + i] *= w;
        }
    }

    if (maxAbs > 1e-6) {
        const scale = targetPeak / maxAbs;
        for (let i = 0; i < n; i++) {
            buf[i] *= scale;
        }
    }
    return buf;
}

/** Smooth 16-sample raised-cosine fade-in so transient starts always cross zero cleanly. */
function applyMicroFadeIn(buf: Float32Array, samples = 16): Float32Array {
    const n = Math.min(samples, buf.length);
    if (n < 2) return buf;
    for (let i = 0; i < n; i++) {
        buf[i] *= 0.5 * (1 - Math.cos((Math.PI * i) / (n - 1)));
    }
    return buf;
}

/**
 * Folds the trailing `fadeSamples` into the opening with equal-power cosine weights
 * so `buf[L - 1]` connects seamlessly to original sample `L` at wraparound (zero click).
 */
function makeSeamlessLoop(buf: Float32Array, fadeSamples = 512): Float32Array {
    const fade = Math.min(fadeSamples, Math.floor(buf.length / 4));
    if (fade < 2) return buf;
    const L = buf.length - fade;
    for (let i = 0; i < fade; i++) {
        const t = i / (fade - 1);
        const wIn = Math.sin(t * Math.PI * 0.5);
        const wOut = Math.cos(t * Math.PI * 0.5);
        buf[i] = buf[i] * wIn + buf[L + i] * wOut;
    }
    return buf.slice(0, L);
}

function normalizeStereo(
    left: Float32Array,
    right: Float32Array,
    targetPeak = 0.9,
): [Float32Array, Float32Array] {
    let maxAbs = 0;
    for (let i = 0; i < left.length; i++) {
        const al = Math.abs(left[i]);
        const ar = Math.abs(right[i]);
        if (al > maxAbs) maxAbs = al;
        if (ar > maxAbs) maxAbs = ar;
    }
    if (maxAbs > 1e-6) {
        const s = targetPeak / maxAbs;
        for (let i = 0; i < left.length; i++) {
            left[i] *= s;
            right[i] *= s;
        }
    }
    return [left, right];
}

// ── Pure PCM Physical-Modeling & Foley Generators ────────────────────────────

/** Carved rosewood / oak / marimba mallet impact (`variant`: 0=rosewood, 1=heavy oak, 2=crisp marimba). */
export function genWoodThock(sr: number, variant: 0 | 1 | 2): Float32Array {
    const dur = variant === 1 ? 0.115 : variant === 2 ? 0.085 : 0.095;
    const len = Math.floor(sr * dur);
    const out = new Float32Array(len);
    const rng = createRng(0x776f6f64 + variant * 1337);

    const bases = [235, 178, 330];
    const base = bases[variant];

    // Layer 1: Warm fundamental wood cavity resonance with smooth mallet pitch-drop
    const bodyDecay = Math.exp(-1 / (0.028 * sr));
    const snapDecay = Math.exp(-1 / (0.0032 * sr));
    const atkSamples = Math.floor(sr * 0.0014);
    let bodyEnv = 1.0;
    let snap = 0.28;
    let ph0 = 0;
    let grainLP = 0;
    const malletLen = Math.floor(sr * 0.0036);

    for (let i = 0; i < len; i++) {
        ph0 += (2 * Math.PI * base * (1 + snap)) / sr;
        const atk = i < atkSamples ? i / atkSamples : 1;
        let sample = Math.sin(ph0) * bodyEnv * atk;
        bodyEnv *= bodyDecay;
        snap *= snapDecay;

        if (i < malletLen) {
            const malletEnv = Math.sin((Math.PI * i) / malletLen);
            grainLP += 0.22 * ((rng() * 2 - 1) - grainLP);
            sample += (malletEnv * 0.36 + grainLP * malletEnv * 0.45) * 0.68;
        }
        out[i] = sample;
    }

    // Layer 2: Fast-damped hardwood overtones (warm woody knock, zero tinny ring)
    addDampedPartial(out, sr, base * 2.52, 0.28, 0.011, 0, 0, atkSamples);
    addDampedPartial(out, sr, base * 4.4, 0.09, 0.004, 0, 0, atkSamples);

    for (let i = 0; i < len; i++) {
        out[i] = Math.tanh(out[i] * 1.05);
    }
    return cleanAndNormalize(out, 0.9, Math.floor(sr * 0.01));
}

/** Polished marble / jade tactile click with soft cushioned micro-settle. */
export function genStoneClick(sr: number, variant: 0 | 1): Float32Array {
    const dur = variant === 1 ? 0.12 : 0.095;
    const len = Math.floor(sr * dur);
    const out = new Float32Array(len);
    const rng = createRng(0x53544f4e + variant * 911);

    // Grounded low-mid stone body dominates; upper modes damp out within 5-8 ms
    const atkSamp = Math.floor(sr * 0.0012);
    const modes =
        variant === 0 ? [240, 620, 1380, 2650] : [175, 460, 1040, 2120];
    const amps = [0.95, 0.52, 0.28, 0.12];
    const decays = [0.022, 0.011, 0.0055, 0.0028];
    const reboundIdx = Math.floor(sr * (variant === 1 ? 0.014 : 0.0105));

    for (let m = 0; m < modes.length; m++) {
        addDampedPartial(out, sr, modes[m], amps[m], decays[m], 0, 0, atkSamp);
        if (m < 2) {
            addDampedPartial(out, sr, modes[m] * 0.94, amps[m] * 0.18, decays[m] * 0.7, reboundIdx, 0, atkSamp);
        }
    }

    // Band-limited marble contact tap (smoothed, no raw white-noise fizz)
    const gritLen = Math.floor(sr * 0.003);
    let gritLP = 0;
    for (let i = 0; i < gritLen; i++) {
        const win = Math.sin((Math.PI * i) / gritLen);
        gritLP += 0.25 * ((rng() * 2 - 1) - gritLP);
        out[i] += gritLP * win * 0.42;
    }
    for (let i = 0; i < len; i++) {
        out[i] = Math.tanh(out[i] * 1.02);
    }
    return cleanAndNormalize(out, 0.9, Math.floor(sr * 0.01));
}

/** Precision damped watchmaker brass detent (`variant`: 0=tight silky tick, 1=solid bolt seat). */
export function genBrassLatch(sr: number, variant: 0 | 1): Float32Array {
    const dur = variant === 1 ? 0.095 : 0.072;
    const len = Math.floor(sr * dur);
    const out = new Float32Array(len);
    const rng = createRng(0x4c415443 + variant * 409);

    const bounces =
        variant === 0
            ? [
                  { at: 0.0, amp: 1.0, pitch: 1.0 },
                  { at: 0.0085, amp: 0.34, pitch: 1.12 },
              ]
            : [
                  { at: 0.0, amp: 0.88, pitch: 0.88 },
                  { at: 0.0115, amp: 0.56, pitch: 0.78 },
              ];
    const atkSamp = Math.floor(sr * 0.0009);
    const modes = [260, 880, 1980, 3650];
    const modeAmps = [0.78, 0.48, 0.3, 0.14];
    const modeDecays = [0.016, 0.009, 0.005, 0.0025];
    const sparkLen = Math.floor(sr * 0.0018);

    for (const b of bounces) {
        const idx = Math.floor(b.at * sr);
        let lp = 0;
        for (let k = 0; k < sparkLen && idx + k < len; k++) {
            const win = Math.sin((Math.PI * k) / sparkLen);
            lp += 0.3 * ((rng() * 2 - 1) - lp);
            out[idx + k] += lp * win * b.amp * 0.36;
        }
        for (let m = 0; m < modes.length; m++) {
            addDampedPartial(out, sr, modes[m] * b.pitch, modeAmps[m] * b.amp, modeDecays[m], idx, 0, atkSamp);
        }
    }
    for (let i = 0; i < len; i++) {
        out[i] = Math.tanh(out[i] * 1.02);
    }
    return cleanAndNormalize(out, 0.88, Math.floor(sr * 0.008));
}

/**
 * Musical Gold Sovereign Resonator tuned cleanly to `D Major9` (`0` = A6 `1760 Hz`, `1` = D7 `2349.32 Hz`, `2` = F#7 `2959.96 Hz`).
 * Pure harmonic overtones with delicate unison beatings — bright & expensive, never out of tune.
 */
export function genGoldCoin(sr: number, variant: 0 | 1 | 2): Float32Array {
    const dur = 0.42;
    const len = Math.floor(sr * dur);
    const out = new Float32Array(len);
    const rng = createRng(0x474f4c44 + variant * 773);

    const f0 = variant === 0 ? GOLD_COIN_REF_HZ : variant === 1 ? 2349.32 : 2959.96;
    const ratios = [1.0, 1.5, 2.0, 3.0];
    const amps = [1.0, 0.36, 0.3, 0.12];
    const decays = [0.22, 0.14, 0.09, 0.055];
    const beatHz = [2.2, 0, 3.2, 0];
    const atkSamp = Math.floor(sr * 0.0016);

    const clinkLen = Math.floor(sr * 0.0028);
    let clinkLP = 0;
    for (let i = 0; i < clinkLen; i++) {
        const win = Math.sin((Math.PI * i) / clinkLen);
        clinkLP += 0.28 * ((rng() * 2 - 1) - clinkLP);
        out[i] += clinkLP * win * 0.34;
    }

    for (let m = 0; m < ratios.length; m++) {
        const f = f0 * ratios[m];
        if (beatHz[m] > 0) {
            addDampedPartial(out, sr, f, amps[m] * 0.64, decays[m], 0, 0, atkSamp);
            addDampedPartial(out, sr, f + beatHz[m], amps[m] * 0.36, decays[m], 0, 0.7, atkSamp);
        } else {
            addDampedPartial(out, sr, f, amps[m], decays[m], 0, 0, atkSamp);
        }
    }

    if (variant === 2) {
        const rebounds = [
            { at: 0.022, scale: 0.46, pitch: 1.0 },
            { at: 0.04, scale: 0.28, pitch: 1.1892 }, // F#7 -> A7 pure minor third up
        ];
        for (const rb of rebounds) {
            const idx = Math.floor(rb.at * sr);
            for (let m = 0; m < 3; m++) {
                addDampedPartial(
                    out,
                    sr,
                    f0 * rb.pitch * ratios[m],
                    amps[m] * rb.scale,
                    decays[m] * 0.82,
                    idx,
                    0,
                    atkSamp,
                );
            }
        }
    }
    return cleanAndNormalize(out, 0.88, Math.floor(sr * 0.025));
}

/**
 * Silky Felt-Hammer Celesta / Vibraphone Chime tuned to C5 (523.25 Hz).
 * Soft wool-mallet onset + singing fundamental + lush harmonic overtones (zero metallic ping).
 */
export function genCelestaBell(sr: number): Float32Array {
    const dur = 0.94;
    const len = Math.floor(sr * dur);
    const out = new Float32Array(len);
    const rng = createRng(0x43454c45);

    const f0 = CELESTA_REF_HZ;
    const atkSamp = Math.floor(sr * 0.0038);
    const partials = [
        { r: 1.0, a: 1.0, d: 0.56, beat: 1.9 },
        { r: 2.0, a: 0.36, d: 0.32, beat: 2.8 },
        { r: 3.0, a: 0.14, d: 0.16, beat: 0 },
        { r: 4.0, a: 0.075, d: 0.09, beat: 3.8 },
        { r: 5.02, a: 0.028, d: 0.045, beat: 0 },
    ];

    for (const p of partials) {
        const f = f0 * p.r;
        if (p.beat > 0) {
            addDampedPartial(out, sr, f, p.a * 0.72, p.d, 0, 0, atkSamp);
            addDampedPartial(out, sr, f + p.beat, p.a * 0.28, p.d, 0, 1.1, atkSamp);
        } else {
            addDampedPartial(out, sr, f, p.a, p.d, 0, 0, atkSamp);
        }
    }

    // Soft wool-felt mallet cushion (warm low-mid breath, zero high-frequency ping)
    const feltLen = Math.floor(sr * 0.0065);
    let feltLP = 0;
    for (let i = 0; i < feltLen; i++) {
        const feltEnv = Math.sin((Math.PI * i) / feltLen);
        feltLP += 0.08 * ((rng() * 2 - 1) - feltLP);
        out[i] += feltLP * feltEnv * 0.55;
    }

    for (let i = 0; i < len; i++) {
        out[i] = Math.tanh(out[i] * 0.8);
    }
    return cleanAndNormalize(out, 0.88, Math.floor(sr * 0.045));
}

/**
 * Karplus-Strong Physical Waveguide Plucked Harp String tuned to D4 (293.66 Hz).
 * Real acoustic string physics: finger-pluck comb excitation -> fractional delay loop
 * with natural high-frequency damping -> warm spruce soundboard body resonance.
 */
export function genHarpPluck(sr: number): Float32Array {
    const dur = 1.22;
    const len = Math.floor(sr * dur);
    const out = new Float32Array(len);
    const rng = createRng(0x48415250);

    const exactDelay = sr / HARP_REF_HZ - 0.5;
    const nInt = Math.floor(exactDelay);
    const frac = exactDelay - nInt;
    const ringLen = nInt + 2;
    const ring = new Float32Array(ringLen);

    const rawExc = new Float32Array(ringLen);
    let lp = 0;
    for (let i = 0; i < ringLen; i++) {
        lp += 0.36 * ((rng() * 2 - 1) - lp);
        rawExc[i] = lp;
    }
    const pluckOffset = Math.max(2, Math.floor(nInt * 0.21));
    for (let i = 0; i < ringLen; i++) {
        const comb = rawExc[i] - 0.65 * rawExc[(i - pluckOffset + ringLen) % ringLen];
        ring[i] = comb * 0.72 + Math.sin((2 * Math.PI * i) / nInt) * 0.38;
    }

    let writeIdx = 0;
    let prevOut = 0;
    let bodyY1 = 0;
    let bodyY2 = 0;
    const w0 = (2 * Math.PI * 340) / sr;
    const rBody = 0.965;
    const a1 = -2 * rBody * Math.cos(w0);
    const a2 = rBody * rBody;

    for (let i = 0; i < len; i++) {
        const r0 = (writeIdx - nInt + ringLen) % ringLen;
        const r1 = (r0 - 1 + ringLen) % ringLen;
        const delayed = ring[r0] * (1 - frac) + ring[r1] * frac;

        const filtered = 0.9972 * (0.54 * delayed + 0.46 * prevOut);
        prevOut = delayed;
        ring[writeIdx] = filtered;
        writeIdx = (writeIdx + 1) % ringLen;

        const body = filtered * 0.08 - a1 * bodyY1 - a2 * bodyY2;
        bodyY2 = bodyY1;
        bodyY1 = body;

        const atk = i < 90 ? i / 90 : 1;
        out[i] = (filtered * 0.88 + body * 0.22) * atk;
    }
    return cleanAndNormalize(out, 0.9, Math.floor(sr * 0.06));
}

/**
 * Physical Waveguide Wooden Lute / Oud Plucked String tuned to D4 (293.66 Hz).
 * Combines bridge-position comb pluck, warm gut/nylon loop damping, and dual
 * pear-wood soundboard resonances (210 Hz belly + 480 Hz air cavity) for AoE/Civ lutes.
 */
export function genLutePluck(sr: number): Float32Array {
    const dur = 0.95;
    const len = Math.floor(sr * dur);
    const out = new Float32Array(len);
    const rng = createRng(0x4c555445);

    const exactDelay = sr / LUTE_REF_HZ - 0.36;
    const nInt = Math.floor(exactDelay);
    const frac = exactDelay - nInt;
    const ringLen = nInt + 2;
    const ring = new Float32Array(ringLen);

    const rawExc = new Float32Array(ringLen);
    let lp = 0;
    for (let i = 0; i < ringLen; i++) {
        lp += 0.24 * ((rng() * 2 - 1) - lp);
        rawExc[i] = lp;
    }
    const bridgeOffset = Math.max(2, Math.floor(nInt * 0.14));
    for (let i = 0; i < ringLen; i++) {
        const comb = rawExc[i] - 0.52 * rawExc[(i - bridgeOffset + ringLen) % ringLen];
        ring[i] = comb * 0.62 + Math.sin((2 * Math.PI * i) / nInt) * 0.44;
    }

    let writeIdx = 0;
    let prevOut = 0;
    // Soundboard resonant pair: 210 Hz belly + 480 Hz soundhole
    const w1 = (2 * Math.PI * 210) / sr;
    const r1 = 0.962;
    const a11 = -2 * r1 * Math.cos(w1);
    const a12 = r1 * r1;
    let y1a = 0,
        y1b = 0;

    const w2 = (2 * Math.PI * 480) / sr;
    const r2 = 0.954;
    const a21 = -2 * r2 * Math.cos(w2);
    const a22 = r2 * r2;
    let y2a = 0,
        y2b = 0;

    for (let i = 0; i < len; i++) {
        const r0 = (writeIdx - nInt + ringLen) % ringLen;
        const r1idx = (r0 - 1 + ringLen) % ringLen;
        const delayed = ring[r0] * (1 - frac) + ring[r1idx] * frac;

        // Warm wooden gut-string damping (0.36 one-pole blend)
        const filtered = 0.9958 * (0.64 * delayed + 0.36 * prevOut);
        prevOut = delayed;
        ring[writeIdx] = filtered;
        writeIdx = (writeIdx + 1) % ringLen;

        const b1 = filtered * 0.08 - a11 * y1a - a12 * y1b;
        y1b = y1a;
        y1a = b1;
        const b2 = filtered * 0.055 - a21 * y2a - a22 * y2b;
        y2b = y2a;
        y2a = b2;

        const atk = i < 72 ? i / 72 : 1;
        out[i] = (filtered * 0.78 + b1 * 0.24 + b2 * 0.14) * atk;
    }
    return cleanAndNormalize(out, 0.9, Math.floor(sr * 0.05));
}

/**
 * Cast Bronze Citadel / Abbey Bell tuned cleanly to D4 (293.66 Hz).
 * Consonant open-fifth / octave partials [0.5, 1.0, 1.5, 2.0, 3.0] with gentle unison
 * beating (+/- 0.25 Hz) and an 8 ms oak-clapper strike — never clashes against D Major.
 */
export function genBronzeBell(sr: number): Float32Array {
    const dur = 1.65;
    const len = Math.floor(sr * dur);
    const out = new Float32Array(len);
    const rng = createRng(0x42524f4e);
    const f0 = BRONZE_BELL_REF_HZ;

    // 8 ms warm oak-clapper strike thud
    const clapperLen = Math.floor(sr * 0.008);
    let clapLP = 0;
    for (let i = 0; i < clapperLen; i++) {
        const env = Math.sin((Math.PI * i) / clapperLen);
        clapLP += 0.14 * ((rng() * 2 - 1) - clapLP);
        out[i] += clapLP * env * 0.34;
    }

    const ratios = [0.5, 1.0, 1.5, 2.0, 3.0];
    const amps = [0.38, 1.0, 0.28, 0.24, 0.08];
    const taus = [0.95, 0.85, 0.42, 0.34, 0.16];
    const atk = Math.floor(sr * 0.0022);

    for (let m = 0; m < ratios.length; m++) {
        const f = f0 * ratios[m];
        addDampedPartial(out, sr, f, amps[m], taus[m], 0, rng() * Math.PI, atk);
        // Subtle bronze warmth beating (+/- 0.25 Hz on fundamental & octave only)
        if (m === 1 || m === 3) {
            const beat = (m === 1 ? -1 : 1) * 0.25;
            addDampedPartial(out, sr, f + beat, amps[m] * 0.22, taus[m] * 0.9, 0, rng() * Math.PI, atk);
        }
    }
    return cleanAndNormalize(out, 0.9, Math.floor(sr * 0.08));
}

/**
 * Pitched Orchestral Timpani / Kettle Drum tuned cleanly to D3 (146.83 Hz).
 * `variant`: `0` = articulate felt mallet strike, `1` = deep resonant kettle boom.
 */
export function genTimpaniHit(sr: number, variant: 0 | 1): Float32Array {
    const dur = variant === 1 ? 1.15 : 0.9;
    const len = Math.floor(sr * dur);
    const out = new Float32Array(len);
    const rng = createRng(0x54494d50 + variant * 431);
    const f0 = TIMPANI_REF_HZ;

    // Kettle-tuned preferred drumhead modes with tight impact pitch settle (+2.6% -> 0% over 26 ms)
    const pitchDrop = f0 * 0.026;
    const dropMul = Math.exp(-1 / (0.026 * sr));
    let bend = pitchDrop;

    const ratios = [1.0, 1.5, 2.0, 2.5];
    const taus = variant === 1 ? [0.58, 0.34, 0.2, 0.1] : [0.42, 0.26, 0.16, 0.085];
    const envs = variant === 1 ? [1.0, 0.36, 0.16, 0.06] : [0.95, 0.4, 0.2, 0.08];
    const muls = taus.map((tau) => Math.exp(-1 / (tau * sr)));
    const ph = new Float64Array(ratios.length);

    // Soft wool/felt mallet impact puff
    const feltLen = Math.floor(sr * 0.016);
    const feltMul = Math.exp(-1 / (0.0045 * sr));
    let feltEnv = variant === 1 ? 0.42 : 0.58;
    let feltLP = 0;
    const atkLen = Math.floor(sr * 0.0042);
    const twoPiOverSr = (2 * Math.PI) / sr;

    for (let i = 0; i < len; i++) {
        const f = f0 + bend;
        bend *= dropMul;
        const atk = i < atkLen ? 0.5 * (1 - Math.cos((Math.PI * i) / atkLen)) : 1;

        let s = 0;
        for (let m = 0; m < ratios.length; m++) {
            ph[m] += f * ratios[m] * twoPiOverSr;
            s += Math.sin(ph[m]) * envs[m];
            envs[m] *= muls[m];
        }

        let felt = 0;
        if (i < feltLen) {
            feltLP += 0.15 * ((rng() * 2 - 1) - feltLP);
            felt = feltLP * feltEnv;
            feltEnv *= feltMul;
        }

        out[i] = Math.tanh((s * atk + felt) * 0.92);
    }
    return applyMicroFadeIn(cleanAndNormalize(out, 0.92, Math.floor(sr * 0.04)));
}

/**
 * Medieval Blacksmith Hammer-on-Anvil over Oak Stump (0.55 s).
 * Pairs a crisp 3 ms steel contact transient and forged-iron partials (around 620 Hz, capped
 * cleanly below piercing 3.5 kHz) with a warm 135 Hz oak-stump body thump.
 */
export function genAnvilStrike(sr: number): Float32Array {
    const dur = 0.55;
    const len = Math.floor(sr * dur);
    const out = new Float32Array(len);
    const rng = createRng(0x414e5649);

    // 3 ms contact transient + 135 Hz oak stump thump
    const clickLen = Math.floor(sr * 0.003);
    const stumpMul = Math.exp(-1 / (0.028 * sr));
    let stumpEnv = 0.55;
    let stumpPh = 0;
    let hpPrev = 0;
    const twoPiOverSr = (2 * Math.PI) / sr;

    for (let i = 0; i < len; i++) {
        stumpPh += 135 * twoPiOverSr;
        let s = Math.sin(stumpPh) * stumpEnv;
        stumpEnv *= stumpMul;
        if (i < clickLen) {
            const w = rng() * 2 - 1;
            const hp = w - hpPrev * 0.65;
            hpPrev = w;
            s += hp * (1 - i / clickLen) * 0.45;
        }
        out[i] = s;
    }

    // Forged-iron modal partials anchored cleanly to D5 (587.33 Hz) so it blends in key
    const ironBase = 587.33;
    const ironRatios = [1.0, 1.5, 2.0, 2.98];
    const ironAmps = [0.68, 0.4, 0.22, 0.1];
    const ironTaus = [0.085, 0.055, 0.032, 0.018];
    const atk = Math.floor(sr * 0.0012);
    for (let m = 0; m < ironRatios.length; m++) {
        addDampedPartial(out, sr, ironBase * ironRatios[m], ironAmps[m], ironTaus[m], 0, rng() * Math.PI, atk);
    }
    return applyMicroFadeIn(cleanAndNormalize(out, 0.9, Math.floor(sr * 0.025)));
}

/**
 * Cinema War-Drum / Taiko Impact (`variant`: 0=punchy tactical taiko, 1=deep monumental odaiko).
 * Combines bachi-stick calfskin slap, nonlinear membrane pitch bend, circular Bessel modes
 * (1.0, 1.593, 2.136), and asymmetric tube warmth so bass hits hard on every speaker.
 */
export function genTaikoDrum(sr: number, variant: 0 | 1): Float32Array {
    const dur = variant === 1 ? 0.54 : 0.38;
    const len = Math.floor(sr * dur);
    const out = new Float32Array(len);
    const rng = createRng(0x5441494b + variant * 613);

    const fStart = variant === 1 ? 142 : 178;
    const fEnd = variant === 1 ? 44 : 58;
    const bendMul = Math.exp(-1 / ((variant === 1 ? 0.052 : 0.036) * sr));
    const tau = variant === 1 ? 0.2 : 0.14;
    const e0Mul = Math.exp(-1 / (tau * sr));
    const e1Mul = Math.exp(-1 / (tau * 0.36 * sr));
    const e2Mul = Math.exp(-1 / (tau * 0.2 * sr));
    const slapMul = Math.exp(-1 / (0.0045 * sr));

    let bend = fStart - fEnd;
    let e0 = 1.0;
    let e1 = 0.26;
    let e2 = 0.11;
    let slapEnv = 0.95;
    let ph0 = 0;
    let ph1 = 0;
    let ph2 = 0;
    let slapLP = 0;
    let slapHP = 0;
    const atkLen = Math.floor(sr * 0.0032);
    const slapLen = Math.floor(sr * 0.018);
    const twoPiOverSr = (2 * Math.PI) / sr;

    for (let i = 0; i < len; i++) {
        const f = fEnd + bend;
        bend *= bendMul;

        const step = f * twoPiOverSr;
        ph0 += step;
        ph1 += step * 1.593;
        ph2 += step * 2.136;

        const atk = i < atkLen ? 0.5 * (1 - Math.cos((Math.PI * i) / atkLen)) : 1;
        const body = (Math.sin(ph0) * e0 + Math.sin(ph1) * e1 + Math.sin(ph2) * e2) * atk;
        e0 *= e0Mul;
        e1 *= e1Mul;
        e2 *= e2Mul;

        let slap = 0;
        if (i < slapLen) {
            const raw = rng() * 2 - 1;
            slapLP += 0.22 * (raw - slapLP);
            slapHP += 0.045 * (slapLP - slapHP);
            slap = (slapLP - slapHP) * slapEnv * atk;
            slapEnv *= slapMul;
        }

        const mix = body * 1.12 + slap * 0.52;
        out[i] = Math.tanh(mix * 1.15);
    }
    return cleanAndNormalize(out, 0.92, Math.floor(sr * 0.028));
}

/**
 * Crisp Forged Blade & Armor Impact (`variant`: 0=sword shear & glint, 1=heavy armor/hull thud).
 * Avoids resonant low-mid "kitchen-pot" plate modes: pairs a tight low-mid momentum punch
 * with a silky bandpass blade-shear transient and fast-damped high metallic shimmer (>2.2 kHz).
 */
export function genSteelClash(sr: number, variant: 0 | 1): Float32Array {
    const dur = variant === 1 ? 0.26 : 0.21;
    const len = Math.floor(sr * dur);
    const out = new Float32Array(len);
    const rng = createRng(0x53544545 + variant * 829);

    // Layer 1: Tight physical momentum thump (no hollow 300-900 Hz tin-pot ringing)
    const bodyStart = variant === 1 ? 165 : 240;
    const bodyEnd = variant === 1 ? 68 : 105;
    const bodyTau = variant === 1 ? 0.032 : 0.02;
    const bodyDecay = Math.exp(-1 / (bodyTau * sr));
    const bendDecay = Math.exp(-1 / (0.008 * sr));
    const atkSamp = Math.floor(sr * 0.0014);
    let bodyEnv = variant === 1 ? 0.85 : 0.52;
    let bodyBend = bodyStart - bodyEnd;
    let ph = 0;

    // Layer 2: Silky filtered blade-shear air & spark transient (bandlimited 2.2-5.5 kHz)
    const shearLen = Math.floor(sr * (variant === 1 ? 0.038 : 0.032));
    const shearDecay = Math.exp(-1 / ((variant === 1 ? 0.011 : 0.009) * sr));
    let shearEnv = 1.0;
    let lp1 = 0,
        lp2 = 0,
        hp = 0;
    const lpCoeff = variant === 1 ? 0.36 : 0.48;
    const hpCoeff = variant === 1 ? 0.14 : 0.22;

    for (let i = 0; i < len; i++) {
        const atk = i < atkSamp ? i / atkSamp : 1;
        const f = bodyEnd + bodyBend;
        bodyBend *= bendDecay;
        ph += (2 * Math.PI * f) / sr;
        let sample = Math.sin(ph) * bodyEnv * atk;
        bodyEnv *= bodyDecay;

        if (i < shearLen) {
            const w = rng() * 2 - 1;
            lp1 += lpCoeff * (w - lp1);
            lp2 += lpCoeff * (lp1 - lp2);
            hp += hpCoeff * (lp2 - hp);
            sample += (lp2 - hp) * shearEnv * atk * (variant === 1 ? 0.95 : 1.15);
            shearEnv *= shearDecay;
        }
        out[i] = sample;
    }

    // Layer 3: Subtle, fast-damped crystalline steel edge shimmer (high Q, quick fade)
    const highBase = variant === 1 ? 1480 : 2380;
    const ratios = [1.0, 1.498, 2.01, 2.74];
    const amps = variant === 1 ? [0.22, 0.16, 0.1, 0.05] : [0.28, 0.2, 0.12, 0.06];
    const taus = variant === 1 ? [0.055, 0.042, 0.028, 0.018] : [0.048, 0.036, 0.024, 0.014];

    for (let m = 0; m < ratios.length; m++) {
        addDampedPartial(out, sr, highBase * ratios[m], amps[m], taus[m], 0, rng() * Math.PI, atkSamp);
        if (m < 2) {
            addDampedPartial(out, sr, highBase * ratios[m] + 6.5, amps[m] * 0.28, taus[m] * 0.8, 0, 1.1, atkSamp);
        }
    }

    for (let i = 0; i < len; i++) {
        out[i] = Math.tanh(out[i] * 0.88);
    }
    return cleanAndNormalize(out, 0.88, Math.floor(sr * 0.022));
}

/** True stereo Paul Kellet pink noise + leaky-integrated DC-blocked brown noise + white noise. */
export function genNoiseSet(sr: number): {
    white: Float32Array;
    pink: [Float32Array, Float32Array];
    brown: [Float32Array, Float32Array];
} {
    const len = Math.floor(sr * 1.8);
    const rng = createRng(0x534f5721);

    const white = new Float32Array(len);
    for (let i = 0; i < len; i++) {
        white[i] = rng() * 2 - 1;
    }

    const buildPinkChannel = (seed: number): Float32Array => {
        const r = createRng(seed);
        const ch = new Float32Array(len);
        let b0 = 0,
            b1 = 0,
            b2 = 0,
            b3 = 0,
            b4 = 0,
            b5 = 0,
            b6 = 0;
        for (let i = 0; i < len; i++) {
            const w = r() * 2 - 1;
            b0 = 0.99886 * b0 + w * 0.0555179;
            b1 = 0.99332 * b1 + w * 0.0750759;
            b2 = 0.969 * b2 + w * 0.153852;
            b3 = 0.8665 * b3 + w * 0.3104856;
            b4 = 0.55 * b4 + w * 0.5329522;
            b5 = -0.7616 * b5 - w * 0.016898;
            ch[i] = clamp((b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * 0.5362) * 0.11, -1, 1);
            b6 = w * 0.115926;
        }
        return ch;
    };

    const buildBrownChannel = (seed: number): Float32Array => {
        const r = createRng(seed);
        const ch = new Float32Array(len);
        let last = 0;
        let dcX = 0;
        let dcY = 0;
        for (let i = 0; i < len; i++) {
            const w = r() * 2 - 1;
            last = (last + 0.036 * w) / 1.036;
            const y = last - dcX + 0.997 * dcY;
            dcX = last;
            dcY = y;
            ch[i] = clamp(y * 3.0, -1, 1);
        }
        return ch;
    };

    return {
        white: makeSeamlessLoop(white, 512),
        pink: [
            makeSeamlessLoop(buildPinkChannel(0x1111aaaa), 512),
            makeSeamlessLoop(buildPinkChannel(0x2222bbbb), 512),
        ],
        brown: [
            makeSeamlessLoop(buildBrownChannel(0x3333cccc), 512),
            makeSeamlessLoop(buildBrownChannel(0x4444dddd), 512),
        ],
    };
}

/**
 * True Stereo Cinematic Explosion Crackle Texture (2.0 s).
 * Combines stochastic power-law gunpowder/fireball crackle spikes with turbulent roar
 * and deep pressure rumble — completely eliminates flat "white-noise hiss" blasts.
 */
export function genExplosionCrackle(sr: number): [Float32Array, Float32Array] {
    const len = Math.floor(sr * 2.0);
    const makeChannel = (seed: number): Float32Array => {
        const rng = createRng(seed);
        const ch = new Float32Array(len);
        let rumble = 0;
        let billow = 0;
        let crackleEnv = 0;
        let crackleLP = 0;
        const modW = (2 * Math.PI * (7.3 + (seed & 3))) / sr;
        const dr = Math.cos(modW);
        const di = Math.sin(modW);
        let mr = 1;
        let mi = 0;

        for (let i = 0; i < len; i++) {
            const w = rng() * 2 - 1;
            rumble = (rumble + 0.045 * w) / 1.045;

            const nmr = mr * dr - mi * di;
            const nmi = mr * di + mi * dr;
            mr = nmr;
            mi = nmi;
            const mod = 0.65 + 0.35 * mi;
            billow += 0.16 * (w - billow);

            const u = rng();
            if (u > 0.9915) {
                const sign = rng() > 0.5 ? 1 : -1;
                const mag = (u - 0.9915) * 117.6;
                crackleEnv += sign * (0.45 + 0.95 * Math.sqrt(mag));
            }
            crackleEnv *= 0.962;
            crackleLP += 0.42 * (crackleEnv - crackleLP);

            ch[i] = Math.tanh((rumble * 2.4 + billow * mod * 0.95 + crackleLP * 1.35) * 0.95);
        }
        return ch;
    };
    return normalizeStereo(
        makeSeamlessLoop(makeChannel(0x45585031), 512),
        makeSeamlessLoop(makeChannel(0x45585032), 512),
        0.92,
    );
}

/**
 * True Stereo Multi-Bubble Water Splash & Surf Texture (1.5 s).
 * Synthesizes 54 wide-panned Minnaert rising-pitch liquid bubbles inside stereo surf spray.
 */
export function genWaterSplash(sr: number): [Float32Array, Float32Array] {
    const len = Math.floor(sr * 1.5);
    const left = new Float32Array(len);
    const right = new Float32Array(len);
    const rng = createRng(0x57415452);

    // Layer 1: Silky stereo-decorrelated ocean spray base
    let lpL = 0,
        hpL = 0,
        lpR = 0,
        hpR = 0;
    for (let i = 0; i < len; i++) {
        const wL = rng() * 2 - 1;
        const wR = rng() * 2 - 1;
        lpL += 0.24 * (wL - lpL);
        hpL += 0.04 * (lpL - hpL);
        lpR += 0.24 * (wR - lpR);
        hpR += 0.04 * (lpR - hpR);
        left[i] = (lpL - hpL) * 0.52;
        right[i] = (lpR - hpR) * 0.52;
    }

    // Layer 2: 54 physical Minnaert rising-pitch bubbles scattered distinctly across L & R
    const twoPiOverSr = (2 * Math.PI) / sr;
    for (let b = 0; b < 54; b++) {
        const startIdx = Math.floor(rng() * (len - sr * 0.06));
        const bDur = 0.016 + rng() * 0.032;
        const bLen = Math.floor(sr * bDur);
        const invBLen = 1 / bLen;
        const f0 = 260 + rng() * 1480;
        const rise = 0.35 + rng() * 0.95;
        // Favor distinct L/R placement + subtle opposite-polarity bleed for wide natural surf
        const toRight = b % 2 === 1;
        const amp = 0.3 + rng() * 0.38;
        const gL = toRight ? amp * -0.22 : amp;
        const gR = toRight ? amp : amp * -0.22;

        let ph = 0;
        const envDecay = Math.exp(-1.5 * invBLen);
        let expEnv = 1.0;
        for (let k = 0; k < bLen; k++) {
            const idx = startIdx + k;
            if (idx >= len) break;
            const u = k * invBLen;
            ph += f0 * (1 + rise * u * u) * twoPiOverSr;
            const win = 4 * u * (1 - u); // fast parabolic bell window
            const sig = Math.sin(ph) * win * expEnv;
            expEnv *= envDecay;
            left[idx] += sig * gL;
            right[idx] += sig * gR;
        }
    }
    return normalizeStereo(makeSeamlessLoop(left, 512), makeSeamlessLoop(right, 512), 0.9);
}

/** True Stereo Silky Cloth / Banner / Luxury UI Card Whoosh Texture (1.3 s). */
export function genParchmentWhoosh(sr: number): [Float32Array, Float32Array] {
    const len = Math.floor(sr * 1.3);
    const makeChannel = (seed: number, flutterHz: number): Float32Array => {
        const rng = createRng(seed);
        const ch = new Float32Array(len);
        let lp = 0;
        let hp = 0;
        const w = (2 * Math.PI * flutterHz) / sr;
        const dr = Math.cos(w);
        const di = Math.sin(w);
        let cr = 1;
        let ci = 0;
        for (let i = 0; i < len; i++) {
            const x = rng() * 2 - 1;
            lp += 0.28 * (x - lp);
            hp += 0.035 * (lp - hp);
            const ncr = cr * dr - ci * di;
            const nci = cr * di + ci * dr;
            cr = ncr;
            ci = nci;
            ch[i] = (lp - hp) * (0.78 + 0.22 * ci);
        }
        return ch;
    };
    return normalizeStereo(
        makeSeamlessLoop(makeChannel(0x50415231, 21.5), 512),
        makeSeamlessLoop(makeChannel(0x50415232, 26.3), 512),
        0.88,
    );
}

/**
 * Tactile velvet/leather brush + damped taut hide snap (0.14 s mono).
 * Designed for crisp kinesthetic feedback without any hollow wooden/sine "pluck/bop".
 */
export function genLeatherSnap(sr: number): Float32Array {
    const len = Math.floor(sr * 0.14);
    const out = new Float32Array(len);
    const rng = createRng(0x4c454154);

    // Layer A: tactile suede/leather friction sweep (0..55ms)
    let lpA = 0;
    let hpA = 0;
    const brushSamples = Math.floor(sr * 0.055);
    const brushDecay = Math.exp(-1 / (0.014 * sr));
    let brushEnv = 1.0;

    // Layer B: ultra-tight damped membrane weight (195 -> 92 Hz, zero hollow resonance)
    let ph = 0;
    const weightDecay = Math.exp(-1 / (0.0085 * sr));
    const pitchDecay = Math.exp(-1 / (0.007 * sr));
    let weightEnv = 1.0;
    let pDrop = 1.0;

    // Layer C: subtle silk/velvet micro-settle tail (10..115ms)
    let hpC = 0;
    let lpC = 0;
    const atkSamples = Math.max(8, Math.floor(sr * 0.0008));

    for (let i = 0; i < len; i++) {
        const atk = i < atkSamples ? i / atkSamples : 1.0;
        const w = rng() * 2 - 1;

        let sample = 0;
        if (i < brushSamples) {
            lpA += 0.34 * (w - lpA);
            hpA += 0.14 * (lpA - hpA);
            sample += (lpA - hpA) * brushEnv * 0.62;
            brushEnv *= brushDecay;
        }

        const f = 92 + 103 * pDrop;
        ph += (2 * Math.PI * f) / sr;
        sample += Math.sin(ph) * weightEnv * 0.52;
        weightEnv *= weightDecay;
        pDrop *= pitchDecay;

        if (i > Math.floor(sr * 0.008)) {
            const tailT = (i - Math.floor(sr * 0.008)) / (sr * 0.036);
            const tailEnv = Math.exp(-tailT);
            lpC += 0.55 * (w - lpC);
            hpC += 0.28 * (lpC - hpC);
            sample += (lpC - hpC) * tailEnv * 0.18;
        }

        out[i] = Math.tanh(sample * 1.1) * atk;
    }

    return cleanAndNormalize(out, 0.9, Math.floor(sr * 0.009));
}

/**
 * Taut bowstring release + feathered arrow air-whip (0.18 s mono).
 * Fast, organic, non-tonal visceral release for Tribal/skirmish attacks.
 */
export function genBowLoose(sr: number): Float32Array {
    const len = Math.floor(sr * 0.18);
    const out = new Float32Array(len);
    const rng = createRng(0x424f574c);

    // Layer A: tight inharmonic bowstring twang (0..68ms)
    const atkSamples = Math.max(6, Math.floor(sr * 0.0006));
    let lpAir = 0;
    let hpAir = 0;

    // String partials with rapid tension settle
    const modes = [
        { r: 1.0, a: 0.55, tau: 0.018 },
        { r: 2.03, a: 0.34, tau: 0.013 },
        { r: 3.11, a: 0.2, tau: 0.009 },
        { r: 4.25, a: 0.12, tau: 0.006 },
    ];
    for (const m of modes) {
        addDampedPartial(out, sr, 132 * m.r, m.a, m.tau, 0, 0, atkSamples);
    }

    const airStart = Math.floor(sr * 0.003);
    const airLen = Math.floor(sr * 0.135);
    for (let i = airStart; i < Math.min(len, airStart + airLen); i++) {
        const u = (i - airStart) / airLen;
        const env = Math.sin(Math.PI * Math.pow(u, 0.55)) * Math.exp(-u * 2.2);
        const cutoff = 0.26 + 0.32 * Math.sin(Math.PI * u);
        const w = rng() * 2 - 1;
        lpAir += cutoff * (w - lpAir);
        hpAir += 0.12 * (lpAir - hpAir);
        out[i] += (lpAir - hpAir) * env * 0.92;
    }

    for (let i = 0; i < len; i++) {
        out[i] = Math.tanh(out[i] * 1.15);
    }
    return cleanAndNormalize(out, 0.9, Math.floor(sr * 0.012));
}

/**
 * Stochastic Geiger-Müller electrostatic click burst (0.80 s true stereo).
 * Uncorrelated L/R random discharges + faint RF hiss bed — unmistakable Atomic cue.
 */
export function genGeigerClicks(sr: number): [Float32Array, Float32Array] {
    const len = Math.floor(sr * 0.8);
    const makeChannel = (seed: number): Float32Array => {
        const rng = createRng(seed);
        const ch = new Float32Array(len);

        // Faint analog detector floor (-32 dB high-passed hiss)
        let prevW = 0;
        for (let i = 0; i < len; i++) {
            const w = rng() * 2 - 1;
            const hp = w - 0.82 * prevW;
            prevW = w;
            ch[i] = hp * 0.018;
        }

        // Stochastic Poisson-like burst cluster (~30-36 discharges in 0.8s)
        const count = 30 + Math.floor(rng() * 7);
        const piezoTau = 0.00048;
        const clickLen = Math.floor(sr * 0.0032);
        const decayPerSample = Math.exp(-1 / Math.max(1, piezoTau * sr));

        for (let c = 0; c < count; c++) {
            // Cluster density slightly richer in early-mid window while staying organic
            const pos = Math.floor((rng() * 0.96 + 0.005) * (len - clickLen));
            const amp = 0.28 + Math.pow(rng(), 0.7) * 0.72;
            const ringHz = 3800 + rng() * 3400;
            const w = (2 * Math.PI * ringHz) / sr;
            const sign = rng() < 0.5 ? 1 : -1;
            let env = 1.0;
            for (let j = 0; j < clickLen; j++) {
                // Sharp initial asymmetric spike + ultra-brief piezo ring
                const spike = j < 3 ? sign * (1 - j * 0.25) : Math.sin(j * w) * 0.55;
                ch[pos + j] += spike * env * amp;
                env *= decayPerSample;
            }
        }
        return cleanAndNormalize(ch, 0.92, Math.floor(sr * 0.015));
    };

    return normalizeStereo(makeChannel(0x47454931), makeChannel(0x47454932), 0.92);
}

/**
 * Heavy locomotive/foundry pressurized steam chug & valve release (0.85 s true stereo).
 * Two rhythmic metallic-filtered steam vents + low boiler chest rumble.
 */
export function genSteamPress(sr: number): [Float32Array, Float32Array] {
    const len = Math.floor(sr * 0.85);
    const makeChannel = (seed: number, pipeBias: number): Float32Array => {
        const rng = createRng(seed);
        const ch = new Float32Array(len);

        const burst1End = Math.floor(sr * 0.3);
        const burst2Start = Math.floor(sr * 0.28);
        const burst2Len = Math.max(1, len - burst2Start);

        let lp1 = 0, hp1 = 0;
        let lp2 = 0, hp2 = 0;
        let pipeA = 0, pipeAv = 0;
        let pipeB = 0, pipeBv = 0;
        let boilerPh = 0;
        const boilerDecay = Math.exp(-1 / (0.095 * sr));
        const pitchDecay = Math.exp(-1 / (0.06 * sr));
        let boilerEnv = 0.26;
        let boilerPitch = 32;

        let kA = 2 * Math.sin((Math.PI * 1350 * pipeBias) / sr);
        let kB = 2 * Math.sin((Math.PI * 3100 * pipeBias) / sr);

        for (let i = 0; i < len; i++) {
            const w = rng() * 2 - 1;
            let env = 0;
            let pressure = 0;

            if (i < burst1End) {
                const u = i / burst1End;
                const ramp = u < 0.14 ? u / 0.14 : 1;
                env += ramp * Math.exp(-u * 3.4) * 0.95;
                pressure = 1 - u * 0.5;
            }
            if (i >= burst2Start) {
                const u = (i - burst2Start) / burst2Len;
                const ramp = u < 0.18 ? u / 0.18 : 1;
                env += ramp * Math.exp(-u * 2.6) * 0.82;
                pressure = Math.max(pressure, 0.85 * (1 - u * 0.65));
            }

            if ((i & 31) === 0) {
                kA = (2 * Math.PI * (1120 + 260 * pressure) * pipeBias) / sr;
                kB = (2 * Math.PI * (2680 + 480 * pressure) * pipeBias) / sr;
            }

            // Swept bandpass air hiss
            const hissCut = 0.24 + 0.34 * pressure;
            lp1 += hissCut * (w - lp1);
            hp1 += 0.07 * (lp1 - hp1);
            const hiss = lp1 - hp1;

            // Metallic pipe formants
            pipeAv += kA * (w * 0.25 - pipeAv * 0.14 - kA * pipeA);
            pipeA += pipeAv;
            pipeBv += kB * (w * 0.2 - pipeBv * 0.16 - kB * pipeB);
            pipeB += pipeBv;

            // Low boiler chest pulse
            boilerPh += (2 * Math.PI * (76 + boilerPitch)) / sr;
            const boiler = Math.sin(boilerPh) * boilerEnv;
            boilerEnv *= boilerDecay;
            boilerPitch *= pitchDecay;

            lp2 += 0.45 * ((hiss * 0.62 + (pipeA + pipeB) * 0.42) * env - lp2);
            hp2 += 0.015 * (lp2 - hp2);
            ch[i] = Math.tanh((lp2 - hp2 + boiler) * 1.15);
        }

        return cleanAndNormalize(ch, 0.9, Math.floor(sr * 0.032));
    };

    return normalizeStereo(makeChannel(0x53544531, 0.97), makeChannel(0x53544532, 1.03), 0.9);
}

/**
 * Crisp outdoor forest foliage / dry leaf rustle foley (0.55 s true stereo).
 * Combines a soft woodland breeze with 24+ asymmetric dry-leaf crinkle impulses per channel.
 */
export function genLeafRustle(sr: number): [Float32Array, Float32Array] {
    const len = Math.floor(sr * 0.55);
    const makeChannel = (seed: number, centerGain: number): Float32Array => {
        const rng = createRng(seed);
        const ch = new Float32Array(len);

        let lp = 0;
        let hp = 0;
        const swellW = (2 * Math.PI * 3.1) / sr;
        const sdr = Math.cos(swellW);
        const sdi = Math.sin(swellW);
        let scr = 1;
        let sci = 0;

        for (let i = 0; i < len; i++) {
            const w = rng() * 2 - 1;
            lp += 0.28 * (w - lp);
            hp += 0.09 * (lp - hp);
            const ncr = scr * sdr - sci * sdi;
            const nci = scr * sdi + sci * sdr;
            scr = ncr;
            sci = nci;
            const swell = 0.68 + 0.32 * sci;
            ch[i] = (lp - hp) * swell * 0.28 * centerGain;
        }

        // Crisp papery dry-leaf micro-impulses (24-28 bursts per ear)
        const crinkleCount = 24 + Math.floor(rng() * 5);
        for (let k = 0; k < crinkleCount; k++) {
            const durMs = 2.6 + rng() * 4.4;
            const bLen = Math.max(24, Math.floor((sr * durMs) / 1000));
            const start = Math.floor(rng() * Math.max(1, len - bLen));
            const amp = 0.32 + rng() * 0.68;
            const cut = 0.34 + rng() * 0.36;
            let blp = 0;
            let bhp = 0;
            for (let j = 0; j < bLen; j++) {
                const win = Math.sin((Math.PI * j) / (bLen - 1));
                const x = rng() * 2 - 1;
                blp += cut * (x - blp);
                bhp += 0.18 * (blp - bhp);
                ch[start + j] += (blp - bhp) * win * win * amp * 0.72;
            }
        }

        return cleanAndNormalize(ch, 0.9, Math.floor(sr * 0.02));
    };

    return normalizeStereo(makeChannel(0x4c454131, 0.96), makeChannel(0x4c454132, 1.04), 0.9);
}

/**
 * Visceral descending exhale + guttural throat rattle foley (0.55 s mono).
 * Gives `PlayerEliminated` an eerie, primal "deathrattle" texture.
 */
export function genDeathRattle(sr: number): Float32Array {
    const len = Math.floor(sr * 0.55);
    const out = new Float32Array(len);
    const rng = createRng(0x44454154);

    let lpBreath = 0;
    let hpBreath = 0;
    let lpTone = 0;
    let chestPh = 0;
    let rattlePh = 0;
    const invLen = 1 / len;
    const atkSamples = Math.max(12, Math.floor(sr * 0.012));

    for (let i = 0; i < len; i++) {
        const u = i * invLen;
        const atk = i < atkSamples ? i / atkSamples : 1.0;
        const env = atk * Math.exp(-u * 2.55) * (1 - u * 0.32);

        // Decelerating 26 -> 14 Hz guttural rattle gate
        const rattleHz = 26 - 12 * u;
        rattlePh += (2 * Math.PI * rattleHz) / sr;
        const pulseRaw = Math.max(0, Math.sin(rattlePh));
        const rattleMod = 0.42 + 0.58 * pulseRaw * pulseRaw;

        // Swept breath turbulence (650 -> 260 Hz)
        const w = rng() * 2 - 1;
        const cut = 0.14 - 0.07 * u;
        lpBreath += cut * (w - lpBreath);
        hpBreath += 0.025 * (lpBreath - hpBreath);
        const breath = (lpBreath - hpBreath) * rattleMod * 1.35;

        // Hoarse descending chest formant (138 -> 68 Hz)
        const chestHz = 138 - 70 * u;
        chestPh += (2 * Math.PI * chestHz) / sr;
        const formantRaw = Math.tanh((Math.sin(chestPh) + 0.45 * Math.sin(chestPh * 2.02) + w * 0.22) * 1.4);
        lpTone += 0.095 * (formantRaw - lpTone);

        out[i] = Math.tanh((breath * 0.68 + lpTone * rattleMod * 0.56) * env * 1.25);
    }

    return cleanAndNormalize(out, 0.9, Math.floor(sr * 0.035));
}

/**
 * Startled dove/pigeon feathered wing-flaps + mournful "coo-COO-coo" flight foley (0.90 s stereo).
 * Layered across L→R so wings and bird call sweep away cleanly without mono phase overlap.
 */
export function genDoveFoley(sr: number): [Float32Array, Float32Array] {
    const len = Math.floor(sr * 0.9);
    const left = new Float32Array(len);
    const right = new Float32Array(len);

    // Layer A: 7 startled feathered wingbeats panning gently Left -> Right (0.00..0.68s)
    const addWingBeats = (ch: Float32Array, seed: number, isRight: boolean): void => {
        const rng = createRng(seed);
        const timesSec = [0.0, 0.088, 0.172, 0.258, 0.352, 0.456, 0.575];
        for (let b = 0; b < timesSec.length; b++) {
            const progress = b / (timesSec.length - 1);
            const panScale = isRight ? 0.28 + 0.72 * progress : 0.95 - 0.68 * progress;
            const distFade = 1.0 - 0.46 * progress;
            const bDur = Math.floor(sr * (0.072 - 0.012 * progress));
            const start = Math.floor((timesSec[b] + (isRight ? 0.009 : 0)) * sr);
            let lp = 0;
            let hp = 0;
            let airPh = 0;
            for (let j = 0; j < bDur && start + j < len; j++) {
                const u = j / bDur;
                const env = Math.sin(Math.PI * u);
                const w = rng() * 2 - 1;
                lp += 0.36 * (w - lp);
                hp += 0.085 * (lp - hp);
                airPh += (2 * Math.PI * (145 - 35 * u)) / sr;
                const whup = Math.sin(airPh) * 0.26;
                ch[start + j] += ((lp - hp) * 0.86 + whup) * env * env * panScale * distFade * 0.52;
            }
        }
    };
    addWingBeats(left, 0x444f5631, false);
    addWingBeats(right, 0x444f5632, true);

    // Layer B: Mournful 3-syllable dove coo ("coo - COO - coo") drifting rightward
    const syllables = [
        { t0: 0.18, dur: 0.12, f0: 465, f1: 510, amp: 0.55 },
        { t0: 0.34, dur: 0.22, f0: 540, f1: 485, amp: 0.82 },
        { t0: 0.6, dur: 0.2, f0: 475, f1: 415, amp: 0.62 },
    ];
    const renderCoo = (ch: Float32Array, seed: number, offsetSec: number, earAmp: number): void => {
        const rng = createRng(seed);
        let purrPh = 0;
        let blp = 0;
        let bhp = 0;
        for (const s of syllables) {
            const start = Math.floor((s.t0 + offsetSec) * sr);
            const sLen = Math.floor(s.dur * sr);
            let ph = 0;
            for (let j = 0; j < sLen && start + j < len; j++) {
                const u = j / sLen;
                const env = Math.sin(Math.PI * Math.pow(u, 0.65));
                const hz = s.f0 + (s.f1 - s.f0) * u;
                ph += (2 * Math.PI * hz) / sr;
                purrPh += (2 * Math.PI * 28) / sr;
                const purr = 0.84 + 0.16 * Math.sin(purrPh);
                const syrinx = Math.sin(ph) * 0.85 + Math.sin(ph * 2) * 0.15;

                const w = rng() * 2 - 1;
                blp += 0.14 * (w - blp);
                bhp += 0.05 * (blp - bhp);
                ch[start + j] += (syrinx * 0.42 + (blp - bhp) * 0.22) * purr * env * s.amp * earAmp;
            }
        }
    };
    // 14 ms interaural time difference + right-weighted distance glide keeps |corr| < 0.35
    renderCoo(left, 0x434f4f31, 0.014, 0.38);
    renderCoo(right, 0x434f4f32, 0.0, 0.84);

    return normalizeStereo(
        cleanAndNormalize(left, 0.9, Math.floor(sr * 0.035)),
        cleanAndNormalize(right, 0.9, Math.floor(sr * 0.035)),
        0.9,
    );
}

/**
 * Tactical Fortress / Outdoor Arena Impulse Response (0.72 s true stereo).
 * Diffused soft early-reflection clusters + air-damped velvet tail (zero Dirac comb spikes).
 */
export function genArenaIR(sr: number): [Float32Array, Float32Array] {
    const len = Math.floor(sr * 0.72);
    const left = new Float32Array(len);
    const right = new Float32Array(len);
    const rng = createRng(0x4152454e);

    // Smoothly diffused early reflection puffs (3.5 ms Hann-windowed micro-clusters)
    const earlyL = [0.009, 0.017, 0.028, 0.041];
    const earlyR = [0.012, 0.022, 0.034, 0.047];
    const puffLen = Math.max(16, Math.floor(sr * 0.0038));
    for (let k = 0; k < earlyL.length; k++) {
        const g = 0.22 * Math.pow(0.72, k);
        const iL = Math.floor(earlyL[k] * sr);
        const iR = Math.floor(earlyR[k] * sr);
        let lpL = 0;
        let lpR = 0;
        for (let j = 0; j < puffLen; j++) {
            const win = 0.5 * (1 - Math.cos((2 * Math.PI * j) / (puffLen - 1)));
            lpL += 0.25 * ((rng() * 2 - 1) - lpL);
            lpR += 0.25 * ((rng() * 2 - 1) - lpR);
            if (iL + j < len) left[iL + j] += lpL * win * g;
            if (iR + j < len) right[iR + j] += lpR * win * g;
        }
    }

    let lpL = 0;
    let lpR = 0;
    const preDelay = Math.floor(sr * 0.014);
    const bloomLen = Math.floor(sr * 0.032);
    const tailLen = len - preDelay;
    const invTail = 1 / tailLen;
    const decayMul = Math.exp(-4.8 * invTail);
    let env = 1.0;

    for (let i = preDelay; i < len; i++) {
        const k = i - preDelay;
        const t = k * invTail;
        const bloom = k < bloomLen ? k / bloomLen : 1;
        const w = env * (1 - t) * bloom * 0.72;
        env *= decayMul;

        const damp = 0.24 - 0.19 * t;
        lpL += damp * ((rng() * 2 - 1) - lpL);
        lpR += damp * ((rng() * 2 - 1) - lpR);
        left[i] += lpL * w;
        right[i] += lpR * w;
    }
    return normalizeStereo(left, right, 0.8);
}

/**
 * Warm Stone Hall / Cathedral Impulse Response (1.35 s true stereo).
 * 16 ms clean pre-delay preserves crisp dry transients; gentle top-end damping gives
 * AoE/Civ wood, stone, strings, and brass an architectural room bloom without slot-hall fizz.
 */
export function genCasinoHallIR(sr: number): [Float32Array, Float32Array] {
    const len = Math.floor(sr * 1.35);
    const left = new Float32Array(len);
    const right = new Float32Array(len);
    const rng = createRng(0x43415349);

    const preDelay = Math.floor(sr * 0.016);
    const bloomLen = Math.floor(sr * 0.045);
    const tailLen = len - preDelay;
    const invTail = 1 / tailLen;
    const warmMul = Math.exp(-4.5 * invTail);
    const brightMul = Math.exp(-5.6 * invTail);
    const chorusW = (2 * Math.PI * 1.4) / sr;
    const cdr = Math.cos(chorusW);
    const cdi = Math.sin(chorusW);

    let envWarm = 1.0;
    let envBright = 1.0;
    let cr = 1.0;
    let ci = 0.0;
    let warmL = 0,
        warmR = 0;
    let brightL = 0,
        brightR = 0;
    let hpL = 0,
        hpR = 0;

    for (let i = preDelay; i < len; i++) {
        const k = i - preDelay;
        const u = k * invTail;
        const bloom = k < bloomLen ? k / bloomLen : 1;
        const fade = (1 - u) * bloom;
        const wWarm = envWarm * fade * 0.92;
        const wBright = envBright * fade * 0.07;
        envWarm *= warmMul;
        envBright *= brightMul;

        const wL = rng() * 2 - 1;
        const wR = rng() * 2 - 1;

        const damp = 0.16 - 0.11 * u;
        warmL += damp * (wL - warmL);
        warmR += damp * (wR - warmR);

        brightL += 0.28 * (wL - brightL);
        hpL += 0.12 * (brightL - hpL);
        brightR += 0.28 * (wR - brightR);
        hpR += 0.12 * (brightR - hpR);

        const ncr = cr * cdr - ci * cdi;
        const nci = cr * cdi + ci * cdr;
        cr = ncr;
        ci = nci;
        const chorus = 0.94 + 0.06 * ci;

        left[i] = (warmL * wWarm + (brightL - hpL) * wBright) * chorus;
        right[i] = (warmR * wWarm + (brightR - hpR) * wBright) * (1.88 - chorus);
    }
    return normalizeStereo(left, right, 0.8);
}

// ── Web Audio Resource Bank ──────────────────────────────────────────────────

function toMonoAudioBuffer(ctx: AudioContext, data: Float32Array, sr: number): AudioBuffer {
    const buf = ctx.createBuffer(1, data.length, sr);
    buf.getChannelData(0).set(data);
    return buf;
}

function toStereoAudioBuffer(
    ctx: AudioContext,
    pair: [Float32Array, Float32Array],
    sr: number,
): AudioBuffer {
    const buf = ctx.createBuffer(2, pair[0].length, sr);
    buf.getChannelData(0).set(pair[0]);
    buf.getChannelData(1).set(pair[1]);
    return buf;
}

function buildPeriodicWave(ctx: AudioContext, harmonics: readonly number[]): PeriodicWave | null {
    if (typeof ctx.createPeriodicWave !== "function") return null;
    try {
        const real = new Float32Array(harmonics.length);
        const imag = new Float32Array(harmonics.length);
        for (let i = 1; i < harmonics.length; i++) {
            imag[i] = harmonics[i];
        }
        return ctx.createPeriodicWave(real, imag, { disableNormalization: false });
    } catch {
        return null;
    }
}

/** Shared pre-baked physical buffers, convolution IRs, Fourier waves, and analog curves. */
export class AudioResourceBank {
    readonly whiteNoise: AudioBuffer;
    readonly pinkNoise: AudioBuffer;
    readonly brownNoise: AudioBuffer;

    readonly explosionCrackle: AudioBuffer;
    readonly waterSplash: AudioBuffer;
    readonly parchmentWhoosh: AudioBuffer;

    readonly woodThock: readonly [AudioBuffer, AudioBuffer, AudioBuffer];
    readonly stoneClick: readonly [AudioBuffer, AudioBuffer];
    readonly brassLatch: readonly [AudioBuffer, AudioBuffer];
    readonly goldCoin: readonly [AudioBuffer, AudioBuffer, AudioBuffer];
    readonly celestaBell: AudioBuffer;
    readonly harpPluck: AudioBuffer;
    readonly lutePluck: AudioBuffer;
    readonly bronzeBell: AudioBuffer;
    readonly timpaniHit: readonly [AudioBuffer, AudioBuffer];
    readonly anvilStrike: AudioBuffer;
    readonly taikoDrum: readonly [AudioBuffer, AudioBuffer];
    readonly steelClash: readonly [AudioBuffer, AudioBuffer];
    readonly leatherSnap: AudioBuffer;
    readonly bowLoose: AudioBuffer;
    readonly geigerClicks: AudioBuffer;
    readonly steamPress: AudioBuffer;
    readonly leafRustle: AudioBuffer;
    readonly deathRattle: AudioBuffer;
    readonly doveFoley: AudioBuffer;

    readonly arenaImpulse: AudioBuffer;
    readonly casinoHallImpulse: AudioBuffer;
    /** Alias preserved for legacy callers. */
    readonly reverbImpulse: AudioBuffer;

    readonly brassWave: PeriodicWave | null;
    readonly hornWave: PeriodicWave | null;
    readonly fluteWave: PeriodicWave | null;
    readonly choirWave: PeriodicWave | null;
    readonly marimbaWave: PeriodicWave | null;
    readonly stringWave: PeriodicWave | null;
    readonly organWave: PeriodicWave | null;
    readonly synthPadWave: PeriodicWave | null;

    readonly warmCurve: Float32Array<ArrayBuffer>;
    readonly softLimiterCurve: Float32Array<ArrayBuffer>;

    constructor(ctx: AudioContext, options?: { reverbs?: boolean }) {
        const sr = ctx.sampleRate || 44100;

        const noises = genNoiseSet(sr);
        this.whiteNoise = toMonoAudioBuffer(ctx, noises.white, sr);
        this.pinkNoise = toStereoAudioBuffer(ctx, noises.pink, sr);
        this.brownNoise = toStereoAudioBuffer(ctx, noises.brown, sr);

        this.explosionCrackle = toStereoAudioBuffer(ctx, genExplosionCrackle(sr), sr);
        this.waterSplash = toStereoAudioBuffer(ctx, genWaterSplash(sr), sr);
        this.parchmentWhoosh = toStereoAudioBuffer(ctx, genParchmentWhoosh(sr), sr);

        this.woodThock = [
            toMonoAudioBuffer(ctx, genWoodThock(sr, 0), sr),
            toMonoAudioBuffer(ctx, genWoodThock(sr, 1), sr),
            toMonoAudioBuffer(ctx, genWoodThock(sr, 2), sr),
        ];
        this.stoneClick = [
            toMonoAudioBuffer(ctx, genStoneClick(sr, 0), sr),
            toMonoAudioBuffer(ctx, genStoneClick(sr, 1), sr),
        ];
        this.brassLatch = [
            toMonoAudioBuffer(ctx, genBrassLatch(sr, 0), sr),
            toMonoAudioBuffer(ctx, genBrassLatch(sr, 1), sr),
        ];
        this.goldCoin = [
            toMonoAudioBuffer(ctx, genGoldCoin(sr, 0), sr),
            toMonoAudioBuffer(ctx, genGoldCoin(sr, 1), sr),
            toMonoAudioBuffer(ctx, genGoldCoin(sr, 2), sr),
        ];
        this.celestaBell = toMonoAudioBuffer(ctx, genCelestaBell(sr), sr);
        this.harpPluck = toMonoAudioBuffer(ctx, genHarpPluck(sr), sr);
        this.lutePluck = toMonoAudioBuffer(ctx, genLutePluck(sr), sr);
        this.bronzeBell = toMonoAudioBuffer(ctx, genBronzeBell(sr), sr);
        this.timpaniHit = [
            toMonoAudioBuffer(ctx, genTimpaniHit(sr, 0), sr),
            toMonoAudioBuffer(ctx, genTimpaniHit(sr, 1), sr),
        ];
        this.anvilStrike = toMonoAudioBuffer(ctx, genAnvilStrike(sr), sr);
        this.taikoDrum = [
            toMonoAudioBuffer(ctx, genTaikoDrum(sr, 0), sr),
            toMonoAudioBuffer(ctx, genTaikoDrum(sr, 1), sr),
        ];
        this.steelClash = [
            toMonoAudioBuffer(ctx, genSteelClash(sr, 0), sr),
            toMonoAudioBuffer(ctx, genSteelClash(sr, 1), sr),
        ];
        this.leatherSnap = toMonoAudioBuffer(ctx, genLeatherSnap(sr), sr);
        this.bowLoose = toMonoAudioBuffer(ctx, genBowLoose(sr), sr);
        this.geigerClicks = toStereoAudioBuffer(ctx, genGeigerClicks(sr), sr);
        this.steamPress = toStereoAudioBuffer(ctx, genSteamPress(sr), sr);
        this.leafRustle = toStereoAudioBuffer(ctx, genLeafRustle(sr), sr);
        this.deathRattle = toMonoAudioBuffer(ctx, genDeathRattle(sr), sr);
        this.doveFoley = toStereoAudioBuffer(ctx, genDoveFoley(sr), sr);

        if (options?.reverbs === false) {
            const silent = ctx.createBuffer(1, 1, sr);
            this.arenaImpulse = silent;
            this.casinoHallImpulse = silent;
        } else {
            this.arenaImpulse = toStereoAudioBuffer(ctx, genArenaIR(sr), sr);
            this.casinoHallImpulse = toStereoAudioBuffer(ctx, genCasinoHallIR(sr), sr);
        }
        this.reverbImpulse = this.arenaImpulse;

        this.brassWave = buildPeriodicWave(ctx, [
            0, 1.0, 0.66, 0.4, 0.24, 0.13, 0.06, 0.025, 0.01, 0.004,
        ]);
        this.hornWave = buildPeriodicWave(ctx, [
            0, 1.0, 0.72, 0.42, 0.2, 0.08, 0.025, 0.008,
        ]);
        this.fluteWave = buildPeriodicWave(ctx, [
            0, 1.0, 0.24, 0.065, 0.015,
        ]);
        this.choirWave = buildPeriodicWave(ctx, [
            0, 1.0, 0.46, 0.22, 0.11, 0.055, 0.028, 0.012,
        ]);
        this.marimbaWave = buildPeriodicWave(ctx, [0, 1.0, 0.06, 0.08, 0.18, 0.02]);
        this.stringWave = buildPeriodicWave(ctx, [
            0, 1.0, 0.52, 0.32, 0.19, 0.11, 0.06, 0.03, 0.015, 0.007,
        ]);
        this.organWave = buildPeriodicWave(ctx, [
            0, 1.0, 0.62, 0.32, 0.38, 0.08, 0.16, 0.03, 0.07,
        ]);
        this.synthPadWave = buildPeriodicWave(ctx, [
            0, 1.0, 0.38, 0.28, 0.12, 0.14, 0.05, 0.06, 0.02,
        ]);

        const curveLen = 1024;
        this.warmCurve = new Float32Array(new ArrayBuffer(curveLen * 4));
        for (let i = 0; i < curveLen; i++) {
            const x = (i / (curveLen - 1)) * 2 - 1;
            const asym = x + 0.08 * x * x;
            this.warmCurve[i] = Math.tanh(asym * 1.45) / Math.tanh(1.45);
        }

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
