// Era advance sheet (new era, 3 compact policy choices, non-blocking 30s timer),
// the right-rail Council entry, and the Council automation panel:
// Both panels share the same Era-framed aesthetic across Desktop, iPad, Portrait Mobile,
// and Compact Landscape Mobile without blocking the battlefield.
import { AudioCue, eraPerkIdFromKey, playUiCue } from "./audio/index.ts";
import { buildingLine, eraName } from "./building-lines.ts";
import { esc } from "./main_menu.core.ts";
import {
  flyArcPointsToKeyframes,
  isLowEndGpuTier,
  samplePerkDeliveryArc,
  syncOdometerValue,
} from "./main_menu.motion.ts";
import type { HudEra, HudEraOffer } from "./main_menu.state.ts";
import { renderHudIcon } from "./sow-icons.ts";

type Send = (type: string, extra?: Record<string, string | number | boolean>) => boolean;

// Icons mirror the live effects in sow-core era.rs: one-time effects and permanent bonuses
// use icons that describe the benefit each card grants.
const CARD_ICONS: Record<string, string> = {
  terra_nullius: "ring_attack",
  squatters_rights: "gold",
  good_fences: "inbox",
  civilizing_mission: "attack",
  spoils_of_war: "inbox",
  bread_and_circuses: "gold",
  divine_right: "attack",
  feudal_obligations: "inbox",
  hold_the_line: "defense",
  tactical_withdrawal: "troops",
  royal_treasury: "inbox",
  maritime_economy: "trading_post",
  proudly_landlocked: "troops",
  mass_mobilization: "troops",
  perimeter_doctrine: "defense",
  coal_and_steel: "upgrade",
  peaceful_atom: "nuke",
  mechanized_advance: "attack",
  impenetrable_terrain: "defense",
  shock_and_awe: "ring_spawn",
  overpressure: "nuke",
  military_industrial_complex: "upgrade",
  mission_accomplished: "nuke",
  end_of_history: "defense",
  trade_corridors: "trading_post",
};

/**
 * The Council settings mask is owned by `sow-core/src/era.rs`: economy bits 0–1,
 * attack bits 2–3, economy rhythm bits 4–5, military rhythm bits 6–7,
 * defense bit 8 (inverted), sea bit 9 and nukes bit 10 (inverted).
 */
interface CouncilSelectorSpec {
  key: "economy" | "attack" | "rhythm" | "military" | "defense" | "sea" | "nukes";
  shift: number;
  fieldMask: number;
  invert?: boolean;
  unlockKey?: "economy" | "attack";
  icon: string;
  /** Option values in display order. */
  values: number[];
  label: (value: number) => string;
  body: (value: number) => string;
}

const ECONOMY_KEYS = ["off", "balanced", "gold", "troops"] as const;
const ATTACK_KEYS = ["off", "passive", "balanced", "aggressive"] as const;
/** Seconds by encoded rhythm value. Value 2 remains readable for saved 60 s settings. */
const RHYTHM_SECONDS = [30, 15, 60, 5] as const;
const MILITARY_SECONDS = [15, 5, 30] as const;

