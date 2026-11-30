import { describe, expect, test } from "bun:test";
import {
    buildHeroAchievementsForSlug,
    enrichAchievement,
    resolveProfileAchievements,
} from "./main_menu.achievements.ts";
import type { MenuLeader } from "./main_menu.state.ts";

describe("Random achievements", () => {
    test("uses the shared fourteen milestone chain without recruitment", () => {
        const achievements = buildHeroAchievementsForSlug("random", "Random", {
            matchesPlayed: 9,
            wins: 4,
        });

        expect(achievements).toHaveLength(14);
        expect(achievements.map((achievement) => achievement.target)).toEqual([
            3, 10, 25, 50, 100, 250, 500, 1000,
            1, 5, 25, 100, 500, 1000,
        ]);
        expect(achievements.some((achievement) => achievement.id === "recruit_random")).toBe(false);
        expect(achievements.find((achievement) => achievement.id === "random_mastery_3")).toMatchObject({
            target: 3,
            progress: 3,
            unlocked: true,
        });
        expect(achievements.find((achievement) => achievement.id === "random_mastery_10")).toMatchObject({
            target: 10,
            progress: 9,
            unlocked: false,
        });
        expect(achievements.find((achievement) => achievement.id === "random_wins_5")).toMatchObject({
            target: 5,
            progress: 4,
            unlocked: false,
        });
    });

    test("resolves the profile line and classifies Random rewards into their own chain", () => {
        const oldWindow = Object.getOwnPropertyDescriptor(globalThis, "window");
        Object.defineProperty(globalThis, "window", {
            configurable: true,
            value: { SOW_hasText: () => false },
        });
        try {
            const profile = resolveProfileAchievements({
                achievements: [
                    {
                        id: "random_mastery_10",
                        category: "commanders",
                        points: 50,
                        progress: 9,
                        target: 10,
                        unlocked: false,
                    },
                    {
                        id: "random_wins_5",
                        category: "victories",
                        points: 50,
                        progress: 4,
                        target: 5,
                        unlocked: false,
                    },
                ],
            });
            expect(profile.find((achievement) => achievement.id === "random_mastery_10")).toMatchObject({
                progress: 9,
                unlocked: false,
            });
            expect(profile.find((achievement) => achievement.id === "random_wins_5")).toMatchObject({
                progress: 4,
                unlocked: false,
            });

            const random: MenuLeader = {
                id: "random",
                slug: "random",
                name: "Random",
                available: true,
                permanently_free: true,
            };
            const mastery = buildHeroAchievementsForSlug("random", "Random")[0];
            const enriched = enrichAchievement(mastery, {
                isOwnProfile: true,
                leaderMap: new Map([["random", random]]),
            });

            expect(enriched.heroSlug).toBe("random");
            expect(enriched.heroKind).toBe("mastery");
            expect(enriched.chainKey).toBe("hero_mastery:random");
            expect(enriched.chainTitleKey).toBe("profile.ach_sub_random_mastery");
            expect(enriched.localizedTitle).toContain("Random");
        } finally {
            if (oldWindow) Object.defineProperty(globalThis, "window", oldWindow);
            else delete (globalThis as { window?: Window }).window;
        }
    });
});
