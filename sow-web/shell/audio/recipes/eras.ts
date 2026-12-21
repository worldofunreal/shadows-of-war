import { type VoiceRenderCtx } from "../dsp.ts";
import { ERA_PERK_KEYS, type CueTrigger, type EraPerkKey } from "../types.ts";
import { getEraAdvanceBuffer, getEraPerkBuffer, playStereoBuffer } from "../umbral.ts";

/**
 * Pure-code modal synthesis for all 8 eras, anchored on Umbral (Classical = 1:1).
 * Replaces Micelio textures in era transitions and policy selections.
 */
export function synthUiEraAdvance(v: VoiceRenderCtx, t: CueTrigger): void {
    const buffer = getEraAdvanceBuffer(v.ctx, Math.round(t.subtype));
    playStereoBuffer(v, buffer, 0.92);
}

// Keep every policy tied to its historical era (0..7) and give it a unique slot inside that era.
const policies: Record<EraPerkKey, readonly [number, number]> = {
    terra_nullius: [0, 0],
    good_fences: [0, 1],
    squatters_rights: [0, 2],
    civilizing_mission: [1, 0],
    spoils_of_war: [1, 1],
    bread_and_circuses: [1, 2],
    divine_right: [2, 0],
    feudal_obligations: [2, 1],
    royal_treasury: [2, 2],
    tactical_withdrawal: [3, 0],
    hold_the_line: [3, 1],
    maritime_economy: [3, 2],
    proudly_landlocked: [3, 3],
    mass_mobilization: [4, 0],
    perimeter_doctrine: [4, 1],
    coal_and_steel: [4, 2],
    peaceful_atom: [5, 0],
    mechanized_advance: [5, 1],
    impenetrable_terrain: [5, 2],
    shock_and_awe: [6, 0],
    military_industrial_complex: [6, 1],
    mission_accomplished: [6, 2],
    trade_corridors: [7, 0],
    end_of_history: [7, 1],
    overpressure: [7, 2],
};

export function synthUiEraPerk(v: VoiceRenderCtx, t: CueTrigger): void {
    const key = ERA_PERK_KEYS[Math.round(t.subtype)] ?? ERA_PERK_KEYS[0];
    const [era, slot] = policies[key];
    const impact = t.intensity >= 0.75;
    const buffer = getEraPerkBuffer(v.ctx, era, slot, impact);
    playStereoBuffer(v, buffer, impact ? 0.85 : 0.7);
}
