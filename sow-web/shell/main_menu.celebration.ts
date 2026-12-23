// Reusable full-screen celebration for achievement unlocks and ranked league promotions.
// The shell owns the stage layer (curtain, inert chrome, focus, dismiss contract); this
// module owns the card markup, the choreography and the particle effects.

import { avatarImageAttribute } from "./avatar-presentation.ts";
import {
    enrichAchievement,
    getAchievementDefinition,
    renderAchievementBadgeIcon,
    type AchievementTierLevel,
    type EnrichedAchievement,
} from "./main_menu.achievements.ts";
import { isLowEndGpuTier, renderKineticText } from "./main_menu.motion.ts";
import type { MenuRewardReceipt, RankedLadder, RankedResult } from "./main_menu.state.ts";
import {
    assetUrl,
    currencyAssetUrl,
    esc,
    leaderArtSlug,
    leaderById,
    leaderDisplayName,
    tSafe,
} from "./sow-profile-helpers.ts";
import {
    RANKED_LEAGUES,
    rankEmblem,
    rankName,
    rankProgress,
    rankProgressMarkup,
    rankTier,
    rankedPointsBreakdownMarkup,
} from "./sow-ranked-presentation.ts";

export interface AchievementCelebrationSpec {
    kind: "achievement";
    achievement: EnrichedAchievement;
    /** 1-based position inside a sequential unlock queue. */
    index: number;
    total: number;
}

export interface LeagueCelebrationSpec {
    kind: "league";
    result: RankedResult;
    ladder?: RankedLadder | null;
}

/** Operator thank-you: its receipt id starts with "gift:" and the gems are already applied. */
export interface GiftCelebrationSpec {
    kind: "gift";
    gems: number;
    /** Community links, rendered by the shell so platform link handling stays in one place. */
    linksMarkup: string;
}

export type CelebrationSpec = AchievementCelebrationSpec | LeagueCelebrationSpec | GiftCelebrationSpec;

export function giftCelebrationSpecs(
    receipts: readonly MenuRewardReceipt[],
    linksMarkup: string,
): GiftCelebrationSpec[] {
    return receipts
        .filter((receipt) => receipt.id.indexOf("gift:") === 0)
        .map((receipt) => ({ kind: "gift", gems: Number(receipt.gems) || 0, linksMarkup }));
}

/**
 * Drop-in art slot: map an achievement id (or "league:<tier>") to a served asset URL
 * (e.g. "shell/celebration/first_victory.webp") to replace the generated placeholder
 * medallion with commissioned artwork. Empty until the real art lands.
 */
export const CELEBRATION_ART: Record<string, string> = {};

export function isLeaguePromotion(result: RankedResult): boolean {
    return result.tier_before !== result.tier_after && result.score_after > result.score_before;
}

/** Every unlock carried by the presented receipts, deduped: match, tutorial, campaign and store. */
export function collectCelebrationAchievementIds(receipts: readonly MenuRewardReceipt[]): string[] {
    const ids = new Set<string>();
    for (const receipt of receipts) {
        for (const id of Array.isArray(receipt.unlocked_achievements) ? receipt.unlocked_achievements : []) {
            if (/^[a-z][a-z0-9_]{0,63}$/.test(id)) ids.add(id);
        }
    }
    return Array.from(ids);
}

export function celebrationAchievementSpecs(
    receipts: readonly MenuRewardReceipt[],
): AchievementCelebrationSpec[] {
    const ids = collectCelebrationAchievementIds(receipts);
    return ids.map(function (id, index): AchievementCelebrationSpec {
        const definition =
            getAchievementDefinition(id) || {
                id,
                category: "general",
                title: id.replace(/_/g, " "),
                points: 0,
                progress: 1,
                target: 1,
                unlocked: true,
            };
        const achievement = enrichAchievement(definition, { isOwnProfile: true });
        return { kind: "achievement", achievement, index: index + 1, total: ids.length };
    });
}

export interface CelebrationTheme {
    key: AchievementTierLevel;
    light: string;
    glow: string;
    accent: string;
    confetti: string[];
    burstCount: number;
}

