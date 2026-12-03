// Era advance sheet (new era, 3 compact policy choices, non-blocking 30s timer),
// the topbar Era & Auto-Pilot badge, and the Council & Policies tactical sheet:
// Both panels share the same Era-framed aesthetic across Desktop, iPad, Portrait Mobile,
// and Compact Landscape Mobile without blocking the battlefield.
import { AudioCue, playUiCue } from "./audio/index.ts";
import { buildingLine, eraName } from "./building-lines.ts";
import { esc } from "./main_menu.core.ts";
import {
  flyArcPointsToKeyframes,
  isLowEndGpuTier,
  samplePerkDeliveryArc,
  syncOdometerValue,
} from "./main_menu.motion.ts";
import type { HudEra } from "./main_menu.state.ts";
import { renderHudIcon } from "./sow-icons.ts";

type Send = (type: string, extra?: Record<string, string | number | boolean>) => boolean;

const CARD_ICONS: Record<string, string> = {
  terra_nullius: "ring_attack",
  squatters_rights: "troops",
  good_fences: "defense",
  civilizing_mission: "attack",
  spoils_of_war: "gold",
  bread_and_circuses: "gold",
  divine_right: "attack",
  feudal_obligations: "troops",
  hold_the_line: "defense",
  naval_blockade: "ring_fleet",
  joint_stock: "gold",
  printing_press: "trading_post",
  proudly_landlocked: "troops",
  voluntary_conscription: "military_camp",
  invisible_hand: "gold",
  coal_and_steel: "upgrade",
  peaceful_atom: "nuke",
  peace_through_strength: "defense",
  peace_dividend: "ring_alliance",
  shock_and_awe: "ring_attack",
  too_big_to_fail: "gold",
  military_industrial_complex: "upgrade",
  mission_accomplished: "nuke",
  end_of_history: "attack",
  gunboat_diplomacy: "fleet",
};

interface CouncilModuleSpec {
  key: string;
  bit: number;
  icon: string;
  title: () => string;
  summary: () => string;
}

const COUNCIL_MODULES: CouncilModuleSpec[] = [
  {
    key: "economy",
    bit: 1 << 0,
    icon: "city",
    title: () => SOW_t("hud.era_branch_buildings"),
    summary: () =>
      [
        SOW_t("hud.era_skill_cities"),
        SOW_t("hud.era_skill_farms"),
        SOW_t("hud.era_skill_factories"),
        SOW_t("hud.era_skill_trading_posts"),
        SOW_t("hud.era_skill_ports"),
      ].join(" · "),
  },
  {
    key: "defense",
    bit: 1 << 1,
    icon: "defense",
    title: () => SOW_t("hud.era_branch_defense"),
    summary: () =>
      [
        SOW_t("hud.era_skill_towers"),
        SOW_t("hud.era_skill_sam"),
        SOW_t("hud.era_skill_anti_nukes"),
        SOW_t("hud.era_skill_retaliation"),
      ].join(" · "),
  },
  {
    key: "expansion",
    bit: 1 << 2,
    icon: "ring_attack",
    title: () => SOW_t("hud.era_branch_army"),
    summary: () =>
      [
        SOW_t("hud.era_skill_camps"),
        SOW_t("hud.era_skill_hunt_tribes"),
        SOW_t("hud.era_skill_warships"),
        SOW_t("hud.era_skill_landings"),
      ].join(" · "),
  },
  {
    key: "offensive",
    bit: 1 << 3,
    icon: "attack",
    title: () => SOW_t("hud.era_skill_offensive"),
    summary: () => SOW_t("hud.era_skill_offensive_body"),
  },
];

interface CouncilPresetSpec {
  id: string;
  mask: number;
  icon: string;
  label: () => string;
}

const COUNCIL_PRESETS: CouncilPresetSpec[] = [
  { id: "eco", mask: 1 << 0, icon: "city", label: () => SOW_t("hud.era_branch_buildings") },
  { id: "def", mask: (1 << 0) | (1 << 1), icon: "defense", label: () => SOW_t("hud.era_branch_defense") },
  { id: "war", mask: (1 << 0) | (1 << 2) | (1 << 3), icon: "attack", label: () => SOW_t("hud.era_skill_offensive") },
  { id: "all", mask: 0b1111, icon: "upgrade", label: () => SOW_t("menu.all") },
  { id: "off", mask: 0, icon: "close", label: () => "OFF" },
];

const ERA_INDEX: Record<string, number> = {
  ancient: 0,
  classical: 1,
  medieval: 2,
  renaissance: 3,
  industrial: 4,
  atomic: 5,
  modern: 6,
  future: 7,
};

const ERA_ROMAN = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII"] as const;

/** Crisp architectural/heraldic emblems for the mid-screen Era Advance Herald. */
const ERA_CREST_SVG: Record<string, string> = {
  ancient:
    '<svg viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">' +
    '<circle cx="20" cy="18" r="6"/><path d="M20 5v4M20 27v8M8 18h4M28 18h4M11.5 9.5l2.8 2.8M25.7 23.7l2.8 2.8M28.5 9.5l-2.8 2.8M14.3 23.7l-2.8 2.8M13 34h14"/></svg>',
  classical:
    '<svg viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">' +
    '<path d="M12 11h16M14 14v16M20 14v16M26 14v16M10 33h20M13 11c0-3 3-5 7-5s7 2 7 5"/><path d="M7 22c0-5 2.5-9 5.5-11M33 22c0-5-2.5-9-5.5-11"/></svg>',
  medieval:
    '<svg viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">' +
    '<path d="M20 6l11 4v9c0 7.5-4.7 12.6-11 15-6.3-2.4-11-7.5-11-15v-9l11-4Z"/><path d="M20 11v17M15 16h10"/></svg>',
  renaissance:
    '<svg viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">' +
    '<circle cx="20" cy="20" r="12"/><path d="M20 4l2.8 11.2L34 20l-11.2 2.8L20 36l-2.8-13.2L6 20l11.2-4.8Z"/><circle cx="20" cy="20" r="2.2" fill="currentColor"/></svg>',
  industrial:
    '<svg viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">' +
    '<circle cx="20" cy="20" r="8"/><circle cx="20" cy="20" r="3.2"/><path d="M20 6v4M20 30v4M6 20h4M30 20h4M10.1 10.1l2.8 2.8M27.1 27.1l2.8 2.8M29.9 10.1l-2.8 2.8M12.9 27.1l-2.8 2.8"/></svg>',
  atomic:
    '<svg viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round">' +
    '<ellipse cx="20" cy="20" rx="14" ry="5.5" transform="rotate(0 20 20)"/>' +
    '<ellipse cx="20" cy="20" rx="14" ry="5.5" transform="rotate(60 20 20)"/>' +
    '<ellipse cx="20" cy="20" rx="14" ry="5.5" transform="rotate(120 20 20)"/>' +
    '<circle cx="20" cy="20" r="2.6" fill="currentColor"/></svg>',
  modern:
    '<svg viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">' +
    '<circle cx="20" cy="20" r="13"/><ellipse cx="20" cy="20" rx="6" ry="13"/><path d="M7.5 16h25M7.5 24h25"/><path d="M15 9l5-3 5 3"/></svg>',
  future:
    '<svg viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">' +
    '<polygon points="20,5 32,12 32,28 20,35 8,28 8,12"/><polygon points="20,12 26,15.5 26,24.5 20,28 14,24.5 14,15.5"/><path d="M20 5v7M32 12l-6 3.5M32 28l-6-3.5M20 35v-7M8 28l6-3.5M8 12l6 3.5"/></svg>',
};

