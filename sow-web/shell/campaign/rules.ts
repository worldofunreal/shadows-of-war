// Campaign data rules shared by validation, runtime, and authoring tools.
import type {
    CampaignDefinition,
    CampaignFaction,
    CampaignRecord,
    CampaignStep,
    CampaignStepType,
    CampaignUnlocks,
} from "./types.ts";

export const TYPES: CampaignStepType[] = ["scene", "choice", "objective", "guide", "branch", "end"];
/** Single source of truth: whether a step uses the dark focus spotlight (and must pause). */
export function stepDimsOutside(step: CampaignStep | null | undefined): boolean {
    if (!step?.guide || step.dim_outside === false) return false;
    return step.dim_outside === true || step.guide.kind === "ui";
}
export const TEAMS = Object.freeze(["Red", "Blue"]);
export const CAMERA_SHOTS = Object.freeze(["reveal", "approach", "threat", "link"]);
// Emote = a short bubble on the speaker's nameplate. Exchange = ordered campaign lines;
// a reaction can play one automatically, and a line can use the shared dialogue modal.
export const EMOTE_KINDS = Object.freeze(["greet", "help", "threat", "celebrate"]);
// Dialogue fields a contact response shows; validated and rendered from this one list.
export const REACTION_DIALOGUE_FIELDS = Object.freeze([
    "speaker_role_key",
    "title_key",
    "show_title",
    "body_key",
]);
export const WAIT_MS = 1100;
// Match EMOTE_DURATION_SECS in sow-core. Clear the previous bubble before another text is installed.
export const EXCHANGE_LINE_MS = 3000;
export const EXCHANGE_GAP_MS = 250;
// Looping emote sequences keep a calibrated quiet beat without changing ordinary exchanges.
export const EXCHANGE_SEQUENCE_GAP_MS = 3000;
export const EXCHANGE_EMOTE_ACK_TIMEOUT_MS = 2500;
export const EXCHANGE_DEFAULT_REPLY_DELAY_MS = 700;
export const EXCHANGE_MAX_DELAY_MS = 10000;
export const EMOTE_TEXT_MAX_CHARS = 160;
export const METRICS: Record<string, string> = {
    deployed: "deployed",
    match_end: "match_end",
    territory: "tiles_gained",
    kills: "kills",
    tribes_eaten: "tribes_eaten",
    attack: "attacks",
    incoming_attack: "incoming_attack_faction_ids",
    troops: "troops",
    building: "buildings",
    city: "cities",
    council_city: "council_cities",
    farm: "farms",
    factory: "factories",
    military_camp: "military_camps",
    trading_post: "trading_posts",
    port: "ports",
    tower: "towers",
    sam: "sams",
    warship_queue: "warship_queues",
    warship_built: "warships_owned",
    warship_selected: "warships_selected",
    warship_move_targeting: "warship_move_targeting",
    warship_move: "warship_move_orders",
    warship_arrived: "warship_move_settled",
    warship_patrol: "warship_patrol_orders",
    nuke_queue: "nuke_queues",
    nuke_armed: "nukes_armed",
    structure_upgrade: "structure_upgrades",
    structure_level: "structure_levels",
    city_upgrade: "city_upgrades",
    city_level: "city_levels",
    port_upgrade: "port_upgrades",
    port_level: "port_levels",
    resource_transfer: "resource_transfers",
    resource_request: "resource_requests",
    resource_request_rejected: "resource_requests_rejected_faction_ids",
    resource_request_resolved: "resource_request_outcomes",
    alliance_broken: "alliances_broken_faction_ids",
    emote: "manual_emotes_by_kind",
    alliance: "alliances_formed",
    support: "ally_support_deliveries",
    alliance_request: "alliance_requests_submitted",
    resources_available: "resources_available",
    fleet: "fleets",
    landing: "landings",
    nuke: "nukes",
    nuke_landed: "nukes_in_flight",
    incoming_nuke_landed: "incoming_nukes_resolved",
    rankings_closed: "leaderboard_open",
    council_closed: "council_open",
    deployment_over: "deployment_active",
    port_site: "port_site_ready",
    elapsed: "elapsed_seconds",
    zoom_in: "zoom_in_events",
    zoom_out: "zoom_out_events",
    camera_drag: "camera_drag_events",
    camera_key_pan: "camera_key_pan_events",
    hover: "tutorial_target_hovered",
    zoom_out_complete: "zoom_out_complete",
    zoom_in_complete: "zoom_in_complete",
    camera_target: "camera_target",
    camera_home: "camera_home",
};
export const WORLD_TARGETS = [
    "landing",
    "expand",
    "assault",
    "target_action",
    "player",
    "nameplate",
    "build_site",
    "upgrade_building",
    "upgrade_structure",
    "warship",
    "warship_destination",
    "nuke_target_city",
    "pan_target",
];
export const STRUCTURE_LEVEL_LIMITS: Record<string, number> = {
    City: 8,
    Farm: 8,
    Factory: 8,
    MilitaryCamp: 8,
    TradingPost: 8,
    Tower: 8,
    Port: 8,
    SAM: 4,
    MissileSilo: 4,
};
export const CAMPAIGN_ACTIONS: readonly string[] = ["transport_fleet", "trade_ship", "warship", "nuke"];
export const CAMPAIGN_ACTION_BUILDING_REQUIREMENTS: Record<string, { kind: string; level: number } | null> =
    Object.freeze({
        transport_fleet: null,
        trade_ship: Object.freeze({ kind: "Port", level: 1 }),
        warship: Object.freeze({ kind: "Port", level: 1 }),
        nuke: Object.freeze({ kind: "MilitaryCamp", level: 6 }),
    });
