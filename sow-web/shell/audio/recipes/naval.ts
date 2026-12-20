import { play, type VoiceRenderCtx } from "../dsp.ts";
import { pod, trill } from "../instruments.ts";
import { FleetOrderSubtype, TradeDeliveryAudioSubtype, type CueTrigger } from "../types.ts";

export function synthTransportLaunch(v: VoiceRenderCtx): void {
    play(v, "inward", 0.42);
    play(v, "surf", 0.43, { at: 0.026, pan: 0.16 });
    play(v, "spray", 0.36, { at: 0.092, pan: -0.24 });
}

export function synthTransportLanded(v: VoiceRenderCtx): void {
    play(v, "fall", 0.35);
    play(v, "thump", 0.47, { at: 0.014 });
    play(v, "soil", 0.23, { at: 0.094, length: 0.32 });
}

export function synthFleetOrder(v: VoiceRenderCtx, t: CueTrigger): void {
    const patrol = t.subtype === FleetOrderSubtype.Patrol;
    pod(v, patrol ? 351 : 315, 0.49);
    play(v, "spray", 0.31, { at: 0.009, pan: -0.18 });
    if (patrol) play(v, "answer", 0.29, { at: 0.09, rate: 1.19, pan: 0.23 });
}

export function synthFleetRecallOrScuttle(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === FleetOrderSubtype.Scuttle) {
        play(v, "sink", 0.61, { rate: 1.23 });
        play(v, "fall", 0.33, { at: 0.059 });
    } else {
        play(v, "inward", 0.41);
        play(v, "answer", 0.38, { at: 0.07 });
        pod(v, 217, 0.38, 0.128);
    }
}

export function synthWarshipSpawned(v: VoiceRenderCtx): void {
    play(v, "root", 0.58);
    play(v, "surf", 0.43, { at: 0.015, rate: 0.84 });
    play(v, "rise", 0.39, { at: 0.093, rate: 1.21 });
    play(v, "spray", 0.29, { at: 0.208 });
}

export function synthNavalShot(v: VoiceRenderCtx): void {
    play(v, "rupture", 0.54, { rate: 1.48, spread: 0.1, length: 0.19 });
    pod(v, 144, 0.55);
    play(v, "pollen", 0.23, { at: 0.007 });
}

export function synthNavalImpact(v: VoiceRenderCtx): void {
    play(v, "thump", 0.46, { length: 0.23, spread: 0.11 });
    play(v, "bloom", 0.37, { at: 0.011, rate: 1.41, spread: 0.12 });
}

export function synthNavalSink(v: VoiceRenderCtx): void {
    play(v, "rupture", 0.39, { length: 0.4 });
    play(v, "sink", 0.71, { rate: 0.79 });
    play(v, "surf", 0.44, { at: 0.081, rate: 0.76 });
    play(v, "fall", 0.34, { at: 0.229, rate: 0.82 });
}

export function synthTradeDelivered(v: VoiceRenderCtx, t: CueTrigger): void {
    if (t.subtype === TradeDeliveryAudioSubtype.Cart) {
        pod(v, 493, 0.34, 0, 0, 0.083);
        play(v, "pollen", 0.14, { rate: 1.38, length: 0.074 });
        return;
    }
    const richness = 0.55 + 0.59 * t.intensity;
    pod(v, 493, 0.6 * richness, 0, -0.33);
    play(v, "fall", 0.44 * richness, { at: 0.023 });
    play(v, "chirp", 0.32 * richness, { at: 0.077, pan: 0.32 });
    if (t.intensity > 0.45) {
        pod(v, 774, 0.38, 0.224, 0.35);
        trill(v, 2100, 0.186, 0.338, 0.55);
    }
    if (t.intensity > 0.65) {
        pod(v, 1040, 0.22, 0.281, -0.37);
        play(v, "spray", 0.21, { at: 0.436, pan: -0.29 });
    }
}

export function synthTradeCaptured(v: VoiceRenderCtx, t: CueTrigger): void {
    play(v, "rupture", 0.39, { length: 0.148, rate: 1.54 });
    play(v, "surf", 0.34, { rate: 1.32 });
    if (t.subtype === 0) play(v, "croak", 0.48, { at: 0.047 });
    else {
        play(v, "call", 0.39, { at: 0.041 });
        play(v, "spray", 0.32, { at: 0.103 });
    }
}