const HERALD_SPARKS: readonly { x: number; y: number; dx: number; dy: number; delay: number; dur: number; size: number }[] = [
  { x: 14, y: 74, dx: -16, dy: -46, delay: 90, dur: 1700, size: 3 },
  { x: 22, y: 62, dx: -10, dy: -56, delay: 220, dur: 1950, size: 2.5 },
  { x: 30, y: 80, dx: -18, dy: -52, delay: 140, dur: 1850, size: 3.5 },
  { x: 38, y: 42, dx: -8, dy: -48, delay: 320, dur: 1650, size: 2 },
  { x: 45, y: 72, dx: -12, dy: -62, delay: 60, dur: 2050, size: 3 },
  { x: 50, y: 28, dx: 4, dy: -44, delay: 180, dur: 1750, size: 2.5 },
  { x: 56, y: 78, dx: 14, dy: -60, delay: 110, dur: 2000, size: 3.5 },
  { x: 63, y: 40, dx: 10, dy: -46, delay: 290, dur: 1680, size: 2 },
  { x: 70, y: 74, dx: 18, dy: -54, delay: 160, dur: 1880, size: 3 },
  { x: 78, y: 60, dx: 12, dy: -50, delay: 250, dur: 1760, size: 2.5 },
  { x: 85, y: 72, dx: 20, dy: -44, delay: 130, dur: 1820, size: 3 },
  { x: 26, y: 34, dx: -14, dy: -38, delay: 420, dur: 1600, size: 2 },
  { x: 74, y: 32, dx: 16, dy: -40, delay: 390, dur: 1620, size: 2 },
  { x: 50, y: 82, dx: -4, dy: -66, delay: 260, dur: 2150, size: 3 },
];

function heraldSparksMarkup(): string {
  return HERALD_SPARKS.map(
    (s) =>
      '<span class="sow-era-herald__spark" style="--x:' +
      s.x +
      "%;--y:" +
      s.y +
      "%;--dx:" +
      s.dx +
      "px;--dy:" +
      s.dy +
      "px;--delay:" +
      s.delay +
      "ms;--dur:" +
      s.dur +
      "ms;--size:" +
      s.size +
      'px"></span>',
  ).join("");
}

interface RadialSparkSpec {
  angleDeg: number;
  radius: number;
  delay: number;
}

const LAUNCH_SPARKS: readonly RadialSparkSpec[] = [
  { angleDeg: 25, radius: 34, delay: 0 },
  { angleDeg: 85, radius: 40, delay: 12 },
  { angleDeg: 145, radius: 32, delay: 20 },
  { angleDeg: 205, radius: 38, delay: 8 },
  { angleDeg: 265, radius: 42, delay: 26 },
  { angleDeg: 325, radius: 30, delay: 34 },
];

const IMPACT_SPARKS: readonly RadialSparkSpec[] = [
  { angleDeg: 0, radius: 36, delay: 0 },
  { angleDeg: 45, radius: 42, delay: 12 },
  { angleDeg: 90, radius: 34, delay: 22 },
  { angleDeg: 135, radius: 44, delay: 8 },
  { angleDeg: 180, radius: 38, delay: 18 },
  { angleDeg: 225, radius: 30, delay: 30 },
  { angleDeg: 270, radius: 40, delay: 14 },
  { angleDeg: 315, radius: 35, delay: 38 },
];

function radialSparksMarkup(specs: readonly RadialSparkSpec[]): string {
  return specs
    .map((s) => {
      const rad = (s.angleDeg * Math.PI) / 180;
      const dx = (Math.cos(rad) * s.radius).toFixed(1);
      const dy = (Math.sin(rad) * s.radius).toFixed(1);
      return (
        '<span class="sow-era-delivery__spark" style="--dx:' +
        dx +
        "px;--dy:" +
        dy +
        "px;--rot:" +
        s.angleDeg +
        "deg;--delay:" +
        s.delay +
        'ms"></span>'
      );
    })
    .join("");
}

function locale(): string {
  return window.SOW_LOCALE || "en";
}

function cardIcon(card: string, cls: string): string {
  return renderHudIcon(CARD_ICONS[card] || "upgrade", cls);
}

/** Eras with a painted scene in assets/shell/eras (Renaissance is still being painted). */
const ERA_ART = new Set(["ancient", "classical", "medieval", "industrial", "atomic", "modern", "future"]);

function eraArtUrl(eraId: string): string {
  if (!ERA_ART.has(eraId)) return "none";
  const prefix = typeof window !== "undefined" && window.SOW_ASSET_BASE ? window.SOW_ASSET_BASE : "/assets/";
  return 'url("' + prefix + "shell/eras/" + eraId + '.webp")';
}

function cardTitle(card: string): string {
  return SOW_t("hud.era_card_" + card);
}

/** The Council's next capital step: the building it upgrades as soon as gold reaches cost. */
function renderCouncil(step: NonNullable<HudEra["council"]>): string {
  const tier = buildingLine(step.kind, locale())[Math.max(1, step.level) - 1];
  const text = SOW_t("hud.era_council_step", {
    building: tier ? tier.name : step.kind,
    level: step.level,
    cost: Math.round(step.cost).toLocaleString(locale()),
  });
  return (
    '<span class="sow-era-badge__council" data-sow-tooltip="' +
    esc(SOW_t("hud.era_council_note")) +
    '" data-sow-tooltip-placement="bottom">' +
    renderHudIcon(step.kind.toLowerCase(), "sow-era-badge__glyph") +
    "<b>" +
    esc(text) +
    "</b></span>"
  );
}