export const BUILDING_METRIC_KINDS: Record<string, string> = {
    city: "City",
    council_city: "City",
    farm: "Farm",
    factory: "Factory",
    factory_level: "Factory",
    factory_upgrade: "Factory",
    city_level: "City",
    city_upgrade: "City",
    military_camp: "MilitaryCamp",
    military_camp_level: "MilitaryCamp",
    military_camp_upgrade: "MilitaryCamp",
    trading_post: "TradingPost",
    trading_post_level: "TradingPost",
    trading_post_upgrade: "TradingPost",
    tower: "Tower",
    tower_level: "Tower",
    tower_upgrade: "Tower",
    port: "Port",
    port_level: "Port",
    port_upgrade: "Port",
    sam: "SAM",
    sam_level: "SAM",
    sam_upgrade: "SAM",
};
export const BUILDING_PICK_TARGETS: Record<string, string> = {
    dock_city: "City",
    district_farm: "Farm",
    district_factory: "Factory",
    dock_military_camp: "MilitaryCamp",
    dock_trading_post: "TradingPost",
    dock_port: "Port",
    dock_tower: "Tower",
    dock_missile_silo: "MissileSilo",
    dock_sam: "SAM",
};
export function emptyCampaignUnlocks(): CampaignUnlocks {
    return { buildings: {}, actions: [] };
}
export function applyCampaignUnlocks(
    previous: CampaignUnlocks | null,
    grant: Partial<CampaignUnlocks> | null,
): CampaignUnlocks {
    const result = copy(previous || emptyCampaignUnlocks());
    const buildings: Record<string, number> = grant && object(grant.buildings) ? grant.buildings : {};
    Object.keys(buildings).forEach((kind) => {
        result.buildings[kind] = Math.max(Number(result.buildings[kind]) || 0, Number(buildings[kind]) || 0);
    });
    const actions = new Set(
        (result.actions || []).concat(grant && Array.isArray(grant.actions) ? grant.actions : []),
    );
    result.actions = CAMPAIGN_ACTIONS.filter((action) => actions.has(action));
    return result;
}
export function intersectCampaignUnlocks(a: CampaignUnlocks, b: CampaignUnlocks): CampaignUnlocks {
    const buildings: Record<string, number> = {};
    Object.keys(STRUCTURE_LEVEL_LIMITS).forEach((kind) => {
        const level = Math.min(
            Number(a && a.buildings && a.buildings[kind]) || 0,
            Number(b && b.buildings && b.buildings[kind]) || 0,
        );
        if (level > 0) buildings[kind] = level;
    });
    const actions = CAMPAIGN_ACTIONS.filter(
        (action) => ((a && a.actions) || []).includes(action) && ((b && b.actions) || []).includes(action),
    );
    return { buildings, actions };
}
export function campaignUnlocksEqual(a: CampaignUnlocks, b: CampaignUnlocks): boolean {
    return (
        Object.keys(STRUCTURE_LEVEL_LIMITS).every(
            (kind) =>
                (Number(a && a.buildings && a.buildings[kind]) || 0) ===
                (Number(b && b.buildings && b.buildings[kind]) || 0),
        ) &&
        CAMPAIGN_ACTIONS.every(
            (action) =>
                ((a && a.actions) || []).includes(action) === ((b && b.actions) || []).includes(action),
        )
    );
}
export function campaignAllowsBuilding(
    unlocks: CampaignUnlocks | null,
    kind: string,
    level: number,
): boolean {
    return Boolean(
        STRUCTURE_LEVEL_LIMITS[kind] &&
        Number(unlocks && unlocks.buildings && unlocks.buildings[kind]) >= level,
    );
}
export function campaignAllowsAction(unlocks: CampaignUnlocks | null, action: string): boolean {
    if (
        !CAMPAIGN_ACTIONS.includes(action) ||
        !(unlocks && Array.isArray(unlocks.actions) && unlocks.actions.includes(action))
    )
        return false;
    const requirement = CAMPAIGN_ACTION_BUILDING_REQUIREMENTS[action];
    return !requirement || campaignAllowsBuilding(unlocks, requirement.kind, requirement.level);
}
export function campaignEdges(
    step: CampaignStep,
    byId: Map<string, CampaignStep>,
    choices?: CampaignRecord,
    facts?: CampaignRecord,
): string[] {
    if (step.type === "branch") {
        const out: string[] = [];
        if (typeof step.then === "string" && byId.has(step.then)) out.push(step.then);
        if (typeof step.else === "string" && byId.has(step.else) && step.else !== step.then) out.push(step.else);
        return out;
    }
    if (step.type === "choice" && choices && choices[step.id]) {
        const selected = (step.choices || []).find(
            (choice: CampaignRecord) => choice && choice.id === choices[step.id],
        );
        return selected && byId.has(selected.next) ? [selected.next] : [];
    }
    if (Array.isArray(step.routes) && (choices || facts)) {
        const route = step.routes.find((candidate: CampaignRecord) => {
            const when = candidate && candidate.when;
            if (!object(when)) return false;
            if (when.choice) return choices && choices[when.choice] === when.equals;
            if (when.fact && facts && Number.isFinite(Number(facts[when.fact])))
                return Number(facts[when.fact]) >= Number(when.gte);
            return false;
        });
        if (route) return byId.has(route.next) ? [route.next] : [];
        const allConditionsKnown = step.routes.every((candidate: CampaignRecord) => {
            const when = candidate && candidate.when;
            return (
                object(when) &&
                (when.choice
                    ? choices && own(choices, when.choice)
                    : when.fact && facts && Number.isFinite(Number(facts[when.fact])))
            );
        });
        if (allConditionsKnown)
            return typeof step.next === "string" && byId.has(step.next) ? [step.next] : [];
    }
    return [step.next]
        .concat(step.unavailable_next || [])
        .concat(
            (Array.isArray(step.routes) ? step.routes : []).map(
                (route: CampaignRecord) => route && route.next,
            ),
        )
        .concat(
            (Array.isArray(step.choices) ? step.choices : []).map(
                (choice: CampaignRecord) => choice && choice.next,
            ),
        )
        .filter((target): target is string => typeof target === "string" && byId.has(target));
}
export function campaignUnlockStates(
    byId: Map<string, CampaignStep>,
    entry: string,
    choices?: CampaignRecord,
    facts?: CampaignRecord,
): Map<string, CampaignUnlocks> {
    const states = new Map<string, CampaignUnlocks>();
    if (!byId.has(entry)) return states;
    states.set(entry, emptyCampaignUnlocks());
    const queue = [entry];
    const queued = new Set(queue);
    while (queue.length) {
        const key = queue.shift()!;
        queued.delete(key);
        const step = byId.get(key)!;
        const outgoing = applyCampaignUnlocks(states.get(key) ?? null, step && step.unlocks);
        campaignEdges(step, byId, choices, facts).forEach((target) => {
            const previous = states.get(target);
            const merged = previous ? intersectCampaignUnlocks(previous, outgoing) : outgoing;
            if (!previous || !campaignUnlocksEqual(previous, merged)) {
                states.set(target, merged);
                if (!queued.has(target)) {
                    queued.add(target);
                    queue.push(target);
                }
            }
        });
    }
    return states;
}
export function campaignUnlocksAtStep(
    byId: Map<string, CampaignStep>,
    entry: string,
    key: string,
    choices?: CampaignRecord,
    facts?: CampaignRecord,
): CampaignUnlocks {
    const step = byId.get(key);
    return step
        ? applyCampaignUnlocks(
              campaignUnlockStates(byId, entry, choices, facts).get(key) ?? null,
              step.unlocks,
          )
        : emptyCampaignUnlocks();
}
export function stepCampaignRequirements(step: CampaignStep): CampaignRecord[] {
    const requirements: CampaignRecord[] = [];
    const trigger = (step && step.trigger) || {};
    const addBuilding = (kind: string, level: number) => {
        if (STRUCTURE_LEVEL_LIMITS[kind])
            requirements.push({ type: "building", kind, level: Math.max(1, Number(level) || 1) });
    };
    const addAction = (action: string) => {
        if (!CAMPAIGN_ACTIONS.includes(action)) return;
        requirements.push({ type: "action", action });
        const building = CAMPAIGN_ACTION_BUILDING_REQUIREMENTS[action];
        if (building) addBuilding(building.kind, building.level);
    };
    const triggerKind = BUILDING_METRIC_KINDS[trigger.type];
    if (triggerKind)
        addBuilding(
            triggerKind,
            trigger.type.endsWith("_level") ? trigger.value : trigger.type.endsWith("_upgrade") ? 2 : 1,
        );
    if (trigger.type === "structure_level") addBuilding(trigger.kind, trigger.value);
    if (trigger.type === "building_selected") addBuilding(trigger.kind, 1);
    if (trigger.type === "structure_upgrade") addBuilding(trigger.kind, 2);
    if (trigger.type === "nuke") {
        addAction("nuke");
        if (trigger.kind === "HydrogenBomb") addBuilding("MilitaryCamp", 7);
        if (trigger.kind === "MIRV") addBuilding("MilitaryCamp", 8);
    }
    if (trigger.type === "fleet") {
        const fleetActions: Record<string, string> = {
            TransportShip: "transport_fleet",
            TradeShip: "trade_ship",
            Warship: "warship",
        };
        const fleetAction = fleetActions[trigger.unit];
        if (fleetAction) addAction(fleetAction);
    }
    const uiTargets = [trigger.action, step.guide && step.guide.target].filter(
        (value) => typeof value === "string",
    );
    uiTargets.forEach((target) => {
        const building = BUILDING_PICK_TARGETS[target];
        if (building) addBuilding(building, 1);
        if (
            target === "map_nuke" ||
            target === "map_nuke_launch" ||
            target === "trading_post_nuke" ||
            target === "hud_atom_bomb" ||
            target === "hud_hydrogen_bomb" ||
            target === "hud_mirv"
        )
            addAction("nuke");
        if (target === "hud_hydrogen_bomb") addBuilding("MilitaryCamp", 7);
        if (target === "hud_mirv") addBuilding("MilitaryCamp", 8);
        if (target === "map_fleet") addAction("transport_fleet");
        if (target === "port_warship") addAction("warship");
    });
    return requirements;
}
export function zoomOutProgress(facts: CampaignRecord): number {
    // Eased zoom settles just above the floor, so trust the engine's own floor tolerance.
    if (Number(facts && facts.zoom_out_complete) >= 1) return 1;
    const start = Number(facts && facts.camera_zoom_start);
    const floor = Number(facts && facts.camera_zoom_floor);
    const current = Number(facts && facts.camera_zoom);
    if (![start, floor, current].every(Number.isFinite) || start <= floor)
        return Number((facts && facts.zoom_out_complete) || 0);
    return Math.max(0, Math.min(1, (start - current) / (start - floor)));
}
export function zoomOutTarget(facts: CampaignRecord, amount: number): number {
    const start = Number(facts && facts.camera_zoom_start);
    const floor = Number(facts && facts.camera_zoom_floor);
    const portion = Number(amount);
    if (![start, floor].every(Number.isFinite) || start <= floor) return floor;
    const normalizedPortion = Number.isFinite(portion) ? Math.max(0, Math.min(1, portion)) : 1;
    if (normalizedPortion === 1) return floor;
    return start - (start - floor) * normalizedPortion;
}
// Building-sheet controls: while the sheet is closed, the guide taps the player's building instead.
export const BUILDING_PANEL_TARGETS: Record<string, string> = {
    hud_upgrade_all: "City",
    port_warship: "Port",
};
export const UI_TARGETS: Record<string, string> = {
    menu_campaign: '#sow-menu [data-command="open_campaign"]',
    campaign_replay: '#sow-menu [data-command="start_campaign_episode"][data-episode-id]',
    menu_lobby: '#sow-menu [data-lobby-list="home"] [data-lobby-kind="Matchmaking"][data-command="join_lobby"]:not(.is-leaving):not([data-lobby-vacancy]):not([aria-disabled="true"])',
    menu_available_hero: '#sow-menu [data-screen-panel="heroes"] [data-command="preview_leader"]:not(.is-selected):not(.is-locked)',
    menu_equip_rabbit: '#sow-menu [data-menu-overlay="skin-picker"] [data-command="equip_skin"][data-skin-id="moon_rabbit"]',
    menu_claim_intro: '#sow-menu [data-command="claim_mission"][data-mission-id="onboarding_1_tutorial"]',
    menu_claim_rabbit: '#sow-menu [data-command="claim_mission"][data-mission-id="onboarding_0_moon_rabbit"]',
    menu_onboarding_tab: '#sow-menu [data-missions-tab="onboarding"]',
    menu_close_missions: '#sow-menu [data-command="close_missions"]',
    menu_heroes: '#sow-menu .sow-menu__main-nav-item[data-nav-screen="heroes"]',
    menu_missions: '#sow-menu [data-command="open_missions"]',
    menu_store: '#sow-menu .sow-menu__main-nav-item[data-nav-screen="store"]',
    menu_skins: '#sow-menu [data-command="open_skin_picker"]',
    menu_home: '#sow-menu .sow-menu__main-nav-item[data-nav-screen="battle"]',
    menu_display_name: '#sow-menu .sow-menu__topbar [data-role="display-name"]',
    menu_public_queue: '#sow-menu .sow-menu__home-public [data-command="join_matchmaking"]',
    menu_browser: '#sow-menu [data-command="open_browser"]',
    menu_online: '#sow-menu [data-command="set_session_mode"][data-mode="online"]',
    menu_public_room: '#sow-menu [data-command="set_create_private"][data-private="false"]',
    menu_create_room: '#sow-menu [data-form="create"] .sow-menu__custom-launch-btn',
    menu_start_room: '#sow-menu [data-command="start_private"]',
    menu_ranked_picker: '#sow-menu [data-command="toggle_ranked_queue_picker"]',
    menu_ranked_ffa: '#sow-menu [data-command="select_ranked_queue"][data-queue="RankedFFA"]',
    menu_ranked_play: '#sow-menu [data-command="quick_match"][data-use-selected-queue="1"]',
    menu_create: '#sow-menu .sow-custom-hub__tab[data-command="open_create"]',
    attack_ratio: "#sow-hud-slider",
    hud_center_camera: '#sow-hud [data-command="center_camera"]',
    hud_cancel_attack: '#sow-hud-operations [data-command="cancel_attack"]',
    map_canvas: "#blade",
    hud_council: "#sow-hud .sow-hud__era-entry",
    hud_council_economy_balanced: '#sow-hud [data-council-row="economy"] [data-council-value="1"]',
    hud_council_attack_passive: '#sow-hud [data-council-row="attack"] [data-council-value="1"]',
    hud_council_attack_balanced: '#sow-hud [data-council-row="attack"] [data-council-value="2"]',
    hud_council_attack_off: '#sow-hud [data-council-row="attack"] [data-council-value="0"]',
    hud_council_attack_aggressive:
        '#sow-hud .sow-council__row[data-council-row="attack"] [data-council-shift="2"][data-council-value="3"]',
    hud_council_nukes_on: '#sow-hud [data-council-row="nukes"] [data-council-value="1"]',
    hud_council_close: "#sow-hud .sow-policies__close",
    hud_upgrade_all: '#sow-hud-map-menu.is-building-card [data-upgrade-city-all-max]',
    hud_inbox: '#sow-hud [data-command="toggle_inbox"]',
    dock_city: '#sow-hud [data-command="select_building"][data-kind="City"]',
    district_farm: '#sow-hud [data-select-district="Farm"]',
    district_factory: '#sow-hud [data-select-district="Factory"]',
    dock_trading_post: '#sow-hud [data-select-district="TradingPost"], #sow-hud [data-command="select_building"][data-kind="TradingPost"]',
    dock_port: '#sow-hud [data-select-district="Port"], #sow-hud [data-command="select_building"][data-kind="Port"]',
    dock_tower: '#sow-hud [data-select-district="Tower"], #sow-hud [data-command="select_building"][data-kind="Tower"]',
    dock_military_camp: '#sow-hud [data-select-district="MilitaryCamp"], #sow-hud [data-command="select_building"][data-kind="MilitaryCamp"]',
    dock_missile_silo: '#sow-hud [data-command="select_building"][data-kind="MissileSilo"]',
    dock_sam: '#sow-hud [data-command="select_building"][data-kind="SAM"]',
    upgrade_structure: '#sow-hud-map-menu.is-building-card [data-map-action="upgrade_structure"]',
    hud_troops: "#sow-hud-nameplate-troops",
    hud_troop_rate: "#sow-hud-nameplate-troop-rate",
    hud_gold: "#sow-hud-nameplate-gold",
    hud_gold_rate: "#sow-hud-nameplate-gold-rate",
    transfer_gold: "#sow-hud-transfer-gold",
    transfer_troops: "#sow-hud-transfer-troops",
    transfer_dir_troops: "#sow-hud-transfer-dir-troops",
    transfer_dir_gold: "#sow-hud-transfer-dir-gold",
    transfer_send: '#sow-hud-transfer [data-command="send_resources"]',
    transfer_request: '#sow-hud-transfer [data-command="request_resources"]',
    map_menu_open: "#sow-hud-map-menu",
    map_spawn: '#sow-hud [data-map-action="spawn"]',
    spawn_deploy_panel: "#sow-hud-deploy-btn",
    map_attack: '#sow-hud [data-map-action="attack"]',
    map_transfer: '#sow-hud [data-map-action="send"]',
    map_request: '#sow-hud [data-map-action="request"]',
    map_fleet: '#sow-hud [data-map-action="fleet"]',
    map_alliance: '#sow-hud [data-map-action="alliance"]',
    alliance_accept:
        '#sow-hud-request-toasts [data-command="accept_alliance"], #sow-hud-inbox [data-command="accept_alliance"]',
    resource_request_reject:
        '#sow-hud-request-toasts [data-command="reject_resource_request"], #sow-hud-inbox [data-command="reject_resource_request"]',
    resource_request_card: "#sow-hud-request-toasts .sow-hud__request-card, #sow-hud-inbox .sow-hud__request-card",
    map_emote: '#sow-hud-map-menu [data-map-group="emote"]',
    emote_help: '#sow-hud-map-menu [data-emote-kind="help"]',
    emote_threat: '#sow-hud-map-menu [data-emote-kind="threat"]',
    map_build: '#sow-hud [data-map-group="build"]',
    map_nuke: '#sow-hud [data-map-action="nuke"]',
    map_build_city: '#sow-hud [data-map-action="build_city"]',
    map_nuke_launch: '#sow-hud [data-map-action="nuke"]',
    port_warship: '#sow-hud [data-production-kind="Warship"]',
    trading_post_nuke: '#sow-hud [data-production-kind="Nuke"], #sow-hud [data-command="select_nuke"]',
    hud_atom_bomb: '#sow-hud-nuclear-strip [data-command="select_nuke"][data-kind="AtomBomb"]',
    hud_hydrogen_bomb: '#sow-hud-nuclear-strip [data-command="select_nuke"][data-kind="HydrogenBomb"]',
    hud_mirv: '#sow-hud-nuclear-strip [data-command="select_nuke"][data-kind="MIRV"]',
    fleet_order_move: '#sow-hud-fleet-control [data-fleet-order="move"]',
    fleet_order_patrol: '#sow-hud-fleet-control [data-fleet-order="patrol"]',
    map_back: "#sow-hud [data-map-back]",
    rankings: '#sow-hud [data-command="toggle_leaderboard"]',
    rankings_second: '#sow-hud-leaderboard .sow-hud__player-card[data-command="focus_player"]',
    deploy_timer: "#sow-hud-deploy-timer",
    era_offer_card: ".sow-era:not(.hidden) .sow-era__card",
    rankings_close: '#sow-hud .sow-hud__close-btn[data-command="toggle_leaderboard"]',
    settings: '#sow-hud [data-command="toggle_settings"]',
};
// Mask and selected value for the guide controls, as encoded by the Core.
export const COUNCIL_SELECTIONS: Record<string, [number, number]> = {
    hud_council_economy_balanced: [3, 1],
    hud_council_attack_passive: [12, 4],
    hud_council_attack_balanced: [12, 8],
    hud_council_attack_off: [12, 0],
    hud_council_attack_aggressive: [12, 12],
    hud_council_nukes_on: [1024, 0],
};
export const ROUTE_FACTS: readonly string[] = Object.freeze([
    ...Object.values(METRICS),
    "tiles",
    "contacts",
    "defeated",
    "touch_controls",
    "coast_city_needed",
    "top_city_military_camps",
]);
export const FACTION_FIELDS: readonly string[] = Object.freeze([
    "id",
    "player_type",
    "name",
    "x",
    "y",
    "starting_troops",
    "relation",
    "team",
    "can_request_alliance",
    "can_attack_player",
    "color",
    "iq",
    "civ",
    "leader",
    "avatar",
    "support_interval_seconds",
    "gold_loot_bonus",
    "gold_loot_override",
    "troop_loot_bonus",
    "prebuilt_buildings",
    "alliance_group",
    "assault_force",
    "hold_structures_until_contact",
    "answers_requests",
]);
export const MENU_GUIDE_OUTCOMES: Record<string, CampaignRecord> = Object.freeze({
    heroes_ready: Object.freeze({ control: "menu_heroes", kind: "screen", screen: "heroes" }),
    missions_ready: Object.freeze({ control: "menu_missions", kind: "counter" }),
    public_joined: Object.freeze({ control: "menu_lobby", kind: "counter" }),
    browser_ready: Object.freeze({ control: "menu_browser", kind: "screen", screen: "browser" }),
    create_ready: Object.freeze({ control: "menu_create", kind: "screen", screen: "create" }),
    store_ready: Object.freeze({ control: "menu_store", kind: "screen", screen: "store" }),
    skins_ready: Object.freeze({ control: "menu_skins", kind: "counter" }),
});

