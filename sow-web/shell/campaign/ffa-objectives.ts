import type { CampaignRecord, CampaignSchoolCelebration, CampaignStep } from "./types.ts";

// Ordered tutorial schools celebrated once each when completed live.
export const SCHOOL_IDS = [
    "deployment",
    "camera",
    "expansion",
    "combat",
    "tribes",
    "diplomacy",
    "development",
    "navigation",
    "naval",
    "nuclear",
    "automator",
    "emojis",
] as const;
export type SchoolId = (typeof SCHOOL_IDS)[number];

// These are presentation cues, not edges. One lesson can reuse a cue or go
// back to a prerequisite without replaying its dialogue or its rewards.
export const lessons = {
    deployment: ["intro", "spawn", "countdown"],
    camera: ["camera_focus", "camera_intro", "zoom", "pan", "home", "zoom_in"],
    // Owner's expansion school: 3 guided taps teach expansion, then troops spread. A boxed-in spawn attacks instead.
    expansion: ["expand", "expand_watch", "attack_tribe"],
    combat: ["ratio_intro", "ratio"],
    // Tribes are the game's food: reach one, call the wilderness push back, then eat it.
    tribes: [
        "tribe_reach_intro",
        "tribe_reach",
        "tribe_recall",
        "tribe_attack",
        "tribe_conquer",
        "tribe_return_intro",
        "tribe_hunt",
        "tribe_hunt_2",
        "tribe_hunt_3",
        "tribe_eaten",
    ],
    diplomacy: [
        "diplomacy_intro",
        "ally_menu",
        "ally_request",
        "ally_pending",
        "ally_sealed",
        "offer_intro",
        "offer_accept",
        "offer_sealed",
        "resource_request_intro",
        "resource_decision",
        "betray_requested_intro",
        "betray_offering_intro",
        "betrayal_intro",
        "betrayal_help_intro",
        "betrayal_reach_offering",
        "betrayal_attack_offering",
        "betrayal_reach_requested",
        "betrayal_attack_requested",
        "allies_turn_offering",
        "allies_turn_requested",
    ],
    emojis: ["emote_help", "emote_threat"],
    development: [
        "city_intro",
        "city_place",
        "city_ready",
        "era2_intro",
        "city_select_era2",
        "city_era2",
        "city_era2_ready",
        "tower_intro",
        "tower_place",
        "tower_ready",
        "farm_intro",
        "farm_place",
        "farm_ready",
        "era3_intro",
        "city_select_era3",
        "city_era3",
        "city_era3_ready",
        "factory_intro",
        "factory_place",
        "factory_ready",
        "trading_intro",
        "trading_place",
        "trading_ready",
        "camp_school_intro",
        "camp_school_place",
        "camp_school_ready",
        "era_offer",
    ],
    navigation: ["boat_intro", "cross"],
    naval: [
        "naval_intro",
        "coast_city_intro",
        "coast_city_place",
        "coast_city_ready",
        "port_place",
        "port_ready",
        "warship_intro",
        "warship_queue",
        "warship_ready",
        "warship_select",
        "warship_orders_intro",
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
        "rankings_intro",
        "rankings_open",
        "rankings_focus",
        "rankings_close",
        "atom_intro",
        "atom_select",
        "atom_launch",
        "atom_watch",
        "camp_select_hydrogen",
        "camp_to_hydrogen",
        "hydrogen_intro",
        "hydrogen_select",
        "hydrogen_launch",
        "hydrogen_watch",
        "camp_select_mirv",
        "camp_to_mirv",
        "mirv_intro",
        "mirv_select",
        "mirv_launch",
        "mirv_watch",
    ],
    victory: [
        "automator_intro",
        "automator_open",
        "automator_config",
        "automator_close",
        "dominate_intro",
        "dominate",
        "end",
    ],
};
const prefix = "deploy_ffa_";
const AID_MILESTONE_CUES = [
    "city_era2_ready",
    "tower_ready",
    "farm_ready",
    "cross_landed",
    "factory_ready",
] as const;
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
    // A fresh board keeps the lessons, not the previous board's buildings.
    let restoreCity = learned.has("development");
    let holdStepId: string | null = null;
    let holdUntilMs = 0;
    let holdStartedMs = 0;
    let watchStepId: string | null = null;
    let watchEnteredAt = 0;
    let sawNukeInFlight = false;
    let boatSentAt = 0;
    let sawBoatInFlight = false;
    let rankingsFocusedAt = 0;
    let rankingsArrivedAt = 0;
    // When each aimed tap landed: the troops get a few seconds on screen before the next lesson.
    const tappedAt = new Map<string, number>();
    const WATCH_MS = 2400;
    let reachSince = 0;
    let tribesAtFind: number | null = null;
    let attackBase: number | null = null;
    const huntSince: Record<string, number> = {};
    const watching = (cue: string) => Date.now() - (tappedAt.get(cue) ?? 0) < WATCH_MS;
    const celebratedSchools = new Set<string>();
    let schoolsPrimed = false;
    let celebrationNonce = 0;
    let pendingCelebration: CampaignSchoolCelebration | null = null;

    function aidChoice(f: CampaignRecord): "accepted" | "rejected" | null {
        if (learned.has("aid_choice_rejected")) return "rejected";
        if (learned.has("aid_choice_accepted")) return "accepted";
        const rejected = f.resource_requests_rejected_faction_ids?.includes("requested_ally") === true;
        const accepted = f.resource_requests_accepted_faction_ids?.includes("requested_ally") === true;
        if (rejected === accepted) return null;
        const choice = rejected ? "rejected" : "accepted";
        const traitor = rejected ? "requested_ally" : "offering_ally";
        learned.add("aid_choice_" + choice);
        learned.add("aid_traitor_" + traitor);
        for (const cue of AID_MILESTONE_CUES) {
            if (!learned.has(cue)) learned.add("aid_pending_" + cue);
        }
        return choice;
    }

    function countPostAidLessons(): number {
        return AID_MILESTONE_CUES.filter((cue) => learned.has("aid_completed_" + cue)).length;
    }

    function firstBetrayalNext(f: CampaignRecord): string | null {
        if (!aidChoice(f) || learned.has("betrayal_done")) return null;
        for (const cue of AID_MILESTONE_CUES) {
            const pending = "aid_pending_" + cue;
            if (learned.has(pending) && learned.has(cue)) {
                learned.delete(pending);
                learned.add("aid_completed_" + cue);
            }
        }
        if (countPostAidLessons() < 2) return null;
        const traitor = learned.has("aid_traitor_requested_ally")
            ? "requested_ally"
            : "offering_ally";
        const dead = f.eliminated_faction_ids?.includes(traitor) || f.defeated_faction_ids?.includes(traitor);
        if (dead) {
            learned.add("betrayal_done");
            return null;
        }
        if (!f.live_allies?.includes(traitor)) {
            // If the pact ended outside this lesson, do not blame the other ally.
            if (f.hostile_faction_ids?.includes(traitor)) learned.add("betrayal_done");
            return null;
        }
        if (!f.campaign_assault_ready_faction_ids?.includes(traitor)) return null;
        const cue = traitor === "requested_ally" ? "betray_requested_intro" : "betray_offering_intro";
        if (!learned.has(cue)) return cue;
        learned.add("betrayal_done");
        return null;
    }

    function isSchoolComplete(id: SchoolId, f: CampaignRecord): boolean {
        switch (id) {
            case "deployment":
                return Boolean(f.deployed && !f.deployment_active);
            case "camera":
                return ["camera_focus", "zoom", "pan", "zoom_in", "home"].every((cue) => learned.has(cue));
            case "expansion":
                return learned.has("expansion_done");
            case "combat":
                return learned.has("combat");
            case "tribes":
                return (
                    learned.has("tribes") &&
                    (learned.has("tribe_conquer") || learned.has("tribe_eaten"))
                );
            case "diplomacy":
                return (
                    learned.has("diplomacy") &&
                    learned.has("betrayal_done") &&
                    learned.has("player_betrayal_done")
                );
            case "development":
                return learned.has("development");
            case "navigation":
                return learned.has("cross_landed");
            case "naval":
                return learned.has("naval");
            case "nuclear":
                return learned.has("mirv_watch");
            case "automator":
                return learned.has("automator_config") && learned.has("automator_close");
            case "emojis":
                return lessons.emojis.every((cue) => learned.has(cue));
        }
    }

    function recordSchoolCompletions(f: CampaignRecord) {
        if (!schoolsPrimed) {
            schoolsPrimed = true;
            for (let i = 0; i < SCHOOL_IDS.length; i++) {
                const id = SCHOOL_IDS[i];
                const priorComplete = SCHOOL_IDS.slice(0, i).every(
                    (prior) => celebratedSchools.has(prior) || isSchoolComplete(prior, f),
                );
                if (isSchoolComplete(id, f) && (id !== "emojis" || priorComplete)) {
                    celebratedSchools.add(id);
                }
            }
            return;
        }
        for (let i = 0; i < SCHOOL_IDS.length; i++) {
            const id = SCHOOL_IDS[i];
            if (celebratedSchools.has(id)) continue;
            if (!isSchoolComplete(id, f)) continue;
            if (
                id === "emojis" &&
                !SCHOOL_IDS.slice(0, i).every(
                    (prior) => celebratedSchools.has(prior) || isSchoolComplete(prior, f),
                )
            )
                continue;
            celebratedSchools.add(id);
            pendingCelebration = {
                id,
                index: i + 1,
                total: SCHOOL_IDS.length,
                nonce: ++celebrationNonce,
            };
        }
    }

    function isCameraReactionCue(cue: string): boolean {
        return cue === "zoom" || cue === "pan" || cue === "home" || cue === "zoom_in";
    }

    function shouldHoldAfterComplete(step: CampaignStep, cue: string): boolean {
        if (isCameraReactionCue(cue)) return true;
        // A paused guide (e.g. the troop slider) may have no more HUD frames.
        if (step.type === "scene" || step.pause_game) return false;
        if (
            cue === "spawn" ||
            cue === "countdown" ||
            cue === "era_offer" ||
            cue === "expand" ||
            cue === "expand_watch" ||
            cue === "tribe_recall" ||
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
        if (f.deployment_active) return "countdown";
        const busyWithPlacement =
            Boolean(f.placing) ||
            Boolean(f.building_panel_open) ||
            ["city_place", "tower_place", "farm_place", "factory_place", "trading_place", "camp_school_place", "port_place", "coast_city_place"].includes(active);

        if (satisfied && lessons.camera.includes(active)) {
            if (active === "home" && f.camera_motion_active) return "home";
            learned.add(active);
        }
        if (!learned.has("camera_focus")) return "camera_focus";
        if (satisfied && lessons.emojis.includes(active)) learned.add(active);
        if (satisfied && active === "resource_decision") learned.add(active);
        if (
            satisfied &&
            ["city_era2_ready", "tower_ready", "farm_ready", "factory_ready"].includes(active)
        )
            learned.add(active);
        if (
            !f.camera_pan_goal_tiles &&
            f.guide_focus === "pan" &&
            !f.pan_target_player_id &&
            (f.camera_drag_events || f.camera_key_pan_events)
        )
            learned.add("pan");
        // Each dialogue announces what comes right after it (Jest #07: a promise, then something else).
        const gestures = lessons.camera.filter((cue) => !["camera_focus", "camera_intro"].includes(cue));
        const gesture = gestures.find((cue) => !learned.has(cue));
        if (gesture) {
            // Announce the camera lessons once, when they actually start, never to a player resuming halfway.
            if (!learned.has("camera_intro") && !gestures.some((cue) => learned.has(cue))) return "camera_intro";
            return gesture;
        }
        if (f.era_offer_open && !busyWithPlacement) return "era_offer";
        aidChoice(f);

        if (satisfied && active === "expand" && !learned.has("expand")) {
            learned.add("expand");
            tappedAt.set("expand", Date.now());
        }
        if (satisfied && active === "attack_tribe") learned.add("expansion_done");
        if (!learned.has("expansion_done")) {
            // A boxed-in spawn only has neighbors: the same tap, aimed at one.
            const boxedIn =
                (f.guide_focus === "expansion" || f.guide_focus === "expansion_follow") && !f.can_expand;
            // Walled in after at least one tap (no wilderness frontier left): the lesson is done, move on.
            if (boxedIn && Number(f.wilderness_orders_accepted || 0) > 0)
                for (const cue of ["expand", "expansion"]) learned.add(cue);
            if (!learned.has("expand")) {
                if (!boxedIn && !learned.has("expansion")) return "expand";
                learned.add("expansion");
                return "attack_tribe";
            }
            if (watching("expand")) return "expand_watch";
            learned.add("expansion_done");
        }
        // Recall any open-land push before building the City (free recall — Six Sky's hint says you can).
        if (!learned.has("tribe_recall")) {
            if (satisfied && active === "tribe_recall") learned.add("tribe_recall");
            else if (!f.expanding) learned.add("tribe_recall");
            else return "tribe_recall";
        }
        // Build the first City right after expanding so its Ancient Era policy offer lands before tribe combat.
        if (!ready.City && !learned.has("development")) {
            if (!learned.has("city_intro") && !busy.City) return "city_intro";
            return busy.City?.level >= 1 ? "city_era2_ready" : busy.City ? "city_ready" : "city_place";
        }
        if (!learned.has("tribes")) {
            const alive = ["tribe", "tribe_2", "tribe_3"].filter((role) => !dead(role));
            const bordering: string[] = Array.isArray(f.bordering_faction_ids)
                ? f.bordering_faction_ids
                : f.contact_faction_ids || [];
            // `tribe_found` marks a wilderness push to call back first; `tribe_spotted` has none.
            if (
                !learned.has("tribe_found") &&
                !learned.has("tribe_spotted") &&
                alive.some((role) => bordering.includes(role))
            )
                learned.add(f.expanding ? "tribe_found" : "tribe_spotted");
            const found = learned.has("tribe_found") || learned.has("tribe_spotted");
            // The troop-bar lesson lands after two hits on the first tribe, so the jump from a little to a lot is felt.
            if (found && learned.has("tribe_attack") && !learned.has("combat")) {
                const hits = Number(f.attacks) - (attackBase ?? Number(f.attacks));
                if (hits >= 2 || learned.has("tribe_conquer") || dead("tribe")) {
                    if (ui.attack_ratio && Number(f.attack_ratio) >= 0.25 - 0.005) learned.add("ratio");
                    if (!learned.has("ratio")) return learned.has("ratio_intro") ? "ratio" : "ratio_intro";
                    learned.add("combat");
                }
            }
            if (!found) {
                // A tribe out of reach (water, walled in) must not block the tutorial.
                if (!reachSince) reachSince = seconds;
                if (alive.includes("tribe") && seconds - reachSince < 120)
                    return learned.has("tribe_reach_intro") ? "tribe_reach" : "tribe_reach_intro";
                learned.add("tribes");
            } else if (!learned.has("tribe_conquer")) {
                if (satisfied && active === "tribe_recall") learned.add("tribe_recall");
                if (satisfied && active === "tribe_attack") learned.add("tribe_attack");
                if (learned.has("tribe_found") && !learned.has("tribe_recall")) {
                    if (f.expanding) return "tribe_recall";
                    learned.add("tribe_recall");
                }
                // Attack with everyone home: wait for the recalled troops.
                if (f.troops_returning && !learned.has("tribe_attack")) return "tribe_recall";
                // Eaten: one tribe fewer than when it was found.
                tribesAtFind ??= alive.length;
                if (alive.length < tribesAtFind) learned.add("tribe_conquer");
                else {
                    if (!learned.has("tribe_attack")) attackBase ??= Number(f.attacks);
                    return learned.has("tribe_attack") ? "tribe_conquer" : "tribe_attack";
                }
            }
            // Only explain troop return right after the player actually defeats a tribe (not if an AI ate one).
            if (learned.has("tribe_conquer")) {
                const playerDefeatedTribe = ["tribe", "tribe_2", "tribe_3"].some((role) =>
                    f.defeated_faction_ids?.includes(role),
                );
                if (playerDefeatedTribe && !learned.has("tribe_return_intro")) return "tribe_return_intro";
                for (const [role, cue] of [["tribe", "tribe_hunt"], ["tribe_2", "tribe_hunt_2"], ["tribe_3", "tribe_hunt_3"]]) {
                    if (learned.has(cue)) continue;
                    huntSince[cue] ??= seconds;
                    if (dead(role) || seconds - huntSince[cue] > 240) learned.add(cue);
                    else return cue;
                }
            }
            if (learned.has("tribe_conquer") && !learned.has("tribe_eaten")) return "tribe_eaten";
            learned.add("tribes");
        }

        if (restoreCity) {
            if (!ready.City) return busy.City ? "city_ready" : "city_place";
            restoreCity = false;
        }

        if (!learned.has("diplomacy")) {
            if (!learned.has("diplomacy_intro") && (!dead("offering_ally") || !dead("requested_ally")))
                return "diplomacy_intro";
            // The player asks for one alliance...
            if (
                !dead("requested_ally") &&
                !f.live_allies?.includes("requested_ally") &&
                !f.hostile_faction_ids?.includes("requested_ally")
            ) {
                if (f.alliance_request_faction_ids?.includes("requested_ally")) return "ally_pending";
                return f.menu_role === "requested_ally" ? "ally_request" : "ally_menu";
            }
            // A sealed alliance gets its own beat (the camera travels to that ally) before the next lesson.
            if (f.live_allies?.includes("requested_ally") && !learned.has("ally_sealed")) {
                if (active !== "ally_sealed") return "ally_sealed";
                learned.add("ally_sealed");
            }
            // ...and accepts another, so there are allies to lose later.
            if (
                !dead("offering_ally") &&
                !f.live_allies?.includes("offering_ally") &&
                !f.hostile_faction_ids?.includes("offering_ally")
            )
                return learned.has("offer_intro") ? "offer_accept" : "offer_intro";
            if (f.live_allies?.includes("offering_ally") && !learned.has("offer_sealed")) {
                if (active !== "offer_sealed") return "offer_sealed";
                learned.add("offer_sealed");
            }
            if (
                !dead("requested_ally") &&
                f.live_allies?.includes("requested_ally") &&
                !f.resource_requests_rejected_faction_ids?.includes("requested_ally") &&
                !f.resource_requests_accepted_faction_ids?.includes("requested_ally")
            ) {
                return learned.has("resource_request_intro")
                    ? "resource_decision"
                    : "resource_request_intro";
            }
            learned.add("diplomacy");
        }

        if (!learned.has("development")) {
            if (!learned.has("city_intro") && !ready.City && !busy.City) return "city_intro";
            if (!ready.City)
                return busy.City?.level >= 1 ? "city_era2_ready" : busy.City ? "city_ready" : "city_place";
            if (ready.City.level < 2) {
                if (!learned.has("era2_intro")) return "era2_intro";
                if (busy.City && busy.City.level >= ready.City.level) return "city_era2_ready";
                return selected(ready.City) ? "city_era2" : "city_select_era2";
            }
            // Era first, then districts: Towers are one of the structures taught after the upgrade.
            if (!ready.Tower && !busy.Tower) {
                return learned.has("tower_intro") ? "tower_place" : "tower_intro";
            }
            if (!ready.Tower) return "tower_ready";
            if (!ready.Farm && !busy.Farm) {
                return learned.has("farm_intro") ? "farm_place" : "farm_intro";
            }
            if (!ready.Farm) return "farm_ready";
            const betrayalAfterFarm = firstBetrayalNext(f);
            if (betrayalAfterFarm) return betrayalAfterFarm;
            // Complete the City upgrade after the first districts, before moving on.
            if (ready.City.level < 3) {
                if (!learned.has("era3_intro")) return "era3_intro";
                if (busy.City && busy.City.level >= ready.City.level) return "city_era3_ready";
                return selected(ready.City) ? "city_era3" : "city_select_era3";
            }

            // Break up the construction chain with a real crossing when this World map has shore.
            if (
                !learned.has("cross_landed") &&
                (!f.manual_transports || active === "cross") &&
                f.has_shore &&
                seconds >= retryLanding &&
                !f.placing &&
                !(ready.Port && f.warships_owned && (!f.warship_move_orders || !f.warship_patrol_orders))
            ) {
                if (f.manual_transports) {
                    if (!boatSentAt) boatSentAt = Date.now();
                    if (f.boats_in_flight) {
                        sawBoatInFlight = true;
                        return "cross";
                    }
                    if (!sawBoatInFlight && Date.now() - boatSentAt < 2500) return "cross";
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

            if (!ready.Factory && !busy.Factory) {
                return learned.has("factory_intro") ? "factory_place" : "factory_intro";
            }
            if (!ready.Factory) return "factory_ready";
            if (!ready.TradingPost && !busy.TradingPost) {
                return learned.has("trading_intro") ? "trading_place" : "trading_intro";
            }
            if (!ready.TradingPost) return "trading_ready";
            if (!ready.MilitaryCamp && !busy.MilitaryCamp) {
                return learned.has("camp_school_intro") ? "camp_school_place" : "camp_school_intro";
            }
            if (!ready.MilitaryCamp) return "camp_school_ready";
            if (!f.manual_builds) return "city_place";
            learned.add("development");
        }

        const betrayalAfterDevelopment = firstBetrayalNext(f);
        if (betrayalAfterDevelopment) return betrayalAfterDevelopment;

        // A map probe is asynchronous. An old HUD with no anchor is not a
        // negative answer. Retry unreachable water later, without blocking land.
        if (
            !learned.has("cross_landed") &&
            (!f.manual_transports || active === "cross") &&
            f.has_shore &&
            seconds >= retryLanding &&
            !f.placing &&
            !(ready.Port && f.warships_owned && (!f.warship_move_orders || !f.warship_patrol_orders))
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
        // Only the completed patrol lesson marks the school learned. Cumulative move/patrol
        // counters would skip the whole chain (coast City -> Port -> warship orders) on an
        // account that once ordered a ship without ever being taught it.
        if (!learned.has("naval")) {
            // An actionable coastal site teaches even when the shoreline flag is stale.
            const coastalSite = f.has_shore || f.port_site_ready || f.coast_city_needed;
            // Always teach building a coastal Port before warship orders, even if a warship already exists.
            if (!ready.Port && !busy.Port && coastalSite && seconds >= retryPort && (!f.placing || f.guide_focus === "naval")) {
                if (!learned.has("naval_intro")) return "naval_intro";
            }
            if (!ready.Port) {
                if (busy.Port) return "port_ready";
                if (coastalSite && seconds >= retryPort && (!f.placing || f.guide_focus === "naval")) {
                    if (f.guide_focus !== "naval" || f.port_site_ready) return "port_place";
                    if (busy.City) return "coast_city_ready";
                    if (f.coast_city_needed)
                        return learned.has("coast_city_intro") ? "coast_city_place" : "coast_city_intro";
                    retryPort = seconds + 30;
                }
            } else {
                if (f.warships_owned) {
                    if (!f.warships_selected) return "warship_select";
                    if (!f.warship_move_orders)
                        return f.warship_move_targeting
                            ? "warship_move"
                            : learned.has("warship_orders_intro")
                              ? "warship_move_mode"
                              : "warship_orders_intro";
                    return f.warship_move_settled ? "warship_patrol" : "warship_arrive";
                }
                if (ready.Port.queued) return "warship_ready";
                return learned.has("warship_intro") ? "warship_queue" : "warship_intro";
            }
        }

        const betrayalAfterNaval = firstBetrayalNext(f);
        if (betrayalAfterNaval) return betrayalAfterNaval;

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
                        if (now - rankingsArrivedAt < 350) return "rankings_focus";
                        learned.add("rankings_focus");
                    }
                    return "rankings_close";
                }
                if (learned.has("rankings_focus") || ui.rankings_second) {
                    learned.add("rankings_focus");
                    learned.add("rankings");
                } else {
                    return learned.has("rankings_intro") ? "rankings_open" : "rankings_intro";
                }
            }
            if (f.leaderboard_open) {
                return "rankings_close";
            }
            if (f.selected_nuke !== kind)
                return learned.has(name + "_intro") ? name + "_select" : name + "_intro";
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
        // Later, teach the player to break the pact with the ally who did not
        // betray them after the aid decision. Keep this separate from the
        // first betrayal and target only a living ally whose pact still exists.
        if (!learned.has("player_betrayal_done")) {
            const choice = aidChoice(f);
            const firstTraitor = learned.has("aid_traitor_requested_ally")
                ? "requested_ally"
                : learned.has("aid_traitor_offering_ally")
                  ? "offering_ally"
                  : choice === "rejected"
                    ? "requested_ally"
                    : "offering_ally";
            const remainingAlly = firstTraitor === "requested_ally" ? "offering_ally" : "requested_ally";
            const remainingAlive = !dead(remainingAlly);
            const remainingLive = f.live_allies?.includes(remainingAlly);
            const pactWasBroken = f.alliances_broken_faction_ids?.includes(remainingAlly);
            const roleSuffix = remainingAlly === "offering_ally" ? "offering" : "requested";
            const retaliationCue = "allies_turn_" + roleSuffix;

            if (remainingAlive && pactWasBroken) {
                if (
                    f.campaign_assault_ready_faction_ids?.includes(remainingAlly) &&
                    !learned.has(retaliationCue)
                )
                    return retaliationCue;
                learned.add("player_betrayal_done");
            } else if (remainingAlive && remainingLive) {
                const intro = firstTraitor === "requested_ally" ? "betrayal_intro" : "betrayal_help_intro";
                if (!learned.has(intro)) return intro;
                const bordering = Array.isArray(f.bordering_faction_ids)
                    ? f.bordering_faction_ids.includes(remainingAlly)
                    : Boolean(f.contact_faction_ids?.includes(remainingAlly));
                const unavailable = f.menu_role === remainingAlly && f.menu_attack_enabled === false;
                return bordering && !unavailable
                    ? "betrayal_attack_" + roleSuffix
                    : "betrayal_reach_" + roleSuffix;
            } else {
                // A defeated or already hostile survivor cannot receive an impossible betrayal prompt.
                learned.add("player_betrayal_done");
            }
        }
        return learned.has("dominate_intro") ? "dominate" : "dominate_intro";
    }

    return {
        confirm(id: string) {
            const cue = id.slice(prefix.length);
            learned.add(cue);
            if (cue.startsWith("allies_turn_")) learned.add("player_betrayal_done");
        },
        next(f: CampaignRecord, ui: CampaignRecord, step: CampaignStep, satisfied: boolean) {
            const cue = step.id.slice(prefix.length);
            const targetId = prefix + choose(f, ui, cue, satisfied);
            recordSchoolCompletions(f);
            // An alliance's beat replaces the step that sealed it at once; the beat holds itself (below).
            if (
                targetId === step.id ||
                !satisfied ||
                !shouldHoldAfterComplete(step, cue) ||
                targetId.endsWith("_sealed")
            ) {
                if (holdStepId === step.id && targetId !== step.id) {
                    holdStepId = null;
                    holdUntilMs = 0;
                    holdStartedMs = 0;
                }
                return targetId;
            }
            const now = Date.now();
            if (holdStepId !== step.id) {
                holdStepId = step.id;
                holdStartedMs = now;
                // Give each completed step a brief reaction beat so actions feel felt, not instant jumps.
                const holdMs = cue.endsWith("_sealed")
                    ? 2600
                    : cue === "home"
                      ? 180
                      : cue === "pan"
                        ? 180
                        : cue === "zoom"
                          ? 180
                          : cue === "zoom_in"
                            ? 180
                            : cue.endsWith("_watch")
                              ? 500
                              : 350;
                holdUntilMs = now + holdMs;
                return step.id;
            }
            // Wait for the Home camera glide to finish (capped at 1.5 s so it can never stall).
            const homeGliding = cue === "home" && f.camera_motion_active === true && now - holdStartedMs < 1500;
            if (now < holdUntilMs || homeGliding) {
                return step.id;
            }
            holdStepId = null;
            holdUntilMs = 0;
            holdStartedMs = 0;
            return targetId;
        },
        holdRemainingMs(stepId: string): number | null {
            const now = Date.now();
            const waits: number[] = [];
            if (holdStepId === stepId) {
                if (holdUntilMs > now) waits.push(holdUntilMs - now);
                if (stepId === prefix + "home" && holdStartedMs > 0 && now - holdStartedMs < 1500) {
                    waits.push(holdStartedMs + 1500 - now);
                }
            }
            if (stepId === prefix + "expand_watch") {
                const tapAt = tappedAt.get("expand");
                if (tapAt != null && tapAt + WATCH_MS > now) waits.push(tapAt + WATCH_MS - now);
            }
            if (stepId === prefix + "rankings_focus") {
                if (rankingsArrivedAt > 0 && rankingsArrivedAt + 350 > now) {
                    waits.push(rankingsArrivedAt + 350 - now);
                } else if (rankingsFocusedAt > 0 && rankingsFocusedAt + 1500 > now) {
                    waits.push(rankingsFocusedAt + 1500 - now);
                }
            }
            if (
                stepId !== prefix + "expand_watch" &&
                stepId.endsWith("_watch") &&
                !sawNukeInFlight &&
                watchEnteredAt > 0 &&
                watchEnteredAt + 3500 > now
            ) {
                waits.push(watchEnteredAt + 3500 - now);
            }
            return waits.length ? Math.max(1, Math.min(...waits)) : null;
        },
        objective(id: string) {
            return objectiveFor.get(id);
        },
        focus(id: string) {
            if (id.endsWith("_launch") || id.endsWith("_watch")) return "strike";
            if (id === prefix + "pan") return "pan";
            // The request decision is answered from the inbox; the HUD opens it for this focus.
            if (id === prefix + "resource_decision") return "requests";
            if (id === prefix + "expand") return "expansion_follow";
            if (id.startsWith(prefix + "warship_") && !id.endsWith("_queue") && !id.endsWith("_ready"))
                return id === prefix + "warship_move" ? "fleet_move" : "fleet";
            return objectiveFor.get(id);
        },
        takeCelebration(): CampaignSchoolCelebration | null {
            const next = pendingCelebration;
            pendingCelebration = null;
            return next;
        },
        exportLearned() {
            return Array.from(learned);
        },
    };
}