const THEMES: Record<AchievementTierLevel, CelebrationTheme> = {
    standard: {
        key: "standard",
        light: "#ffd36a",
        glow: "#c8974d",
        accent: "#e8ecef",
        confetti: ["#ffd36a", "#e8ecef", "#c8974d", "#fff4dc"],
        burstCount: 30,
    },
    elite: {
        key: "elite",
        light: "#ffe9a8",
        glow: "#e2b857",
        accent: "#2aa5a0",
        confetti: ["#ffd36a", "#2aa5a0", "#f5c542", "#e8f6f4", "#ffe9a8"],
        burstCount: 40,
    },
    mythic: {
        key: "mythic",
        light: "#f3e2ff",
        glow: "#b06ae8",
        accent: "#ffd36a",
        confetti: ["#d9b5ff", "#ffd36a", "#ff7a1a", "#b06ae8", "#fff4dc", "#7ef0e4"],
        burstCount: 52,
    },
};

export function achievementCelebrationTheme(tier: AchievementTierLevel): CelebrationTheme {
    return THEMES[tier] || THEMES.standard;
}

export interface CelebrationParticle {
    dx: number;
    apexY: number;
    fallY: number;
    rotateDeg: number;
    delayMs: number;
    durationMs: number;
    sizePx: number;
    color: string;
    shape: "rect" | "circle" | "spark";
}