export function zoomInputMode(info: CampaignRecord = {}): "pinch" | "trackpad" | "wheel" {
    info = info || {};
    const platform = String(info.platform || "");
    const userAgent = String(info.userAgent || "");
    const appleTouchDevice = /mac/i.test(platform) && Number(info.maxTouchPoints) > 1;
    if (info.androidTwa || info.mobile || appleTouchDevice || /android|iphone|ipad|ipod/i.test(userAgent))
        return "pinch";
    return /mac/i.test(platform) ? "trackpad" : "wheel";
}
export function guideAction(step: CampaignStep): string | null {
    const guide = step && step.guide;
    const trigger = (step && step.trigger) || {};
    if (!guide || guide.gesture !== "tap") return null;
    const target = guide.target;
    // A level goal on the upgrade button asks for the click; elsewhere it waits on progress.
    if (trigger.type === "structure_level") return target === "upgrade_structure" ? "upgrade" : "upgrade_progress";
    if (trigger.type === "building_selected") return "select";
    if (trigger.type === "structure_upgrade") return "upgrade";
    if (trigger.type === "resource_transfer") return "send";
    if (trigger.type === "resource_request") return "request";
    if (trigger.type === "alliance_request") return "select";
    if (trigger.type === "nuke") return "nuke";
    if (["territory", "attack", "kills", "defeated", "eliminated", "alliance_broken", "tribes_eaten"].includes(trigger.type)) {
        return trigger.type === "territory" ? "expand" : "attack";
    }
    if (["resource_request_resolved", "emote"].includes(trigger.type)) return "select";
    if (["contact", "alliance"].includes(trigger.type)) return target === "expand" ? "expand" : "contact";
    if (["city", "farm", "factory", "military_camp", "trading_post", "port", "tower"].includes(trigger.type)) return "build";
    if (trigger.type === "ui") {
        if (
            trigger.action === "map_transfer" ||
            trigger.action === "map_request" ||
            target === "transfer_send" ||
            target === "transfer_request"
        )
            return target === "transfer_send" ? "send" : target === "transfer_request" ? "request" : "select";
        if (target === "hud_center_camera") return "home";
        if (target === "menu_lobby") return "return";
        if (/^dock_/.test(target || "")) return "build";
        return "select";
    }
    if (target === "expand") return "expand";
    if (target === "assault" || target === "target_action" || target === "nameplate") return "attack";
    if (target === "build_site") return "build";
    if (target === "upgrade_building" || target === "confirm_building_placement") return "select";
    return "interact";
}
export const own = (object: CampaignRecord | null | undefined, key: string): boolean =>
    object != null && Object.prototype.hasOwnProperty.call(object, key);
