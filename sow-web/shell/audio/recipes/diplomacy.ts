import { play, type VoiceRenderCtx } from "../dsp.ts";
import { fold, pod, sprout, trill } from "../instruments.ts";
import {
    AbilityAudioFamily,
    BetrayalSubtype,
    EmoteAudioKind,
    ResourceAudioSubtype,
    type CueTrigger,
} from "../types.ts";

export function synthAllianceRequest(v: VoiceRenderCtx): void {
    pod(v, 323, 0.44, 0, -0.18);
    play(v, "call", 0.41, { at: 0.059, pan: 0.22, rate: 1.14 });
    trill(v, 1650, 0.14, 0.157, 0.37);
}

export function synthAllianceFormed(v: VoiceRenderCtx): void {
    // Two separate calls meet in a single resonant bloom.
    play(v, "call", 0.43, { pan: -0.51 });
    play(v, "answer", 0.4, { at: 0.141, pan: 0.51 });
    play(v, "canopy", 0.32, { at: 0.104, rate: 1.29 });
    play(v, "bloom", 0.33, { at: 0.229 });
    pod(v, 393, 0.43, 0.247);
}

export function synthAllianceEnded(v: VoiceRenderCtx): void {
    play(v, "inward", 0.4);
    play(v, "fall", 0.26, { at: 0.038, pan: -0.4 });
    play(v, "croak", 0.41, { at: 0.099, pan: 0.4 });
}

export function synthBetrayal(v: VoiceRenderCtx, t: CueTrigger): void {
    const victim = t.subtype === BetrayalSubtype.Victim;
    play(v, "rupture", victim ? 0.65 : 0.4, { length: 0.31, rate: 1.16 });
    play(v, "sink", 0.62, { rate: victim ? 0.81 : 1.18 });
    play(v, "answer", 0.43, { pan: -0.27 });
    if (victim) {
        play(v, "cicada", 0.24, { at: 0.099, pan: 0.27 });
        play(v, "croak", 0.54, { at: 0.19, rate: 0.76 });
    }
}

export function synthResourceTransfer(v: VoiceRenderCtx, t: CueTrigger): void {
    switch (t.subtype) {
        case ResourceAudioSubtype.Rejected:
            return fold(v, 0.4);
        case ResourceAudioSubtype.HelpCall:
            play(v, "call", 0.55, { pan: -0.26 });
            trill(v, 1340, 0.3, 0.09, 0.31);
            break;
        case ResourceAudioSubtype.Requested:
            pod(v, 324, 0.43);
            play(v, "chirp", 0.28, { at: 0.061 });
            break;
        case ResourceAudioSubtype.Received:
            play(v, "fall", 0.32, { pan: -0.33 });
            sprout(v, 253, 0.34, 0.047, 0.166, 3);
            break;
        default:
            pod(v, 458, 0.42);
            play(v, "spray", 0.32, { at: 0.033, pan: 0.31 });
    }
}

export function synthHeroAbility(v: VoiceRenderCtx, t: CueTrigger): void {
    switch (t.subtype) {
        case AbilityAudioFamily.Strength:
            play(v, "thump", 0.61);
            play(v, "rupture", 0.44, { length: 0.26 });
            break;
        case AbilityAudioFamily.Conquest:
            play(v, "rise", 0.51);
            play(v, "soil", 0.36, { at: 0.09 });
            break;
        case AbilityAudioFamily.Income:
            sprout(v, 289, 0.39, 0, 0.2, 4);
            play(v, "spray", 0.3, { at: 0.13 });
            break;
        case AbilityAudioFamily.Tower:
            play(v, "inward", 0.51);
            play(v, "call", 0.49, { at: 0.078, rate: 1.33 });
            break;
        case AbilityAudioFamily.City:
            play(v, "canopy", 0.29, { rate: 1.38 });
            pod(v, 213, 0.52);
            break;
        case AbilityAudioFamily.Losses:
            play(v, "fall", 0.36);
            play(v, "croak", 0.45, { at: 0.04 });
            break;
        case AbilityAudioFamily.Alliance:
            play(v, "call", 0.44, { pan: -0.29 });
            play(v, "answer", 0.41, { at: 0.12, pan: 0.29 });
            break;
        case AbilityAudioFamily.Retreat:
            play(v, "sink", 0.41, { rate: 1.5 });
            play(v, "inward", 0.38, { at: 0.046 });
            break;
        case AbilityAudioFamily.Naval:
            play(v, "surf", 0.46);
            play(v, "bloom", 0.32, { at: 0.067 });
            break;
    }
    trill(v, 1130 + 94 * t.subtype, 0.19, 0.134);
}

export function synthEmote(v: VoiceRenderCtx, t: CueTrigger): void {
    switch (t.subtype) {
        case EmoteAudioKind.Help:
            play(v, "call", 0.43);
            trill(v, 1420, 0.23, 0.121);
            break;
        case EmoteAudioKind.Threat:
            play(v, "croak", 0.51, { rate: 0.83 });
            play(v, "cicada", 0.22, { at: 0.06 });
            break;
        case EmoteAudioKind.Celebrate:
            sprout(v, 290, 0.34, 0, 0.146, 3);
            trill(v, 2020, 0.21, 0.097);
            break;
        default:
            pod(v, 420, 0.41);
            play(v, "chirp", 0.29, { at: 0.048, rate: 1.36 });
    }
}
