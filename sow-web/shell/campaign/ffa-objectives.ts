import type { CampaignRecord, CampaignStep } from "./types.ts";

// These are presentation cues, not edges. One lesson can reuse a cue or go
// back to a prerequisite without replaying its dialogue or its rewards.
export const lessons = {
    deployment: ["intro", "spawn", "landed", "countdown"],
    camera: ["zoom_in", "pan", "home", "zoom"],
    // Expanding and attacking are one action, so they are one lesson.
    expansion: ["expand", "attack_tribe"],
    combat: ["ratio"],
    development: [
        "city_intro",
        "city_place",
        "city_ready",
        "tower_place",
        "tower_ready",
        "era2_intro",
        "city_select_era2",
        "city_era2",
        "city_era2_ready",
        "farm_place",
        "farm_ready",
        "trading_place",
        "trading_ready",
        "era_offer",
    ],
    diplomacy: [
        "diplomacy_intro",
        "calakmul_menu",
        "calakmul_request",
        "calakmul_allied",
        "calakmul_betray",
        "tikal_menu",
        "tikal_request",
        "tikal_allied",
        "tikal_transfer_menu",
        "tikal_transfer_choose",
        "tikal_transfer_send",
        "betray_tikal",
        "attack_tikal",
    ],
    navigation: ["boat_intro", "cross"],
    naval: [
        "naval_intro",
        "coast_city_place",
        "coast_city_ready",
        "port_place",
        "port_ready",
        "warship_queue",
        "warship_ready",
        "warship_select",
        "warship_move_mode",
        "warship_move",
        "warship_arrive",
        "warship_patrol",
    ],
    nuclear: [
        "nuclear_era_intro",
        "city_select_nuclear",
        "city_to_nuclear",
        "nuclear_camp_intro",
        "camp_place",
        "camp_ready",
        "camp_select_era6",
        "camp_to_atom",
        "rankings_open",
        "rankings_focus",
        "rankings_close",
        "atom_select",
        "atom_launch",
        "atom_watch",
        "camp_select_hydrogen",
        "camp_to_hydrogen",
        "hydrogen_select",
        "hydrogen_launch",
        "hydrogen_watch",
        "camp_select_mirv",
        "camp_to_mirv",
        "mirv_select",
        "mirv_launch",
        "mirv_watch",
    ],
    victory: ["automator_intro", "automator_open", "automator_config", "automator_close", "dominate", "end"],
};
const prefix = "deploy_ffa_";
const objectiveFor = new Map(
    Object.entries(lessons).flatMap(([name, cues]) => cues.map((cue) => [prefix + cue, name] as const)),
);

export function adaptiveFFA(definition: CampaignRecord) {
    return definition.episode_id === "deploy_ffa" && Array.isArray(definition.objectives);
}