export const object = (value: unknown): value is CampaignRecord =>
    value !== null && typeof value === "object" && !Array.isArray(value);
export const id = (value: unknown): value is string =>
    typeof value === "string" &&
    /^[a-z][a-z0-9_-]{0,95}$/.test(value) &&
    !["constructor", "prototype", "__proto__"].includes(value);
export const copy = <T>(value: T): T => JSON.parse(JSON.stringify(value));

export function replaceFactionNames(text: string, replacements: Map<string, string>): string {
    if (typeof text !== "string" || !(replacements instanceof Map) || !replacements.size) return text;
    const names = Array.from(replacements.keys()).sort((a, b) => b.length - a.length);
    const pattern = new RegExp(
        "(^|[^\\p{L}\\p{N}_])(" +
            names.map((name) => name.replace(/[.*+?^${}()|[\\]\\]/g, "\\$&")).join("|") +
            ")(?=$|[^\\p{L}\\p{N}_])",
        "gu",
    );
    return text.replace(pattern, (_, prefix, name) => prefix + replacements.get(name));
}

export function renameFactionText(
    definition: CampaignDefinition,
    renames: CampaignRecord[],
    factions: CampaignFaction[],
): CampaignDefinition {
    const replacements = new Map(
        (Array.isArray(renames) ? renames : [])
            .filter(
                (item) =>
                    object(item) &&
                    typeof item.from === "string" &&
                    item.from &&
                    typeof item.to === "string" &&
                    item.to &&
                    item.from !== item.to,
            )
            .map((item) => [item.from, item.to]),
    );
    const result = copy(definition);
    if (replacements.size && Array.isArray(factions)) {
        const storyNames = object(result.faction_story_names) ? result.faction_story_names : {};
        factions.forEach((faction) => {
            if (
                object(faction) &&
                replacements.has(faction.name) &&
                typeof faction.id === "string" &&
                !storyNames[faction.id]
            ) {
                storyNames[faction.id] = faction.name;
            }
        });
        if (Object.keys(storyNames).length) result.faction_story_names = storyNames;
    }
    return result;
}

