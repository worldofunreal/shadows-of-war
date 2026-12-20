import { clamp, play, type Sound, type VoiceRenderCtx } from "../dsp.ts";
import { pod, trill } from "../instruments.ts";
import { ERA_PERK_KEYS, type CueTrigger, type EraPerkKey } from "../types.ts";

interface Era {
    opening: Sound;
    answer: Sound;
    rate: number;
    beat: number;
}

// The colony keeps the same pulse through history. Only one answering
// gesture per era, with the classical call from the Micelio audition at unity.
const eras: readonly Era[] = [
    { opening: "soil", answer: "cicada", rate: 0.88, beat: 0.18 },
    { opening: "bloom", answer: "chirp", rate: 1, beat: 0.15 },
    { opening: "rupture", answer: "croak", rate: 0.84, beat: 0.17 },
    { opening: "surf", answer: "trill", rate: 1.13, beat: 0.146 },
    { opening: "cicada", answer: "rise", rate: 0.94, beat: 0.132 },
    { opening: "inward", answer: "sink", rate: 0.81, beat: 0.156 },
    { opening: "spray", answer: "call", rate: 1.19, beat: 0.129 },
    { opening: "fall", answer: "canopy", rate: 1.31, beat: 0.141 },
];

export function synthUiEraAdvance(v: VoiceRenderCtx, t: CueTrigger): void {
    const { opening, answer, rate, beat } = eras[clamp(Math.round(t.subtype), 0, eras.length - 1)];
    play(v, "root", 0.53, { rate, spread: 0.006 });
    play(v, "canopy", 0.23, { rate, spread: 0.006 });
    play(v, opening, 0.24, { rate, length: 0.51 });
    play(v, "call", 0.34, { rate: rate * 0.73, pan: -0.24 });
    trill(v, 1090 * rate, 0.14, 0.025, 0.26);
    play(v, "answer", 0.22, { rate, at: beat * 2, pan: 0.29 });
    pod(v, 292 * rate, 0.22, beat * 3, -0.18);
    play(v, answer, 0.24, { at: beat * 5, rate, pan: -0.21, length: 0.65 });
    play(v, "thump", 0.38, { at: beat * 8, rate, spread: 0.008 });
    play(v, "spray", 0.21, { at: beat * 8 + 0.016, rate });
}

// Keep every policy tied to its historical era, even for later additions
// whose numeric IDs are not grouped in threes. The pick and impact form a pair.
const policies: Record<EraPerkKey, [number, Sound]> = {
    terra_nullius: [0, "soil"],
    good_fences: [0, "inward"],
    squatters_rights: [0, "spray"],
    civilizing_mission: [1, "call"],
    spoils_of_war: [1, "fall"],
    bread_and_circuses: [1, "chirp"],
    divine_right: [2, "rise"],
    feudal_obligations: [2, "answer"],
    royal_treasury: [2, "spray"],
    tactical_withdrawal: [3, "croak"],
    hold_the_line: [3, "thump"],
    maritime_economy: [3, "surf"],
    mass_mobilization: [4, "bloom"],
    perimeter_doctrine: [4, "inward"],
    coal_and_steel: [4, "rupture"],
    peaceful_atom: [5, "canopy"],
    mechanized_advance: [5, "cicada"],
    impenetrable_terrain: [5, "soil"],
    shock_and_awe: [6, "rupture"],
    trade_corridors: [7, "spray"],
    military_industrial_complex: [6, "rise"],
    end_of_history: [7, "sink"],
    mission_accomplished: [6, "chirp"],
    overpressure: [7, "bloom"],
    proudly_landlocked: [3, "soil"],
};

export function synthUiEraPerk(v: VoiceRenderCtx, t: CueTrigger): void {
    const key = ERA_PERK_KEYS[Math.round(t.subtype)] ?? ERA_PERK_KEYS[0];
    const [era, voice] = policies[key];
    const { rate, beat } = eras[era];
    const impact = t.intensity >= 0.75;
    if (impact) {
        pod(v, 336 * rate, 0.41);
        play(v, voice, 0.34, { rate, at: 0.022, length: 0.42 });
        play(v, "pollen", 0.18, { at: beat });
    } else {
        play(v, "inward", 0.28, { rate });
        play(v, voice, 0.25, { rate: rate * 1.19, at: 0.051, length: 0.22 });
    }
}
