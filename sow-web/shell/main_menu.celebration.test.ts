import { describe, expect, test } from "bun:test";
import {
    achievementCelebrationTheme,
    buildCelebrationCardMarkup,
    collectCelebrationAchievementIds,
    isLeaguePromotion,
    planCelebrationBurst,
    type AchievementCelebrationSpec,
    type LeagueCelebrationSpec,
} from "./main_menu.celebration.ts";
import { enrichAchievement } from "./main_menu.achievements.ts";
import type { MenuRewardReceipt, RankedResult } from "./main_menu.state.ts";

// enrichAchievement localizes through window.SOW_hasText, like the live shell.
Object.defineProperty(globalThis, "window", {
    configurable: true,
    value: { SOW_hasText: () => false },
});
(globalThis as { SOW_t?: unknown }).SOW_t = (key: string) =>
    key === "site.ranked_lore_gold" ? "Shiny metal for people who enjoy being stared at." : "[" + key + "]";

const receipt = (overrides: Partial<MenuRewardReceipt>): MenuRewardReceipt => ({
    id: "m1",
    match_id: "m1",
    xp: 100,
    leader_xp: 0,
    crowns: 10,
    laurels: 5,
    unlocked_leaders: [],
    status: "applied",
    verification_status: "verified",
    ...overrides,
});

const rankedResult = (overrides: Partial<RankedResult>): RankedResult => ({
    score_before: 3950,
    score_after: 4030,
    rating_delta: 80,
    tier_before: "Governor",
    tier_after: "King",
    division_before: null,
    division_after: null,
    games_played: 12,
    placements_complete: true,
    ...overrides,
});

describe("isLeaguePromotion", () => {
    test("fires only when the tier changes upward", () => {
        expect(isLeaguePromotion(rankedResult({}))).toBe(true);
        expect(
            isLeaguePromotion(rankedResult({ tier_before: "King", tier_after: "King", score_after: 4100 })),
        ).toBe(false);
        expect(
            isLeaguePromotion(rankedResult({ tier_before: "King", tier_after: "Governor", score_after: 3900 })),
        ).toBe(false);
        expect(
            isLeaguePromotion(rankedResult({ tier_before: "Governor", tier_after: "King", score_after: 3900 })),
        ).toBe(false);
    });
});

describe("collectCelebrationAchievementIds", () => {
    test("dedupes unlocks across match, bonus, purchase and tutorial receipts", () => {
        const ids = collectCelebrationAchievementIds([
            receipt({ unlocked_achievements: ["first_victory", "kills_10"] }),
            receipt({ id: "verified_bonus:m1", unlocked_achievements: ["first_victory"] }),
            receipt({ id: "purchase:skin_x", match_id: "purchase:skin_x", unlocked_achievements: ["skin_collector"] }),
            receipt({ id: "tutorial", match_id: "tutorial", unlocked_achievements: ["first_command"] }),
        ]);
        expect(ids).toEqual(["first_victory", "kills_10", "skin_collector", "first_command"]);
    });

    test("rejects malformed ids and missing lists", () => {
        const ids = collectCelebrationAchievementIds([
            receipt({ unlocked_achievements: ["UPPER", "9lives", "ok_id", "x".repeat(65)] }),
            receipt({}),
        ]);
        expect(ids).toEqual(["ok_id"]);
    });
});

describe("achievementCelebrationTheme", () => {
    test("mythic and elite get richer palettes and bigger bursts than standard", () => {
        const standard = achievementCelebrationTheme("standard");
        const elite = achievementCelebrationTheme("elite");
        const mythic = achievementCelebrationTheme("mythic");
        expect(standard.burstCount).toBeLessThan(elite.burstCount);
        expect(elite.burstCount).toBeLessThan(mythic.burstCount);
        expect(mythic.confetti.length).toBeGreaterThan(standard.confetti.length);
        expect(achievementCelebrationTheme("bogus" as never).key).toBe("standard");
    });
});

describe("planCelebrationBurst", () => {
    test("is deterministic for a given seed", () => {
        const a = planCelebrationBurst({ count: 24, colors: ["#ffd36a"], seed: 42 });
        const b = planCelebrationBurst({ count: 24, colors: ["#ffd36a"], seed: 42 });
        expect(a).toEqual(b);
        expect(a).toHaveLength(24);
    });

    test("low-GPU tiers cut density to a third", () => {
        const full = planCelebrationBurst({ count: 30, colors: ["#fff"], seed: 7 });
        const low = planCelebrationBurst({ count: 30, colors: ["#fff"], seed: 7, lowGpu: true });
        expect(low).toHaveLength(10);
        expect(full).toHaveLength(30);
    });

    test("particles stay within sane physics bounds", () => {
        const plan = planCelebrationBurst({ count: 40, colors: ["#fff", "#000"], seed: 99, spreadPx: 250 });
        for (const p of plan) {
            expect(Math.abs(p.dx)).toBeLessThanOrEqual(250);
            expect(p.fallY).toBeGreaterThan(p.apexY);
            expect(p.durationMs).toBeGreaterThanOrEqual(1050);
            expect(p.delayMs).toBeLessThanOrEqual(140);
            expect(["#fff", "#000"]).toContain(p.color);
        }
    });
});

describe("buildCelebrationCardMarkup", () => {
    const achievementSpec = (points: number, id = "first_victory"): AchievementCelebrationSpec => ({
        kind: "achievement",
        achievement: enrichAchievement({
            id,
            category: "victories",
            title: "First <Victory>",
            description: "Win your first match & earn glory",
            points,
            progress: 1,
            target: 1,
            unlocked: true,
        }),
        index: 1,
        total: 1,
    });

    test("achievement card escapes hostile text and carries the info pills", () => {
        const html = buildCelebrationCardMarkup(achievementSpec(25));
        expect(html).toContain("First &#60;Victory&#62;");
        expect(html).not.toContain("<Victory>");
        expect(html).toContain("Win your first match &#38; earn glory");
        expect(html).toContain("data-celebration-title");
        expect(html).toContain("data-celebration-particles");
        expect(html).toContain("+25");
        expect(html).toContain("data-celebration-continue");
        expect(html).toContain("sow-celebration__laurel");
    });

    test("queue counter and NEXT label appear only for multi-unlock queues", () => {
        const single = buildCelebrationCardMarkup(achievementSpec(25));
        expect(single).not.toContain("sow-celebration__queue");
        const queued = buildCelebrationCardMarkup({ ...achievementSpec(25), index: 2, total: 3 });
        expect(queued).toContain("2 / 3");
        expect(queued).toContain("sow-celebration__queue");
    });

    test("mythic achievements get the flame ring and mythic pill", () => {
        const html = buildCelebrationCardMarkup(achievementSpec(250, "kills_1000"));
        expect(html).toContain("sow-celebration__mythic-flame");
        expect(html).toContain("sow-celebration__pill--mythic");
    });

    test("league card shows the new emblem, score vault, lore and both actions", () => {
        const spec: LeagueCelebrationSpec = { kind: "league", result: rankedResult({}) };
        const html = buildCelebrationCardMarkup(spec);
        expect(html).toContain("sow-celebration__card--league");
        expect(html).toContain("data-tier='king'");
        expect(html).toContain("sow-celebration__old-badge");
        expect(html).toContain("data-celebration-emblem");
        expect(html).toContain("data-celebration-score");
        expect(html).toContain("data-celebration-again");
        expect(html).toContain("data-celebration-continue");
        expect(html).toContain("sow-celebration__lore");
        expect(html).toContain("+80");
    });
});