export function replaceFactionStoryNames(
    text: string,
    definition: CampaignDefinition,
    roster: CampaignRecord,
): string {
    const sourceNames = object(definition && definition.faction_story_names)
        ? definition.faction_story_names
        : {};
    const factions = Array.isArray(roster && roster.factions) ? roster.factions : [];
    const replacements = new Map();
    Object.keys(sourceNames).forEach((id) => {
        const faction = factions.find((item: CampaignFaction) => item && item.id === id);
        const source = sourceNames[id];
        if (
            faction &&
            typeof source === "string" &&
            source &&
            typeof faction.name === "string" &&
            faction.name
        )
            replacements.set(source, faction.name);
    });
    return replaceFactionNames(text, replacements);
}

export function factionReferenceIds(definition: CampaignDefinition): Set<string> {
    const refs = new Set<string>();
    const add = (value: unknown) => {
        if (typeof value === "string" && value && value !== "player") refs.add(value);
    };
    if (!object(definition)) return refs;
    const settings = definition.settings || {};
    if (settings.campaign_support && settings.campaign_support.after_defeated !== "immediate") {
        add(settings.campaign_support.after_defeated);
    }
    Object.values(object(definition.speakers) ? definition.speakers : {}).forEach((speaker) => {
        add(speaker && speaker.faction);
        add(speaker && speaker.base_expression && speaker.base_expression?.until?.target);
    });
    (Array.isArray(definition.steps) ? definition.steps : []).forEach((step) => {
        if (!object(step)) return;
        if (object(step.trigger)) {
            add(step.trigger.target);
            add(step.trigger.recipient);
            (Array.isArray(step.trigger.targets) ? step.trigger.targets : []).forEach(add);
        }
        if (object(step.campaign_attack_on_enter)) add(step.campaign_attack_on_enter.faction_id);
        if (object(step.campaign_halt_on_enter)) add(step.campaign_halt_on_enter.faction_id);
        if (object(step.campaign_answer_request)) add(step.campaign_answer_request.faction_id);
        if (object(step.campaign_offer_alliance_on_enter))
            add(step.campaign_offer_alliance_on_enter.faction_id);
        if (object(step.campaign_offer_resource_request_on_enter))
            add(step.campaign_offer_resource_request_on_enter.faction_id);
        if (
            object(step.campaign_assault_on_enter) &&
            step.campaign_assault_on_enter.target !== "player_and_allies"
        )
            add(step.campaign_assault_on_enter.target);
        if (object(step.campaign_nuke_on_enter)) add(step.campaign_nuke_on_enter.attacker_faction_id);
        if (object(step.marker)) add(step.marker.target);
        if (object(step.camera)) {
            add(step.camera.from);
            add(step.camera.to);
        }
    });
    (Array.isArray(definition.reactions) ? definition.reactions : []).forEach((reaction) => {
        if (!object(reaction) || !object(reaction.when)) return;
        add(reaction.when.target);
        (Array.isArray(reaction.when.targets) ? reaction.when.targets : []).forEach(add);
    });
    return refs;
}