const COUNCIL_SELECTORS: CouncilSelectorSpec[] = [
  {
    key: "economy",
    shift: 0,
    fieldMask: 3,
    unlockKey: "economy",
    icon: "city",
    values: [0, 1, 2, 3],
    label: (v) => SOW_t("hud.council_" + ECONOMY_KEYS[v]),
    body: (v) => SOW_t("hud.council_economy_" + ECONOMY_KEYS[v] + "_body"),
  },
  {
    key: "attack",
    shift: 2,
    fieldMask: 3,
    unlockKey: "attack",
    icon: "attack",
    values: [0, 1, 2, 3],
    label: (v) => SOW_t("hud.council_" + ATTACK_KEYS[v]),
    body: (v) => SOW_t("hud.council_attack_" + ATTACK_KEYS[v] + "_body"),
  },
  {
    key: "rhythm",
    shift: 4,
    fieldMask: 3,
    icon: "upgrade",
    values: [3, 1, 0],
    label: (v) => String(RHYTHM_SECONDS[v] ?? 30) + " s",
    body: () => SOW_t("hud.council_rhythm_body"),
  },
  {
    key: "military",
    shift: 6,
    fieldMask: 3,
    icon: "attack",
    values: [1, 0, 2],
    label: (v) => String(MILITARY_SECONDS[v] ?? 15) + " s",
    body: (v) => SOW_t("hud.council_military_body", { seconds: MILITARY_SECONDS[v] ?? 15 }),
  },
  {
    key: "defense",
    shift: 8,
    fieldMask: 1,
    invert: true,
    icon: "defense",
    values: [0, 1],
    label: (v) => SOW_t(v ? "hud.council_enabled" : "hud.council_disabled"),
    body: () => SOW_t("hud.council_defense_body"),
  },
  {
    key: "sea",
    shift: 9,
    fieldMask: 1,
    icon: "ring_fleet",
    values: [0, 1],
    label: (v) => SOW_t(v ? "hud.council_enabled" : "hud.council_disabled"),
    body: () => SOW_t("hud.council_sea_body"),
  },
  {
    key: "nukes",
    shift: 10,
    fieldMask: 1,
    invert: true,
    icon: "ring_nuke",
    values: [0, 1],
    label: (v) => SOW_t(v ? "hud.council_enabled" : "hud.council_disabled"),
    body: () => SOW_t("hud.council_nukes_body"),
  },
];

function councilField(mask: number, selector: CouncilSelectorSpec): number {
  const value = (mask >> selector.shift) & selector.fieldMask;
  return selector.invert ? value ^ 1 : value;
}

/** Whether any Council module is enabled. */
function councilOn(mask: number, eraIndex: number): boolean {
  return (
    councilField(mask, COUNCIL_SELECTORS[0]) !== 0 ||
    councilField(mask, COUNCIL_SELECTORS[1]) !== 0 ||
    councilField(mask, COUNCIL_SELECTORS[4]) !== 0 ||
    councilField(mask, COUNCIL_SELECTORS[5]) !== 0 ||
    (eraIndex >= ERA_IDS.indexOf("atomic") && councilField(mask, COUNCIL_SELECTORS[6]) !== 0)
  );
}

export const ERA_IDS = ["ancient", "classical", "medieval", "renaissance", "industrial", "atomic", "modern", "future"];
const ERA_INDEX: Record<string, number> = Object.fromEntries(ERA_IDS.map((era, index) => [era, index]));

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

const HERALD_SPARK_MARKUP = heraldSparksMarkup();
const LAUNCH_SPARK_MARKUP = radialSparksMarkup(LAUNCH_SPARKS);
const IMPACT_SPARK_MARKUP = radialSparksMarkup(IMPACT_SPARKS);

function locale(): string {
  return window.SOW_LOCALE || "en";
}

function cardIcon(card: string, cls: string): string {
  return renderHudIcon(CARD_ICONS[card] || "upgrade", cls);
}

/** Painted scenes are published under shell/eras (Renaissance still uses its crest). */
const ERA_ART = new Set(["ancient", "classical", "medieval", "industrial", "atomic", "modern", "future"]);

function eraArtSource(eraId: string): string | null {
  if (!ERA_ART.has(eraId)) return null;
  const prefix = typeof window !== "undefined" && window.SOW_ASSET_BASE ? window.SOW_ASSET_BASE : "/assets/";
  return prefix + "shell/eras/" + eraId + ".webp";
}

function eraArtUrl(eraId: string): string {
  const src = eraArtSource(eraId);
  return src ? 'url("' + src + '")' : "none";
}

export function applyEraScene(element: HTMLElement, eraId: string): void {
  element.dataset.era = eraId;
  const art = eraArtUrl(eraId);
  const crest = ERA_CREST_SVG[eraId];
  // Use the era's existing crest until its painted scene is available.
  const scene = art === "none" && crest
    ? 'url("data:image/svg+xml,' + encodeURIComponent(
        crest.replace("<svg ", '<svg xmlns="http://www.w3.org/2000/svg" ').replaceAll("currentColor", "#7fb7d8"),
      ) + '")'
    : art;
  element.style.setProperty("--sow-era-art", scene);
}

function cardTitle(card: string): string {
  return SOW_t("hud.era_card_" + card);
}

