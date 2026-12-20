import { play, type VoiceRenderCtx } from "../dsp.ts";
import { pod, sprout, trill } from "../instruments.ts";
import { MatchPhaseAudioKind, type CueTrigger } from "../types.ts";

export function synthMatchPhaseStart(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === MatchPhaseAudioKind.Playing) {
        play(v, "thump", 0.65);
        play(v, "rise", 0.49, { at: 0.033 });
        play(v, "bloom", 0.39, { at: 0.147 });
        trill(v, 1390, 0.21, 0.219);
    } else {
        play(v, "soil", 0.33);
        pod(v, 234, 0.48);
        play(v, "call", 0.31, { at: 0.091, pan: 0.24 });
    }
}

export function synthActionError(v: VoiceRenderCtx): void {
    pod(v, 238, 0.48, 0, 0, 0.063);
    play(v, "answer", 0.39, { at: 0.046, rate: 0.88, length: 0.17 });
}

export function synthVictory(v: VoiceRenderCtx, t: CueTrigger): void {
    const style = t.subtype >= 1 && t.subtype <= 3 ? t.subtype : 1 + Math.floor(v.rng() * 3);
    play(v, "root", 0.74);
    play(v, "canopy", 0.39, { rate: 0.86 });
    if (style === 1) {
        play(v, "soil", 0.38);
        sprout(v, 206, 0.41, 0.036, 0.41, 6);
        play(v, "rise", 0.43, { at: 0.44, pan: -0.25 });
        trill(v, 1760, 0.22, 0.77, 0.42);
    } else if (style === 2) {
        play(v, "surf", 0.43);
        play(v, "chirp", 0.37, { at: 0.118, pan: 0.36 });
        play(v, "fall", 0.37, { at: 0.31, pan: -0.36 });
        pod(v, 476, 0.47, 0.459);
        play(v, "call", 0.38, { at: 0.62 });
    } else {
        play(v, "call", 0.41, { pan: -0.42 });
        trill(v, 1390, 0.19, 0.2, 0.41);
        play(v, "answer", 0.33, { at: 0.39, pan: 0.46 });
        play(v, "cicada", 0.17, { at: 0.51, pan: -0.43 });
        trill(v, 2150, 0.19, 0.675, -0.29);
    }
    play(v, "bloom", 0.38, { at: 0.81, rate: 0.84 });
    play(v, "canopy", 0.33, { at: 0.87, rate: 1.34 });
    play(v, "thump", 0.41, { at: 0.98, rate: 0.89 });
}

export function synthDefeat(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === 1) {
        play(v, "canopy", 0.33, { rate: 1.13 });
        sprout(v, 224, 0.39, 0.014, 0.263, 4);
        trill(v, 1510, 0.2, 0.268);
    } else if (t.subtype === 2) {
        play(v, "soil", 0.35);
        pod(v, 273, 0.45);
        play(v, "answer", 0.36, { at: 0.102 });
    } else {
        play(v, "sink", 0.57, { rate: 0.77 });
        play(v, "fall", 0.32, { rate: 0.68 });
        play(v, "canopy", 0.23, { rate: 0.74 });
        play(v, "croak", 0.3, { at: 0.261, rate: 0.73 });
    }
}