export function removeFactionReferences(
    definition: CampaignDefinition,
    removedFactions: CampaignFaction[],
): CampaignRecord {
    const removed = new Map(
        (Array.isArray(removedFactions) ? removedFactions : [])
            .filter((faction) => object(faction) && typeof faction.id === "string")
            .map((faction) => [faction.id, faction.name]),
    );
    const result = copy(definition);
    const adjusted = { steps_to_scenes: 0, reactions_removed: 0, speakers_unlinked: 0, settings_cleared: 0 };
    if (!removed.size || !object(result)) return { definition: result, adjusted };

    const settings = object(result.settings) ? result.settings : {};
    if (object(settings.campaign_support) && removed.has(settings.campaign_support.after_defeated)) {
        delete settings.campaign_support;
        adjusted.settings_cleared++;
    }
    Object.values(object(result.speakers) ? result.speakers : {}).forEach((speaker) => {
        if (speaker && speaker.base_expression && removed.has(speaker.base_expression?.until?.target)) {
            delete speaker.base_expression;
        }
        if (!object(speaker) || !removed.has(speaker.faction)) return;
        const factionId = speaker.faction;
        delete speaker.faction;
        if (
            !(typeof speaker.name === "string" && speaker.name.trim()) &&
            !(typeof speaker.name_key === "string" && speaker.name_key.trim())
        ) {
            speaker.name = removed.get(factionId) || factionId;
        }
        adjusted.speakers_unlinked++;
    });

    (Array.isArray(result.steps) ? result.steps : []).forEach((step) => {
        if (!object(step)) return;
        const trigger = object(step.trigger) ? step.trigger : null;
        let targetRemoved = false;
        if (trigger && Array.isArray(trigger.targets)) {
            const originalTargetCount = trigger.targets.length;
            const targets = trigger.targets.filter((target) => !removed.has(target));
            if (targets.length !== trigger.targets.length) trigger.targets = targets;
            if (targets.length) {
                if (trigger.type === "contact" && Number.isInteger(trigger.value))
                    trigger.value = Math.min(trigger.value, targets.length);
                if (trigger.type === "defeated") trigger.value = targets.length;
            } else if (originalTargetCount) targetRemoved = true;
        }
        if (trigger && removed.has(trigger.target)) {
            delete trigger.target;
            if (
                ["contact", "defeated", "eliminated", "camera_target"].includes(trigger.type) &&
                !Array.isArray(trigger.targets)
            )
                targetRemoved = true;
        }
        if (trigger && removed.has(trigger.recipient)) delete trigger.recipient;

        if (targetRemoved && ["objective", "guide"].includes(step.type)) {
            step.type = "scene";
            ["trigger", "guide", "marker", "hint_key", "camera_only"].forEach((field) => delete step[field]);
            adjusted.steps_to_scenes++;
            return;
        }
        if (object(step.marker) && removed.has(step.marker.target)) {
            const targets = trigger && (Array.isArray(trigger.targets) ? trigger.targets : [trigger.target]);
            const replacement =
                Array.isArray(targets) &&
                targets.find((target) => typeof target === "string" && !removed.has(target));
            if (replacement) step.marker.target = replacement;
            else delete step.marker;
        }
        if (
            object(step.campaign_nuke_on_enter) &&
            removed.has(step.campaign_nuke_on_enter.attacker_faction_id)
        ) {
            delete step.campaign_nuke_on_enter;
        }
        if (object(step.campaign_assault_on_enter) && removed.has(step.campaign_assault_on_enter.target)) {
            delete step.campaign_assault_on_enter;
        }
        if (object(step.campaign_attack_on_enter) && removed.has(step.campaign_attack_on_enter.faction_id)) {
            delete step.campaign_attack_on_enter;
        }
        if (object(step.campaign_halt_on_enter) && removed.has(step.campaign_halt_on_enter.faction_id)) {
            delete step.campaign_halt_on_enter;
        }
        if (object(step.campaign_answer_request) && removed.has(step.campaign_answer_request.faction_id))
            delete step.campaign_answer_request;
        if (
            object(step.campaign_offer_alliance_on_enter) &&
            removed.has(step.campaign_offer_alliance_on_enter.faction_id)
        )
            delete step.campaign_offer_alliance_on_enter;
        if (
            object(step.campaign_offer_resource_request_on_enter) &&
            removed.has(step.campaign_offer_resource_request_on_enter.faction_id)
        )
            delete step.campaign_offer_resource_request_on_enter;
        if (object(step.camera) && removed.has(step.camera.to)) delete step.camera;
        if (object(step.camera) && removed.has(step.camera.from)) delete step.camera.from;
    });

    if (Array.isArray(result.reactions)) {
        result.reactions = result.reactions.filter((reaction) => {
            const when = object(reaction && reaction.when) ? reaction.when : null;
            if (!when) return true;
            if (removed.has(when.target)) {
                adjusted.reactions_removed++;
                return false;
            }
            if (Array.isArray(when.targets)) {
                when.targets = when.targets.filter((target: string) => !removed.has(target));
                if (!when.targets.length) {
                    adjusted.reactions_removed++;
                    return false;
                }
            }
            return true;
        });
    }
    if (object(result.faction_story_names)) {
        Object.keys(result.faction_story_names).forEach((id) => {
            if (removed.has(id)) delete result.faction_story_names[id];
        });
    }
    return { definition: result, adjusted };
}