export function createEraView(hudRoot: HTMLElement, send: Send, onPanelOpen?: () => void) {
  const overlay = document.createElement("section");
  overlay.className = "sow-era hidden";
  overlay.setAttribute("role", "dialog");
  overlay.setAttribute("aria-labelledby", "sow-era-name");
  const tree = document.createElement("aside");
  tree.className = "sow-policies hidden";
  tree.hidden = true;
  tree.setAttribute("role", "dialog");
  tree.setAttribute("aria-labelledby", "sow-council-title");
  const heraldRegion = document.createElement("div");
  heraldRegion.setAttribute("role", "status");
  heraldRegion.setAttribute("aria-live", "polite");
  heraldRegion.setAttribute("aria-atomic", "true");
  const deliveryLayer = document.createElement("div");
  deliveryLayer.className = "sow-era-delivery";
  deliveryLayer.setAttribute("aria-hidden", "true");
  hudRoot.append(overlay, tree, heraldRegion, deliveryLayer);

  let treeHeadKey = "";
  let treeBodyKey = "";
  let treeControlsKey = -1;

  let optimisticMask: number | null = null;
  let optimisticTimer = 0;

  let offerKey = "";
  let renderedOfferKey = "";
  let offerLocale = "";
  let deadline = 0;
  let total = 1;
  let timer = 0;
  let countdown: HTMLElement | null = null;
  let goldPreviews: (HTMLElement | null)[] = [];
  let displayedGold: HudEraOffer["gold_amounts"];
  let restoreFocus: HTMLElement | null = null;
  let current: HudEra | null = null;
  let lastEraId = "";
  let lastAnnouncedEra = "";
  let overlayEnterTimer = 0;
  let overlayCloseTimer = 0;
  let offerShowTimer = 0;
  let herald: HTMLElement | null = null;
  let heraldExitTimer = 0;
  let heraldClearTimer = 0;
  let warmedEraIndex = -1;
  let deliverySeq = 0;
  let activeDeliveryAnims: Animation[] = [];
  let deliveryFlyAudioTimer = 0;
  let deliveryCleanupTimer = 0;
  let deliveryCalloutTimer = 0;
  let deliveryCalloutRemoveTimer = 0;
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

  function clearOptimisticSoon(): void {
    window.clearTimeout(optimisticTimer);
    optimisticTimer = window.setTimeout(() => {
      optimisticTimer = 0;
      optimisticMask = null;
      treeHeadKey = "";
      treeBodyKey = "";
      renderTree();
    }, 1500);
  }

  function tick(): void {
    timer = 0;
    if (!countdown || !isOpen()) return;
    const remaining = Math.max(0, deadline - performance.now());
    const seconds = Math.ceil(remaining / 1000);
    syncOdometerValue(countdown, String(seconds), {
      urgent: seconds <= 5,
      dir: -1,
      reduced: isReducedMotion(),
    });
    overlay.classList.toggle("is-urgent", seconds <= 5);
    if (seconds > 0) {
      const nextSecond = remaining - (seconds - 1) * 1000;
      timer = window.setTimeout(tick, Math.max(1, Math.ceil(nextSecond)));
    }
  }

  function stopTimer(): void {
    if (timer) window.clearTimeout(timer);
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
    herald?.remove();
    herald = null;
  }

  function clearDelivery(): void {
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
    window.clearTimeout(chooseHideTimer);
    deliveryFlyAudioTimer = 0;
    deliveryCleanupTimer = 0;
    deliveryCalloutTimer = 0;
    deliveryCalloutRemoveTimer = 0;
    chooseHideTimer = 0;
    deliveryLayer.innerHTML = "";
    delete deliveryLayer.dataset.era;
  }

  function resolvePerkLandingPoint(): { x: number; y: number } {
    return { x: window.innerWidth * 0.5, y: 26 };
  }

  function triggerImpactAndCallout(
    eraId: string,
    card: string,
    token: number,
    skipParticles: boolean,
  ): void {
    if (token !== deliverySeq) return;
    const landing = resolvePerkLandingPoint();
    const reduced = isReducedMotion();

    playUiCue(AudioCue.UiEraPerk, eraPerkIdFromKey(card), 0.92);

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
            IMPACT_SPARK_MARKUP);
      deliveryLayer.appendChild(impactEl);
    }

    const callout = document.createElement("div");
    callout.className = "sow-era-delivery__callout";
    const calloutTop = Math.round(landing.y + 24);
    const centerAnchor = landing.x;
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
    origin: DOMRect | null;
  }): void {
    clearDelivery();
    const token = deliverySeq;
    deliveryLayer.dataset.era = opts.era;
    if (!opts.card) return;

    const oRect = opts.origin;
    if (!oRect || oRect.width <= 0 || oRect.height <= 0) {
      triggerImpactAndCallout(opts.era, opts.card, token, true);
      return;
    }

    const landing = resolvePerkLandingPoint();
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
      (lowGpu ? "" : LAUNCH_SPARK_MARKUP);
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

    let landed = false;
    const finishFlight = () => {
      if (token !== deliverySeq || landed) return;
      landed = true;
      window.clearTimeout(deliveryCleanupTimer);
      deliveryCleanupTimer = 0;
      activeDeliveryAnims = [];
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
    }
    deliveryCleanupTimer = window.setTimeout(
      finishFlight,
      flightDuration + (typeof tokenEl.animate === "function" ? 420 : 0),
    );
  }

  function announceEra(eraId: string, eraIndex: number, openerLevel: number | null): void {
    lastAnnouncedEra = eraId;
    clearHerald();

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

    const banner = document.createElement("div");
    banner.className = "sow-era-herald is-active";
    banner.dataset.era = eraId;
    banner.dataset.hasArt = ERA_ART.has(eraId) ? "true" : "false";
    banner.style.setProperty("--sow-era-art", eraArtUrl(eraId));
    banner.innerHTML =
      '<div class="sow-era-herald__wash" aria-hidden="true"></div>' +
      '<div class="sow-era-herald__art" aria-hidden="true"></div>' +
      '<div class="sow-era-herald__vfx" aria-hidden="true">' +
      '<span class="sow-era-herald__ring"></span>' +
      '<span class="sow-era-herald__ring is-outer"></span>' +
      '<span class="sow-era-herald__sweep"></span>' +
      HERALD_SPARK_MARKUP +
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

    herald = banner;
    heraldRegion.appendChild(banner);
    playUiCue(AudioCue.UiEraAdvance, idx, 0.85);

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
      banner.classList.add("is-exiting");
      heraldClearTimer = window.setTimeout(() => {
        clearHerald();
      }, exitMs);
    }, holdMs);
  }

  function show(): void {
    const era = current;
    if (!era?.offer) return;
    window.clearTimeout(offerShowTimer);
    offerShowTimer = 0;
    if (renderedOfferKey !== offerKey || offerLocale !== locale()) renderOffer(era);
    onPanelOpen?.();
    if (!tree.hidden) {
      tree.hidden = true;
      tree.classList.add("hidden");
    }
    window.clearTimeout(overlayCloseTimer);
    overlayCloseTimer = 0;
    window.clearTimeout(overlayEnterTimer);
    overlayEnterTimer = 0;
    overlay.classList.remove("is-closing", "is-minimizing", "hidden");
    if (!isReducedMotion()) {
      overlay.classList.add("is-entering");
      overlayEnterTimer = window.setTimeout(() => {
        overlayEnterTimer = 0;
        overlay.classList.remove("is-entering");
      }, 360);
    }
    hudRoot.dataset.eraOpen = "true";
    stopTimer();
    tick();
    if (!(document.activeElement instanceof HTMLElement && overlay.contains(document.activeElement))) {
      restoreFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    }
    const safe = overlay.querySelector<HTMLButtonElement>(".sow-era__card.is-safe");
    safe?.focus({ preventScroll: true });
  }

  function hide(minimize: boolean, replaced = false): void {
    // A pending era offer is a forced choice: outside clicks, Escape and panel switches
    // must not dismiss it. Only locking in a card (dataset.chosen) or the offer expiring
    // (current.offer cleared by the server) closes the overlay.
    if (!replaced && current?.offer && !overlay.dataset.chosen) return;
    stopTimer();
    const wasVisible = !overlay.classList.contains("hidden");
    hudRoot.dataset.eraOpen = "false";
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
    if (!pickedCardKey || !send("choose_era_card", { era: offer.era, slot })) return;
    const clickedBtn = overlay.querySelector<HTMLButtonElement>('.sow-era__card[data-slot="' + slot + '"]');
    const originArt = clickedBtn?.querySelector<HTMLElement>(".sow-era__card-art") || clickedBtn;
    const origin = isReducedMotion() ? null : originArt?.getBoundingClientRect() ?? null;
    overlay.dataset.chosen = String(slot);
    overlay.querySelectorAll<HTMLButtonElement>(".sow-era__card").forEach((button) => {
      const pickedCard = button.dataset.slot === String(slot);
      button.classList.toggle("is-chosen", pickedCard);
      button.classList.toggle("is-locked-in", pickedCard);
      button.disabled = true;
    });
    if (herald && !herald.classList.contains("is-exiting")) {
      window.clearTimeout(heraldExitTimer);
      heraldExitTimer = 0;
      herald.classList.add("is-exiting");
      window.clearTimeout(heraldClearTimer);
      heraldClearTimer = window.setTimeout(clearHerald, isReducedMotion() ? 0 : 260);
    }
    playUiCue(AudioCue.UiEraPerk, eraPerkIdFromKey(pickedCardKey), 0.55);
    launchPerkDelivery({ era: offer.era, card: pickedCardKey, origin });
    const chosenOffer = offerKey;
    window.clearTimeout(chooseHideTimer);
    chooseHideTimer = window.setTimeout(() => {
      chooseHideTimer = 0;
      if (offerKey === chosenOffer || !current?.offer) hide(false);
    }, isReducedMotion() ? 60 : 150);
  }

  function renderOffer(era: HudEra): void {
    const offer = era.offer!;
    const lang = locale();
    const index = ERA_INDEX[offer.era] ?? offer.index;
    const tier = buildingLine("City", lang)[Math.max(1, offer.level) - 1];
    const cityLabel = (tier ? tier.name : "City") + " N" + offer.level;
    const cards = offer.cards
      .map((card, slot) => {
        const safe = slot === offer.safe_slot;
        const isOnce = Boolean(offer.once[slot]);
        const isClaimed = isOnce && Boolean(offer.claimed?.[slot]);
        const goldAdvance = offer.gold_amounts?.[slot];
        const goldPreview = goldPreviewText(goldAdvance);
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
            ? '<span class="sow-era__type" data-type="' +
              (isClaimed ? "claimed" : "once") +
              '">' +
              esc(SOW_t(isClaimed ? "hud.era_claimed" : "hud.era_card_once")) +
              "</span>"
            : "") +
          (safe ? '<span class="sow-era__safe">★ DEFAULT</span>' : "") +
          "</span>" +
          '<span class="sow-era__card-body">' +
          esc(SOW_t("hud.era_card_" + card + "_body")) +
          (goldPreview
            ? '<br><strong class="sow-era__gold-preview">' + esc(goldPreview) + "</strong>"
            : "") +
          "</span>" +
          "</span>" +
          "</button>"
        );
      })
      .join("");
    applyEraScene(overlay, offer.era);
    delete overlay.dataset.chosen;
    const remainingMs = Math.max(0, deadline - performance.now());
    overlay.innerHTML =
      '<div class="sow-era__stage">' +
      '<header class="sow-era__banner sow-era-scene">' +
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
      esc(eraName(index, lang)) +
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
      Math.round(remainingMs) +
      "ms;--sow-era-start:" +
      Math.min(1, remainingMs / total).toFixed(3) +
      '"></i></div>' +
      '<span class="sow-era__count" role="timer" aria-live="off"></span>' +
      '<button type="button" class="sow-era__map-pill sow-era__map">' +
      esc(SOW_t("hud.era_view_map")) +
      "</button>" +
      "</footer>" +
      "</div>";
    renderedOfferKey = offerKey;
    offerLocale = lang;
    countdown = overlay.querySelector<HTMLElement>(".sow-era__count");
    goldPreviews = Array.from(overlay.querySelectorAll(".sow-era__card"), (card) =>
      card.querySelector<HTMLElement>(".sow-era__gold-preview"),
    );
    displayedGold = offer.gold_amounts;
  }

  function goldPreviewText(amount: number | null | undefined): string {
    return typeof amount === "number" && Number.isFinite(amount)
      ? SOW_t("hud.era_gold_advance_now", { gold: amount.toLocaleString(locale(), { maximumFractionDigits: 2 }) })
      : "";
  }

  function warmNextEra(points: number): void {
    if (points === warmedEraIndex || document.hidden) return;
    warmedEraIndex = points;
    const next = ERA_IDS[points];
    const source = next && eraArtSource(next);
    if (!source) return;
    const image = new Image();
    image.decoding = "async";
    image.fetchPriority = "low";
    image.src = source;
  }

  /** Council automation: one row per setting; options above the
   * player's era stay locked and name the era that opens them. */
  function renderCouncilPanel(era: HudEra): string {
    const mask = effectiveMask(era);
    const eraIndex = ERA_INDEX[era.era] ?? era.index;
    const on = councilOn(mask, eraIndex);
    const statusText = on ? SOW_t("hud.era_active") : SOW_t("hud.council_off");
    const rows = COUNCIL_SELECTORS.map((sel) => {
      const value = councilField(mask, sel);
      const unlockEras = sel.unlockKey
        ? era.council_unlock_eras?.[sel.unlockKey] || null
        : null;
      const rhythmValues = sel.key === "rhythm" && value === 2 ? [2, ...sel.values] : sel.values;
      const buttons = rhythmValues
        .map((v) => {
          const needs = unlockEras ? (unlockEras[v] ?? 0) : 0;
          const legacyRhythm = sel.key === "rhythm" && v === 2;
          const locked = legacyRhythm || needs > eraIndex;
          const tip = legacyRhythm
            ? sel.body(v)
            : locked
              ? SOW_t("hud.council_unlocks_in", { era: eraName(needs, locale()) })
              : sel.body(v);
          return (
            '<button type="button" class="sow-council__preset' +
            (v === value ? " is-active" : "") +
            '" data-council-shift="' +
            sel.shift +
            '" data-council-mask="' +
            sel.fieldMask +
            '" data-council-invert="' +
            String(Boolean(sel.invert)) +
            '" data-council-value="' +
            v +
            '" aria-pressed="' +
            String(v === value) +
            '"' +
            (locked ? ' aria-disabled="true" data-locked="true"' : "") +
            ' data-sow-tooltip="' +
            esc(tip) +
            '" data-sow-tooltip-placement="top"><b>' +
            esc(sel.label(v)) +
            "</b></button>"
          );
        })
        .join("");
      return (
        '<div class="sow-era__card sow-council__module sow-council__row' +
        (!['rhythm', 'military'].includes(sel.key) && value !== 0 ? " is-on" : "") +
        '" data-council-row="' +
        sel.key +
        '">' +
        '<span class="sow-era__card-art sow-council__module-icon" aria-hidden="true">' +
        renderHudIcon(sel.icon, "sow-era__card-glyph") +
        "</span>" +
        '<span class="sow-era__card-copy">' +
        '<strong class="sow-era__card-title">' +
        esc(SOW_t("hud.council_" + sel.key)) +
        "</strong>" +
        '<span class="sow-era__card-body" data-council-body>' +
        esc(sel.body(value)) +
        "</span>" +
        "</span>" +
        '<div class="sow-council__presets" role="group">' +
        buttons +
        "</div>" +
        "</div>"
      );
    }).join("");
    return (
      '<div class="sow-council">' +
      '<div class="sow-council__status"><span data-council-status aria-live="polite">' +
      esc(statusText) +
      "</span></div>" +
      '<div class="sow-council__grid">' +
      rows +
      "</div></div>"
    );
  }

  function ensureTreeFrame(): { banner: HTMLElement; body: HTMLElement } {
    let stage = tree.querySelector<HTMLElement>(".sow-era__stage");
    let banner = tree.querySelector<HTMLElement>(".sow-policies__banner");
    let body = tree.querySelector<HTMLElement>(".sow-policies__body");
    if (!stage || !banner || !body) {
      tree.innerHTML =
        '<div class="sow-era__stage">' +
        '<header class="sow-era__banner sow-era-scene sow-policies__banner"></header>' +
        '<div class="sow-policies__body"></div>' +
        "</div>";
      stage = tree.querySelector<HTMLElement>(".sow-era__stage")!;
      banner = tree.querySelector<HTMLElement>(".sow-policies__banner")!;
      body = tree.querySelector<HTMLElement>(".sow-policies__body")!;
    }
    return { banner, body };
  }

  function syncCouncilInPlace(body: HTMLElement, mask: number, eraIndex: number): void {
    const on = councilOn(mask, eraIndex);
    const status = body.querySelector<HTMLElement>("[data-council-status]");
    const statusText = on ? SOW_t("hud.era_active") : SOW_t("hud.council_off");
    if (status && status.textContent !== statusText) status.textContent = statusText;
    for (const sel of COUNCIL_SELECTORS) {
      const row = body.querySelector<HTMLElement>('[data-council-row="' + sel.key + '"]');
      if (!row) continue;
      const value = councilField(mask, sel);
      if (sel.key !== "rhythm" && sel.key !== "military") {
        row.classList.toggle("is-on", value !== 0);
      }
      row.querySelectorAll<HTMLButtonElement>(".sow-council__preset").forEach((btn) => {
        const active = Number(btn.dataset.councilValue) === value;
        btn.classList.toggle("is-active", active);
        btn.setAttribute("aria-pressed", String(active));
      });
      if (sel.key === "rhythm" && value !== 2) {
        row.querySelector('[data-council-value="2"]')?.remove();
      }
      const bodyEl = row.querySelector<HTMLElement>("[data-council-body]");
      const text = sel.body(value);
      if (bodyEl && bodyEl.textContent !== text) bodyEl.textContent = text;
    }
  }

  function renderTree(): void {
    const era = current;
    if (tree.hidden || !era) return;
    const mask = effectiveMask(era);
    const eraIndex = ERA_INDEX[era.era] ?? era.index;
    const { banner, body } = ensureTreeFrame();

    const headKey = [era.era, eraIndex, locale()].join("|");

    if (headKey !== treeHeadKey) {
      treeHeadKey = headKey;
      applyEraScene(tree, era.era);
      banner.innerHTML =
        '<div class="sow-era__banner-top">' +
        '<h2 id="sow-council-title" class="sow-era__name">' +
        esc(SOW_t("hud.era_automation")) +
        "</h2>" +
        '<button type="button" class="sow-policies__close sow-hud__close-btn" aria-label="' +
        esc(SOW_t("hud.era_close")) +
        '">×</button>' +
        "</div>" +
        '<p class="sow-council__description">' +
        esc(SOW_t("hud.era_automation_description", { era: eraName(eraIndex, locale()) })) +
        "</p>";
    }

    const bodyKey = [eraIndex, JSON.stringify(era.council_unlock_eras || null), locale()].join("|");

    if (bodyKey !== treeBodyKey) {
      treeBodyKey = bodyKey;
      const scrollTop = body.scrollTop;
      body.innerHTML = renderCouncilPanel(era);
      body.scrollTop = scrollTop;
      treeControlsKey = -1;
    }
    const controlsKey = mask;
    if (controlsKey !== treeControlsKey) {
      treeControlsKey = controlsKey;
      syncCouncilInPlace(body, mask, eraIndex);
    }
  }

  function openTree(open: boolean): void {
    if (open) {
      onPanelOpen?.();
      if (offerShowTimer) {
        window.clearTimeout(offerShowTimer);
        offerShowTimer = 0;
      }
      if (current?.offer && !overlay.dataset.chosen) {
        show();
        return;
      }
      if (isOpen()) hide(true);
    }
    const changed = tree.hidden === open;
    tree.hidden = !open;
    tree.classList.toggle("hidden", !open);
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
    }
    if (!tree.hidden) openTree(false);
    if (isOpen()) hide(true);
    if (current?.offer && !overlay.dataset.chosen && !isOpen()) show();
  }

  function commitCouncilMask(nextMask: number): void {
    const cleanMask = nextMask & 0b111_1111_1111;
    optimisticMask = cleanMask;
    treeHeadKey = "";
    playUiCue(AudioCue.UiClick);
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
    const choice = target.closest<HTMLButtonElement>(".sow-council__preset");
    if (choice && choice.dataset.councilShift != null && choice.dataset.locked !== "true") {
      const shift = Number(choice.dataset.councilShift);
      const fieldMask = Number(choice.dataset.councilMask || 3);
      const value = Number(choice.dataset.councilValue) & fieldMask;
      const rawValue = choice.dataset.councilInvert === "true" ? value ^ 1 : value;
      const mask = effectiveMask(current);
      commitCouncilMask((mask & ~(fieldMask << shift)) | (rawValue << shift));
      return;
    }

  });

  function render(era: HudEra | null | undefined): void {
    if (!era && !current) return;
    current = era || null;
    if (current) {
      if (optimisticMask !== null && Number(current.council_mask || 0) === optimisticMask) {
        optimisticMask = null;
      }
      if (optimisticTimer && optimisticMask === null) {
        window.clearTimeout(optimisticTimer);
        optimisticTimer = 0;
      }
    } else {
      optimisticMask = null;
      window.clearTimeout(optimisticTimer);
      window.clearTimeout(offerShowTimer);
      optimisticTimer = 0;
      offerShowTimer = 0;
      clearHerald();
      clearDelivery();
      if (!tree.hidden) {
        tree.hidden = true;
        tree.classList.add("hidden");
      }
      lastEraId = "";
      lastAnnouncedEra = "";
      warmedEraIndex = -1;
      offerKey = "";
      renderedOfferKey = "";
      hide(false);
      return;
    }
    if (current) {
      const prevIdx = lastEraId ? (ERA_INDEX[lastEraId] ?? -1) : -1;
      const index = ERA_INDEX[current.era] ?? current.index;
      const upgraded = Boolean(lastEraId && lastEraId !== current.era && index > prevIdx);
      lastEraId = current.era;
      if (
        upgraded &&
        current.era !== lastAnnouncedEra &&
        !(current.offer && current.offer.era === current.era)
      ) {
        announceEra(current.era, index, null);
      }
    }
    renderTree();
    const offer = current && current.offer;
    if (!offer) {
      if (current && !herald && !deliveryLayer.hasChildNodes()) warmNextEra(current.points);
      if (!offerKey) return;
      offerKey = "";
      window.clearTimeout(offerShowTimer);
      offerShowTimer = 0;
      stopTimer();
      if (!(overlay.dataset.chosen && chooseHideTimer)) {
        hide(false);
      }
      return;
    }
    const key = offer.era + ":" + offer.id;
    if (key === offerKey) {
      if (Math.abs(offer.remaining_ms - (deadline - performance.now())) > 800) {
        deadline = performance.now() + Math.max(0, offer.remaining_ms);
      }
      if (isOpen() && renderedOfferKey === key && !overlay.dataset.chosen) {
        if (locale() !== offerLocale) {
          renderOffer(current!);
          stopTimer();
          tick();
          overlay.querySelector<HTMLButtonElement>(".sow-era__card.is-safe")?.focus({ preventScroll: true });
        } else {
          goldPreviews.forEach((preview, slot) => {
            const amount = offer.gold_amounts?.[slot];
            if (preview && amount !== displayedGold?.[slot]) preview.textContent = goldPreviewText(amount);
          });
          displayedGold = offer.gold_amounts;
        }
      }
      return;
    }
    offerKey = key;
    total = Math.max(1, offer.total_ms);
    deadline = performance.now() + Math.max(0, offer.remaining_ms);
    stopTimer();
    if (isOpen()) hide(false, true);
    delete overlay.dataset.chosen;
    window.clearTimeout(offerShowTimer);
    offerShowTimer = 0;
    const freshAdvance = offer.remaining_ms >= total - 4500;
    const offerIndex = ERA_INDEX[offer.era] ?? offer.index;
    if (freshAdvance && offer.era !== lastAnnouncedEra) {
      announceEra(offer.era, offerIndex, offer.level);
      if (isReducedMotion()) {
        show();
      } else {
        const delayMs = document.querySelector(".sow-campaign:not(.hidden)") ? 1000 : 720;
        offerShowTimer = window.setTimeout(() => {
          offerShowTimer = 0;
          if (offerKey === key && current?.offer) show();
        }, delayMs);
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
  hudRoot.addEventListener("click", (event) => {
    const entry = (event.target as Element).closest<HTMLElement>(".sow-hud__era-entry");
    if (entry && current) openTree(Boolean(tree.hidden));
  });
  document.addEventListener(
    "keydown",
    (event) => {
      if (!tree.hidden && event.key === "Escape") {
        openTree(false);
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