function mulberry32(seed: number): () => number {
    let a = seed >>> 0;
    return function () {
        a |= 0;
        a = (a + 0x6d2b79f5) | 0;
        let t = Math.imul(a ^ (a >>> 15), 1 | a);
        t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
        return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
}

/**
 * Deterministic radial confetti burst: particles shoot out and up, hang at an apex,
 * then tumble down and fade. Low-GPU tiers get a third of the density.
 */
export function planCelebrationBurst(opts: {
    count: number;
    colors: readonly string[];
    seed?: number;
    lowGpu?: boolean;
    spreadPx?: number;
}): CelebrationParticle[] {
    const lowGpu = Boolean(opts.lowGpu);
    const count = Math.max(0, Math.floor(lowGpu ? opts.count / 3 : opts.count));
    const colors = opts.colors.length ? opts.colors : ["#ffd36a"];
    const spread = Math.max(60, Number(opts.spreadPx) || 230);
    const rand = mulberry32(Number(opts.seed) || 20261204);
    const particles: CelebrationParticle[] = [];
    for (let i = 0; i < count; i++) {
        const angle = (Math.PI * 2 * i) / count + (rand() - 0.5) * 0.5;
        const dist = spread * (0.42 + rand() * 0.58);
        const lift = 40 + rand() * 90;
        const dx = Math.cos(angle) * dist;
        const apexY = Math.sin(angle) * dist * 0.52 - lift;
        const fallY = apexY + 130 + rand() * 190;
        const shapes: CelebrationParticle["shape"][] = ["rect", "rect", "circle", "spark"];
        particles.push({
            dx: Math.round(dx),
            apexY: Math.round(apexY),
            fallY: Math.round(fallY),
            rotateDeg: Math.round((rand() - 0.5) * 720),
            delayMs: Math.round(rand() * 140),
            durationMs: Math.round(1050 + rand() * 650),
            sizePx: Math.round(5 + rand() * 6),
            color: colors[Math.floor(rand() * colors.length)],
            shape: shapes[Math.floor(rand() * shapes.length)],
        });
    }
    return particles;
}

/** Stylized laurel wreath placeholder art, generated so it scales crisply at any size. */
function laurelWreathSvg(): string {
    const cx = 100;
    const cy = 100;
    const r = 80;
    const point = (deg: number, radius: number): [number, number] => {
        const rad = (deg * Math.PI) / 180;
        return [cx + Math.cos(rad) * radius, cy + Math.sin(rad) * radius];
    };
    let leaves = "";
    for (const side of [1, -1] as const) {
        const start = 90;
        const sweep = 168;
        const steps = 12;
        for (let i = 0; i <= steps; i++) {
            const t = i / steps;
            const deg = start + side * sweep * t;
            const [lx, ly] = point(deg, r + 5);
            const tilt = deg + side * 28;
            const scale = 1 - Math.abs(t - 0.45) * 0.45;
            leaves +=
                "<ellipse cx='" + lx.toFixed(1) + "' cy='" + ly.toFixed(1) +
                "' rx='" + (14 * scale).toFixed(1) + "' ry='" + (6.2 * scale).toFixed(1) +
                "' transform='rotate(" + tilt.toFixed(1) + " " + lx.toFixed(1) + " " + ly.toFixed(1) + ")'/>";
            const [ix, iy] = point(deg + side * 7, r - 6);
            leaves +=
                "<ellipse cx='" + ix.toFixed(1) + "' cy='" + iy.toFixed(1) +
                "' rx='" + (10.5 * scale).toFixed(1) + "' ry='" + (4.6 * scale).toFixed(1) +
                "' transform='rotate(" + (tilt + side * 24).toFixed(1) + " " + ix.toFixed(1) + " " + iy.toFixed(1) + ")' opacity='0.82'/>";
        }
    }
    const stem = (side: 1 | -1): string => {
        const [x0, y0] = point(90, r);
        const [x1, y1] = point(90 + side * 168, r);
        return (
            "<path d='M" + x0.toFixed(1) + " " + y0.toFixed(1) +
            " A" + r + " " + r + " 0 0 " + (side === 1 ? 1 : 0) +
            " " + x1.toFixed(1) + " " + y1.toFixed(1) +
            "' fill='none' stroke='url(#sowCelLaurel)' stroke-width='3.4' stroke-linecap='round'/>"
        );
    };
    return (
        "<svg class='sow-celebration__laurel' viewBox='0 0 200 200' aria-hidden='true'>" +
        "<defs><linearGradient id='sowCelLaurel' x1='0' y1='0' x2='0' y2='1'>" +
        "<stop offset='0' stop-color='#ffe9a8'/><stop offset='0.55' stop-color='#e2b857'/><stop offset='1' stop-color='#a9762a'/>" +
        "</linearGradient></defs>" +
        "<g fill='url(#sowCelLaurel)'>" + leaves + "</g>" +
        stem(1) + stem(-1) +
        "<g fill='url(#sowCelLaurel)'>" +
        "<path d='M92 181q8 6 16 0l-3 9q-5 3-10 0z'/>" +
        "<circle cx='100' cy='180' r='4.6'/>" +
        "</g></svg>"
    );
}

function achievementMedallionMarkup(ach: EnrichedAchievement): string {
    const override = CELEBRATION_ART[ach.id];
    let core: string;
    if (override) {
        core = "<img class='sow-celebration__art' src='" + esc(assetUrl(override)) + "' alt='' decoding='async'>";
    } else if (ach.heroSlug) {
        const heroArtSlug = leaderArtSlug(ach.heroSlug);
        core =
            "<img class='sow-celebration__art sow-celebration__art--hero' " +
            avatarImageAttribute(assetUrl("gameplay/avatars/" + heroArtSlug + ".webp")) +
            " alt='' decoding='async'>";
    } else {
        core = renderAchievementBadgeIcon(ach);
    }
    const mythicFlame =
        ach.tierLevel === "mythic" ? "<div class='sow-celebration__mythic-flame'></div>" : "";
    return (
        "<div class='sow-celebration__medallion' data-ach-tier='" + esc(ach.tierLevel) + "'>" +
        "<div class='sow-celebration__medallion-glow'></div>" +
        mythicFlame +
        laurelWreathSvg() +
        "<div class='sow-celebration__medallion-ring'></div>" +
        "<div class='sow-celebration__medallion-core'>" + core + "</div>" +
        "</div>"
    );
}

function leagueMedallionMarkup(result: RankedResult): string {
    const override = CELEBRATION_ART["league:" + rankTier(result.tier_after)];
    const emblem = override
        ? "<img class='sow-celebration__art' src='" + esc(assetUrl(override)) + "' alt='' decoding='async'>"
        : rankEmblem(result.tier_after || "Nomad", result.division_after);
    return (
        "<div class='sow-celebration__medallion sow-celebration__medallion--league'>" +
        "<div class='sow-celebration__medallion-glow'></div>" +
        "<div class='sow-celebration__old-badge'>" +
        rankEmblem(result.tier_before || "Nomad", result.division_before) +
        "<small>" + esc(rankName(result.tier_before || "Nomad", result.division_before)) + "</small>" +
        "</div>" +
        "<div class='sow-celebration__league-emblem' data-celebration-emblem>" + emblem + "</div>" +
        "</div>"
    );
}

function achievementInfoMarkup(ach: EnrichedAchievement): string {
    const tierPill =
        ach.tierLevel === "mythic"
            ? "<span class='sow-celebration__pill sow-celebration__pill--mythic'>" +
              esc(tSafe("profile.achievement_mythic", "Mythic")) + "</span>"
            : ach.tierLevel === "elite"
              ? "<span class='sow-celebration__pill sow-celebration__pill--elite'>" +
                esc(tSafe("profile.achievement_elite", "Elite")) + "</span>"
              : "";
    const laurels =
        "<span class='sow-celebration__pill sow-celebration__pill--laurels' aria-label='" +
        esc("+" + ach.points + " " + tSafe("profile.laurels", "Laurels")) +
        "'><img src='" + esc(currencyAssetUrl("laurel")) + "' alt='' width='16' height='16'><b>+" +
        esc(ach.points) + "</b></span>";
    let chain = "";
    if (ach.heroSlug) {
        const leader = leaderById(ach.heroSlug);
        const name = leader ? leaderDisplayName(leader) : ach.heroSlug.replace(/_/g, " ");
        chain = "<span class='sow-celebration__pill'>" + esc(name) + "</span>";
    } else if (ach.chainFallbackTitle) {
        chain =
            "<span class='sow-celebration__pill'>" +
            esc(ach.chainTitleKey ? tSafe(ach.chainTitleKey, ach.chainFallbackTitle) : ach.chainFallbackTitle) +
            "</span>";
    }
    return tierPill + laurels + chain;
}

function achievementExtraMarkup(ach: EnrichedAchievement): string {
    const gems = Number(ach.reward_gems) || 0;
    const crowns = Number(ach.reward_crowns) || 0;
    const hero = ach.reward_hero || "";
    const skin = ach.reward_skin || "";
    if (gems <= 0 && crowns <= 0 && !hero && !skin) return "";
    let pills = "";
    if (gems > 0) {
        pills +=
            "<span class='sow-celebration__reward'><img src='" + esc(currencyAssetUrl("gem")) +
            "' alt='' width='20' height='20'><b>+" + esc(gems) + "</b></span>";
    }
    if (crowns > 0) {
        pills +=
            "<span class='sow-celebration__reward'><img src='" + esc(currencyAssetUrl("crown")) +
            "' alt='' width='20' height='20'><b>+" + esc(crowns) + "</b></span>";
    }
    if (hero) {
        const leader = leaderById(hero);
        pills +=
            "<span class='sow-celebration__reward'>" +
            esc(leader ? leaderDisplayName(leader) : hero) + "</span>";
    }
    if (skin) {
        pills +=
            "<span class='sow-celebration__reward'>" +
            esc(tSafe("store.skin_" + skin, skin)) +
            "</span>";
    }
    const label = ach.claimed
        ? tSafe("missions.claimed", "Claimed")
        : tSafe("endgame.celebration_extra_pending", "Bonus reward waiting in your profile");
    return (
        "<div class='sow-celebration__rewards'>" + pills +
        "<small class='sow-celebration__rewards-note'>" + esc(label) + "</small></div>"
    );
}

function leagueInfoMarkup(result: RankedResult, ladder?: RankedLadder | null): string {
    const delta = result.score_after - result.score_before;
    const league = RANKED_LEAGUES.find((entry) => entry.tier === result.tier_after);
    const lore = league ? tSafe(league.loreKey, "") : "";
    const breakdown = result.points_breakdown ? rankedPointsBreakdownMarkup(result.points_breakdown) : "";
    return (
        "<div class='sow-celebration__score-vault'>" +
        "<strong class='sow-celebration__score' data-celebration-score>" +
        esc(tSafe("lobbies.rank_score", "{score} pts", { score: result.score_before })) +
        "</strong>" +
        "<span class='sow-celebration__delta'>+" + esc(delta) + "</span>" +
        "</div>" +
        (lore ? "<p class='sow-celebration__lore'>" + esc(lore) + "</p>" : "") +
        "<div data-celebration-progress>" + rankProgressMarkup(result.score_after, ladder) + "</div>" +
        breakdown
    );
}

/** Builds the celebration card contents; the shell wraps this in the stage layer. */
export function buildCelebrationCardMarkup(spec: CelebrationSpec): string {
    if (spec.kind === "gift") return giftCardMarkup(spec);
    const isLeague = spec.kind === "league";
    const tierAttr = isLeague
        ? " data-tier='" + esc(rankTier(spec.result.tier_after || "Nomad")) + "'"
        : " data-ach-tier='" + esc(spec.achievement.tierLevel) + "'";
    const kicker = isLeague
        ? tSafe("ranked.league_up", "League Up!")
        : tSafe("endgame.achievement_unlocked", "Achievement Unlocked");
    const title = isLeague
        ? rankName(spec.result.tier_after || "Nomad", spec.result.division_after)
        : spec.achievement.localizedTitle;
    const description = isLeague ? "" : spec.achievement.localizedDescription;
    const medallion = isLeague ? leagueMedallionMarkup(spec.result) : achievementMedallionMarkup(spec.achievement);
    const info = isLeague
        ? leagueInfoMarkup(spec.result, spec.ladder)
        : "<div class='sow-celebration__info'>" + achievementInfoMarkup(spec.achievement) + "</div>" +
          achievementExtraMarkup(spec.achievement);
    const queue =
        !isLeague && spec.total > 1
            ? "<span class='sow-celebration__queue'>" + esc(spec.index + " / " + spec.total) + "</span>"
            : "";
    const swordsIcon =
        "<svg viewBox='0 0 36 36' fill='none' aria-hidden='true'>" +
        "<path d='M6 30L13 23M7 25L11 29M29 7L25 7L11 21L15 25L29 11L29 7Z' stroke='currentColor' stroke-width='2.4' stroke-linecap='round' stroke-linejoin='round'/>" +
        "<path d='M30 30L23 23M29 25L25 29M7 7L11 7L25 21L21 25L7 11L7 7Z' stroke='currentColor' stroke-width='2.4' stroke-linecap='round' stroke-linejoin='round'/>" +
        "</svg>";
    const chevronIcon =
        "<svg viewBox='0 0 24 24' fill='none' aria-hidden='true'>" +
        "<path d='M9 5l7 7-7 7' stroke='currentColor' stroke-width='2.6' stroke-linecap='round' stroke-linejoin='round'/>" +
        "</svg>";
    const actions = isLeague
        ? "<button type='button' class='sow-menu__primary' data-celebration-again>" +
          swordsIcon +
          "<span>" + esc(tSafe("ranked.play_again", "Play again")) + "</span>" +
          "</button><button type='button' class='sow-menu__secondary' data-celebration-continue>" +
          "<span>" + esc(tSafe("lobbies.rank_continue", "CONTINUE")) + "</span>" + chevronIcon + "</button>"
        : "<button type='button' class='sow-menu__primary' data-celebration-continue>" +
          "<span>" +
          esc(
              spec.total > 1
                  ? tSafe("endgame.celebration_next", "NEXT")
                  : tSafe("endgame.reward_continue", "CONTINUE"),
          ) +
          "</span>" + chevronIcon + "</button>";
    return celebrationCardFrame({
        cardClass: isLeague ? " sow-celebration__card--league" : "",
        tierAttr,
        queue,
        kicker,
        medallion,
        title,
        description,
        info,
        actions,
    });
}

function giftCardMarkup(spec: GiftCelebrationSpec): string {
    const gem = esc(currencyAssetUrl("gem"));
    return celebrationCardFrame({
        cardClass: "",
        tierAttr: " data-ach-tier='mythic'",
        queue: "",
        kicker: tSafe("endgame.gift_kicker", "From the development team"),
        medallion:
            "<div class='sow-celebration__medallion'>" +
            "<div class='sow-celebration__medallion-glow'></div>" +
            laurelWreathSvg() +
            "<div class='sow-celebration__medallion-ring'></div>" +
            "<div class='sow-celebration__medallion-core'><img src='" + gem + "' alt=''></div>" +
            "</div>",
        title: tSafe("endgame.gift_title", "Thank you, top player!"),
        description: tSafe(
            "endgame.gift_body",
            "You are one of our most dedicated players. These gems are yours. Come talk to us on Discord or Telegram.",
        ),
        info:
            "<div class='sow-celebration__rewards'><span class='sow-celebration__reward'><img src='" + gem +
            "' alt='' width='20' height='20'><b>+" + esc(spec.gems) + "</b></span></div>" +
            "<div class='sow-celebration__links'>" + spec.linksMarkup + "</div>",
        actions:
            "<button type='button' class='sow-menu__primary' data-celebration-continue><span>" +
            esc(tSafe("endgame.reward_continue", "CONTINUE")) +
            "</span></button>",
    });
}

function celebrationCardFrame(parts: {
    cardClass: string;
    tierAttr: string;
    queue: string;
    kicker: string;
    medallion: string;
    title: string;
    description: string;
    info: string;
    actions: string;
}): string {
    const { cardClass, tierAttr, queue, kicker, medallion, title, description, info, actions } = parts;
    return (
        "<div class='sow-celebration__card" + cardClass + "'" + tierAttr + ">" +
        "<div class='sow-celebration__fx' aria-hidden='true'>" +
        "<div class='sow-celebration__aura'></div>" +
        "<div class='sow-celebration__rays'></div>" +
        "<div class='sow-celebration__flash'></div>" +
        "<div class='sow-celebration__shockwave'></div>" +
        "<div class='sow-celebration__shockwave sow-celebration__shockwave--late'></div>" +
        "<div class='sow-celebration__particles' data-celebration-particles></div>" +
        "</div>" +
        "<div class='sow-celebration__content'>" +
        queue +
        "<div class='sow-celebration__kicker-wrap'>" +
        "<span class='sow-celebration__wing'></span>" +
        "<span class='sow-celebration__kicker'>" + esc(kicker) + "</span>" +
        "<span class='sow-celebration__wing'></span>" +
        "</div>" +
        medallion +
        "<div class='sow-celebration__title-box'>" +
        "<h2 class='sow-celebration__title' data-celebration-title>" + esc(title) + "</h2>" +
        "<div class='sow-celebration__sheen'></div>" +
        "</div>" +
        (description ? "<p class='sow-celebration__desc'>" + esc(description) + "</p>" : "") +
        info +
        "<div class='sow-celebration__actions'>" + actions + "</div>" +
        "<span class='sow-celebration__hint'>" + esc(tSafe("endgame.celebration_hint", "Tap anywhere to SKIP")) + "</span>" +
        "</div></div>"
    );
}

export interface CelebrationMotion {
    finish: () => void;
    accelerate: () => void;
    cancel: () => void;
}

export interface CelebrationMotionOptions {
    reduced: boolean;
    /** Fired when the medallion slams home (fanfare/impact hook). */
    onImpact?: () => void;
    /** Fired when the reward row reveals (second burst hook). */
    onReveal?: () => void;
}

const IMPACT_MS = 220;
const TITLE_MS = 640;
const REVEAL_MS = 1180;
const COUNT_START_MS = 560;
const COUNT_DURATION_MS = 900;

function easeOutCubic(t: number): number {
    return 1 - Math.pow(1 - t, 3);
}

/**
 * Runs the celebration choreography on a mounted card. CSS keyframes carry the
 * entrance (medallion slam, kicker, sheen, staggered info); WAAPI carries confetti
 * and the league score count-up so accelerate() can scale playbackRate cleanly.
 */
export function animateCelebration(
    card: HTMLElement,
    spec: CelebrationSpec,
    opts: CelebrationMotionOptions,
): CelebrationMotion {
    const reduced = opts.reduced;
    const timers = new Set<number>();
    const anims = new Set<Animation>();
    let frameId = 0;
    let stopped = false;
    let accelerated = false;
    let impactFired = false;
    let revealFired = false;

    const titleEl = card.querySelector<HTMLElement>("[data-celebration-title]");
    const particlesEl = card.querySelector<HTMLElement>("[data-celebration-particles]");
    const scoreEl = card.querySelector<HTMLElement>("[data-celebration-score]");
    const progressFill = card.querySelector<HTMLElement>("[data-celebration-progress] [role=progressbar] i");
    const progressRemaining = card.querySelector<HTMLElement>("[data-celebration-progress] [data-rank-remaining]");
    // Anchor rays/shockwaves/confetti to the medallion center, whatever the card height.
    const medallion = card.querySelector<HTMLElement>(".sow-celebration__medallion");
    if (medallion && typeof card.getBoundingClientRect === "function") {
        const cardRect = card.getBoundingClientRect();
        const medRect = medallion.getBoundingClientRect();
        if (cardRect.height > 0) {
            card.style.setProperty(
                "--cel-origin-y",
                Math.round(medRect.top - cardRect.top + medRect.height / 2) + "px",
            );
        }
    }
    const theme = achievementCelebrationTheme(spec.kind === "achievement" ? spec.achievement.tierLevel : "mythic");
    const finalTitle = spec.kind === "league"
        ? rankName(spec.result.tier_after || "Nomad", spec.result.division_after)
        : spec.kind === "gift"
          ? tSafe("endgame.gift_title", "Thank you, top player!")
          : spec.achievement.localizedTitle;
    const hasExtra = spec.kind === "achievement" && Boolean(achievementExtraMarkup(spec.achievement));

    function later(fn: () => void, ms: number) {
        const id = window.setTimeout(function () {
            timers.delete(id);
            if (!stopped) fn();
        }, ms);
        timers.add(id);
    }

    function colors(): string[] {
        if (spec.kind === "league") {
            const style = typeof getComputedStyle === "function" ? getComputedStyle(card) : null;
            const read = (name: string, fallback: string) =>
                (style && style.getPropertyValue(name).trim()) || fallback;
            return [
                read("--rank-light", "#f1cb7d"),
                read("--rank-glow", "#c8974d"),
                read("--rank-accent", "#e2b857"),
                "#fff4dc",
            ];
        }
        return theme.confetti;
    }

    function burst(count: number, seed: number, spreadPx: number) {
        if (reduced || !particlesEl || typeof particlesEl.animate !== "function") return;
        const plan = planCelebrationBurst({
            count,
            colors: colors(),
            seed,
            lowGpu: isLowEndGpuTier(),
            spreadPx,
        });
        for (const p of plan) {
            const el = document.createElement("i");
            el.className = "sow-celebration__confetti sow-celebration__confetti--" + p.shape;
            el.style.setProperty("--cc", p.color);
            el.style.width = p.sizePx + "px";
            el.style.height = (p.shape === "rect" ? Math.round(p.sizePx * 0.62) : p.sizePx) + "px";
            particlesEl.appendChild(el);
            const anim = el.animate(
                [
                    { transform: "translate3d(0,0,0) scale(0.3) rotate(0deg)", opacity: 0, offset: 0 },
                    { opacity: 1, offset: 0.1 },
                    {
                        transform:
                            "translate3d(" + Math.round(p.dx * 0.82) + "px," + p.apexY + "px,0) scale(1) rotate(" + Math.round(p.rotateDeg * 0.55) + "deg)",
                        opacity: 1,
                        offset: 0.52,
                    },
                    {
                        transform:
                            "translate3d(" + p.dx + "px," + p.fallY + "px,0) scale(0.86) rotate(" + p.rotateDeg + "deg)",
                        opacity: 0,
                        offset: 1,
                    },
                ],
                { duration: p.durationMs, delay: p.delayMs, easing: "cubic-bezier(0.16,0.6,0.4,1)", fill: "forwards" },
            );
            anims.add(anim);
            if (accelerated) {
                try {
                    anim.playbackRate = 5;
                } catch {}
            }
            anim.onfinish = function () {
                anims.delete(anim);
                el.remove();
            };
            anim.oncancel = function () {
                anims.delete(anim);
                el.remove();
            };
        }
    }

    function fireImpact() {
        if (impactFired) return;
        impactFired = true;
        card.classList.add("is-impact");
        burst(
            spec.kind === "league" ? 46 : theme.burstCount,
            spec.kind === "league" ? 777 : 1234,
            250,
        );
        opts.onImpact?.();
    }

    function fireReveal() {
        if (revealFired) return;
        revealFired = true;
        card.classList.add("is-revealed");
        if (hasExtra) burst(16, 4321, 130);
        opts.onReveal?.();
    }

    function writeScore(value: number) {
        if (spec.kind !== "league") return;
        if (scoreEl) scoreEl.textContent = tSafe("lobbies.rank_score", "{score} pts", { score: value });
        const progress = rankProgress(value, spec.ladder);
        if (progress) {
            if (progressFill) progressFill.style.transform = "scaleX(" + progress.fraction + ")";
            if (progressRemaining) {
                progressRemaining.textContent = Math.round(value) + " / " + progress.ceiling;
            }
        }
    }

    function runCountUp() {
        if (spec.kind !== "league" || !scoreEl) return;
        const from = spec.result.score_before;
        const to = spec.result.score_after;
        let virtual = 0;
        let last: number | null = null;
        const step = (now: number) => {
            if (stopped) return;
            if (last === null) last = now;
            const dt = Math.min(100, Math.max(0, now - last));
            last = now;
            virtual += dt * (accelerated ? 5 : 1);
            const t = Math.max(0, Math.min(1, virtual / COUNT_DURATION_MS));
            writeScore(Math.round(from + (to - from) * easeOutCubic(t)));
            if (t < 1) frameId = requestAnimationFrame(step);
        };
        frameId = requestAnimationFrame(step);
    }

    function finish() {
        if (stopped) return;
        stopped = true;
        timers.forEach((id) => window.clearTimeout(id));
        timers.clear();
        cancelAnimationFrame(frameId);
        fireImpact();
        fireReveal();
        if (titleEl) {
            titleEl.textContent = finalTitle;
            titleEl.classList.remove("sow-kt--active");
        }
        if (spec.kind === "league") writeScore(spec.result.score_after);
        card.classList.remove("is-entering");
        card.classList.add("is-revealed", "is-impact");
    }

    function accelerate() {
        if (stopped || accelerated) return;
        accelerated = true;
        card.classList.add("is-accelerating");
        if (typeof card.getAnimations === "function") {
            card.getAnimations({ subtree: true }).forEach((anim) => {
                if (anim.playState !== "finished" && anim.playState !== "idle") {
                    try {
                        anim.playbackRate = 5;
                    } catch {}
                }
            });
        }
        anims.forEach((anim) => {
            if (anim.playState !== "finished") {
                try {
                    anim.playbackRate = 5;
                } catch {}
            }
        });
        const pending = Array.from(timers);
        timers.clear();
        pending.forEach((id) => window.clearTimeout(id));
        fireImpact();
        if (titleEl) renderKineticText(titleEl, finalTitle, { reduced: true });
        fireReveal();
    }

    function cancel() {
        stopped = true;
        timers.forEach((id) => window.clearTimeout(id));
        timers.clear();
        cancelAnimationFrame(frameId);
        anims.forEach((anim) => {
            try {
                anim.cancel();
            } catch {}
        });
        anims.clear();
        if (particlesEl) particlesEl.replaceChildren();
    }

    if (reduced) {
        card.classList.add("is-static");
        finish();
        return { finish, accelerate: finish, cancel };
    }

    card.classList.add("is-entering");
    later(fireImpact, IMPACT_MS);
    later(function () {
        if (titleEl) renderKineticText(titleEl, finalTitle, { dir: 1 });
    }, TITLE_MS);
    later(fireReveal, REVEAL_MS);
    if (spec.kind === "league") {
        writeScore(spec.result.score_before);
        later(runCountUp, COUNT_START_MS);
    }
    return { finish, accelerate, cancel };
}