// A speaker's authored mood ends on a confirmed, cumulative campaign fact.
export function campaignBaseExpressions(
    definition: CampaignDefinition,
    facts: CampaignRecord,
): Record<string, string> {
    const expressions: Record<string, string> = {};
    for (const speaker of Object.values(definition.speakers || {}) as CampaignRecord[]) {
        const rule = speaker.base_expression;
        if (!rule) continue;
        const fact = rule.until.type === "defeated" ? facts.defeated_faction_ids : facts.alliance_faction_ids;
        const reached = (fact || []).includes(rule.until.target);
        const expression = reached ? rule.after_expression : rule.expression;
        if (expression) expressions[speaker.faction || "player"] = expression;
    }
    return expressions;
}


export const CAMERA_POLICIES = ["manual", "frame", "track", "frontier", "ui", "cinematic"] as const;
export type CameraPolicy = typeof CAMERA_POLICIES[number];

/** The editor and the live guide share the same defaults. DOM controls always take
 * priority over map framing when an action moves from a building to its card. */
export function guidePolicy(step: CampaignStep, anchor?: CampaignRecord | null): CameraPolicy {
    const guide = step.guide;
    const trigger = step.trigger?.type;
    if (anchor?.control || anchor?.closePanel) return "ui";
    // Rotating points are already on screen: chasing each one would swing the camera.
    if (anchor?.spot) return "manual";
    if (trigger === "camera_home" && !guide) return "frame";
    if (step.camera_only || trigger === "deployed" || trigger === "deployment_over" ||
        ["zoom_in", "zoom_out", "pan_keys"].includes(guide?.gesture)) return "manual";
    if (CAMERA_POLICIES.includes(guide?.policy)) return guide.policy;
    if (anchor?.conquestWhileWaiting) return "frontier";
    if (step.type === "scene" || step.type === "choice") return "cinematic";
    if (anchor?.mover || anchor?.guideState === "select_ship" || ["warship", "warship_destination"].includes(guide?.target) ||
        ["warship_arrived", "incoming_nuke_landed", "nuke_landed", "landing"].includes(trigger)) return "track";
    if (guide?.kind === "ui" && !Number.isFinite(anchor?.worldX)) return "ui";
    if (step.camera?.follow && !guide) return "track";
    if (guide?.target === "expand" || (guide?.target === "assault" && !step.trigger?.target))
        return anchor?.firstOrder ? "frame" : "frontier";
    return step.camera && !guide ? "cinematic" : "frame";
}

