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

/**
 * Lightweight shared audio resources (Micelio PCM bank removed — 0 MB dead buffers).
 * Keeps only the master soft-ceiling limiter curve used by `AudioEngine`.
 */
export class AudioResourceBank {
    readonly softLimiterCurve: Float32Array<ArrayBuffer>;

    constructor(_ctx?: AudioContext) {
        const curveLen = 1024;
        this.softLimiterCurve = new Float32Array(new ArrayBuffer(curveLen * 4));
        for (let i = 0; i < curveLen; i++) {
            const x = (i / (curveLen - 1)) * 2 - 1;
            const ax = Math.abs(x);
            if (ax <= 0.86) {
                this.softLimiterCurve[i] = x;
            } else {
                const excess = (ax - 0.86) / 0.14;
                const shaped = 0.86 + 0.12 * Math.tanh(excess * 1.35);
                this.softLimiterCurve[i] = x < 0 ? -shaped : shaped;
            }
        }
    }
}
