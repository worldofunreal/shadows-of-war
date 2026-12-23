import { adaptiveFFA, lessons } from "./ffa-objectives.ts";
import * as rules from "./rules.ts";
import type { CampaignStep } from "./types.ts";
import type { CampaignValidationContext } from "./validation-context.ts";

export function validateFlow(context: CampaignValidationContext) {
    const { definition, steps, byId, issue, warnings } = context;
    const {
        applyCampaignUnlocks,
        campaignAllowsAction,
        campaignEdges,
        campaignUnlockStates,
        stepCampaignRequirements,
        object,
    } = rules;

    const edges = (step: CampaignStep) => campaignEdges(step, byId);
    const menuFlowReachable = new Set<string>();
    if (object(definition.menu_guide) && byId.has(definition.menu_guide.entry)) {
        const visitMenu = (key: string) => {
            if (menuFlowReachable.has(key) || !byId.has(key)) return;
            menuFlowReachable.add(key);
            edges(byId.get(key)!).forEach(visitMenu);
        };
        visitMenu(definition.menu_guide.entry);
        const menuEnds = new Set<string>(
            steps.filter((step) => step && step.type === "end").map((step) => step.id),
        );
        let menuChanged = true;
        while (menuChanged) {
            menuChanged = false;
            byId.forEach((step) => {
                const targets = edges(step);
                if (
                    !menuEnds.has(step.id) &&
                    targets.length &&
                    targets.every((target) => menuEnds.has(target))
                ) {
                    menuEnds.add(step.id);
                    menuChanged = true;
                }
            });
        }
        menuFlowReachable.forEach((key) => {
            const step = byId.get(key);
            if (!menuEnds.has(key)) issue(step, "next", "Every menu-guide path must lead to an ending.");
            if (
                ["objective", "guide"].includes(step!.type) &&
                (!step!.trigger || step!.trigger.type !== "ui" || (step!.guide && step!.guide.kind !== "ui"))
            )
                issue(step, "trigger", "The menu guide can teach menu controls, not battlefield actions.");
            if (
                step!.trigger &&
                step!.trigger.type === "ui" &&
                (typeof step!.trigger.action !== "string" ||
                    (!step!.trigger.action.startsWith("menu_") && step!.trigger.action !== "campaign_replay"))
            )
                issue(step, "trigger.action", "Choose a campaign-menu control for the return guide.");
        });
    }
    const reached = new Set<string>();
    const visit = (key: string) => {
        if (reached.has(key) || !byId.has(key)) return;
        reached.add(key);
        edges(byId.get(key)!).forEach(visit);
    };
    const adaptive = definition.flow !== "graph" && adaptiveFFA(definition);
    // Graph FFA also uses objectives to group steps into schools.
    if (definition.objectives !== undefined && !adaptiveFFA(definition))
        issue(null, "objectives", "Only the world FFA supports adaptive objectives.");
    if (adaptive) {
        if (JSON.stringify(definition.objectives) !== JSON.stringify(Object.keys(lessons)) ||
            definition.entry !== "deploy_ffa_intro" || byId.get("deploy_ffa_end")?.type !== "end")
            issue(null, "objectives", "Use the ten FFA objectives with their introduction and ending.");
        for (const cue of Object.values(lessons).flat()) {
            const id = "deploy_ffa_" + cue;
            if (!byId.has(id)) warnings.push({ step: null, field: "steps", message: "Missing FFA cue " + id });
            else reached.add(id);
        }
        byId.forEach(step => {
            if (step.next || step.routes || step.unavailable_next || !reached.has(step.id))
                issue(step, "next", "FFA cues are selected by live objectives.");
        });
    } else visit(definition.entry);
    const unlockStateByStep = campaignUnlockStates(byId, definition.entry);
    if (adaptive) {
        const policy = applyCampaignUnlocks(null, byId.get(definition.entry)?.unlocks);
        reached.forEach(key => unlockStateByStep.set(key, policy));
    }
    reached.forEach((key) => {
        const step = byId.get(key)!;
        const policy = applyCampaignUnlocks(unlockStateByStep.get(key) ?? null, step!.unlocks);
        const seenRequirements = new Set();
        stepCampaignRequirements(step).forEach((requirement) => {
            const requirementKey = JSON.stringify(requirement);
            if (seenRequirements.has(requirementKey)) return;
            seenRequirements.add(requirementKey);
            if (requirement.type === "building") {
                const available = Number(policy.buildings[requirement.kind]) || 0;
                if (available < requirement.level)
                    issue(
                        step,
                        "unlocks",
                        "This route reaches the step without " +
                            requirement.kind +
                            " level " +
                            requirement.level +
                            " unlocked (available: " +
                            available +
                            ").",
                    );
            } else if (!campaignAllowsAction(policy, requirement.action)) {
                issue(
                    step,
                    "unlocks",
                    "This route reaches the step without the " + requirement.action + " action unlocked.",
                );
            }
        });
    });
    byId.forEach((step) => {
        if (step.trigger?.type === "port_site" && !step.skip_when && !step.unavailable_next)
            warnings.push({ step: step.id, field: "trigger", message: "Provide a fallback if the coast is lost." });
        const guide = step.guide;
        if (definition.flow === "graph" && !step.skip_when && !step.unavailable_next &&
            ["structure_level", "building_selected", "warship_arrived", "warship_move_targeting", "landing"].includes(step.trigger?.type))
            warnings.push({ step: step.id, field: "trigger", message: "Choose a recovery route if the subject disappears." });
        if (guide) {
            const advise = (message: string) => warnings.push({ step: step.id, field: "guide", message });
            if (guide.kind === "world" && guide.target === "nameplate" &&
                !step.marker?.target && !step.trigger?.target && !step.trigger?.targets)
                advise("Choose the player whose nameplate the hand should use.");
            if (guide.kind === "world" && guide.target === "build_site" &&
                !rules.BUILDING_METRIC_KINDS[step.trigger?.type])
                advise("The build site needs a matching building trigger.");
            if (step.dim_outside && guide.kind === "ui" && !rules.UI_TARGETS[guide.target] &&
                !["era_offer_card", "map_canvas"].includes(guide.target))
                advise("The spotlight has no known control to follow.");
            if (step.camera?.follow && step.next) {
                const next = byId.get(step.next);
                if (next?.camera?.follow && next.objective !== step.objective &&
                    next.camera.to !== step.camera.to) advise("Tracking changes subject across schools. Verify the handoff.");
            }
            if (guide.policy && !rules.CAMERA_POLICIES.includes(guide.policy))
                advise("Unknown camera policy. The automatic default applies.");
            if (guide.target === "upgrade_building" && !step.trigger?.kind &&
                !["port_level", "city_level"].includes(step.trigger?.type))
                advise("Select a building kind so the hand has a subject.");
            if (step.camera?.to && step.marker?.target && step.marker.target !== "player" &&
                step.camera.to !== step.marker.target)
                advise("The shot and the action point to different subjects.");
            if (guide.kind === "world" && guide.policy === "ui")
                advise("UI policy cannot recover an offscreen map target.");
            if (guide.policy === "cinematic" && !step.camera)
                advise("Add a shot or use automatic map framing.");
            if (guide.target === "target_action" && !step.trigger?.target && !step.marker?.target && !step.trigger?.targets)
                advise("Choose a faction for the map action or use a free frontier.");
            if (step.camera?.follow && guide.kind === "ui")
                advise("Tracking yields to the open control.");
        }
        if (!reached.has(step.id) && !menuFlowReachable.has(step.id) &&
            !definition.interrupts?.some(item => item.entry === step.id))
            warnings.push({
                step: step.id,
                field: "id",
                message: "This step is not connected to either flow.",
            });
    });
    if (adaptive) return;
    const ends = new Set<string>(steps.filter((s) => s && s.type === "end").map((s) => s.id));
    let changed = true;
    while (changed) {
        changed = false;
        byId.forEach((step) => {
            // A retry is a separate reachable path. Require the normal success
            // path to end even when the failure route can return to this lesson.
            const targets = edges(step).filter(target =>
                target !== step.unavailable_next || target === step.next);
            // Live branches can retry a lost subject (e.g. replace a sunk ship).
            // Each reachable destination is checked below, including closed cycles.
            const canReachEnding =
                step.type === "choice" || step.type === "branch"
                    ? targets.some((target) => ends.has(target))
                    : targets.length && targets.every((target) => ends.has(target));
            if (!ends.has(step.id) && canReachEnding) {
                ends.add(step.id);
                changed = true;
            }
        });
    }
    reached.forEach((key) => {
        if (!ends.has(key)) issue(byId.get(key), "next", "This path cannot reach an ending.");
    });
    const checked = new Set<string>(),
        visiting = new Set<string>();
    const canAdvanceWithoutInput = (step: CampaignStep) => {
        if (!step || !["objective", "guide"].includes(step.type) || !step.trigger) return false;
        const trigger = step.trigger;
        const canLoseTarget =
            [
                "attack",
                "contact",
                "alliance",
                "defeated",
                "fleet",
                "resource_transfer",
                "resource_request",
                "resource_request_rejected",
                "resource_request_resolved",
                "alliance_broken",
                "camera_target",
                "hover",
                "zoom_in_complete",
            ].includes(trigger.type) &&
            (trigger.target || trigger.recipient || Array.isArray(trigger.targets));
        return (
            trigger.type === "elapsed" ||
            trigger.type === "troops" ||
            trigger.type === "camera_home" ||
            trigger.scope !== "step" ||
            canLoseTarget
        );
    };
    function cycle(key: string) {
        const step = byId.get(key)!;
        if (!canAdvanceWithoutInput(step) || checked.has(key)) return;
        if (visiting.has(key)) {
            issue(step, "next", "Automatic steps form a loop. Add a conversation or decision.");
            return;
        }
        visiting.add(key);
        edges(step).forEach(cycle);
        visiting.delete(key);
        checked.add(key);
    }
    byId.forEach((step) => cycle(step.id));

    // Advisory check: in graph mode, warn when a build step has a path that never checks
    // whether the player already owns or is building that structure.
    if (definition.flow === "graph") {
        const buildGuards: Record<string, string[]> = {
            city: ["has_city", "city_building", "cities"],
            tower: ["has_tower", "tower_building", "towers", "tower_level"],
            farm: ["has_farm", "farm_building", "farms"],
            factory: ["has_factory", "factory_building", "factories"],
            trading_post: ["has_trading", "trading_building", "trading_posts"],
            military_camp: ["has_camp", "camp_building", "military_camps", "camp_cap", "camp_building_cap"],
            port: ["has_port", "port_building", "ports"],
            sam: ["has_sam", "sam_building", "sams"],
        };
        const whenMentionsFact = (when: any, facts: Set<string>): boolean => {
            if (!when || typeof when !== "object") return false;
            if (typeof when.fact === "string" && facts.has(when.fact)) return true;
            if (Array.isArray(when.all) && when.all.some((c: any) => whenMentionsFact(c, facts))) return true;
            if (Array.isArray(when.any) && when.any.some((c: any) => whenMentionsFact(c, facts))) return true;
            if (when.not && whenMentionsFact(when.not, facts)) return true;
            return false;
        };
        reached.forEach((key) => {
            const step = byId.get(key)!;
            const triggerType = step.trigger?.type;
            if (!triggerType || !buildGuards[triggerType]) return;
            const guardSet = new Set(buildGuards[triggerType]);
            const seen = new Set<string>();
            const queue = [definition.entry];
            let unguarded = false;
            while (queue.length) {
                const cur = queue.pop()!;
                if (cur === key) {
                    unguarded = true;
                    break;
                }
                if (seen.has(cur) || !byId.has(cur)) continue;
                seen.add(cur);
                const node = byId.get(cur)!;
                if (node.type === "branch" && whenMentionsFact(node.when, guardSet)) continue;
                edges(node).forEach((next) => queue.push(next));
            }
            if (unguarded) {
                warnings.push({
                    step: step.id,
                    field: "trigger",
                    message:
                        "Reachable without checking " +
                        buildGuards[triggerType][0] +
                        " / " +
                        buildGuards[triggerType][1] +
                        " first.",
                });
            }
        });
        reached.forEach((key) => {
            const step = byId.get(key)!;
            if (step.guide?.kind === "ui" && step.camera) {
                warnings.push({
                    step: step.id,
                    field: "camera",
                    message:
                        "UI-guided step also declares a camera shot; verify it skips when the target menu/panel is already open.",
                });
            }
        });
    }
}
