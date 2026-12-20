import { describe, expect, test } from "bun:test";
import { createFfaObjectives } from "./campaign/ffa-objectives.ts";
import type { CampaignRecord, CampaignStep } from "./campaign/types.ts";

// Everything before the naval school, already learned, so `choose` reaches the naval branch.
const PRIOR_SCHOOLS = [
    "intro",
    "camera_focus",
    "camera_intro",
    "zoom_in",
    "pan",
    "home",
    "zoom",
    "expansion_done",
    "ratio",
    "combat",
    "tribes",
    "diplomacy",
    "development",
    "cross_landed",
];

const step = (cue: string): CampaignStep => ({ id: "deploy_ffa_" + cue });

function navalFacts(overrides: CampaignRecord = {}): CampaignRecord {
    return {
        deployed: true,
        deployment_active: false,
        elapsed_seconds: 600,
        ready: { City: { id: 1, level: 8 }, Port: { id: 2, level: 4 } },
        busy: {},
        has_shore: true,
        warships_owned: true,
        warships_selected: true,
        warship_move_settled: true,
        guide_focus: "fleet",
        ...overrides,
    };
}

describe("FFA naval school", () => {
    test("cumulative move/patrol counters do not skip the lessons", () => {
        const objectives = createFfaObjectives(PRIOR_SCHOOLS);
        // An account that ordered ships before, without ever completing the patrol lesson.
        const target = objectives.next(
            navalFacts({ warship_move_orders: 3, warship_patrol_orders: 2 }),
            {},
            step("cross"),
            false,
        );
        expect(target).toBe("deploy_ffa_warship_patrol");
        expect(objectives.exportLearned()).not.toContain("naval");
    });

    test("completing the patrol lesson marks the school learned", () => {
        const objectives = createFfaObjectives(PRIOR_SCHOOLS);
        objectives.next(
            navalFacts({ warship_move_orders: 1, warship_patrol_orders: 1 }),
            {},
            step("warship_patrol"),
            true,
        );
        expect(objectives.exportLearned()).toContain("naval");
    });

    test("no Port and no coastal City teaches the coast City first", () => {
        const objectives = createFfaObjectives([...PRIOR_SCHOOLS, "naval_intro"]);
        const target = objectives.next(
            navalFacts({
                ready: { City: { id: 1, level: 8 } },
                warships_owned: false,
                guide_focus: "naval",
                port_site_ready: false,
                coast_city_needed: true,
            }),
            {},
            step("cross"),
            false,
        );
        expect(target).toBe("deploy_ffa_coast_city_intro");
    });

    test("an actionable coastal site teaches even when the shoreline flag is stale", () => {
        const objectives = createFfaObjectives([...PRIOR_SCHOOLS, "naval_intro"]);
        const target = objectives.next(
            navalFacts({
                ready: { City: { id: 1, level: 8 } },
                warships_owned: false,
                has_shore: false,
                guide_focus: "naval",
                port_site_ready: false,
                coast_city_needed: true,
            }),
            {},
            step("cross"),
            false,
        );
        expect(target).toBe("deploy_ffa_coast_city_intro");
    });

    test("a ready Port site goes straight to placing the Port", () => {
        const objectives = createFfaObjectives([...PRIOR_SCHOOLS, "naval_intro"]);
        const target = objectives.next(
            navalFacts({
                ready: { City: { id: 1, level: 8 } },
                warships_owned: false,
                guide_focus: "naval",
                port_site_ready: true,
            }),
            {},
            step("cross"),
            false,
        );
        expect(target).toBe("deploy_ffa_port_place");
    });
});