/** Native projections are requested by mechanic even in a newly named school. */
export function guideFocus(step: CampaignStep) {
    if (step.focus) return step.focus;
    const target = step.guide?.target;
    const type = step.trigger?.type;
    if (target === "pan_target") return "pan";
    if (target === "warship_destination") return "fleet_move";
    if (target === "warship" || type?.startsWith("warship_") || target?.startsWith("fleet_order_")) return "fleet";
    if (type === "incoming_nuke_landed") return "incoming_nuke";
    if (target === "nuke_target_city") return "strike_neighbor";
    if (type === "nuke_landed") return "strike";
    if (target === "landing" || step.marker?.target === "boat_target" || step.trigger?.target === "boat_target" ||
        (target === "assault" && step.objective === "navigation")) return "navigation";
    if (target === "assault" && type === "territory") return "victory";
    if (target === "expand") return "expansion";
    if (["target_action", "assault"].includes(target) || type === "structure_level")
        return ["combat", "tribes", "diplomacy", "nuclear"].includes(step.objective) ? step.objective : "combat";
    if (["upgrade_building", "upgrade_structure", "build_site"].includes(target) ||
        BUILDING_PANEL_TARGETS[target] || type === "port_site")
        return ["development", "naval", "nuclear"].includes(step.objective) ? step.objective : "development";
    return step.objective;
}

export function guideZoom(step: CampaignStep, anchor?: CampaignRecord | null) {
    const target = step.guide?.target;
    if (anchor?.control) return "control";
    if (anchor?.conquestWhileWaiting) return "frontier";
    if (["build_site", "upgrade_building", "upgrade_structure"].includes(target) ||
        BUILDING_PANEL_TARGETS[target] || ["port_site", "warship_built"].includes(step.trigger?.type)) return "building";
    if (anchor?.guideState === "select_ship" || ["warship", "warship_destination"].includes(target) || step.trigger?.type === "warship_arrived") return "fleet";
    if (target === "nuke_target_city" ||
        step.trigger?.type === "incoming_nuke_landed") return "strike";
    if (target === "landing" || anchor?.mover === "boat") return "crossing";
    if (target === "expand") return "frontier";
    if (["assault", "target_action", "nameplate"].includes(target) || step.camera?.to) return "territory";
    return "current";
}
