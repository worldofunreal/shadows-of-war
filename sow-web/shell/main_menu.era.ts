// Era advance sheet (new era, 3 compact policy choices, non-blocking 30s timer),
// the topbar Era & Auto-Pilot badge, and the Council & Policies tactical sheet:
// Both panels share the same Era-framed aesthetic across Desktop, iPad, Portrait Mobile,
// and Compact Landscape Mobile without blocking the battlefield.
import { AudioCue, playUiCue } from "./audio/index.ts";
import { buildingLine, eraName } from "./building-lines.ts";
import { esc } from "./main_menu.core.ts";
import { syncOdometerValue } from "./main_menu.motion.ts";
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
  {
    key: "diplomacy",
    bit: 1 << 4,
    icon: "ring_alliance",
    title: () => SOW_t("hud.era_branch_diplomacy"),
    summary: () =>
      [
        SOW_t("hud.era_skill_answer_alliances"),
        SOW_t("hud.era_skill_propose_alliances"),
        SOW_t("hud.era_skill_help_allies"),
      ].join(" · "),
  },
  {
    key: "nuclear",
    bit: 1 << 5,
    icon: "ring_nuke",
    title: () => SOW_t("hud.era_branch_nuclear"),
    summary: () =>
      [
        SOW_t("hud.era_skill_deterrence"),
        SOW_t("hud.era_skill_bombing"),
        SOW_t("hud.era_skill_mirv"),
      ].join(" · "),
  },
];

interface CouncilPresetSpec {
  id: string;
  mask: number;
  icon: string;
  label: () => string;
}

const COUNCIL_PRESETS: CouncilPresetSpec[] = [
  { id: "eco", mask: (1 << 0) | (1 << 4), icon: "city", label: () => SOW_t("hud.era_branch_buildings") },
  { id: "def", mask: (1 << 0) | (1 << 1) | (1 << 4), icon: "defense", label: () => SOW_t("hud.era_branch_defense") },
  { id: "war", mask: (1 << 0) | (1 << 2) | (1 << 3), icon: "attack", label: () => SOW_t("hud.era_skill_offensive") },
  { id: "all", mask: 0b0011_1111, icon: "upgrade", label: () => SOW_t("menu.all") },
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
  hudRoot.append(overlay, chip, tree);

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
  let overlayEnterTimer = 0;
  let overlayCloseTimer = 0;
  let badgeUpgradeTimer = 0;
  const reducedMotionMq = window.matchMedia
    ? window.matchMedia("(prefers-reduced-motion: reduce)")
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

  function show(): void {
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
    overlay.dataset.chosen = String(slot);
    overlay.querySelectorAll<HTMLButtonElement>(".sow-era__card").forEach((button) => {
      const pickedCard = button.dataset.slot === String(slot);
      button.classList.toggle("is-chosen", pickedCard);
      button.classList.toggle("is-locked-in", pickedCard);
      button.disabled = true;
    });
    playUiCue(AudioCue.UiClick);
    send("choose_era_card", { era: offer.era, slot });
    window.setTimeout(() => {
      if (overlay.dataset.chosen === String(slot)) hide(false);
    }, 320);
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
      return;
    }
    const upgraded = Boolean(lastEraId && lastEraId !== era.era);
    lastEraId = era.era;
    const index = ERA_INDEX[era.era] ?? era.index;
    const name = eraName(index, locale());
    const cards = era.cards
      .map(
        (held) =>
          '<span class="sow-era-badge__card" data-sow-tooltip="' +
          esc(cardTitle(held.card) + " — " + SOW_t("hud.era_card_" + held.card + "_body")) +
          '" data-sow-tooltip-placement="bottom">' +
          cardIcon(held.card, "sow-era-badge__glyph") +
          "</span>",
      )
      .join("");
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
    if (!tree.hidden) openTree(false);
    if (isOpen()) hide(true);
  }

  function commitCouncilMask(nextMask: number): void {
    const cleanMask = nextMask & 0b0011_1111;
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
    const id = policy.dataset.era + ":" + policy.dataset.slot;
    if (picked === id) {
      playUiCue(AudioCue.UiClick);
      send("swap_era_policy", { era: policy.dataset.era || "", slot: Number(policy.dataset.slot) });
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
      stopTimer();
      hide(false);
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
    playUiCue(AudioCue.UiModalOpen);
    show();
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