export function createFfaObjectives(initialLearned?: Iterable<string>) {
    const learned = new Set<string>(initialLearned || []);
    let retryLanding = 0,
        retryPort = 0;
    let retryStrike = 0;
    let betrayalPromptSeen = false;
    // A fresh board keeps the lessons, not the previous board's buildings.
    let restoreCity = learned.has("development");
    let holdStepId: string | null = null;
    let holdUntilMs = 0;
    let watchStepId: string | null = null;
    let watchEnteredAt = 0;
    let sawNukeInFlight = false;
    let boatSentAt = 0;
    let sawBoatInFlight = false;
    let rankingsFocusedAt = 0;
    let rankingsArrivedAt = 0;

    function shouldHoldAfterComplete(step: CampaignStep, cue: string): boolean {
        // A paused guide (e.g. the troop slider) may have no more HUD frames.
        if (step.type === "scene" || step.pause_game) return false;
        if (
            cue === "spawn" ||
            cue === "countdown" ||
            cue === "era_offer" ||
            cue === "home" ||
            cue === "pan" ||
            cue === "expand" ||
            cue === "zoom" ||
            cue === "zoom_in" ||
            cue === "rankings_open" ||
            cue === "rankings_focus" ||
            cue === "rankings_close" ||
            cue === "automator_open" ||
            cue === "automator_config" ||
            cue === "automator_close" ||
            cue === "warship_select" ||
            cue === "warship_move_mode" ||
            cue.endsWith("_menu") ||
            cue.endsWith("_choose") ||
            cue.endsWith("_select") ||
            cue.includes("_select_") ||
            cue.endsWith("_ready") ||
            cue.endsWith("_launch") ||
            cue.endsWith("_place")
        ) {
            return false;
        }
        return true;
    }

    function choose(f: CampaignRecord, ui: CampaignRecord, active: string, satisfied: boolean) {
        const dead = (role: string) =>
            f.eliminated_faction_ids?.includes(role) || f.defeated_faction_ids?.includes(role);
        const ready = f.ready || {},
            busy = f.busy || {};
        const selected = (building: CampaignRecord) => building && building.id === f.selected_building_id;
        const seconds = Number(f.elapsed_seconds || 0);
        if (!learned.has("intro")) return "intro";
        if (!f.deployed) return "spawn";
        if (!learned.has("landed")) return "landed";
        if (f.deployment_active) return "countdown";
        if (f.era_offer_open) return "era_offer";

        if (satisfied && lessons.camera.includes(active)) {
            if (active === "home" && f.camera_motion_active) return "home";
            learned.add(active);
        }
        if (
            !f.camera_pan_goal_tiles &&
            f.guide_focus === "pan" &&
            !f.pan_target_player_id &&
            (f.camera_drag_events || f.camera_key_pan_events)
        )
            learned.add("pan");
        const gesture = lessons.camera.find((cue) => !learned.has(cue));
        if (gesture) return gesture;

        // One tap outside the border teaches it, whoever owns that land.
        if (satisfied && (active === "expand" || active === "attack_tribe")) learned.add("expansion_done");
        if (f.manual_expansions || f.manual_attacks) learned.add("expansion_done");
        if (!learned.has("expansion_done")) {
            if (!learned.has("expansion") && (f.guide_focus !== "expansion" || f.can_expand)) return "expand";
            // A boxed-in spawn only has neighbors: the same tap, aimed at one.
            learned.add("expansion");
            return "attack_tribe";
        }
        if (ui.attack_ratio && Number(f.attack_ratio) >= 0.2 - 0.005) learned.add("ratio");
        if (!learned.has("ratio")) return "ratio";
        learned.add("combat");

        if (restoreCity) {
            if (!ready.City) return busy.City ? "city_ready" : "city_place";
            restoreCity = false;
        }
        if (!learned.has("development")) {
            if (!learned.has("city_intro")) return "city_intro";
            if (!ready.City)
                return busy.City?.level >= 1 ? "city_era2_ready" : busy.City ? "city_ready" : "city_place";
            if (!ready.Tower && !busy.Tower) return "tower_place";
            if (!ready.Tower) return "tower_ready";
            if (ready.City.level < 2) {
                if (!learned.has("era2_intro")) return "era2_intro";
                if (busy.City && busy.City.level >= ready.City.level) return "city_era2_ready";
                return selected(ready.City) ? "city_era2" : "city_select_era2";
            }
            if (!ready.Farm && !busy.Farm) return "farm_place";
            if (!ready.Farm) return "farm_ready";
            if (!ready.TradingPost && !busy.TradingPost) return "trading_place";
            if (!ready.TradingPost) return "trading_ready";
            if (!f.manual_builds) return "city_place";
            learned.add("development");
        }

        if (!learned.has("diplomacy")) {
            // Opening the explanation is not proof of a betrayal. The player
            // can decline, and territory can change while the menu is open.
            if (active === "attack_tikal" && f.betrayal_prompt) {
                betrayalPromptSeen = true;
                return active;
            }
            if (active === "attack_tikal" && betrayalPromptSeen) {
                betrayalPromptSeen = false;
                if (f.live_allies?.includes("second_ally") && !ui.betrayal_confirmed)
                    learned.add("betrayal_skipped");
            }
            if (
                !learned.has("diplomacy_intro") &&
                !learned.has("calakmul_betray") &&
                (!dead("first_ally") || !dead("second_ally"))
            ) {
                return "diplomacy_intro";
            }

            if (!dead("first_ally") && !learned.has("calakmul_betray")) {
                if (!f.live_allies?.includes("first_ally")) {
                    if (!f.hostile_faction_ids?.includes("first_ally")) {
                        if (f.alliance_request_faction_ids?.includes("first_ally")) {
                            return "calakmul_allied";
                        }
                        return f.menu_role === "first_ally" ? "calakmul_request" : "calakmul_menu";
                    }
                }
            }
            if (
                !dead("second_ally") &&
                !learned.has("betray_tikal") &&
                (f.live_allies?.includes("second_ally") || Number(f.any_allies_count || 0) < 2)
            ) {
                if (!f.live_allies?.includes("second_ally")) {
                    if (!f.hostile_faction_ids?.includes("second_ally")) {
                        if (f.alliance_request_faction_ids?.includes("second_ally")) {
                            return "tikal_allied";
                        }
                        return f.menu_role === "second_ally" ? "tikal_request" : "tikal_menu";
                    }
                } else if (!f.resource_transfers_by_recipient_faction_id?.["second_ally"]?.total) {
                    if (f.transfer_role === "second_ally") return "tikal_transfer_send";
                    return f.menu_role === "second_ally"
                        ? "tikal_transfer_choose"
                        : "tikal_transfer_menu";
                }
            }
            if (
                !dead("first_ally") &&
                !learned.has("calakmul_betray") &&
                (f.live_allies?.includes("first_ally") || active === "calakmul_betray")
            ) {
                return "calakmul_betray";
            }
            const canBetrayTikal = Array.isArray(f.bordering_faction_ids)
                ? f.bordering_faction_ids.includes("second_ally")
                : Boolean(f.contact_faction_ids?.includes("second_ally"));
            if (!dead("second_ally") && f.live_allies?.includes("second_ally")) {
                const unavailable = f.menu_role === "second_ally" && f.menu_attack_enabled === false;
                if (canBetrayTikal && !unavailable && !learned.has("betrayal_skipped") &&
                    !ui.betrayal_cancelled) {
                    return learned.has("betray_tikal") ? "attack_tikal" : "betray_tikal";
                }
                learned.add("betrayal_skipped");
            } else if (active === "attack_tikal" && ui.betrayal_confirmed) {
                learned.add("attack_tikal");
            }
            learned.add("diplomacy");
        }

        // A map probe is asynchronous. An old HUD with no anchor is not a
        // negative answer. Retry unreachable water later, without blocking land.
        if (
            !learned.has("cross_landed") &&
            (!f.manual_transports || active === "cross") &&
            f.has_shore &&
            seconds >= retryLanding &&
            !f.placing &&
            !(f.warships_owned && (!f.warship_move_orders || !f.warship_patrol_orders))
        ) {
            if (f.manual_transports) {
                if (!boatSentAt) boatSentAt = Date.now();
                if (f.boats_in_flight) {
                    sawBoatInFlight = true;
                    return "cross";
                }
                if (!sawBoatInFlight && Date.now() - boatSentAt < 2500) {
                    return "cross";
                }
                learned.add("cross_landed");
            } else {
                if (f.guide_focus !== "navigation" || f.landing) {
                    if (!learned.has("boat_intro")) return "boat_intro";
                    boatSentAt = 0;
                    sawBoatInFlight = false;
                    return "cross";
                }
                retryLanding = seconds + 30;
            }
        }
        if (satisfied && active === "warship_patrol") learned.add("naval");
        if (f.warship_move_orders && f.warship_patrol_orders) learned.add("naval");
        if (!learned.has("naval")) {
            if (f.warships_owned) {
                if (!f.warships_selected) return "warship_select";
                if (!f.warship_move_orders)
                    return f.warship_move_targeting ? "warship_move" : "warship_move_mode";
                return f.warship_move_settled ? "warship_patrol" : "warship_arrive";
            }
            if (ready.Port || busy.Port || (f.has_shore && seconds >= retryPort && (!f.placing || f.guide_focus === "naval"))) {
                if (!learned.has("naval_intro")) return "naval_intro";
            }
            if (ready.Port) return ready.Port.queued ? "warship_ready" : "warship_queue";
            if (busy.Port) return "port_ready";
            if (f.has_shore && seconds >= retryPort && (!f.placing || f.guide_focus === "naval")) {
                if (f.guide_focus !== "naval" || f.port_site_ready) return "port_place";
                if (busy.City) return "coast_city_ready";
                if (f.coast_city_needed) return "coast_city_place";
                retryPort = seconds + 30;
            }
        }

        const weapons = [
            ["atom", "AtomBomb", "era6"],
            ["hydrogen", "HydrogenBomb", "hydrogen"],
            ["mirv", "MIRV", "mirv"],
        ];
        for (const [index, [name, kind, select]] of weapons.entries()) {
            const watchId = name + "_watch";
            if (learned.has(watchId)) continue;
            if (f.manual_nukes?.includes(kind)) {
                if (!learned.has(watchId)) {
                    if (active !== watchId) {
                        watchStepId = watchId;
                        watchEnteredAt = Date.now();
                        sawNukeInFlight = Boolean(f.nukes_in_flight);
                        return watchId;
                    }
                    if (watchStepId !== watchId) {
                        watchStepId = watchId;
                        watchEnteredAt = Date.now();
                        sawNukeInFlight = Boolean(f.nukes_in_flight);
                    }
                    if (f.nukes_in_flight) {
                        sawNukeInFlight = true;
                        return watchId;
                    }
                    if (!sawNukeInFlight && Date.now() - watchEnteredAt < 3500) {
                        return watchId;
                    }
                    if (!satisfied) return watchId;
                    learned.add(watchId);
                }
                continue;
            }
            if (!ready.City || ready.City.level < 8) {
                if (!learned.has("nuclear_era_intro")) return "nuclear_era_intro";
                if (!ready.City && !busy.City) return "city_place";
                if (busy.City && (!ready.City || busy.City.level >= ready.City.level)) return "city_to_nuclear";
                return selected(ready.City) ? "city_to_nuclear" : "city_select_nuclear";
            }
            const camp = ready.MilitaryCamp;
            if (!learned.has("nuclear_camp_intro") && (!camp || camp.cap < 8 || camp.level < 6)) {
                return "nuclear_camp_intro";
            }
            if (
                busy.MilitaryCamp?.cap >= 8 &&
                (!camp || camp.cap < 8 || (busy.MilitaryCamp.level >= camp.level && camp.level < index + 6))
            )
                return "camp_ready";
            if (!camp || camp.cap < 8) return "camp_place";
            if (camp.level < index + 6) return selected(camp) ? "camp_to_" + name : "camp_select_" + select;
            if (!learned.has("rankings")) {
                if (f.leaderboard_open) {
                    if (!learned.has("rankings_focus")) {
                        if (!ui.rankings_second) {
                            rankingsFocusedAt = 0;
                            rankingsArrivedAt = 0;
                            return "rankings_focus";
                        }
                        const now = Date.now();
                        if (!rankingsFocusedAt) rankingsFocusedAt = now;
                        const settled = !f.camera_motion_active || now - rankingsFocusedAt >= 1500;
                        if (!settled) return "rankings_focus";
                        if (!rankingsArrivedAt) rankingsArrivedAt = now;
                        if (now - rankingsArrivedAt < 1000) return "rankings_focus";
                        learned.add("rankings_focus");
                    }
                    return "rankings_close";
                }
                if (learned.has("rankings_focus") || ui.rankings_second) {
                    learned.add("rankings_focus");
                    learned.add("rankings");
                } else {
                    return "rankings_open";
                }
            }
            if (f.leaderboard_open) {
                return "rankings_close";
            }
            if (f.selected_nuke !== kind) return name + "_select";
            if (f.guide_focus === "strike" && !f.strike_target) retryStrike = seconds + 5;
            if (seconds < retryStrike) break;
            return name + "_launch";
        }
        if (!learned.has("automator_intro")) return "automator_intro";
        if (!learned.has("automator_config")) {
            if (!f.council_open) return "automator_open";
            const nukesOn = Number.isInteger(f.council_mask) && (Number(f.council_mask) & 1024) === 0;
            if (nukesOn || ui.hud_council_nukes_on || f.council_configured) {
                learned.add("automator_open");
                learned.add("automator_config");
            } else {
                return "automator_config";
            }
        }
        if (!learned.has("automator_close")) {
            if (f.council_open) return "automator_close";
            learned.add("automator_close");
        }
        return "dominate";
    }

    return {
        confirm(id: string) {
            learned.add(id.slice(prefix.length));
        },
        next(f: CampaignRecord, ui: CampaignRecord, step: CampaignStep, satisfied: boolean) {
            const cue = step.id.slice(prefix.length);
            const targetId = prefix + choose(f, ui, cue, satisfied);
            if (targetId === step.id || !satisfied || !shouldHoldAfterComplete(step, cue)) {
                if (holdStepId === step.id && targetId !== step.id) {
                    holdStepId = null;
                    holdUntilMs = 0;
                }
                return targetId;
            }
            const now = Date.now();
            if (holdStepId !== step.id) {
                holdStepId = step.id;
                holdUntilMs = now + (cue.endsWith("_watch") ? 1500 : 1300);
                return step.id;
            }
            if (now < holdUntilMs) {
                return step.id;
            }
            holdStepId = null;
            holdUntilMs = 0;
            return targetId;
        },
        objective(id: string) {
            return objectiveFor.get(id);
        },
        focus(id: string) {
            if (id.endsWith("_launch") || id.endsWith("_watch")) return "strike";
            if (id === prefix + "pan") return "pan";
            if (id.startsWith(prefix + "warship_") && !id.endsWith("_queue") && !id.endsWith("_ready"))
                return id === prefix + "warship_move" ? "fleet_move" : "fleet";
            return objectiveFor.get(id);
        },
        exportLearned() {
            return Array.from(learned);
        },
    };
}
