import { adaptiveFFA, createFfaObjectives } from "./ffa-objectives.ts";
import * as rules from "./rules.ts";
import type {
    CampaignDefinition,
    CampaignMachine,
    CampaignRoster,
    CampaignRecord,
    CampaignStep,
    CampaignUnlocks,
} from "./types.ts";

type Exchange = {
    lines: CampaignRecord[];
    index: number;
    reactionInstance: string | null;
    ownerStepId: string;
    phase: "dialogue" | "gap";
    token: string | null;
    until: number | null;
};
type ActiveReaction = { reaction: CampaignRecord; target: string; instanceId: string };
type BackgroundEmoteSequence = {
    faction: string;
    lines: CampaignRecord[];
    index: number;
    ownerStepId: string;
    token: string | null;
    phase: "prepare" | "speaking" | "gap";
    until: number | null;
    ackStartedAt: number | null;
    loop: boolean;
    reaction: ActiveReaction | null;
    loopHadVisibleLine: boolean;
};
type RuntimeState = {
    id: string;
    line: number;
    choices: CampaignRecord;
    completed: string[];
    reactionsShown: string[];
    reactionChoices: CampaignRecord;
    contactsResolved: string[];
    firstContactTarget: string | null;
    done: boolean;
    unlocks: CampaignUnlocks;
};
type CampaignCameraCue = {
    id: string;
    kind: "step" | "contact";
    stepId: string;
    target: string | null;
    camera: CampaignRecord | null;
};

const {
    REACTION_DIALOGUE_FIELDS,
    WAIT_MS,
    EXCHANGE_LINE_MS,
    EXCHANGE_GAP_MS,
    EXCHANGE_SEQUENCE_GAP_MS,
    EXCHANGE_EMOTE_ACK_TIMEOUT_MS,
    stepDimsOutside,
    METRICS,
    COUNCIL_SELECTIONS,
    emptyCampaignUnlocks,
    applyCampaignUnlocks,
    campaignUnlocksAtStep,
    zoomOutProgress,
    MENU_GUIDE_OUTCOMES,
    object,
    copy,
} = rules;