export function createEraView(hudRoot: HTMLElement, send: Send, onPanelOpen?: () => void) {
  const overlay = document.createElement("section");
  overlay.className = "sow-era hidden";
  overlay.setAttribute("role", "dialog");
  overlay.setAttribute("aria-labelledby", "sow-era-name");
  const chip = document.createElement("button");
  chip.type = "button";
  chip.className = "sow-era-chip";
  chip.hidden = true;
  const tree = document.createElement("aside");
  tree.className = "sow-policies hidden";
  tree.hidden = true;
  tree.setAttribute("role", "dialog");
  tree.setAttribute("aria-labelledby", "sow-policies-title");
  const herald = document.createElement("div");
  herald.className = "sow-era-herald hidden";
  herald.setAttribute("role", "status");
  herald.setAttribute("aria-live", "polite");
  herald.setAttribute("aria-atomic", "true");
  const deliveryLayer = document.createElement("div");
  deliveryLayer.className = "sow-era-delivery";
  deliveryLayer.setAttribute("aria-hidden", "true");
  hudRoot.append(overlay, chip, tree, herald, deliveryLayer);

  let tab: "policies" | "skills" = "skills";
  let picked = "";
  let treeHeadKey = "";
  let treeBodyKey = "";

  let optimisticMask: number | null = null;
  let optimisticPaused: boolean | null = null;
  let optimisticTimer = 0;

  let offerKey = "";
  let offerLocale = "";
  let deadline = 0;
  let total = 1;
  let timer = 0;
  let restoreFocus: HTMLElement | null = null;
  let current: HudEra | null = null;
  let badgeKey = "";
  let lastEraId = "";
  let lastAnnouncedEra = "";
  let overlayEnterTimer = 0;
  let overlayCloseTimer = 0;
  let badgeUpgradeTimer = 0;
  let offerShowTimer = 0;
  let heraldExitTimer = 0;
  let heraldClearTimer = 0;
  let deliverySeq = 0;
  let pendingDelivery: { era: string; card: string; token: number } | null = null;
  let recentSocketCard: { era: string; card: string; until: number } | null = null;
  let activeDeliveryAnims: Animation[] = [];
  let deliveryFlyAudioTimer = 0;
  let deliveryCleanupTimer = 0;
  let deliveryCalloutTimer = 0;
  let deliveryCalloutRemoveTimer = 0;
  let badgeReceiveTimer = 0;
  let badgeSocketClearTimer = 0;
  let chooseHideTimer = 0;
  const reducedMotionMq = window.matchMedia
    ? window.matchMedia("(prefers-reduced-motion: reduce)")
    : null;
  const compactLandscapeMq = window.matchMedia
    ? window.matchMedia("(orientation: landscape) and (max-height: 600px)")
    : null;

  function isReducedMotion(): boolean {
    return (
      hudRoot.classList.contains("is-reduced-motion") ||
      Boolean(reducedMotionMq && reducedMotionMq.matches)
    );
  }

  function effectiveMask(era: HudEra | null): number {
    if (!era) return 0;
    return optimisticMask !== null ? optimisticMask : Number(era.council_mask || 0);
  }

  function effectivePaused(era: HudEra | null): boolean {
    if (!era) return false;
    return optimisticPaused !== null ? optimisticPaused : Boolean(era.paused);
  }

  function countEnabledModules(mask: number): number {
    let count = 0;
    for (const mod of COUNCIL_MODULES) {
      if ((mask & mod.bit) !== 0) count++;
    }
    return count;
  }

  function clearOptimisticSoon(): void {
    window.clearTimeout(optimisticTimer);
    optimisticTimer = window.setTimeout(() => {
      optimisticMask = null;
      optimisticPaused = null;
      treeHeadKey = "";
      treeBodyKey = "";
      badgeKey = "";
      renderBadge(current);
      renderTree();
    }, 1500);
  }

  function secondsLeft(): number {
    return Math.max(0, Math.ceil((deadline - performance.now()) / 1000));
  }

  function tick(): void {
    const seconds = secondsLeft();
    const count = overlay.querySelector<HTMLElement>(".sow-era__count");
    if (count) {
      syncOdometerValue(count, String(seconds), {
        urgent: seconds <= 5,
        dir: -1,
        reduced: isReducedMotion(),
      });
    }
    overlay.classList.toggle("is-urgent", seconds <= 5);
    chip.textContent = SOW_t("hud.era_reopen", { seconds });
    chip.classList.toggle("is-urgent", seconds <= 5);
    if (seconds <= 0) stopTimer();
  }

  function stopTimer(): void {
    if (timer) window.clearInterval(timer);
    timer = 0;
  }

  function isOpen(): boolean {
    return !overlay.classList.contains("hidden") && !overlay.classList.contains("is-closing");
  }

  function finalizeHide(): void {
    overlayCloseTimer = 0;
    overlay.classList.remove("is-closing", "is-minimizing", "is-entering");
    overlay.classList.add("hidden");
  }

  function clearHerald(): void {
    window.clearTimeout(heraldExitTimer);
    window.clearTimeout(heraldClearTimer);
    heraldExitTimer = 0;
    heraldClearTimer = 0;
    herald.classList.remove("is-active", "is-exiting");
    herald.classList.add("hidden");
    herald.innerHTML = "";
  }

  function clearDelivery(revealPending = true): void {
    deliverySeq += 1;
    for (let i = 0; i < activeDeliveryAnims.length; i++) {
      try {
        activeDeliveryAnims[i].cancel();
      } catch {}
    }
    activeDeliveryAnims = [];
    window.clearTimeout(deliveryFlyAudioTimer);
    window.clearTimeout(deliveryCleanupTimer);
    window.clearTimeout(deliveryCalloutTimer);
    window.clearTimeout(deliveryCalloutRemoveTimer);
    window.clearTimeout(badgeReceiveTimer);
    window.clearTimeout(badgeSocketClearTimer);
    window.clearTimeout(chooseHideTimer);
    deliveryFlyAudioTimer = 0;
    deliveryCleanupTimer = 0;
    deliveryCalloutTimer = 0;
    deliveryCalloutRemoveTimer = 0;
    badgeReceiveTimer = 0;
    badgeSocketClearTimer = 0;
    chooseHideTimer = 0;
    const badge = hudRoot.querySelector<HTMLElement>("#sow-hud-era");
    if (badge) {
      badge.classList.remove("is-perk-received");
      if (revealPending && pendingDelivery) {
        badge
          .querySelectorAll<HTMLElement>(".sow-era-badge__card.is-perk-pending")
          .forEach((slotEl) => slotEl.classList.remove("is-perk-pending"));
      }
    }
    pendingDelivery = null;
    recentSocketCard = null;
    deliveryLayer.innerHTML = "";
    delete deliveryLayer.dataset.era;
  }

  function resolvePerkLandingPoint(
    eraId: string,
    card: string,
  ): { x: number; y: number; badgeRect: DOMRect | null } {
    const badge = hudRoot.querySelector<HTMLElement>("#sow-hud-era");
    if (!badge || badge.hidden) {
      return { x: window.innerWidth * 0.5, y: 26, badgeRect: null };
    }
    const badgeRect = badge.getBoundingClientRect();
    const escapedEra = CSS.escape(eraId);
    const escapedCard = CSS.escape(card);
    const exactSlot =
      badge.querySelector<HTMLElement>(
        '.sow-era-badge__card[data-era="' + escapedEra + '"][data-card="' + escapedCard + '"]',
      ) ||
      badge.querySelector<HTMLElement>('.sow-era-badge__card[data-era="' + escapedEra + '"]');
    if (exactSlot) {
      const r = exactSlot.getBoundingClientRect();
      if (r.width > 0 && r.height > 0) {
        return { x: r.left + r.width * 0.5, y: r.top + r.height * 0.5, badgeRect };
      }
    }
    const isRtl = document.documentElement?.dir === "rtl";
    const cardsContainer = badge.querySelector<HTMLElement>(".sow-era-badge__cards");
    if (cardsContainer) {
      const r = cardsContainer.getBoundingClientRect();
      if (r.width > 0 && r.height > 0) {
        const edgeX = isRtl ? r.left - 11 : r.right + 11;
        const clampedX = Math.max(badgeRect.left + 12, Math.min(badgeRect.right - 12, edgeX));
        return { x: clampedX, y: r.top + r.height * 0.5, badgeRect };
      }
    }
    const nameEl = badge.querySelector<HTMLElement>(".sow-era-badge__name");
    if (nameEl) {
      const r = nameEl.getBoundingClientRect();
      if (r.width > 0 && r.height > 0) {
        const edgeX = isRtl ? r.left - 12 : r.right + 12;
        const clampedX = Math.max(badgeRect.left + 14, Math.min(badgeRect.right - 14, edgeX));
        return { x: clampedX, y: r.top + r.height * 0.5, badgeRect };
      }
    }
    return {
      x: badgeRect.left + badgeRect.width * 0.5,
      y: badgeRect.top + badgeRect.height * 0.5,
      badgeRect,
    };
  }

  function triggerImpactAndCallout(
    eraId: string,
    card: string,
    token: number,
    skipParticles: boolean,
  ): void {
    if (token !== deliverySeq) return;
    pendingDelivery = null;
    const landing = resolvePerkLandingPoint(eraId, card);
    const badge = hudRoot.querySelector<HTMLElement>("#sow-hud-era");
    const reduced = isReducedMotion();
    if (badge) {
      const escapedEra = CSS.escape(eraId);
      const escapedCard = CSS.escape(card);
      const slotEl =
        badge.querySelector<HTMLElement>(
          '.sow-era-badge__card[data-era="' + escapedEra + '"][data-card="' + escapedCard + '"]',
        ) ||
        badge.querySelector<HTMLElement>('.sow-era-badge__card[data-era="' + escapedEra + '"]');
      if (slotEl) {
        slotEl.classList.remove("is-perk-pending");
        if (!reduced) {
          slotEl.classList.remove("is-perk-socketed");
          slotEl.classList.add("is-perk-socketed");
          window.clearTimeout(badgeSocketClearTimer);
          badgeSocketClearTimer = window.setTimeout(() => {
            badgeSocketClearTimer = 0;
            slotEl.classList.remove("is-perk-socketed");
          }, 520);
        }
      } else if (!reduced) {
        recentSocketCard = { era: eraId, card, until: performance.now() + 900 };
      }
      if (!badge.hidden && !reduced) {
        window.clearTimeout(badgeReceiveTimer);
        badge.classList.remove("is-perk-received");
        requestAnimationFrame(() => {
          if (!badge.hidden && token === deliverySeq) {
            badge.classList.add("is-perk-received");
          }
        });
        badgeReceiveTimer = window.setTimeout(() => {
          badgeReceiveTimer = 0;
          badge.classList.remove("is-perk-received");
        }, 460);
      }
    }

    playUiCue(AudioCue.UiHeroEquip, ERA_INDEX[eraId] ?? 0, 0.78);

    if (!skipParticles) {
      const lowGpu = isLowEndGpuTier();
      const impactEl = document.createElement("div");
      impactEl.className = "sow-era-delivery__impact";
      impactEl.style.left = landing.x.toFixed(1) + "px";
      impactEl.style.top = landing.y.toFixed(1) + "px";
      impactEl.innerHTML =
        '<span class="sow-era-delivery__flash"></span>' +
        '<span class="sow-era-delivery__ring"></span>' +
        (lowGpu
          ? ""
          : '<span class="sow-era-delivery__ring is-outer"></span>' +
            radialSparksMarkup(IMPACT_SPARKS));
      deliveryLayer.appendChild(impactEl);
    }

    const callout = document.createElement("div");
    callout.className = "sow-era-delivery__callout";
    const calloutTop = Math.round((landing.badgeRect ? landing.badgeRect.bottom : landing.y + 16) + 8);
    const centerAnchor = landing.badgeRect
      ? landing.badgeRect.left + landing.badgeRect.width * 0.5
      : landing.x;
    const clampedLeft = Math.round(
      Math.max(108, Math.min(Math.max(108, window.innerWidth - 108), centerAnchor)),
    );
    callout.style.top = calloutTop + "px";
    callout.style.left = clampedLeft + "px";
    callout.innerHTML =
      cardIcon(card, "sow-era-delivery__callout-icon") +
      '<span class="sow-era-delivery__callout-name">' +
      esc(cardTitle(card)) +
      "</span>";
    deliveryLayer.appendChild(callout);

    window.clearTimeout(deliveryCalloutTimer);
    window.clearTimeout(deliveryCalloutRemoveTimer);
    deliveryCalloutTimer = window.setTimeout(() => {
      deliveryCalloutTimer = 0;
      if (token !== deliverySeq) return;
      callout.classList.add("is-exiting");
      deliveryCalloutRemoveTimer = window.setTimeout(() => {
        deliveryCalloutRemoveTimer = 0;
        if (token === deliverySeq) {
          deliveryLayer.innerHTML = "";
          delete deliveryLayer.dataset.era;
        }
      }, reduced ? 20 : 240);
    }, 900);
  }

  function launchPerkDelivery(opts: {
    era: string;
    card: string;
    originEl: HTMLElement | null;
  }): void {
    clearDelivery(true);
    const token = deliverySeq;
    deliveryLayer.dataset.era = opts.era;
    if (!opts.card) return;

    if (isReducedMotion() || !opts.originEl) {
      triggerImpactAndCallout(opts.era, opts.card, token, true);
      return;
    }

    const oRect = opts.originEl.getBoundingClientRect();
    if (oRect.width <= 0 || oRect.height <= 0) {
      triggerImpactAndCallout(opts.era, opts.card, token, true);
      return;
    }

    pendingDelivery = { era: opts.era, card: opts.card, token };
    const badge = hudRoot.querySelector<HTMLElement>("#sow-hud-era");
    if (badge) {
      const existing = badge.querySelector<HTMLElement>(
        '.sow-era-badge__card[data-era="' +
          CSS.escape(opts.era) +
          '"][data-card="' +
          CSS.escape(opts.card) +
          '"]',
      );
      if (existing) existing.classList.add("is-perk-pending");
    }

    const landing = resolvePerkLandingPoint(opts.era, opts.card);
    const startX = oRect.left + oRect.width * 0.5;
    const startY = oRect.top + oRect.height * 0.5;
    const dx = landing.x - startX;
    const dy = landing.y - startY;
    const lowGpu = isLowEndGpuTier();

    const launchEl = document.createElement("div");
    launchEl.className = "sow-era-delivery__launch";
    launchEl.style.left = startX.toFixed(1) + "px";
    launchEl.style.top = startY.toFixed(1) + "px";
    launchEl.innerHTML =
      '<span class="sow-era-delivery__launch-ring"></span>' +
      (lowGpu ? "" : radialSparksMarkup(LAUNCH_SPARKS));
    deliveryLayer.appendChild(launchEl);

    const keyframes = flyArcPointsToKeyframes(samplePerkDeliveryArc(dx, dy, lowGpu ? 12 : 18));
    const flightDuration = lowGpu ? 460 : 540;
    const iconSvg = cardIcon(opts.card, "sow-era-delivery__glyph");

    const trailEls: HTMLElement[] = [];
    if (!lowGpu) {
      const trails = [
        { opacity: 0.52, scale: 0.84, delay: 26 },
        { opacity: 0.32, scale: 0.66, delay: 54 },
        { opacity: 0.16, scale: 0.48, delay: 84 },
      ];
      for (let i = 0; i < trails.length; i++) {
        const spec = trails[i];
        const trailEl = document.createElement("div");
        trailEl.className = "sow-era-delivery__trail";
        trailEl.style.left = startX.toFixed(1) + "px";
        trailEl.style.top = startY.toFixed(1) + "px";
        trailEl.style.setProperty("--trail-opacity", String(spec.opacity));
        trailEl.style.setProperty("--trail-scale", String(spec.scale));
        trailEl.innerHTML = iconSvg;
        deliveryLayer.appendChild(trailEl);
        trailEls.push(trailEl);
        if (typeof trailEl.animate === "function") {
          activeDeliveryAnims.push(
            trailEl.animate(keyframes, {
              duration: flightDuration,
              delay: spec.delay,
              easing: "linear",
              fill: "forwards",
            }),
          );
        }
      }
    }

    const tokenEl = document.createElement("div");
    tokenEl.className = "sow-era-delivery__token";
    tokenEl.style.left = startX.toFixed(1) + "px";
    tokenEl.style.top = startY.toFixed(1) + "px";
    tokenEl.innerHTML = '<span class="sow-era-delivery__token-core">' + iconSvg + "</span>";
    deliveryLayer.appendChild(tokenEl);

    deliveryFlyAudioTimer = window.setTimeout(() => {
      deliveryFlyAudioTimer = 0;
      if (token === deliverySeq) playUiCue(AudioCue.UiCelebrationFly, 0, 0.72);
    }, 90);

    const finishFlight = () => {
      if (token !== deliverySeq) return;
      tokenEl.remove();
      launchEl.remove();
      for (let i = 0; i < trailEls.length; i++) trailEls[i].remove();
      triggerImpactAndCallout(opts.era, opts.card, token, false);
    };

    if (typeof tokenEl.animate === "function") {
      const anim = tokenEl.animate(keyframes, {
        duration: flightDuration,
        easing: "linear",
        fill: "forwards",
      });
      activeDeliveryAnims.push(anim);
      anim.onfinish = finishFlight;
      anim.oncancel = () => {
        if (token === deliverySeq && pendingDelivery) {
          pendingDelivery = null;
          const curBadge = hudRoot.querySelector<HTMLElement>("#sow-hud-era");
          curBadge
            ?.querySelectorAll<HTMLElement>(".sow-era-badge__card.is-perk-pending")
            .forEach((slotEl) => slotEl.classList.remove("is-perk-pending"));
        }
      };
    } else {
      window.setTimeout(finishFlight, flightDuration);
    }

    deliveryCleanupTimer = window.setTimeout(() => {
      deliveryCleanupTimer = 0;
      if (token === deliverySeq && pendingDelivery) {
        finishFlight();
      }
    }, flightDuration + 420);
  }

  function announceEra(eraId: string, eraIndex: number, openerLevel: number | null): void {
    lastAnnouncedEra = eraId;
    window.clearTimeout(heraldExitTimer);
    window.clearTimeout(heraldClearTimer);
    heraldExitTimer = 0;
    heraldClearTimer = 0;

    const idx = Math.max(0, Math.min(7, eraIndex));
    const roman = ERA_ROMAN[idx] || String(idx + 1);
    const title = eraName(idx, locale());
    const kicker =
      SOW_t("hud.era_new") + " · " + SOW_t("hud.era_progress", { n: idx + 1 });
    const crest = ERA_CREST_SVG[eraId] || ERA_CREST_SVG.classical;
    let milestoneHtml = "";
    if (openerLevel && openerLevel > 0) {
      const tier = buildingLine("City", locale())[Math.max(1, openerLevel) - 1];
      const cityLabel = (tier ? tier.name : "City") + " N" + openerLevel;
      milestoneHtml =
        '<div class="sow-era-herald__milestone">' +
        '<span class="sow-era-herald__milestone-bar" aria-hidden="true"></span>' +
        renderHudIcon("city", "sow-era-herald__milestone-icon") +
        "<b>" +
        esc(cityLabel) +
        "</b>" +
        '<span class="sow-era-herald__milestone-bar" aria-hidden="true"></span>' +
        "</div>";
    }

    herald.dataset.era = eraId;
    herald.dataset.hasArt = ERA_ART.has(eraId) ? "true" : "false";
    herald.style.setProperty("--sow-era-art", eraArtUrl(eraId));
    herald.classList.remove("hidden", "is-active", "is-exiting");
    herald.innerHTML =
      '<div class="sow-era-herald__wash" aria-hidden="true"></div>' +
      '<div class="sow-era-herald__art" aria-hidden="true"></div>' +
      '<div class="sow-era-herald__vfx" aria-hidden="true">' +
      '<span class="sow-era-herald__ring"></span>' +
      '<span class="sow-era-herald__ring is-outer"></span>' +
      '<span class="sow-era-herald__sweep"></span>' +
      heraldSparksMarkup() +
      "</div>" +
      '<div class="sow-era-herald__core">' +
      '<div class="sow-era-herald__rule is-top" aria-hidden="true">' +
      '<i class="sow-era-herald__line is-left"></i>' +
      '<span class="sow-era-herald__crest">' +
      crest +
      '<em class="sow-era-herald__roman">' +
      roman +
      "</em>" +
      "</span>" +
      '<i class="sow-era-herald__line is-right"></i>' +
      "</div>" +
      '<div class="sow-era-herald__copy">' +
      '<span class="sow-era-herald__kicker">' +
      esc(kicker) +
      "</span>" +
      '<h2 class="sow-era-herald__title">' +
      esc(title) +
      "</h2>" +
      milestoneHtml +
      "</div>" +
      '<div class="sow-era-herald__rule is-bottom" aria-hidden="true">' +
      '<i class="sow-era-herald__line is-left"></i>' +
      '<span class="sow-era-herald__diamond"></span>' +
      '<i class="sow-era-herald__line is-right"></i>' +
      "</div>" +
      "</div>";

    playUiCue(AudioCue.UiEraAdvance, idx, 0.85);
    void herald.offsetWidth;
    herald.classList.add("is-active");

    const reduced = isReducedMotion();
    const compact = Boolean(compactLandscapeMq && compactLandscapeMq.matches);
    const holdMs = reduced ? 2400 : compact ? 2500 : 3150;
    const exitMs = reduced ? 0 : compact ? 400 : 480;

    heraldExitTimer = window.setTimeout(() => {
      heraldExitTimer = 0;
      if (exitMs <= 0) {
        clearHerald();
        return;
      }
      herald.classList.add("is-exiting");
      heraldClearTimer = window.setTimeout(() => {
        clearHerald();
      }, exitMs);
    }, holdMs);
  }

  function show(): void {
    window.clearTimeout(offerShowTimer);
    offerShowTimer = 0;
    onPanelOpen?.();
    if (!tree.hidden) {
      tree.hidden = true;
      tree.classList.add("hidden");
    }
    window.clearTimeout(overlayCloseTimer);
    overlayCloseTimer = 0;
    window.clearTimeout(overlayEnterTimer);
    overlayEnterTimer = 0;
    chip.hidden = true;
    chip.classList.remove("is-chip-entering");
    overlay.classList.remove("is-closing", "is-minimizing", "hidden");
    if (!isReducedMotion()) {
      overlay.classList.add("is-entering");
      overlayEnterTimer = window.setTimeout(() => {
        overlayEnterTimer = 0;
        overlay.classList.remove("is-entering");
      }, 360);
    }
    hudRoot.dataset.eraOpen = "true";
    if (!(document.activeElement instanceof HTMLElement && overlay.contains(document.activeElement))) {
      restoreFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    }
    const safe = overlay.querySelector<HTMLButtonElement>(".sow-era__card.is-safe");
    safe?.focus({ preventScroll: true });
  }

  function hide(minimize: boolean): void {
    const wasVisible = !overlay.classList.contains("hidden");
    hudRoot.dataset.eraOpen = "false";
    if (minimize && current?.offer) {
      chip.hidden = false;
      if (!isReducedMotion()) chip.classList.add("is-chip-entering");
    } else {
      chip.hidden = true;
      chip.classList.remove("is-chip-entering");
    }
    if (wasVisible && overlay.contains(document.activeElement)) {
      (document.activeElement as HTMLElement).blur();
      if (restoreFocus && restoreFocus.isConnected) restoreFocus.focus({ preventScroll: true });
    }
    if (!wasVisible || isReducedMotion()) {
      window.clearTimeout(overlayCloseTimer);
      finalizeHide();
      return;
    }
    if (overlay.classList.contains("is-closing")) {
      overlay.classList.toggle("is-minimizing", minimize);
      return;
    }
    window.clearTimeout(overlayEnterTimer);
    overlayEnterTimer = 0;
    overlay.classList.remove("is-entering");
    overlay.classList.add("is-closing");
    overlay.classList.toggle("is-minimizing", minimize);
    window.clearTimeout(overlayCloseTimer);
    overlayCloseTimer = window.setTimeout(finalizeHide, 200);
  }

  function choose(slot: number): void {
    const offer = current && current.offer;
    if (!offer || overlay.dataset.chosen) return;
    const pickedCardKey = offer.cards[slot] || "";
    const clickedBtn = overlay.querySelector<HTMLButtonElement>('.sow-era__card[data-slot="' + slot + '"]');
    const originArt = clickedBtn?.querySelector<HTMLElement>(".sow-era__card-art") || clickedBtn;
    overlay.dataset.chosen = String(slot);
    overlay.querySelectorAll<HTMLButtonElement>(".sow-era__card").forEach((button) => {
      const pickedCard = button.dataset.slot === String(slot);
      button.classList.toggle("is-chosen", pickedCard);
      button.classList.toggle("is-locked-in", pickedCard);
      button.disabled = true;
    });
    if (herald.classList.contains("is-active") && !herald.classList.contains("is-exiting")) {
      window.clearTimeout(heraldExitTimer);
      heraldExitTimer = 0;
      herald.classList.add("is-exiting");
      window.clearTimeout(heraldClearTimer);
      heraldClearTimer = window.setTimeout(clearHerald, isReducedMotion() ? 0 : 260);
    }
    playUiCue(AudioCue.UiClick);
    launchPerkDelivery({ era: offer.era, card: pickedCardKey, originEl: originArt });
    send("choose_era_card", { era: offer.era, slot });
    window.clearTimeout(chooseHideTimer);
    chooseHideTimer = window.setTimeout(() => {
      chooseHideTimer = 0;
      if (overlay.dataset.chosen === String(slot)) hide(false);
    }, isReducedMotion() ? 60 : 150);
  }

  function renderOffer(era: HudEra): void {
    const offer = era.offer!;
    const index = ERA_INDEX[offer.era] ?? offer.index;
    const tier = buildingLine("City", locale())[Math.max(1, offer.level) - 1];
    const cityLabel = (tier ? tier.name : "City") + " N" + offer.level;
    const cards = offer.cards
      .map((card, slot) => {
        const safe = slot === offer.safe_slot;
        const isOnce = Boolean(offer.once[slot]);
        return (
          '<button type="button" class="sow-era__card' +
          (safe ? " is-safe" : "") +
          '" data-slot="' +
          slot +
          '" style="--sow-era-card-i:' +
          slot +
          '">' +
          '<kbd class="sow-era__key" aria-hidden="true">' +
          (slot + 1) +
          "</kbd>" +
          '<span class="sow-era__card-art" data-card="' +
          esc(card) +
          '" aria-hidden="true">' +
          cardIcon(card, "sow-era__card-glyph") +
          "</span>" +
          '<span class="sow-era__card-copy">' +
          '<span class="sow-era__card-head">' +
          '<strong class="sow-era__card-title">' +
          esc(cardTitle(card)) +
          "</strong>" +
          (isOnce
            ? '<span class="sow-era__type" data-type="once">' +
              esc(SOW_t("hud.era_card_once")) +
              "</span>"
            : "") +
          (safe ? '<span class="sow-era__safe">★ DEFAULT</span>' : "") +
          "</span>" +
          '<span class="sow-era__card-body">' +
          esc(SOW_t("hud.era_card_" + card + "_body")) +
          "</span>" +
          "</span>" +
          "</button>"
        );
      })
      .join("");
    overlay.dataset.era = offer.era;
    overlay.style.setProperty("--sow-era-art", eraArtUrl(offer.era));
    delete overlay.dataset.chosen;
    overlay.innerHTML =
      '<div class="sow-era__stage">' +
      '<header class="sow-era__banner">' +
      '<div class="sow-era__banner-top">' +
      '<span class="sow-era__kicker">' +
      esc(SOW_t("hud.era_new")) +
      " · " +
      esc(SOW_t("hud.era_progress", { n: index + 1 })) +
      "</span>" +
      '<button type="button" class="sow-era__map sow-hud__close-btn" aria-label="' +
      esc(SOW_t("hud.era_view_map")) +
      '">×</button>' +
      "</div>" +
      '<div class="sow-era__banner-title">' +
      '<h2 class="sow-era__name" id="sow-era-name">' +
      esc(eraName(index, locale())) +
      "</h2>" +
      '<span class="sow-era__opener">' +
      renderHudIcon("city", "sow-era__opener-icon") +
      "<b>" +
      esc(cityLabel) +
      "</b></span>" +
      "</div>" +
      "</header>" +
      '<div class="sow-era__cards">' +
      cards +
      "</div>" +
      '<footer class="sow-era__footer">' +
      '<div class="sow-era__timer" aria-hidden="true"><i style="animation-duration:' +
      Math.round(Math.max(0, deadline - performance.now())) +
      "ms;--sow-era-start:" +
      Math.max(0, Math.min(1, (deadline - performance.now()) / total)).toFixed(3) +
      '"></i></div>' +
      '<span class="sow-era__count" role="timer" aria-live="off"></span>' +
      '<button type="button" class="sow-era__map-pill sow-era__map">' +
      esc(SOW_t("hud.era_view_map")) +
      "</button>" +
      "</footer>" +
      "</div>";
  }

  function renderBadge(era: HudEra | null): void {
    const badge = hudRoot.querySelector<HTMLElement>("#sow-hud-era");
    if (!badge) return;
    const mask = effectiveMask(era);
    const paused = effectivePaused(era);
    const activeCount = countEnabledModules(mask);
    const key = era
      ? [
          era.era,
          paused,
          mask,
          era.cards.map((c) => c.card).join(","),
          era.council ? [era.council.kind, era.council.level, era.council.cost].join(":") : "",
          locale(),
        ].join("|")
      : "";
    if (key === badgeKey) return;
    badgeKey = key;
    badge.hidden = !era;
    if (!era) {
      lastEraId = "";
      lastAnnouncedEra = "";
      return;
    }
    const prevIdx = lastEraId ? (ERA_INDEX[lastEraId] ?? -1) : -1;
    const index = ERA_INDEX[era.era] ?? era.index;
    const upgraded = Boolean(lastEraId && lastEraId !== era.era && index > prevIdx);
    lastEraId = era.era;
    if (upgraded && era.era !== lastAnnouncedEra && !(era.offer && era.offer.era === era.era)) {
      announceEra(era.era, index, null);
    }
    const name = eraName(index, locale());
    const cards = era.cards
      .map((held) => {
        const isPending = Boolean(
          pendingDelivery && pendingDelivery.era === held.era && pendingDelivery.card === held.card,
        );
        const isSocketed = Boolean(
          !isPending &&
            !isReducedMotion() &&
            recentSocketCard &&
            recentSocketCard.era === held.era &&
            recentSocketCard.card === held.card &&
            performance.now() <= recentSocketCard.until,
        );
        if (isSocketed) recentSocketCard = null;
        return (
          '<span class="sow-era-badge__card' +
          (isPending ? " is-perk-pending" : "") +
          (isSocketed ? " is-perk-socketed" : "") +
          '" data-era="' +
          esc(held.era) +
          '" data-card="' +
          esc(held.card) +
          '" data-sow-tooltip="' +
          esc(cardTitle(held.card) + " — " + SOW_t("hud.era_card_" + held.card + "_body")) +
          '" data-sow-tooltip-placement="bottom">' +
          cardIcon(held.card, "sow-era-badge__glyph") +
          "</span>"
        );
      })
      .join("");
    if (badge.querySelector(".sow-era-badge__card.is-perk-socketed")) {
      window.clearTimeout(badgeSocketClearTimer);
      badgeSocketClearTimer = window.setTimeout(() => {
        badgeSocketClearTimer = 0;
        badge
          .querySelectorAll<HTMLElement>(".sow-era-badge__card.is-perk-socketed")
          .forEach((slotEl) => slotEl.classList.remove("is-perk-socketed"));
      }, 520);
    }
    const pauseLabel = SOW_t(paused ? "hud.era_resume" : "hud.era_pause");
    badge.dataset.paused = String(paused);
    badge.innerHTML =
      '<span class="sow-era-badge__name" data-sow-tooltip="' +
      esc(SOW_t(paused ? "hud.era_paused" : "hud.era_manual_note")) +
      '" data-sow-tooltip-placement="bottom">' +
      esc(name) +
      "</span>" +
      (cards
        ? '<button type="button" class="sow-era-badge__cards" data-tab="policies" data-sow-tooltip="' +
          esc(SOW_t("hud.era_policies")) +
          '" data-sow-tooltip-placement="bottom">' +
          cards +
          "</button>"
        : "") +
      '<button type="button" class="sow-era-badge__tree" data-tab="skills"' +
      (activeCount > 0 && !paused ? ' data-free="true"' : "") +
      ' data-sow-tooltip="' +
      esc(SOW_t("hud.era_skills")) +
      '" data-sow-tooltip-placement="bottom">' +
      renderHudIcon("tools", "sow-era-badge__glyph") +
      "<b>" +
      (activeCount > 0 ? String(activeCount) + "/" + COUNCIL_MODULES.length : "AUTO") +
      "</b></button>" +
      (era.council && !paused ? renderCouncil(era.council) : "") +
      (mask !== 0
        ? '<button type="button" class="sow-era-badge__pause" aria-pressed="' +
          String(paused) +
          '" aria-label="' +
          esc(pauseLabel) +
          '" data-sow-tooltip="' +
          esc(pauseLabel) +
          '" data-sow-tooltip-placement="bottom">' +
          (paused ? "▶" : "❚❚") +
          "</button>"
        : "");
    if (upgraded && !isReducedMotion()) {
      window.clearTimeout(badgeUpgradeTimer);
      badge.classList.remove("is-era-upgraded");
      requestAnimationFrame(() => {
        if (!badge.hidden) badge.classList.add("is-era-upgraded");
      });
      badgeUpgradeTimer = window.setTimeout(() => {
        badgeUpgradeTimer = 0;
        badge.classList.remove("is-era-upgraded");
      }, 520);
    }
  }

  function gold(cost: number): string {
    return Math.round(cost).toLocaleString(locale());
  }

  /** Policies tab: compact era sections matching the Era card styling. */
  function renderPolicies(era: HudEra): string {
    const ordered = [...era.policies].sort((a, b) => Number(b.reached) - Number(a.reached) || a.index - b.index);
    return (
      '<div class="sow-policies__grid">' +
      ordered
        .map((row) => {
          const cards = row.cards
            .map((card, slot) => {
              const id = row.era + ":" + slot;
              const kept = row.kept === card;
              const isOnce = Boolean(row.once[slot]);
              const state = !row.reached || !row.kept ? "locked" : kept ? "active" : "open";
              const label =
                state === "locked"
                  ? row.reached
                    ? SOW_t("hud.era_choose")
                    : SOW_t("hud.era_locked", { era: eraName(row.index, locale()) })
                  : kept
                    ? SOW_t("hud.era_active")
                    : picked === id
                      ? SOW_t("hud.era_swap_confirm", { cost: gold(row.swap_cost) })
                      : SOW_t("hud.era_swap", { cost: gold(row.swap_cost) });
              return (
                '<button type="button" class="sow-era__card sow-policy" data-era="' +
                row.era +
                '" data-slot="' +
                slot +
                '" data-state="' +
                state +
                '"' +
                (picked === id ? ' data-picked="true"' : "") +
                (state === "open" ? "" : " disabled") +
                '>' +
                '<span class="sow-era__card-art" aria-hidden="true">' +
                cardIcon(card, "sow-era__card-glyph") +
                '</span><span class="sow-era__card-copy">' +
                '<span class="sow-era__card-head"><strong class="sow-era__card-title">' +
                esc(cardTitle(card)) +
                "</strong>" +
                (isOnce
                  ? '<span class="sow-era__type" data-type="once">' +
                    esc(SOW_t("hud.era_card_once")) +
                    "</span>"
                  : "") +
                '</span><span class="sow-era__card-body">' +
                esc(SOW_t("hud.era_card_" + card + "_body")) +
                '</span></span><span class="sow-policy__state">' +
                esc(label) +
                "</span></button>"
              );
            })
            .join("");
          return (
            '<section class="sow-policies__era" data-era="' +
            row.era +
            '"' +
            (row.reached ? ' data-reached="true"' : "") +
            "><h3>" +
            esc(eraName(row.index, locale())) +
            '</h3><div class="sow-policies__cards">' +
            cards +
            "</div></section>"
          );
        })
        .join("") +
      "</div>"
    );
  }

  /** Council Auto-Pilot tab: 1-click presets + clean stacked module cards. */
  function renderCouncilPanel(era: HudEra): string {
    const mask = effectiveMask(era);
    const presets =
      '<div class="sow-council__presets" role="group">' +
      COUNCIL_PRESETS.map((preset) => {
        const isCurrent = mask === preset.mask;
        return (
          '<button type="button" class="sow-council__preset' +
          (isCurrent ? " is-active" : "") +
          '" data-preset-mask="' +
          preset.mask +
          '" aria-pressed="' +
          String(isCurrent) +
          '">' +
          renderHudIcon(preset.icon, "sow-council__preset-icon") +
          "<b>" +
          esc(preset.label()) +
          "</b></button>"
        );
      }).join("") +
      "</div>";

    const modules =
      '<div class="sow-council__grid">' +
      COUNCIL_MODULES.map((mod) => {
        const enabled = (mask & mod.bit) !== 0;
        return (
          '<button type="button" class="sow-era__card sow-council__module' +
          (enabled ? " is-on" : "") +
          '" data-module-bit="' +
          mod.bit +
          '" aria-pressed="' +
          String(enabled) +
          '">' +
          '<span class="sow-era__card-art sow-council__module-icon" aria-hidden="true">' +
          renderHudIcon(mod.icon, "sow-era__card-glyph") +
          "</span>" +
          '<span class="sow-era__card-copy">' +
          '<strong class="sow-era__card-title">' +
          esc(mod.title()) +
          "</strong>" +
          '<span class="sow-era__card-body">' +
          esc(mod.summary()) +
          "</span>" +
          "</span>" +
          '<span class="sow-council__module-pill">' +
          (enabled ? "ON" : "OFF") +
          "</span>" +
          "</button>"
        );
      }).join("") +
      "</div>";

    return '<div class="sow-council">' + presets + modules + "</div>";
  }

  function ensureTreeFrame(): { banner: HTMLElement; body: HTMLElement } {
    let stage = tree.querySelector<HTMLElement>(".sow-era__stage");
    let banner = tree.querySelector<HTMLElement>(".sow-policies__banner");
    let body = tree.querySelector<HTMLElement>(".sow-policies__body");
    if (!stage || !banner || !body) {
      tree.innerHTML =
        '<div class="sow-era__stage">' +
        '<header class="sow-era__banner sow-policies__banner"></header>' +
        '<div class="sow-policies__body"></div>' +
        "</div>";
      stage = tree.querySelector<HTMLElement>(".sow-era__stage")!;
      banner = tree.querySelector<HTMLElement>(".sow-policies__banner")!;
      body = tree.querySelector<HTMLElement>(".sow-policies__body")!;
    }
    return { banner, body };
  }

  function syncCouncilInPlace(body: HTMLElement, mask: number): void {
    body.querySelectorAll<HTMLButtonElement>(".sow-council__preset").forEach((btn) => {
      const active = Number(btn.dataset.presetMask) === mask;
      btn.classList.toggle("is-active", active);
      btn.setAttribute("aria-pressed", String(active));
    });
    body.querySelectorAll<HTMLButtonElement>(".sow-council__module").forEach((btn) => {
      const bit = Number(btn.dataset.moduleBit);
      const on = (mask & bit) !== 0;
      btn.classList.toggle("is-on", on);
      btn.setAttribute("aria-pressed", String(on));
      const pill = btn.querySelector<HTMLElement>(".sow-council__module-pill");
      if (pill) pill.textContent = on ? "ON" : "OFF";
    });
  }

  function renderTree(): void {
    const era = current;
    if (tree.hidden || !era) return;
    const mask = effectiveMask(era);
    const paused = effectivePaused(era);
    const activeCount = countEnabledModules(mask);
    const eraIndex = ERA_INDEX[era.era] ?? era.index;
    tree.dataset.era = era.era;
    tree.style.setProperty("--sow-era-art", eraArtUrl(era.era));

    const { banner, body } = ensureTreeFrame();

    const headKey = [
      era.era,
      eraIndex,
      paused,
      mask,
      era.council ? [era.council.kind, era.council.level, era.council.cost].join(":") : "",
      tab,
      locale(),
    ].join("|");

    if (headKey !== treeHeadKey) {
      treeHeadKey = headKey;
      const pauseLabel = SOW_t(paused ? "hud.era_resume" : "hud.era_pause");
      const statusText = paused
        ? SOW_t("hud.era_paused")
        : activeCount > 0
          ? SOW_t("hud.era_active") + " · " + activeCount + "/" + COUNCIL_MODULES.length
          : "AUTO OFF";
      const councilStep =
        era.council && !paused
          ? SOW_t("hud.era_council_step", {
              building:
                buildingLine(era.council.kind, locale())[Math.max(1, era.council.level) - 1]?.name ||
                era.council.kind,
              level: era.council.level,
              cost: gold(era.council.cost),
            })
          : "";
      const tabs = (["skills", "policies"] as const)
        .map(
          (id) =>
            '<button type="button" class="sow-policies__tab" role="tab" data-tab="' +
            id +
            '" aria-selected="' +
            String(tab === id) +
            '">' +
            esc(SOW_t(id === "policies" ? "hud.era_policies" : "hud.era_skills")) +
            "</button>",
        )
        .join("");

      banner.innerHTML =
        '<div class="sow-era__banner-top">' +
        '<span class="sow-era__kicker">' +
        esc(SOW_t("hud.era_progress", { n: eraIndex + 1 })) +
        " · " +
        esc(statusText) +
        "</span>" +
        '<button type="button" class="sow-policies__close sow-hud__close-btn" aria-label="' +
        esc(SOW_t("hud.era_close")) +
        '">×</button>' +
        "</div>" +
        '<div class="sow-era__banner-title">' +
        '<h2 id="sow-policies-title" class="sow-era__name">' +
        esc(eraName(eraIndex, locale())) +
        "</h2>" +
        '<div class="sow-policies__banner-meta">' +
        (councilStep
          ? '<span class="sow-era__opener">' +
            renderHudIcon(era.council!.kind.toLowerCase(), "sow-era__opener-icon") +
            "<b>" +
            esc(councilStep) +
            "</b></span>"
          : "") +
        (mask !== 0
          ? '<button type="button" class="sow-council__pause-btn" aria-pressed="' +
            String(paused) +
            '">' +
            (paused ? "▶ " : "❚❚ ") +
            esc(pauseLabel) +
            "</button>"
          : "") +
        "</div>" +
        "</div>" +
        '<div class="sow-policies__tabs" role="tablist">' +
        tabs +
        "</div>";
    }

    const bodyKey =
      tab === "skills"
        ? ["skills", locale()].join("|")
        : ["policies", JSON.stringify(era.policies), picked, locale()].join("|");

    if (bodyKey !== treeBodyKey) {
      treeBodyKey = bodyKey;
      const scrollTop = body.scrollTop;
      body.innerHTML = tab === "skills" ? renderCouncilPanel(era) : renderPolicies(era);
      body.scrollTop = scrollTop;
    }
    if (tab === "skills") {
      syncCouncilInPlace(body, mask);
    }
  }

  function openTree(open: boolean, which?: "policies" | "skills"): void {
    if (open) {
      onPanelOpen?.();
      if (offerShowTimer) {
        window.clearTimeout(offerShowTimer);
        offerShowTimer = 0;
        if (current?.offer) chip.hidden = false;
      }
      if (isOpen()) hide(true);
    }
    const changed = tree.hidden === open;
    tree.hidden = !open;
    tree.classList.toggle("hidden", !open);
    if (which) tab = which;
    picked = "";
    if (open) {
      treeHeadKey = "";
      treeBodyKey = "";
      if (changed) playUiCue(AudioCue.UiModalOpen);
      renderTree();
    } else if (changed) {
      playUiCue(AudioCue.UiModalClose);
    }
  }

  function closePanels(): void {
    if (offerShowTimer) {
      window.clearTimeout(offerShowTimer);
      offerShowTimer = 0;
      if (current?.offer) chip.hidden = false;
    }
    if (!tree.hidden) openTree(false);
    if (isOpen()) hide(true);
  }

  function commitCouncilMask(nextMask: number): void {
    const cleanMask = nextMask & COUNCIL_MODULES.reduce((bits, mod) => bits | mod.bit, 0);
    const prevMask = effectiveMask(current);
    optimisticMask = cleanMask;
    if (cleanMask !== 0 && prevMask === 0) optimisticPaused = false;
    badgeKey = "";
    treeHeadKey = "";
    playUiCue(AudioCue.UiClick);
    renderBadge(current);
    renderTree();
    clearOptimisticSoon();
    send("set_council_mask", { mask: cleanMask });
  }

  tree.addEventListener("click", (event) => {
    const target = event.target as Element;
    if (target.closest(".sow-policies__close")) {
      event.stopPropagation();
      return openTree(false);
    }
    const tabButton = target.closest<HTMLButtonElement>(".sow-policies__tab");
    if (tabButton) return openTree(true, tabButton.dataset.tab === "policies" ? "policies" : "skills");

    const pauseBtn = target.closest<HTMLButtonElement>(".sow-council__pause-btn");
    if (pauseBtn && current) {
      const nextPaused = !effectivePaused(current);
      optimisticPaused = nextPaused;
      badgeKey = "";
      treeHeadKey = "";
      playUiCue(AudioCue.UiClick);
      renderBadge(current);
      renderTree();
      clearOptimisticSoon();
      send("set_era_automation_paused", { paused: nextPaused });
      return;
    }

    const presetBtn = target.closest<HTMLButtonElement>(".sow-council__preset");
    if (presetBtn && presetBtn.dataset.presetMask != null) {
      commitCouncilMask(Number(presetBtn.dataset.presetMask));
      return;
    }

    const moduleBtn = target.closest<HTMLButtonElement>(".sow-council__module");
    if (moduleBtn && moduleBtn.dataset.moduleBit != null) {
      const bit = Number(moduleBtn.dataset.moduleBit);
      const mask = effectiveMask(current);
      commitCouncilMask(mask ^ bit);
      return;
    }

    const policy = target.closest<HTMLButtonElement>(".sow-policy");
    if (!policy || policy.dataset.state !== "open") return;
    const policyEra = policy.dataset.era || "";
    const policySlot = Number(policy.dataset.slot);
    const id = policyEra + ":" + policy.dataset.slot;
    if (picked === id) {
      const swappedCard =
        current?.policies.find((p) => p.era === policyEra)?.cards[policySlot] || "";
      const originArt = policy.querySelector<HTMLElement>(".sow-era__card-art");
      playUiCue(AudioCue.UiClick);
      if (swappedCard && originArt) {
        launchPerkDelivery({ era: policyEra, card: swappedCard, originEl: originArt });
      }
      send("swap_era_policy", { era: policyEra, slot: policySlot });
      picked = "";
    } else picked = id;
    treeBodyKey = "";
    renderTree();
  });

  function render(era: HudEra | null | undefined): void {
    current = era || null;
    if (current) {
      if (optimisticMask !== null && Number(current.council_mask || 0) === optimisticMask) {
        optimisticMask = null;
      }
      if (optimisticPaused !== null && Boolean(current.paused) === optimisticPaused) {
        optimisticPaused = null;
      }
      if (optimisticMask === null && optimisticPaused === null) {
        window.clearTimeout(optimisticTimer);
      }
    } else {
      optimisticMask = null;
      optimisticPaused = null;
      window.clearTimeout(offerShowTimer);
      offerShowTimer = 0;
      clearHerald();
      clearDelivery(false);
      if (!tree.hidden) {
        tree.hidden = true;
        tree.classList.add("hidden");
      }
    }
    renderBadge(current);
    renderTree();
    const offer = current && current.offer;
    if (!offer) {
      offerKey = "";
      window.clearTimeout(offerShowTimer);
      offerShowTimer = 0;
      stopTimer();
      if (!(overlay.dataset.chosen && chooseHideTimer)) {
        hide(false);
      }
      chip.hidden = true;
      return;
    }
    const key = offer.era + ":" + offer.id;
    const lang = locale();
    if (key === offerKey) {
      if (lang !== offerLocale && !overlay.dataset.chosen) {
        offerLocale = lang;
        renderOffer(current!);
        tick();
        if (isOpen()) overlay.querySelector<HTMLButtonElement>(".sow-era__card.is-safe")?.focus({ preventScroll: true });
      }
      return;
    }
    offerKey = key;
    offerLocale = lang;
    total = Math.max(1, offer.total_ms);
    deadline = performance.now() + Math.max(0, offer.remaining_ms);
    renderOffer(current!);
    stopTimer();
    tick();
    timer = window.setInterval(tick, 250);
    window.clearTimeout(offerShowTimer);
    offerShowTimer = 0;
    const freshAdvance = offer.remaining_ms >= total - 4500;
    const offerIndex = ERA_INDEX[offer.era] ?? offer.index;
    if (freshAdvance && offer.era !== lastAnnouncedEra) {
      announceEra(offer.era, offerIndex, offer.level);
      if (isReducedMotion()) {
        show();
      } else {
        offerShowTimer = window.setTimeout(() => {
          offerShowTimer = 0;
          if (offerKey === key && current?.offer && tree.hidden) show();
          else if (offerKey === key && current?.offer) chip.hidden = false;
        }, 720);
      }
    } else {
      playUiCue(AudioCue.UiModalOpen);
      show();
    }
  }

  overlay.addEventListener("click", (event) => {
    const target = event.target as Element;
    const card = target.closest<HTMLButtonElement>(".sow-era__card");
    if (card) {
      choose(Number(card.dataset.slot));
      return;
    }
    if (target.closest(".sow-era__map")) hide(true);
  });
  chip.addEventListener("click", show);
  hudRoot.addEventListener("click", (event) => {
    const pause = (event.target as Element).closest(".sow-era-badge__pause");
    if (pause && current) {
      const nextPaused = !effectivePaused(current);
      optimisticPaused = nextPaused;
      badgeKey = "";
      treeHeadKey = "";
      renderBadge(current);
      renderTree();
      clearOptimisticSoon();
      send("set_era_automation_paused", { paused: nextPaused });
    }
    const open = (event.target as Element).closest<HTMLElement>(".sow-era-badge [data-tab]");
    if (open) {
      const which = open.dataset.tab === "policies" ? "policies" : "skills";
      openTree(Boolean(tree.hidden) || tab !== which, which);
    }
  });
  document.addEventListener(
    "keydown",
    (event) => {
      if (!tree.hidden && event.key === "Escape") {
        if (picked) {
          picked = "";
          treeBodyKey = "";
          renderTree();
        } else openTree(false);
        event.preventDefault();
        event.stopPropagation();
        return;
      }
      if (!isOpen() || event.ctrlKey || event.metaKey || event.altKey) return;
      const slot = ["Digit1", "Digit2", "Digit3", "Numpad1", "Numpad2", "Numpad3"].indexOf(event.code) % 3;
      if (slot >= 0 && !event.repeat) choose(slot);
      else if (event.key === "Escape") hide(true);
      else if (event.key === "ArrowLeft" || event.key === "ArrowRight" || event.key === "ArrowUp" || event.key === "ArrowDown") {
        const buttons = Array.from(overlay.querySelectorAll<HTMLButtonElement>(".sow-era__card"));
        const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
        const step = event.key === "ArrowLeft" || event.key === "ArrowUp" ? -1 : 1;
        buttons[(Math.max(0, at) + step + buttons.length) % buttons.length]?.focus();
      } else if (event.key !== "Tab" && event.key !== "Enter" && event.key !== " ") return;
      if (event.key === "Tab") {
        const focusable = Array.from(overlay.querySelectorAll<HTMLButtonElement>("button:not(:disabled)"));
        const at = focusable.indexOf(document.activeElement as HTMLButtonElement);
        const next = (at + (event.shiftKey ? -1 : 1) + focusable.length) % focusable.length;
        focusable[next]?.focus();
      }
      if (event.key !== "Enter" && event.key !== " ") event.preventDefault();
      event.stopPropagation();
    },
    true,
  );

  return { render, closePanels };
}

export const ERA_BADGE_MARKUP = '<div class="sow-era-badge" id="sow-hud-era" hidden></div>';