export function create(
    definition: CampaignDefinition,
    entry?: string,
    roster: CampaignRoster | null = null,
    clock: CampaignRecord = {},
    hooks: CampaignRecord = {},
): CampaignMachine {
    // Each run owns its definition; editor changes cannot mutate an active game.
    definition = copy(definition);
    const byId = new Map<string, CampaignStep>(definition.steps.map((step) => [step.id, step]));
    // Steps aimed at whoever the player's boats sailed at: the role is only known once a boat has left.
    const isBoatTarget = (step: CampaignStep) =>
        step.trigger?.target === "boat_target" || step.marker?.target === "boat_target";
    const boatTargetStepIds = new Set(definition.steps.filter(isBoatTarget).map(step => step.id));
    function bindBoatTarget(step: CampaignStep) {
        const role = facts.boat_target_faction_id;
        if (typeof role !== "string" || !role) return;
        if (step.trigger) step.trigger.target = role;
        // A hero outside the roster has no role name: its marker keeps resolving through the picked player.
        if (step.marker) step.marker.target = "boat_target";
    }
    const allianceOfferFactionIds = new Set(
        ((roster && roster.factions) || [])
            .filter((faction) => faction.can_request_alliance === true)
            .map((faction) => faction.id),
    );
    const graphFlow = definition.flow === "graph";
    const planner = !graphFlow && adaptiveFFA(definition)
        ? createFfaObjectives()
        : null;
    const campaignEntry = entry || definition.entry;
    // Both adaptive FFA and graph-flow FFA grant the entry step's unlocks up front so resuming never locks buildings.
    function unlocksFor(key: string, from: string) {
        return planner || graphFlow
            ? applyCampaignUnlocks(null, byId.get(definition.entry)?.unlocks)
            : campaignUnlocksAtStep(byId, from, key, state.choices, facts);
    }
    function emitCameraCue(cue: CampaignCameraCue) {
        if (typeof hooks?.onCameraCue === "function") hooks.onCameraCue(cue);
    }
    const state: RuntimeState = {
        id: "",
        line: 0,
        choices: Object.create(null),
        completed: [],
        reactionsShown: [],
        reactionChoices: Object.create(null),
        contactsResolved: [],
        firstContactTarget: null,
        done: false,
        unlocks: emptyCampaignUnlocks(),
    };
    const readClock = (): number => {
        const value =
            typeof clock === "function"
                ? clock()
                : typeof performance !== "undefined" && performance.now
                  ? performance.now()
                  : Date.now();
        return Number.isFinite(value) ? value : Date.now();
    };
    let facts: CampaignRecord = {},
        ui: CampaignRecord = {},
        initial: CampaignRecord | null = null;
    let initialUi: CampaignRecord = {},
        baseline: CampaignRecord = {},
        uiBaseline: CampaignRecord = {},
        externallyPaused = false,
        externalPauseStartedAtMs: number | null = null;
    let currentTimeMs = readClock(),
        waitUntilMs: number | null = null,
        waitKind: "before" | "hold" | null = null,
        reactionTimerStartedAtMs: number | null = null,
        exchange: Exchange | null = null,
        backgroundEmotes = new Map<string, BackgroundEmoteSequence>(),
        backgroundReactions = new Map<string, ActiveReaction>(),
        exchangeSerial = 0;
    function exchangeOnlyScene(step: CampaignStep) {
        return (
            step.type === "scene" &&
            Array.isArray(step.exchange) &&
            !step.title_key &&
            !step.body_key &&
            !step.lines &&
            !["dialogue", "chapter", "celebration"].includes(step.presentation || "")
        );
    }
    // A step an interrupt took the player away from comes back as it was: same progress baseline,
    // skip the introductory shot while still reacquiring the actionable subject.
    let resumedStepId: string | null = null;
    const interruptResume = new Map<string, { line: number; baseline: CampaignRecord; uiBaseline: CampaignRecord }>();
    function enter(key: string, resuming = false) {
        if (!byId.has(key)) throw new Error("Unknown campaign destination: " + key);
        resumedStepId = resuming ? key : null;
        if (exchange) clearExchange();
        state.id = key;
        state.line = 0;
        state.done = false;
        state.unlocks = applyCampaignUnlocks(state.unlocks, byId.get(key)!.unlocks);
        baseline = copy(facts);
        uiBaseline = { ...ui };
        currentTimeMs = readClock();
        waitUntilMs = byId.get(key)!.wait_before === true ? currentTimeMs + WAIT_MS : null;
        waitKind = waitUntilMs !== null ? "before" : null;
        reactionTimerStartedAtMs = currentTimeMs;
        const step = byId.get(key)!;
        if (boatTargetStepIds.has(key)) bindBoatTarget(step);
        if (step.camera && !resuming)
            emitCameraCue({
                id: "step:" + key,
                kind: "step",
                stepId: key,
                target: step.camera.to || null,
                camera: copy(step.camera),
            });
        if (step.exchange) beginExchange(step.exchange, null);
    }
    // Pure read-only derived predicates for graph `branch` / `interrupts` conditions (no ordering logic here).
    function deriveGraphFacts(f: CampaignRecord, u: CampaignRecord): CampaignRecord {
        const dead = (role: string) =>
            Boolean(f.eliminated_faction_ids?.includes(role) || f.defeated_faction_ids?.includes(role));
        const bordering: string[] = Array.isArray(f.bordering_faction_ids)
            ? f.bordering_faction_ids
            : f.contact_faction_ids || [];
        const ready = f.ready || {},
            busy = f.busy || {};
        const selected = (b: CampaignRecord) => Boolean(b && b.id === f.selected_building_id);
        const liveAllies: string[] = f.live_allies || [];
        const hostile: string[] = f.hostile_faction_ids || [];
        const reqSent: string[] = f.alliance_request_faction_ids || [];
        const nukes: string[] = f.manual_nukes || [];
        const reqAidDone = Boolean(
            f.resource_requests_rejected_faction_ids?.includes("requested_ally") ||
                f.resource_requests_accepted_faction_ids?.includes("requested_ally"),
        );
        const aliveTribes = ["tribe", "tribe_2", "tribe_3"].filter((r) => !dead(r));
        const camp = ready.MilitaryCamp;
        return {
            has_city: Boolean(ready.City),
            city_building: Boolean(busy.City),
            city_level: Number(ready.City?.level || 0),
            city_selected: selected(ready.City),
            // District lessons check player-finished counts (`StructureReady` while owned) so
            // captured bot/tribe buildings never skip teaching a district. Live structural
            // prerequisites (`has_city`, `city_level`, `has_port`, `camp_cap`) stay on `ready`.
            has_tower: Number(f.towers || 0) > 0,
            tower_building: Boolean(busy.Tower),
            has_farm: Number(f.farms || 0) > 0,
            farm_building: Boolean(busy.Farm),
            has_factory: Number(f.factories || 0) > 0,
            factory_building: Boolean(busy.Factory),
            factory_level: Number(ready.Factory?.level || 0),
            factory_cap: Number(ready.Factory?.cap || 0),
            factory_selected: selected(ready.Factory),
            has_trading: Number(f.trading_posts || 0) > 0,
            trading_building: Boolean(busy.TradingPost),
            has_camp: Number(f.military_camps || 0) > 0,
            camp_building: Boolean(busy.MilitaryCamp),
            camp_level: Number(camp?.level || 0),
            camp_cap: Number(camp?.cap || 0),
            camp_selected: selected(camp),
            // The Tower under the highest City: its level is the SAM lesson's goal (Lv 6).
            tower_level: Number(ready.Tower?.level || 0),
            tower_selected: selected(ready.Tower),
            has_port: Boolean(ready.Port),
            port_building: Boolean(busy.Port),
            port_queued: Boolean(ready.Port?.queued),
            port_site_ready: Boolean(f.port_site_ready),
            has_warship: Number(f.warships_owned || 0) > 0,
            camp_building_cap: Number(busy.MilitaryCamp?.cap || 0),
            coastal_site: Boolean(f.has_shore || f.port_site_ready || f.coast_city_needed),
            // Allies or water close every way to the sea.
            sea_blocked: f.guide_focus === "sea" && !f.has_shore && f.sea_route === false,
            boxed_in:
                (f.guide_focus === "expansion" || f.guide_focus === "expansion_follow") &&
                !f.can_expand,
            boat_target_alive:
                typeof f.boat_target_faction_id === "string" && !dead(f.boat_target_faction_id) &&
                !liveAllies.includes(f.boat_target_faction_id),
            boat_target_bordering: bordering.includes(f.boat_target_faction_id),
            // Lessons already finished in this match, so a detour can run once.
            completed_steps: state.completed,
            no_landing_site: f.guide_focus === "navigation" && f.landing === false &&
                Number(f.boats_in_flight) === 0 && (!f.has_shore || !f.boat_capacity_full),
            tribe_bordering: Boolean(f.tribe_on_border),
            rival_alive: !dead("rival"),
            decoy_city_available: f.decoy_city_available === true,
            tribe_1_alive: !dead("tribe"),
            tribe_2_alive: !dead("tribe_2"),
            tribe_3_alive: !dead("tribe_3"),
            any_tribe_alive: aliveTribes.length > 0,
            player_defeated_tribe: Number(f.tribes_eaten) > 0,
            req_ally_open:
                !dead("requested_ally") &&
                !liveAllies.includes("requested_ally") &&
                !hostile.includes("requested_ally"),
            req_ally_pending: reqSent.includes("requested_ally"),
            req_ally_menu: f.menu_role === "requested_ally",
            req_ally_allied: liveAllies.includes("requested_ally"),
            req_ally_alive: !dead("requested_ally"),
            off_ally_alive: !dead("offering_ally"),
            req_ally_aid_pending:
                !dead("requested_ally") && liveAllies.includes("requested_ally") && !reqAidDone,
            off_ally_open:
                !dead("offering_ally") &&
                !liveAllies.includes("offering_ally") &&
                !hostile.includes("offering_ally"),
            off_ally_allied: liveAllies.includes("offering_ally"),
            has_atom: nukes.includes("AtomBomb"),
            has_hydrogen: nukes.includes("HydrogenBomb"),
            has_mirv: nukes.includes("MIRV"),
            atom_selected: f.selected_nuke === "AtomBomb",
            hydrogen_selected: f.selected_nuke === "HydrogenBomb",
            mirv_selected: f.selected_nuke === "MIRV",
            council_nukes_on:
                Boolean(
                    (Number.isInteger(f.council_mask) && (Number(f.council_mask) & 1024) === 0) ||
                        u.hud_council_nukes_on ||
                        f.council_configured,
                ),
            can_betray_requested: !dead("requested_ally") && liveAllies.includes("requested_ally"),
            rankings_second: Boolean(u.rankings_second),
        };
    }
    let derivedFacts: CampaignRecord = Object.create(null);
    function matches(when: CampaignRecord): boolean {
        if (!when || typeof when !== "object") return false;
        if (Array.isArray(when.all)) return when.all.every((clause: CampaignRecord) => matches(clause));
        if (Array.isArray(when.any)) return when.any.some((clause: CampaignRecord) => matches(clause));
        if (when.not) return !matches(when.not);
        if (when.choice) return state.choices[when.choice] === when.equals;
        if (!when.fact) return false;
        const val = when.fact in facts ? facts[when.fact] : derivedFacts[when.fact];
        if (when.truthy === true) return Boolean(val);
        if (when.truthy === false) return !val;
        if ("eq" in when) return val === when.eq;
        if ("includes" in when) return Array.isArray(val) && val.includes(when.includes);
        if ("lte" in when) return Number(val || 0) <= Number(when.lte);
        return Number(val || 0) >= Number(when.gte ?? 1);
    }
    const interruptReturnStack: string[] = [];
    const interruptsFired = new Set<string>();
    const activeInterrupts = new Set<string>();
    let cameraSettleStartedMs: number | null = null;
    function resumeInterrupted(key: string) {
        const saved = interruptResume.get(key);
        interruptResume.delete(key);
        enter(key, true);
        if (saved) {
            state.line = saved.line;
            baseline = saved.baseline;
            uiBaseline = saved.uiBaseline;
        }
    }
    function popInterruptReturn(): string | null {
        while (interruptReturnStack.length) {
            const back = interruptReturnStack.pop()!;
            if (byId.has(back)) return back;
        }
        return null;
    }
    function progress() {
        const step = byId.get(state.id),
            trigger = step!.trigger;
        if (!trigger) return { current: 0, target: 0 };
        if (planner || graphFlow) {
            if (step?.camera_only && ["zoom_in_complete", "zoom_out_complete"].includes(trigger.type)) {
                // Jest #04: "One pinch out should be enough." One deliberate gesture from this
                // lesson's starting scale passes, on touch, trackpad and wheel alike.
                // Accept an attempted gesture at the physical limit as well.
                const inward = trigger.type === "zoom_in_complete";
                const events = inward ? "zoom_in_events" : "zoom_out_events";
                const start = Number(baseline.camera_zoom);
                const scale = Number(facts.camera_zoom);
                const moved = Number(facts[events] || 0) > Number(baseline[events] || 0);
                const reached = inward
                    ? scale >= start * 1.2 || facts.zoom_in_complete
                    : scale <= start / 1.2 || facts.zoom_out_complete;
                return { current: moved && reached ? 1 : 0, target: 1 };
            }
            if (trigger.type === "warship_selected" || trigger.type === "warship_move_targeting")
                return { current: Number(Boolean(facts[METRICS[trigger.type]])), target: 1 };
            if (trigger.type === "territory" && step?.guide?.target === "assault")
                return { current: Number(facts.territory_percent || 0), target: trigger.value };
            if (trigger.type === "fleet" && trigger.unit === "TransportShip" && !trigger.target &&
                step?.guide?.target === "landing" && facts.manual_transports != null) {
                const from = trigger.scope === "step" ? baseline : trigger.scope === "episode" ? initial : null;
                const total = Number(facts.manual_transports) - Number(from?.manual_transports || 0);
                return { current: Math.max(0, total), target: Number(trigger.value || 1) };
            }
            if (trigger.type === "territory" && step?.guide?.target === "expand") {
                // Taps made during this step, so earlier orders never pre-fill the goal.
                const goal = Number(trigger.value || 1);
                // Expanding and attacking are one action: a tap counts whoever owns the land.
                const orders = (from: CampaignRecord) =>
                    Number(from.manual_expansions || 0) + Number(from.manual_attacks || 0);
                const taps = orders(facts) - orders(baseline);
                return { current: Math.min(Math.max(taps, 0), goal), target: goal };
            }
            if (trigger.type === "structure_level") {
                const ready = facts.ready?.[trigger.kind], busy = facts.busy?.[trigger.kind];
                const building = !ready || (busy && (busy.cap > ready.cap ||
                    (busy.cap === ready.cap && busy.level > ready.level))) ? busy : ready;
                return { current: Math.min(building?.level || 0, trigger.value), target: trigger.value };
            }
            if (trigger.type === "attack" && !trigger.target) {
                // Accepted orders, like the paused gate: a tap that joins a live attack on the
                // same faction starts no new attack, so the attacks count would never move.
                const origin =
                    trigger.scope === "step" ? baseline : trigger.scope === "episode" ? initial || {} : {};
                const goal = Number(trigger.value || 1);
                const taps = Number(facts.manual_attacks || 0) - Number(origin.manual_attacks || 0);
                return { current: Math.min(Math.max(taps, 0), goal), target: goal };
            }
        }
        const reference =
            trigger.scope === "step" ? baseline : trigger.scope === "episode" ? initial || {} : {};
        let current: number,
            target = Number(trigger.value || 1);
        if (trigger.type === "contact" || trigger.type === "defeated" || trigger.type === "eliminated") {
            // `live` asks who touches the border now; plain contact is a memory that never clears.
            const field =
                trigger.type === "contact"
                    ? trigger.live === true
                        ? "bordering_faction_ids"
                        : "contact_faction_ids"
                    : trigger.type === "defeated"
                      ? "defeated_faction_ids"
                      : "eliminated_faction_ids";
            if (trigger.type === "contact" && Array.isArray(trigger.targets)) {
                current = trigger.targets.filter(
                    (factionId: string) =>
                        (facts[field] || []).includes(factionId) &&
                        (trigger.live === true || !(reference[field] || []).includes(factionId)),
                ).length;
                target = Number(trigger.value || 1);
            } else if (
                (trigger.type === "defeated" || trigger.type === "eliminated") &&
                Array.isArray(trigger.targets)
            ) {
                current = trigger.targets.filter(
                    (factionId: string) =>
                        (facts[field] || []).includes(factionId) &&
                        !(reference[field] || []).includes(factionId),
                ).length;
                target = Number(trigger.value || trigger.targets.length);
            } else {
                current =
                    (facts[field] || []).includes(trigger.target) &&
                    (trigger.live === true || !(reference[field] || []).includes(trigger.target))
                        ? 1
                        : 0;
                target = 1;
            }
        } else if (trigger.type === "ui") {
            const uiReference =
                trigger.scope === "step" ? uiBaseline : trigger.scope === "episode" ? initialUi : {};
            const inputCount = Number(ui[trigger.action] || 0) - Number(uiReference[trigger.action] || 0);
            const outcomes = Array.isArray(trigger.outcomes)
                ? trigger.outcomes
                : trigger.outcome
                  ? [trigger.outcome]
                  : [];
            if (outcomes.length) {
                const outcome = MENU_GUIDE_OUTCOMES[outcomes[0]];
                if (outcome && outcome.kind === "screen") {
                    current = facts.screen === outcome.screen ? 1 : 0;
                    target = 1;
                } else {
                    const currentOutcomes = facts.menu_outcomes || {};
                    const referenceOutcomes = reference.menu_outcomes || {};
                    current = outcomes.reduce(
                        (sum: number, outcomeId: string) =>
                            sum +
                            Number(currentOutcomes[outcomeId] || 0) -
                            Number(referenceOutcomes[outcomeId] || 0),
                        0,
                    );
                    target = 1;
                }
            } else if (trigger.action === "attack_ratio") {
                const ratio = Number(facts.attack_ratio);
                const reached =
                    graphFlow && step?.guide?.target === "attack_ratio"
                        ? ratio >= target - 0.005
                        : Math.abs(ratio - target) < 0.005;
                current = inputCount > 0 && reached ? 1 : 0;
                target = 1;
            } else if (Object.hasOwn(COUNCIL_SELECTIONS, trigger.action)) {
                const [mask, selected] = COUNCIL_SELECTIONS[trigger.action];
                current =
                    inputCount > 0 && Number.isInteger(facts.council_mask) &&
                    (facts.council_mask & mask) === selected ? 1 : 0;
                target = 1;
            } else {
                current = inputCount;
                target = 1;
            }
        } else if (trigger.type === "building_selected") {
            const expected = step?.guide?.target === "upgrade_building"
                ? (facts.ready?.[trigger.kind] || facts.busy?.[trigger.kind])?.id : null;
            current = facts.selected_building_kind === trigger.kind &&
                (expected != null ? Number(facts.selected_building_id) === Number(expected)
                    : !(graphFlow && step?.guide?.target === "upgrade_building")) ? 1 : 0;
            target = 1;
        } else if (trigger.type === "camera_home") {
            current = facts.camera_home === true ? 1 : 0;
            target = 1;
        } else if (trigger.type === "zoom_out_complete") {
            current = zoomOutProgress(facts);
            target = Number(trigger.value || 1);
            if (Number(facts.zoom_out_events || 0) - Number(reference.zoom_out_events || 0) < 1) current = 0;
        } else if (trigger.type === "zoom_in_complete") {
            const zoomEvents = Number(facts.zoom_in_events || 0) - Number(reference.zoom_in_events || 0);
            const reachedZoom =
                Number.isFinite(Number(facts.camera_zoom)) &&
                Number(facts.camera_zoom) >= Number(facts.camera_zoom_target);
            const triggerDistance = Number(trigger.distance || 12);
            const cameraTargetRadius =
                Number.isFinite(facts.camera_target_radius) && facts.camera_target_radius > 0
                    ? facts.camera_target_radius
                    : triggerDistance;
            const reachedFaction =
                !trigger.target ||
                (Number.isFinite(Number(facts.camera_target_distance)) &&
                    Number(facts.camera_target_distance) <= Math.min(cameraTargetRadius, triggerDistance));
            current = zoomEvents > 0 && reachedZoom && reachedFaction ? 1 : 0;
            target = 1;
        } else if (trigger.type === "hover") {
            current = facts.tutorial_target_hovered === true ? 1 : 0;
            target = 1;
        } else if (trigger.type === "camera_target" && Number.isFinite(trigger.distance)) {
            const distance = facts.camera_target_distance;
            const cameraTargetRadius =
                Number.isFinite(facts.camera_target_radius) && facts.camera_target_radius > 0
                    ? facts.camera_target_radius
                    : trigger.distance;
            current =
                typeof distance === "number" && Number.isFinite(distance) && distance <= cameraTargetRadius &&
                    (!trigger.required ||
                        Number(facts.camera_drag_events || 0) > Number(reference.camera_drag_events || 0) ||
                        Number(facts.camera_key_pan_events || 0) > Number(reference.camera_key_pan_events || 0))
                    ? 1
                    : 0;
            target = 1;
        } else if (trigger.type === "alliance_request" && trigger.target) {
            const submitted = (facts.alliance_request_faction_ids || []).includes(trigger.target);
            const formed = (facts.alliance_faction_ids || []).includes(trigger.target);
            const alreadyAllied = (reference.alliance_faction_ids || []).includes(trigger.target);
            current = submitted || (formed && (!trigger.required || !alreadyAllied)) ? 1 : 0;
            target = 1;
        } else if (trigger.type === "alliance" && trigger.target) {
            current =
                (facts.alliance_faction_ids || []).includes(trigger.target) &&
                !(reference.alliance_faction_ids || []).includes(trigger.target)
                    ? 1
                    : 0;
            target = 1;
        } else if (trigger.type === "troops") {
            current = Number(facts.troops || 0);
        } else if (trigger.type === "attack" && trigger.target) {
            const field = graphFlow && facts.manual_attacks_by_faction ? "manual_attacks_by_faction" : "attacks_by_faction_id";
            current = Number(facts[field]?.[trigger.target] || 0) - Number(reference[field]?.[trigger.target] || 0);
        } else if (trigger.type === "incoming_attack") {
            current =
                (facts.incoming_attack_faction_ids || []).includes(trigger.target) &&
                !(reference.incoming_attack_faction_ids || []).includes(trigger.target) ? 1 : 0;
            target = 1;
        } else if (trigger.type === "fleet" && trigger.target) {
            const byTarget =
                Number((facts.transport_fleets_by_faction_id || {})[trigger.target] || 0) -
                Number((reference.transport_fleets_by_faction_id || {})[trigger.target] || 0);
            const byType = trigger.unit
                ? Number((facts.fleets_by_type || {})[trigger.unit] || 0) -
                  Number((reference.fleets_by_type || {})[trigger.unit] || 0)
                : byTarget;
            current = Math.min(byTarget, byType);
        } else if (trigger.type === "fleet" && trigger.unit) {
            current =
                Number((facts.fleets_by_type || {})[trigger.unit] || 0) -
                Number((reference.fleets_by_type || {})[trigger.unit] || 0);
        } else if (trigger.type === "resource_transfer" && trigger.recipient) {
            const resources = (trigger.resources && trigger.resources.slice().sort().join("_")) || "total";
            const currentCounts =
                (facts.resource_transfers_by_recipient_faction_id || {})[trigger.recipient] || {};
            const baselineCounts =
                (reference.resource_transfers_by_recipient_faction_id || {})[trigger.recipient] || {};
            current = Number(currentCounts[resources] || 0) - Number(baselineCounts[resources] || 0);
        } else if (trigger.type === "resource_request_rejected" && trigger.target) {
            current = (facts.resource_requests_rejected_faction_ids || []).includes(trigger.target) ? 1 : 0;
            target = 1;
        } else if (trigger.type === "resource_request_resolved" && trigger.target) {
            current =
                (facts.resource_requests_rejected_faction_ids || []).includes(trigger.target) ||
                (facts.resource_requests_accepted_faction_ids || []).includes(trigger.target)
                    ? 1
                    : 0;
            target = 1;
        } else if (trigger.type === "alliance_broken" && trigger.target) {
            current = (facts.alliances_broken_faction_ids || []).includes(trigger.target) ? 1 : 0;
            target = 1;
        } else if (trigger.type === "emote" && trigger.kind) {
            current =
                Number((facts.manual_emotes_by_kind || {})[trigger.kind] || 0) -
                Number((reference.manual_emotes_by_kind || {})[trigger.kind] || 0);
            target = Number(trigger.value || 1);
        } else if (trigger.type === "resource_request" && (trigger.target || trigger.recipient)) {
            const targetFaction = String(trigger.target || trigger.recipient);
            if (Array.isArray(trigger.resources) && trigger.resources.length) {
                const resources = trigger.resources.slice().sort().join("_");
                const currentCounts =
                    (facts.resource_requests_by_target_resources || {})[targetFaction] || {};
                const baselineCounts =
                    (reference.resource_requests_by_target_resources || {})[targetFaction] || {};
                current = Number(currentCounts[resources] || 0) - Number(baselineCounts[resources] || 0);
            } else {
                current =
                    Number((facts.resource_requests_by_target_faction_id || {})[targetFaction] || 0) -
                    Number((reference.resource_requests_by_target_faction_id || {})[targetFaction] || 0);
            }
        } else if (trigger.type === "structure_level") {
            const kind = String(trigger.kind || "").replace(/([a-z0-9])([A-Z])/g, "$1_$2").toLowerCase();
            // A faction-scoped trigger counts that campaign faction's buildings instead of the player's.
            const currentLevels = trigger.faction
                ? (facts.faction_structure_levels || {})[trigger.faction] || {}
                : facts.structure_levels || {};
            const baselineLevels = trigger.faction
                ? (reference.faction_structure_levels || {})[trigger.faction] || {}
                : reference.structure_levels || {};
            current = Number(currentLevels[kind] || 0) - Number(baselineLevels[kind] || 0);
            target = Number(trigger.value || 1);
        } else if (trigger.type === "deployment_over") {
            // A state: the deployment countdown has run out and the match is live.
            current = facts.deployment_active === true ? 0 : 1;
            target = 1;
        } else if (trigger.type === "rankings_closed") {
            // A state: the rankings sheet the previous step opened is closed again.
            current = facts.leaderboard_open === true ? 0 : 1;
            target = 1;
        } else if (trigger.type === "council_closed") {
            // A state: the X, the robot button, Escape, another panel or an Era offer all close it.
            current = facts.council_open === true ? 0 : 1;
            target = 1;
        } else if (trigger.type === "nuke_landed") {
            // A state, not a count: every nuke the player fired has detonated or been shot down.
            current = Number(facts.nukes_in_flight || 0) === 0 ? 1 : 0;
            target = 1;
        } else if (trigger.type === "nuke" && trigger.kind) {
            // Any launch of that bomb counts, wherever it lands: a miss never strands the lesson.
            const currentCounts = facts.nukes_by_kind || {};
            const baselineCounts = reference.nukes_by_kind || {};
            current =
                Number(currentCounts[trigger.kind] || 0) - Number(baselineCounts[trigger.kind] || 0);
        } else {
            let field = METRICS[trigger.type];
            if (trigger.type === "territory" && trigger.scope === "total") field = "tiles";
            current = Number(facts[field] || 0) - Number(reference[field] || 0);
        }
        if (trigger.type === "territory" && trigger.scope === "total" && trigger.comparison === "lte") {
            return { current: current <= target ? target : 0, target };
        }
        return { current: Math.min(target, Math.max(0, current)), target };
    }
    /** Every player action breathes before the next line; longer when there is something to watch.
     * A step's own `hold_after_complete_ms` wins. Automatic steps and nuke launches (the watch
     * step is their beat) move straight on. */
    function holdAfter(step: CampaignStep): number {
        const own = step.hold_after_complete_ms;
        if (typeof own === "number") return Number.isSafeInteger(own) && own > 0 ? own : 0;
        const type = String(step.trigger?.type || "");
        if (!["objective", "guide"].includes(step.type) || !type ||
            ["camera_home", "deployment_over", "nuke"].includes(type)) return 0;
        const watch = /^(attack|territory|tribes_eaten|eliminated|defeated|alliance_broken|warship_|city_upgrade|structure_)/
            .test(type) || step.trigger?.action === "hud_upgrade_all";
        return watch ? 1500 : 350;
    }
    function targetUnavailable(step: CampaignStep, result: { current: number; target: number }) {
        const trigger = step.trigger;
        if (!trigger || !["objective", "guide"].includes(step.type)) return false;
        // An empty projection during an Era handoff is not evidence of a lost coastal city.
        if (trigger.type === "port_site" && facts.building_anchors_ready === false) return false;
        // `skip_when` ends a step the player can no longer do (an isolated target): same path as a vanished target.
        if (step.skip_when != null && matches(step.skip_when)) return true;
        const eliminated = facts.eliminated_faction_ids || [];
        // Only decide loss after the native owner has published this step's collection.
        if (step.unavailable_next && trigger.kind && facts.building_anchors_ready &&
            ["building_selected", "structure_level"].includes(trigger.type) &&
            !facts.ready?.[trigger.kind] && !facts.busy?.[trigger.kind]) return true;
        const namedOpponent = trigger.target || (step.guide?.target === "target_action" && step.marker?.target);
        if (graphFlow && namedOpponent && ["attack", "defeated", "eliminated"].includes(trigger.type) &&
            facts.live_allies?.includes(namedOpponent)) return true;
        const targets = Array.isArray(trigger.targets)
            ? trigger.targets
            : [trigger.target || trigger.recipient];
        const factionTargets: string[] = targets.filter(
            (target: unknown): target is string => typeof target === "string" && target !== "player",
        );
        if (!factionTargets.length) return false;
        const field =
            trigger.type === "contact"
                ? trigger.live === true
                    ? "bordering_faction_ids"
                    : "contact_faction_ids"
                : trigger.type === "defeated"
                  ? "defeated_faction_ids"
                  : trigger.type === "eliminated"
                    ? "eliminated_faction_ids"
                    : null;
        const observed = field ? facts[field] || [] : [];
        const reference =
            trigger.scope === "step" ? baseline : trigger.scope === "episode" ? initial || {} : {};
        const priorObserved = field ? reference[field] || [] : [];
        const remaining = factionTargets.filter(
            (target: string) =>
                !eliminated.includes(target) &&
                !(observed.includes(target) && !priorObserved.includes(target)) &&
                !(trigger.type === "contact" && observed.includes(target)),
        );
        if (factionTargets.length > 1) return result.current + remaining.length < result.target;
        if (
            trigger.type === "contact" &&
            observed.includes(factionTargets[0]) &&
            result.current < result.target
        )
            return true;
        if (
            (trigger.type === "alliance" || (trigger.required && trigger.type === "alliance_request")) &&
            (facts.alliance_faction_ids || []).includes(factionTargets[0]) &&
            result.current < result.target
        )
            return true;
        return eliminated.includes(factionTargets[0]) && result.current < result.target;
    }
    let activeReaction: ActiveReaction | null = null;
    function activePreDefeatTargets() {
        if (state.done) return [];
        const step = byId.get(state.id);
        if (
            !step ||
            !["objective", "guide"].includes(step.type) ||
            !step.trigger ||
            step.trigger.type !== "defeated"
        )
            return [];
        const objectiveTargets = Array.isArray(step.trigger.targets)
            ? step.trigger.targets
            : [step.trigger.target];
        return (definition.reactions || [])
            .filter(
                (reaction: CampaignRecord) =>
                    reaction.when.type === "pre_defeat" &&
                    reaction.during === step.id &&
                    objectiveTargets.includes(reaction.when.target) &&
                    !state.reactionsShown.includes(reaction.id + "@" + reaction.when.target),
            )
            .map((reaction: CampaignRecord) => reaction.when.target);
    }
    function loopShouldStop(sequence: BackgroundEmoteSequence) {
        if (!sequence.loop) return false;
        if (sequence.reaction?.reaction.during && sequence.reaction.reaction.during !== state.id) return true;
        const step = byId.get(state.id)!;
        const result = ["objective", "guide"].includes(step.type) && step.trigger ? progress() : null;
        if (!result || result.current >= result.target || targetUnavailable(step, result)) return true;
        if (
            step.guide?.kind === "world" &&
            step.guide.target === "target_action" &&
            step.trigger?.type === "defeated" &&
            step.trigger.target
        ) {
            const target = step.trigger.target;
            return (
                Number((facts.attacks_by_faction_id || {})[target] || 0) >
                Number((baseline.attacks_by_faction_id || {})[target] || 0)
            );
        }
        return false;
    }
    function timerOccurrence(reaction: CampaignRecord) {
        if (reactionTimerStartedAtMs === null) return null;
        const afterMs = reaction.when.after_ms;
        const repeatMs = reaction.when.repeat_ms;
        if (!Number.isSafeInteger(afterMs) || afterMs <= 0) return null;
        if (repeatMs != null && (!Number.isSafeInteger(repeatMs) || repeatMs <= 0)) return null;
        const firstDueAt = reactionTimerStartedAtMs + afterMs;
        if (repeatMs == null)
            return {
                dueAt: firstDueAt,
                instanceId: reaction.id,
                ready: currentTimeMs >= firstDueAt,
                nextDueAt: firstDueAt,
                repeats: false,
            };
        if (currentTimeMs < firstDueAt)
            return {
                dueAt: firstDueAt,
                instanceId: reaction.id + "@timer:0",
                ready: false,
                nextDueAt: firstDueAt,
                repeats: true,
            };
        const occurrence = Math.floor((currentTimeMs - firstDueAt) / repeatMs);
        const dueAt = firstDueAt + occurrence * repeatMs;
        const ready = currentTimeMs - dueAt <= EXCHANGE_GAP_MS;
        return {
            dueAt,
            instanceId: reaction.id + "@timer:" + occurrence,
            ready,
            nextDueAt: dueAt + repeatMs,
            repeats: true,
        };
    }
    function nextReaction() {
        const contactFactionIds = facts.contact_faction_ids || [];
        const gameplayActive = !["scene", "choice", "end"].includes(byId.get(state.id)!.type);
        return (
            (definition.reactions || [])
                .flatMap((reaction: CampaignRecord, index: number) => {
                    const type = reaction.when.type;
                    const isFirstContact = type === "first_contact";
                    const isContact = type === "contact" || isFirstContact;
                    const duringActive = !reaction.during || reaction.during === state.id;
                    let targets: string[] = [];
                    if (isFirstContact && !state.firstContactTarget) {
                        const eligible = reaction.when.targets || [];
                        targets = eligible
                            .filter(
                                (factionId: string) =>
                                    contactFactionIds.includes(factionId) &&
                                    !state.contactsResolved.includes(factionId),
                            )
                            .slice(0, 1);
                    } else if (type === "contact" && reaction.when.target) {
                        const isNewContact =
                            !reaction.during ||
                            !(baseline.contact_faction_ids || []).includes(reaction.when.target);
                        if (
                            duringActive &&
                            isNewContact &&
                            contactFactionIds.includes(reaction.when.target) &&
                            !state.contactsResolved.includes(reaction.when.target)
                        )
                            targets = [reaction.when.target];
                    } else if (type === "contact" && reaction.when.relation) {
                        const factions = new Map<string, CampaignRecord>(
                            ((roster && roster.factions) || []).map((faction) => [faction.id, faction]),
                        );
                        targets = contactFactionIds.filter((factionId: string) => {
                            const faction = factions.get(factionId);
                            return (
                                !state.contactsResolved.includes(factionId) &&
                                (!faction || faction.can_request_alliance !== false) &&
                                ((faction && faction.relation) || "neutral") === reaction.when.relation
                            );
                        });
                    }
                    if (isContact) {
                        if (!gameplayActive) return [];
                        if (reaction.after && !state.completed.includes(reaction.after)) return [];
                        return targets.map((target) => ({
                            reaction,
                            index,
                            target,
                            isContact,
                            isFirstContact,
                            priority: isFirstContact ? 0 : reaction.when.target ? 1 : 2,
                            instanceId: reaction.id + "@" + target,
                        }));
                    }
                    if (type === "alliance") {
                        return gameplayActive &&
                            (facts.alliance_faction_ids || []).includes(reaction.when.target) &&
                            (!reaction.after || state.completed.includes(reaction.after))
                            ? [
                                  {
                                      reaction,
                                      index,
                                      target: reaction.when.target,
                                      isContact: false,
                                      isFirstContact: false,
                                      priority: 1,
                                      instanceId: reaction.id,
                                  },
                              ]
                            : [];
                    }
                    if (type === "pre_defeat") {
                        const ready =
                            gameplayActive &&
                            duringActive &&
                            (facts.pre_defeat_faction_ids || []).includes(reaction.when.target);
                        return ready
                            ? [
                                  {
                                      reaction,
                                      index,
                                      target: reaction.when.target,
                                      isContact: false,
                                      isFirstContact: false,
                                      priority: 0,
                                      instanceId: reaction.id + "@" + reaction.when.target,
                                  },
                              ]
                            : [];
                    }
                    if (type === "timer") {
                        const step = byId.get(state.id)!;
                        const result =
                            ["objective", "guide"].includes(step.type) && step.trigger ? progress() : null;
                        const timer = timerOccurrence(reaction);
                        const ready =
                            gameplayActive &&
                            duringActive &&
                            result &&
                            result.current < result.target &&
                            timer &&
                            timer.ready;
                        return ready
                            ? [
                                  {
                                      reaction,
                                      index,
                                      target: "",
                                      isContact: false,
                                      isFirstContact: false,
                                      priority: 2,
                                      instanceId: timer.instanceId,
                                      dueAt: timer.dueAt,
                                  },
                              ]
                            : [];
                    }
                    const receipt =
                        type === "support" &&
                        facts.support_deliveries_by_faction_id &&
                        facts.support_deliveries_by_faction_id[reaction.when.target];
                    const ready =
                        gameplayActive &&
                        state.completed.includes(reaction.after) &&
                        receipt &&
                        receipt.deliveries > 0;
                    return ready
                        ? [
                              {
                                  reaction,
                                  index,
                                  receipt,
                                  target: reaction.when.target,
                                  isContact: false,
                                  isFirstContact: false,
                                  priority: 3,
                                  instanceId: reaction.id,
                              },
                          ]
                        : [];
                })
                .filter(
                    (item: CampaignRecord) =>
                        !state.reactionsShown.includes(item.instanceId) &&
                        !backgroundReactions.has(item.instanceId),
                )
                .sort(
                    (a: CampaignRecord, b: CampaignRecord) =>
                        a.priority - b.priority ||
                        (Number.isFinite(a.dueAt) && Number.isFinite(b.dueAt) ? b.dueAt - a.dueAt : 0) ||
                        Number((a.receipt && a.receipt.first_tick) || 0) -
                            Number((b.receipt && b.receipt.first_tick) || 0) ||
                        a.index - b.index,
                )[0] || null
        );
    }
    function nextTimerDelayMs() {
        const remaining = [...backgroundEmotes.values()].map((sequence) =>
            sequence.phase === "prepare"
                ? 100
                : Math.max(1, (sequence.until || currentTimeMs) - currentTimeMs),
        );
        const step = byId.get(state.id)!;
        const dialogueActive = Boolean(activeReaction || exchange?.phase === "dialogue");
        if (
            !state.done &&
            !dialogueActive &&
            step.trigger &&
            ["objective", "guide"].includes(step.type) &&
            reactionTimerStartedAtMs !== null
        ) {
            const result = progress();
            if (result.current < result.target) {
                remaining.push(
                    ...(definition.reactions || [])
                        .filter(
                            (reaction: CampaignRecord) =>
                                reaction.when.type === "timer" &&
                                reaction.during === state.id &&
                                !(reaction.when.repeat_ms == null && state.reactionsShown.includes(reaction.id)),
                        )
                        .map((reaction: CampaignRecord) => {
                            const timer = timerOccurrence(reaction);
                            if (!timer) return null;
                            if (backgroundReactions.has(timer.instanceId)) return null;
                            if (state.reactionsShown.includes(timer.instanceId))
                                return timer.repeats ? timer.nextDueAt - currentTimeMs : null;
                            if (!timer.ready) return timer.nextDueAt - currentTimeMs;
                            return 1;
                        })
                        .filter((delay: number | null): delay is number => Number.isFinite(delay)),
                );
            }
        }
        if (planner && !state.done && !dialogueActive && !exchange) {
            const holdDelay = planner.holdRemainingMs?.(state.id);
            if (holdDelay != null && Number.isFinite(holdDelay)) remaining.push(holdDelay);
        }
        return remaining.length ? Math.max(1, Math.min(...remaining)) : null;
    }
    function pausesForStep(step: CampaignStep) {
        if (
            step.pause_game === true ||
            // Dimming pauses unless the step says the match keeps running.
            (step.pause_game !== false && stepDimsOutside(step)) ||
            step.type === "choice" ||
            step.type === "end"
        )
            return true;
        if (step.type !== "scene") return false;
        if (
            ["dialogue", "chapter", "celebration"].includes(step.presentation || "")
        )
            return true;
        return Boolean(step.title_key || step.body_key || step.lines);
    }
    function targetedFactionActionStep(step: CampaignStep) {
        return Boolean(
            step.guide?.kind === "world" &&
                ["target_action", "nameplate", "player", "expand"].includes(step.guide.target) &&
                step.trigger &&
                ["attack", "contact", "defeated", "eliminated"].includes(step.trigger.type),
        );
    }
    function targetAttackPauseForStep(step: CampaignStep) {
        if (
            step.pause_game === false ||
            !targetedFactionActionStep(step) ||
            step.trigger?.type === "contact" ||
            facts.target_action_mode !== "attack"
        )
            return false;
        const targets = Array.isArray(step.trigger.targets)
            ? step.trigger.targets
            : [step.trigger.target];
        const target = targets.find(
            (id: string) =>
                id &&
                !(facts.defeated_faction_ids || []).includes(id) &&
                !(facts.eliminated_faction_ids || []).includes(id),
        );
        if (!target) return false;
        return (
            Number((facts.attacks_by_faction_id || {})[target] || 0) <=
            Number((baseline.attacks_by_faction_id || {})[target] || 0)
        );
    }
    function view() {
        currentTimeMs = readClock();
        const step = byId.get(state.id)!;
        const expansionStarted =
            step!.paused_action === "expand_once_then_resume" &&
            Number(facts.wilderness_orders_accepted || 0) > Number(baseline.wilderness_orders_accepted || 0);
        const targetAttackPause = targetAttackPauseForStep(step!);
        const nonBlockingContactReaction =
            activeReaction &&
            ["contact", "first_contact"].includes(activeReaction.reaction.when.type) &&
            activeReaction.reaction.pause_game !== true;
        const dynamicAttackPause =
            targetAttackPause && !nonBlockingContactReaction && activeReaction?.reaction.pause_game !== false;
        const targetedFactionStep = targetedFactionActionStep(step!);
        // The simulation opens the era offer on its own ticks and a paused game never ticks, so this
        // pause starts only once the offer is open.
        const eraOfferWait = step!.paused_action === "era_offer_stay_paused" && !facts.era_offer_open;
        // Post-completion holds on `*_then_resume` steps must run unpaused so the player sees the
        // action they just triggered (patrol, recall, aid response) play out instead of freezing.
        const holdingResumeStep =
            waitKind === "hold" &&
            waitUntilMs !== null &&
            currentTimeMs < waitUntilMs &&
            typeof step!.paused_action === "string" &&
            step!.paused_action.endsWith("_then_resume");
        const stepPaused = holdingResumeStep
            ? false
            : targetedFactionStep
              ? step!.trigger?.type !== "contact" && dynamicAttackPause
              : pausesForStep(step!) && !expansionStarted && !eraOfferWait;
        const stepPausedAction = stepPaused
            ? targetAttackPause
                ? "attack_once_then_resume"
                : step!.paused_action || null
            : null;
        if (exchange) {
            const exchangeLine = exchange.lines[exchange.index];
            const modalLine: CampaignStep | null =
                exchange.phase === "dialogue"
                    ? {
                          id: "exchange-" + exchange.token,
                          type: "scene",
                          speaker: exchangeLine.speaker,
                          title_key: exchangeLine.title_key,
                          show_title: exchangeLine.show_title,
                          body_key: exchangeLine.body_key || exchangeLine.emote_text_key,
                          presentation: "dialogue",
                          ...(exchange.reactionInstance === null && step!.camera
                              ? { camera: step!.camera }
                              : {}),
                      }
                    : null;
            return {
                definition,
                step: modalLine || step,
                line: modalLine || step,
                progress: progress(),
                paused: exchange.phase === "dialogue" || Boolean(activeReaction) || stepPaused,
                paused_action:
                    exchange.phase === "dialogue" || activeReaction ? null : stepPausedAction,
                done: false,
                choices: [],
                state,
                unlocks: copy(state.unlocks),
                waiting: exchange.phase !== "dialogue",
                wait_remaining_ms: Math.max(1, (exchange.until || currentTimeMs) - currentTimeMs),
                exchange: exchangeLine,
                exchange_phase: exchange.phase,
                exchange_token: exchange.token,
                pre_defeat_targets: activePreDefeatTargets(),
                ...(activeReaction
                    ? {
                          reaction: activeReaction.reaction.id,
                          reactionInstance: activeReaction.instanceId,
                          reactionTarget: activeReaction.target,
                          reactionData: activeReaction.reaction,
                      }
                    : {}),
            };
        }
        if (activeReaction) {
            const reaction = activeReaction.reaction;
            const hasChoices = Array.isArray(reaction.choices) && reaction.choices.length > 0;
            const factionSpeaker =
                reaction.when.type === "first_contact" || reaction.when.relation
                    ? Object.keys(definition.speakers || {}).find(
                          (key) => definition.speakers[key].faction === activeReaction!.target,
                      )
                    : null;
            const response: CampaignStep = {
                ...Object.fromEntries(REACTION_DIALOGUE_FIELDS.map((field) => [field, reaction[field]])),
                id: "reaction-" + activeReaction.instanceId,
                type: hasChoices ? "choice" : "scene",
                speaker: reaction.speaker || factionSpeaker,
                presentation: "dialogue",
            };
            return {
                definition,
                step: response,
                line: response,
                progress: progress(),
                paused: reaction.pause_game === false ? stepPaused : true,
                paused_action: reaction.pause_game === false ? stepPausedAction : null,
                done: false,
                choices: reaction.choices || [],
                state,
                unlocks: copy(state.unlocks),
                waiting: false,
                reaction: reaction.id,
                reactionInstance: activeReaction.instanceId,
                reactionTarget: activeReaction.target,
                reactionData: reaction,
                pre_defeat_targets: activePreDefeatTargets(),
            };
        }
        const line = step!.lines ? step!.lines[state.line] : step;
        const waitRemainingMs = waitUntilMs === null ? 0 : Math.max(0, waitUntilMs - currentTimeMs);
        const result = progress();
        const requiredTargetLost = !planner && step.trigger?.required === true && targetUnavailable(step, result);
        const paused = stepPaused || requiredTargetLost;
        return {
            definition,
            step,
            line,
            progress: result,
            objective: step.objective ?? planner?.objective(state.id),
            focus: step.focus ?? planner?.focus(state.id) ?? (graphFlow ? rules.guideFocus(step) : step.objective),
            required_target_lost: requiredTargetLost,
            paused,
            paused_action: stepPausedAction,
            done: state.done,
            choices: step!.choices || [],
            state,
            unlocks: copy(state.unlocks),
            resumed: resumedStepId === state.id,
            waiting: waitRemainingMs > 0,
            holding: waitKind === "hold" && waitRemainingMs > 0,
            wait_remaining_ms: waitRemainingMs,
            timer_remaining_ms: nextTimerDelayMs(),
            pre_defeat_targets: activePreDefeatTargets(),
        };
    }
    function setPaused(paused: boolean) {
        paused = Boolean(paused);
        const now = readClock();
        if (paused && !externallyPaused) {
            externalPauseStartedAtMs = now;
        } else if (!paused && externallyPaused && externalPauseStartedAtMs !== null) {
            const elapsed = now - externalPauseStartedAtMs;
            if (exchange?.phase === "gap" && exchange.until !== null) exchange.until += elapsed;
            externalPauseStartedAtMs = null;
        }
        externallyPaused = paused;
        currentTimeMs = now;
    }
    function clearExchange() {
        exchange = null;
    }
    function cancelBackgroundEmoteFor(step: CampaignRecord) {
        if (!step.emote) return;
        const faction = definition.speakers?.[step.speaker]?.faction || "player";
        const sequence = backgroundEmotes.get(faction);
        if (sequence) finishBackgroundSequence(sequence);
    }
    function clearBackgroundCue(sequence: BackgroundEmoteSequence) {
        if (!sequence.token || !["prepare", "speaking"].includes(sequence.phase)) return;
        const line = sequence.lines[sequence.index];
        const token = sequence.token;
        sequence.token = null;
        if (line && hooks && typeof hooks.onExchangeClear === "function")
            hooks.onExchangeClear(line, token);
    }
    function finishBackgroundSequence(sequence: BackgroundEmoteSequence, clearCue = true) {
        if (backgroundEmotes.get(sequence.faction) !== sequence) return;
        if (clearCue) clearBackgroundCue(sequence);
        backgroundEmotes.delete(sequence.faction);
        const reaction = sequence.reaction;
        if (
            reaction &&
            ![...backgroundEmotes.values()].some((item) => item.reaction?.instanceId === reaction.instanceId)
        ) {
            backgroundReactions.delete(reaction.instanceId);
            completeReaction(reaction);
        }
    }
    function startBackgroundEmotes(
        lines: CampaignRecord[],
        ownerStepId: string,
        reaction: ActiveReaction | null = null,
    ) {
        const byFaction = new Map<string, CampaignRecord[]>();
        lines.forEach((line) => {
            if (line.presentation === "dialogue") return;
            const faction = definition.speakers?.[line.speaker]?.faction || "player";
            const sequence = byFaction.get(faction) || [];
            sequence.push(line);
            byFaction.set(faction, sequence);
        });
        if (reaction?.reaction.loop === true) backgroundReactions.set(reaction.instanceId, reaction);
        byFaction.forEach((speakerLines, faction) => {
            const previous = backgroundEmotes.get(faction);
            if (previous) finishBackgroundSequence(previous);
            backgroundEmotes.set(faction, {
                faction,
                lines: speakerLines,
                index: 0,
                ownerStepId,
                token: null,
                phase: "prepare",
                until: null,
                ackStartedAt: null,
                loop: reaction?.reaction.loop === true,
                reaction: reaction?.reaction.loop === true ? reaction : null,
                loopHadVisibleLine: false,
            });
        });
        if (reaction && reaction.reaction.loop !== true) completeReaction(reaction);
        else if (reaction?.reaction.loop === true && !byFaction.size) completeReaction(reaction);
    }
    function advanceBackgroundSequence(sequence: BackgroundEmoteSequence) {
        sequence.index++;
        if (sequence.index < sequence.lines.length) {
            sequence.phase = "prepare";
            sequence.token = null;
            sequence.ackStartedAt = null;
            sequence.until = null;
        } else if (sequence.loop && sequence.loopHadVisibleLine && !loopShouldStop(sequence)) {
            sequence.index = 0;
            sequence.loopHadVisibleLine = false;
            sequence.phase = "prepare";
            sequence.token = null;
            sequence.ackStartedAt = null;
            sequence.until = null;
        } else finishBackgroundSequence(sequence);
    }
    function updateBackgroundEmotes() {
        [...backgroundEmotes.values()].forEach((sequence) => {
            if (backgroundEmotes.get(sequence.faction) !== sequence) return;
            if (sequence.loop && loopShouldStop(sequence)) {
                finishBackgroundSequence(sequence);
                return;
            }
            const line = sequence.lines[sequence.index];
            if (sequence.phase === "prepare") {
                if ((facts.eliminated_faction_ids || []).includes(sequence.faction)) {
                    advanceBackgroundSequence(sequence);
                    return;
                }
                if (sequence.token === null)
                    sequence.token = sequence.ownerStepId + ":emote:" + ++exchangeSerial + ":" + sequence.index;
                const result =
                    hooks && typeof hooks.onExchangeLine === "function"
                        ? hooks.onExchangeLine(line, sequence.token)
                        : true;
                if (result === "unavailable") {
                    clearBackgroundCue(sequence);
                    advanceBackgroundSequence(sequence);
                } else if (result === "pending") {
                    if (sequence.ackStartedAt === null) sequence.ackStartedAt = currentTimeMs;
                    if (currentTimeMs - sequence.ackStartedAt >= EXCHANGE_EMOTE_ACK_TIMEOUT_MS) {
                        clearBackgroundCue(sequence);
                        advanceBackgroundSequence(sequence);
                    }
                } else if (result !== false) {
                    sequence.loopHadVisibleLine = true;
                    sequence.phase = "speaking";
                    sequence.until = currentTimeMs + EXCHANGE_LINE_MS;
                }
                return;
            }
            if (sequence.until !== null && currentTimeMs < sequence.until) return;
            if (sequence.phase === "speaking") {
                clearBackgroundCue(sequence);
                if (sequence.loop && loopShouldStop(sequence)) {
                    finishBackgroundSequence(sequence, false);
                    return;
                }
                sequence.phase = "gap";
                sequence.until = currentTimeMs +
                    (sequence.loop
                        ? EXCHANGE_SEQUENCE_GAP_MS
                        : Number.isInteger(line.delay_ms)
                          ? line.delay_ms
                          : EXCHANGE_GAP_MS);
                return;
            }
            advanceBackgroundSequence(sequence);
        });
    }
    function beginExchange(
        lines: CampaignRecord[],
        reaction: ActiveReaction | null = null,
        ownerStepId = state.id,
    ) {
        if (!lines.some((line) => line.presentation === "dialogue")) {
            if (reaction && activeReaction?.instanceId === reaction.instanceId) activeReaction = null;
            startBackgroundEmotes(lines, ownerStepId, reaction);
            return;
        }
        if (reaction) activeReaction = reaction;
        exchange = {
            lines,
            index: 0,
            reactionInstance: reaction?.instanceId || null,
            ownerStepId,
            phase: "gap",
            token: null,
            until: null,
        };
        processExchangeUntilDialogue();
    }
    function processExchangeUntilDialogue() {
        if (!exchange) return false;
        while (exchange.index < exchange.lines.length) {
            if (exchange.lines[exchange.index].presentation === "dialogue") {
                exchange.phase = "dialogue";
                exchange.token = exchange.ownerStepId + ":dialogue:" + ++exchangeSerial;
                exchange.until = null;
                return true;
            }
            const start = exchange.index;
            while (
                exchange.index < exchange.lines.length &&
                exchange.lines[exchange.index].presentation !== "dialogue"
            )
                exchange.index++;
            startBackgroundEmotes(exchange.lines.slice(start, exchange.index), exchange.ownerStepId);
        }
        endExchange();
        return false;
    }
    function endExchange() {
        const finished = exchange!;
        exchange = null;
        if (finished.ownerStepId === state.id) waitUntilMs = null;
        if (
            finished.reactionInstance !== null &&
            activeReaction?.instanceId === finished.reactionInstance
        )
            completeReaction(activeReaction);
    }
    function dispose() {
        clearExchange();
        backgroundEmotes.forEach((sequence) => clearBackgroundCue(sequence));
        backgroundEmotes.clear();
        backgroundReactions.clear();
        activeReaction = null;
        externallyPaused = true;
    }
    function completeReaction(active: ActiveReaction) {
        const reaction = active.reaction;
        const target = active.target;
        if (reaction.when.type === "timer" && reaction.when.repeat_ms != null) {
            const prefix = reaction.id + "@timer:";
            for (let index = state.reactionsShown.length - 1; index >= 0; index--)
                if (state.reactionsShown[index].startsWith(prefix)) state.reactionsShown.splice(index, 1);
        }
        if (!state.reactionsShown.includes(active.instanceId)) state.reactionsShown.push(active.instanceId);
        if (
            ["contact", "first_contact"].includes(reaction.when.type) &&
            !state.contactsResolved.includes(active.target)
        )
            state.contactsResolved.push(active.target);
        if (activeReaction?.instanceId === active.instanceId) activeReaction = null;
        if (reaction.when.type === "timer") reactionTimerStartedAtMs = currentTimeMs = readClock();
        // A response's emote, like a step's, fires when it completes.
        cancelBackgroundEmoteFor(reaction);
        if (hooks && typeof hooks.onStepComplete === "function") hooks.onStepComplete(reaction);
        if (hooks && typeof hooks.onReactionComplete === "function")
            hooks.onReactionComplete(reaction, target);
    }
    function advance(
        choiceId?: string | null,
        expectedStepId?: string,
        allowUnavailable = false,
    ) {
        if (state.done || externallyPaused) return false;
        if (exchange && exchange.phase === "dialogue") {
            if (expectedStepId !== "exchange-" + exchange.token) return false;
            const delay = Number.isInteger(exchange.lines[exchange.index].delay_ms)
                ? exchange.lines[exchange.index].delay_ms
                : 0;
            exchange.index++;
            if (delay > 0) {
                exchange.phase = "gap";
                exchange.until = readClock() + delay;
                return true;
            }
            processExchangeUntilDialogue();
            return true;
        }
        if (activeReaction && (!exchange || exchange.phase === "dialogue")) {
            const reaction = activeReaction.reaction;
            if (expectedStepId !== "reaction-" + activeReaction.instanceId) return false;
            let answer: CampaignRecord | null = null;
            if (reaction.choices && reaction.choices.length) {
                answer = reaction.choices.find((option: CampaignRecord) => option.id === choiceId) || null;
                if (!answer) return false;
                state.reactionChoices[activeReaction.instanceId] = answer.id;
                state.choices[reaction.id] = answer.id;
            }
            const exchangeLines = Array.isArray(answer?.exchange) ? answer.exchange : reaction.exchange;
            if (Array.isArray(exchangeLines) && exchangeLines.length)
                beginExchange(exchangeLines, activeReaction);
            else completeReaction(activeReaction);
            return true;
        }
        if (expectedStepId && expectedStepId !== state.id) return false;
        currentTimeMs = readClock();
        const step = byId.get(state.id)!;
        if (waitUntilMs !== null && currentTimeMs < waitUntilMs) return false;
        if (step!.type === "scene" && step!.lines && state.line + 1 < step!.lines.length) {
            state.line++;
            return true;
        }
        let unavailable = false;
        if (["objective", "guide"].includes(step!.type)) {
            const result = progress();
            unavailable = result.current < result.target && allowUnavailable && !step.trigger?.required && targetUnavailable(step, result);
            if (result.current < result.target && !unavailable) return false;
        }
        if (step!.type === "end") {
            if (!state.completed.includes(step!.id)) state.completed.push(step!.id);
            state.done = true;
            return true;
        }
        if (planner) {
            if (step.type !== "scene" || state.completed.includes(step.id)) return false;
            state.completed.push(step.id);
            planner.confirm(step.id);
            hooks.onStepComplete?.(step);
            return true;
        }
        let destination =
            step!.type === "branch"
                ? matches(step!.when || {})
                    ? step!.then
                    : step!.else
                : step!.next;
        if (step!.type === "choice") {
            const answer = step!.choices.find((option: CampaignRecord) => option.id === choiceId);
            if (!answer) return false;
            state.choices[step!.id] = answer.id;
            destination = answer.next;
        } else if (step!.type !== "branch") {
            const route = (step!.routes || []).find((route: CampaignRecord) => matches(route.when));
            if (route) destination = route.next;
        }
        if (unavailable && step.unavailable_next) destination = step.unavailable_next;
        let resuming = false;
        if (typeof destination !== "string" || !byId.has(destination)) {
            const returnTo = popInterruptReturn();
            if (!returnTo) return false;
            destination = returnTo;
            resuming = true;
        }
        if (!state.completed.includes(step!.id)) state.completed.push(step!.id);
        // A step's emote directive takes effect exactly when the step completes.
        cancelBackgroundEmoteFor(step!);
        if (hooks && typeof hooks.onStepComplete === "function") hooks.onStepComplete(step);
        if (resuming) resumeInterrupted(destination);
        else enter(destination);
        return true;
    }
    function update(nextFacts?: CampaignRecord, nextUi?: CampaignRecord) {
        currentTimeMs = readClock();
        facts = copy(nextFacts || {});
        ui = { ...(nextUi || {}) };
        if (graphFlow) derivedFacts = deriveGraphFacts(facts, ui);
        if (boatTargetStepIds.has(state.id)) bindBoatTarget(byId.get(state.id)!);
        if (initial == null) {
            initial = copy(facts);
            initialUi = { ...ui };
            baseline = copy(facts);
            uiBaseline = { ...ui };
            if (!exchange) {
                waitUntilMs = byId.get(state.id)!.wait_before === true ? currentTimeMs + WAIT_MS : null;
                waitKind = waitUntilMs !== null ? "before" : null;
            }
        }
        if (state.done || externallyPaused) return view();
        if (
            definition.settings?.deployment_practice &&
            (facts.match_end === true || Number(facts.match_end || 0) > 0)
        ) {
            const finishStep =
                definition.steps.find(
                    (step) => step.type === "objective" && step.trigger?.type === "match_end",
                ) || definition.steps.find((step) => step.type === "end");
            if (finishStep && state.id !== finishStep.id) {
                activeReaction = null;
                enter(finishStep.id);
            }
        }
        if (!planner && Array.isArray(definition.interrupts) && !activeReaction && !exchange) {
            for (const item of definition.interrupts) {
                if (!item || typeof item.id !== "string") continue;
                if (!matches(item.when)) {
                    activeInterrupts.delete(item.id);
                    // If the player resolved/expired the interrupt (e.g., era timer ended), return automatically.
                    if (item.entry === state.id && interruptReturnStack.length) {
                        const returnTo = popInterruptReturn();
                        if (returnTo) resumeInterrupted(returnTo);
                    }
                }
            }
            const hit = definition.interrupts.find(
                (item) =>
                    item &&
                    typeof item.entry === "string" &&
                    byId.has(item.entry) &&
                    item.entry !== state.id &&
                    !(item.once && interruptsFired.has(item.id)) &&
                    !activeInterrupts.has(item.id) &&
                    !interruptReturnStack.includes(item.entry) &&
                    matches(item.when),
            );
            const curStep = byId.get(state.id);
            const curProg =
                curStep && ["objective", "guide"].includes(curStep.type) ? progress() : null;
            const holdPending = Boolean(
                curStep &&
                    holdAfter(curStep) > 0 &&
                    curProg &&
                    curProg.target > 0 &&
                    curProg.current >= curProg.target &&
                    (waitUntilMs === null || currentTimeMs < waitUntilMs),
            );
            const waitActive = waitUntilMs !== null && currentTimeMs < waitUntilMs;
            if (hit && !waitActive && !holdPending) {
                interruptsFired.add(hit.id);
                activeInterrupts.add(hit.id);
                interruptReturnStack.push(state.id);
                interruptResume.set(state.id, { line: state.line, baseline: copy(baseline), uiBaseline: { ...uiBaseline } });
                enter(hit.entry);
            }
        }
        const current = byId.get(state.id)!;
        if (planner && facts.deployed !== undefined && current.type !== "end" && !activeReaction && !exchange) {
            const result = progress();
            const satisfied = result.target > 0 && result.current >= result.target;
            const next = planner.next(facts, ui, current, satisfied);
            const celebration = planner.takeCelebration?.();
            if (celebration) hooks.onSchoolComplete?.(celebration);
            if (next !== state.id) {
                if (satisfied && !state.completed.includes(state.id)) {
                    state.completed.push(state.id);
                    cancelBackgroundEmoteFor(current);
                    hooks.onStepComplete?.(current);
                }
                enter(next);
            }
        }
        updateBackgroundEmotes();
        while (!state.done) {
            const availableStep = byId.get(state.id);
            const partner =
                (availableStep!.marker && availableStep!.marker.target) ||
                (availableStep!.trigger &&
                    (availableStep!.trigger.target || availableStep!.trigger.recipient));
            const allianceAlreadyHandled =
                availableStep!.trigger &&
                availableStep!.trigger.type === "ui" &&
                availableStep!.trigger.action === "map_menu_open" &&
                typeof partner === "string" &&
                allianceOfferFactionIds.has(partner) &&
                ((facts.alliance_faction_ids || []).includes(partner) ||
                    (facts.alliance_request_faction_ids || []).includes(partner));
            if (
                availableStep!.unavailable_next &&
                ((facts.eliminated_faction_ids || []).includes(partner) ||
                    (facts.hostile_faction_ids || []).includes(partner) ||
                    allianceAlreadyHandled)
            ) {
                activeReaction = null;
                enter(availableStep!.unavailable_next);
                continue;
            }
            if (exchange) {
                if (exchange.phase === "dialogue") return view();
                if (exchange.until !== null && currentTimeMs < exchange.until) break;
                if (processExchangeUntilDialogue()) return view();
                if (exchange) break;
                continue;
            }
            const step = byId.get(state.id)!;
            const objectiveStep = ["objective", "guide"].includes(step!.type);
            const result = objectiveStep ? progress() : null;
            const unavailable = objectiveStep && targetUnavailable(step, result!);
            if (!activeReaction && !exchange) {
                const next = nextReaction();
                if (next) {
                    if (next.isFirstContact) state.firstContactTarget = next.target;
                    if (["contact", "first_contact"].includes(next.reaction.when.type))
                        emitCameraCue({
                            id: "contact:" + next.instanceId,
                            kind: "contact",
                            stepId: state.id,
                            target: next.target,
                            camera: null,
                        });
                    const active: ActiveReaction = {
                        reaction: next.reaction,
                        target: next.target,
                        instanceId: next.instanceId,
                    };
                    if (next.reaction.presentation === "exchange" && next.reaction.exchange) {
                        beginExchange(next.reaction.exchange, active);
                        continue;
                    }
                    activeReaction = active;
                }
            }
            if (activeReaction) return view();
            // Branch nodes evaluate immediately and follow `then` or `else` without waiting.
            if (step!.type === "branch") {
                if (!advance(null, step!.id)) break;
                continue;
            }
            // Emote-only scenes hand off immediately; exchanges stop only at a dialogue line.
            if (exchangeOnlyScene(step!) && !exchange) {
                if (!advance(null, step!.id)) break;
                continue;
            }
            if (planner || !objectiveStep) break;
            if (unavailable && step.trigger?.required) break;
            if (result!.current < result!.target && !unavailable) break;
            const holdMs = holdAfter(step);
            if (!unavailable && holdMs > 0) {
                if (waitUntilMs === null) {
                    waitUntilMs = currentTimeMs + holdMs;
                    waitKind = "hold";
                    break;
                }
                if (currentTimeMs < waitUntilMs) break;
                waitUntilMs = null;
                waitKind = null;
            }
            if (!unavailable && step.wait_for_camera_settle === true) {
                if (cameraSettleStartedMs === null) cameraSettleStartedMs = currentTimeMs;
                if (facts.camera_motion_active === true && currentTimeMs - cameraSettleStartedMs < 1500) break;
                cameraSettleStartedMs = null;
            }
            // An interrupt's entry step lasts as long as its condition: a queue of era offers is
            // chosen to the end before the lesson it interrupted comes back.
            if (
                interruptReturnStack.length &&
                definition.interrupts?.some((item) => item.entry === step!.id && matches(item.when))
            )
                break;
            if (!advance(null, step!.id, true)) break;
        }
        return view();
    }
    function jump(key: string, nextFacts?: CampaignRecord, priorChoices?: CampaignRecord) {
        activeReaction = null;
        if (nextFacts) facts = copy(nextFacts);
        Object.entries(object(priorChoices) ? priorChoices : {}).forEach(([decisionId, answerId]) => {
            const decision = byId.get(decisionId);
            if (
                decision &&
                decision.type === "choice" &&
                Array.isArray(decision.choices) &&
                decision.choices.some((answer) => answer.id === answerId)
            )
                state.choices[decisionId] = answerId;
        });
        state.unlocks = unlocksFor(key, campaignEntry);
        enter(key);
        return view();
    }
    function replaceDefinition(nextDefinition: CampaignDefinition) {
        if (!object(nextDefinition) || !Array.isArray(nextDefinition.steps)) return false;
        const replacement = copy(nextDefinition);
        const nextById = new Map<string, CampaignStep>(
            replacement.steps.filter(object).map((step) => [step.id, step]),
        );
        const previousStep = byId.get(state.id),
            nextStep = nextById.get(state.id);
        if (!nextStep) return false;
        if ((previousStep && previousStep.wait_before === true) !== (nextStep.wait_before === true)) {
            currentTimeMs = readClock();
            waitUntilMs = nextStep.wait_before === true ? currentTimeMs + WAIT_MS : null;
            waitKind = waitUntilMs !== null ? "before" : null;
        }
        const resetProgress =
            !previousStep ||
            previousStep.type !== nextStep.type ||
            JSON.stringify(previousStep.trigger) !== JSON.stringify(nextStep.trigger);
        const previousExchangeOwner = activeReaction ? activeReaction.reaction : previousStep;
        const nextExchangeOwner = activeReaction
            ? (replacement.reactions || []).find(
                  (reaction: CampaignRecord) => reaction.id === activeReaction!.reaction.id,
              )
            : nextStep;
        const exchangeChanged =
            exchange &&
            (JSON.stringify(previousExchangeOwner && previousExchangeOwner.exchange) !==
                JSON.stringify(nextExchangeOwner && nextExchangeOwner.exchange) ||
                JSON.stringify(definition.speakers) !== JSON.stringify(replacement.speakers));
        const reactionForExchange =
            activeReaction && nextExchangeOwner
                ? { ...activeReaction, reaction: nextExchangeOwner }
                : null;
        if (exchangeChanged) clearExchange();
        definition = replacement;
        byId.clear();
        boatTargetStepIds.clear();
        nextById.forEach((step, key) => {
            if (isBoatTarget(step)) boatTargetStepIds.add(key);
            byId.set(key, step);
        });
        state.line = Math.min(state.line, Math.max(0, (nextStep.lines || []).length - 1));
        state.done = state.done && nextStep.type === "end";
        state.completed = state.completed.filter((key) => byId.has(key));
        Object.keys(state.choices).forEach((key) => {
            const decision = byId.get(key);
            if (
                !decision ||
                !Array.isArray(decision.choices) ||
                !decision.choices.some((answer) => answer && answer.id === state.choices[key])
            )
                delete state.choices[key];
        });
        if (resetProgress) {
            baseline = copy(facts);
            uiBaseline = { ...ui };
        }
        if (activeReaction) {
            if (nextExchangeOwner) activeReaction.reaction = nextExchangeOwner;
            else activeReaction = null;
        }
        if (exchangeChanged && nextExchangeOwner && nextExchangeOwner.exchange)
            beginExchange(nextExchangeOwner.exchange, reactionForExchange);
        return true;
    }
    if (campaignEntry !== definition.entry) state.unlocks = unlocksFor(campaignEntry, definition.entry);
    enter(campaignEntry);
    return {
        get definition() {
            return definition;
        },
        state,
        update,
        advance,
        jump,
        replaceDefinition,
        setPaused,
        view,
        dispose,
    };
}
