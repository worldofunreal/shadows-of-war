// Era overlay (new era, 3 policies, countdown), the era badge (policies, skill points, the
// Council's next capital step, pause) and the era panel: a Policies tab where a reached era's
// policy swaps for gold, and a Skills tab, the Council's talent tree.
// The sim owns the deadline and every rule; this view only counts down between HUD publishes.
import { AudioCue, playUiCue } from "./audio/index.ts";
import { buildingLine, eraName } from "./building-lines.ts";
import { asset, esc } from "./main_menu.core.ts";
import { syncOdometerValue } from "./main_menu.motion.ts";
import type { HudEra, HudEraSkill } from "./main_menu.state.ts";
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

const SKILL_ICONS: Record<string, string> = {
  cities: "city",
  farms: "farm",
  trading_posts: "trading_post",
  ports: "port",
  towers: "tower",
  retaliation: "defense",
  sam: "sam",
  anti_nukes: "ring_nuke",
  camps: "military_camp",
  hunt_tribes: "ring_attack",
  warships: "fleet",
  landings: "ring_fleet",
  offensive: "attack",
  deterrence: "ring_nuke",
  bombing: "nuke",
  mirv: "nuke",
  answer_alliances: "ring_alliance",
  propose_alliances: "request",
  help_allies: "send",
};

const BRANCHES = ["buildings", "defense", "army", "nuclear", "diplomacy"];

const BRANCH_ICONS: Record<string, string> = {
  buildings: "city",
  defense: "defense",
  army: "attack",
  nuclear: "nuke",
  diplomacy: "ring_alliance",
};

const ERA_ORDER = ["ancient", "classical", "medieval", "renaissance", "industrial", "atomic", "modern", "future"];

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

function cardTitle(card: string): string {
  return SOW_t("hud.era_card_" + card);
}

/** The Council's next era step: the building it upgrades as soon as the gold is there. */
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
    esc(text) +
    "</span>"
  );
}

export function createEraView(hudRoot: HTMLElement, send: Send) {
  const overlay = document.createElement("div");
  overlay.className = "sow-era hidden";
  overlay.setAttribute("role", "dialog");
  overlay.setAttribute("aria-modal", "true");
  overlay.setAttribute("aria-labelledby", "sow-era-name");
  const chip = document.createElement("button");
  chip.type = "button";
  chip.className = "sow-era-chip";
  chip.hidden = true;
  const tree = document.createElement("div");
  tree.className = "sow-policies";
  tree.hidden = true;
  tree.setAttribute("role", "dialog");
  tree.setAttribute("aria-labelledby", "sow-policies-title");
  hudRoot.append(overlay, chip, tree);
  /** Open tab of the era panel, and the policy waiting for a second click to swap in. */
  let tab: "policies" | "skills" = "policies";
  let picked = "";
  let treeKey = "";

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

  function secondsLeft(): number {
    return Math.max(0, Math.ceil((deadline - performance.now()) / 1000));
  }

  function tick(): void {
    const seconds = secondsLeft();
    const count = overlay.querySelector<HTMLElement>(".sow-era__count");
    if (count) {
      syncOdometerValue(count, String(seconds), {
        urgent: seconds <= 3,
        dir: -1,
        reduced: isReducedMotion(),
      });
    }
    overlay.classList.toggle("is-urgent", seconds <= 3);
    chip.textContent = SOW_t("hud.era_reopen", { seconds });
    chip.classList.toggle("is-urgent", seconds <= 3);
    // The sim closes the offer at its deadline; keep the view until that publish arrives.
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
      }, 540);
    }
    hudRoot.dataset.eraOpen = "true";
    if (!(document.activeElement instanceof HTMLElement && overlay.contains(document.activeElement))) {
      restoreFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    }
    // Focus keeps map hotkeys from firing while the cards are up.
    const safe = overlay.querySelector<HTMLButtonElement>(".sow-era__card.is-safe");
    safe?.focus({ preventScroll: true });
  }

  function hide(minimize: boolean): void {
    const wasVisible = !overlay.classList.contains("hidden");
    hudRoot.dataset.eraOpen = "false";
    if (minimize) {
      chip.hidden = false;
      if (!isReducedMotion()) {
        chip.classList.add("is-chip-entering");
      }
    } else {
      chip.hidden = true;
      chip.classList.remove("is-chip-entering");
    }
    if (wasVisible && overlay.contains(document.activeElement)) {
      (document.activeElement as HTMLElement).blur();
      if (restoreFocus && restoreFocus.isConnected) restoreFocus.focus({ preventScroll: true });
    }
    if (!wasVisible) {
      window.clearTimeout(overlayCloseTimer);
      finalizeHide();
      return;
    }
    if (isReducedMotion()) {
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
    overlayCloseTimer = window.setTimeout(finalizeHide, 210);
  }

  function choose(slot: number): void {
    const offer = current && current.offer;
    if (!offer || overlay.dataset.chosen) return;
    overlay.dataset.chosen = String(slot);
    overlay.querySelectorAll<HTMLButtonElement>(".sow-era__card").forEach((button) => {
      const picked = button.dataset.slot === String(slot);
      button.classList.toggle("is-chosen", picked);
      button.classList.toggle("is-locked-in", picked);
      button.disabled = true;
    });
    send("choose_era_card", { era: offer.era, slot });
    // The next publish drops the offer; close now so the choice feels instant.
    window.setTimeout(() => {
      if (overlay.dataset.chosen === String(slot)) hide(false);
    }, 360);
  }

  function renderOffer(era: HudEra): void {
    const offer = era.offer!;
    const index = ERA_INDEX[offer.era] ?? offer.index;
    const tier = buildingLine("City", locale())[Math.max(1, offer.level) - 1];
    const opener = SOW_t("hud.era_opened_by_you", { building: tier ? tier.name : "City", level: offer.level });
    const cards = offer.cards
      .map((card, slot) => {
        const safe = slot === offer.safe_slot;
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
          // assets/shell/policies/<card>.webp: a placeholder until the card's painting ships.
          '<span class="sow-era__card-art" data-card="' +
          esc(card) +
          '"><img src="' +
          esc(asset("shell/policies/" + card + ".webp")) +
          '" alt="" decoding="async"></span>' +
          '<span class="sow-era__type" data-type="' +
          (offer.once[slot] ? "once" : "permanent") +
          '">' +
          esc(SOW_t(offer.once[slot] ? "hud.era_card_once" : "hud.era_card_permanent")) +
          "</span>" +
          '<strong class="sow-era__card-title">' +
          esc(cardTitle(card)) +
          "</strong>" +
          '<span class="sow-era__card-body">' +
          esc(SOW_t("hud.era_card_" + card + "_body")) +
          "</span>" +
          (safe
            ? '<span class="sow-era__safe">★ ' + esc(SOW_t("hud.era_safe")) + "</span>"
            : "") +
          "</button>"
        );
      })
      .join("");
    overlay.dataset.era = offer.era;
    overlay.style.setProperty(
      "--sow-era-art",
      ERA_ART.has(offer.era) ? 'url("' + asset("shell/eras/" + offer.era + ".webp") + '")' : "none",
    );
    delete overlay.dataset.chosen;
    overlay.innerHTML =
      '<div class="sow-era__stage">' +
      '<header class="sow-era__banner">' +
      '<span class="sow-era__kicker">' +
      esc(SOW_t("hud.era_new")) +
      " · " +
      esc(SOW_t("hud.era_progress", { n: index + 1 })) +
      "</span>" +
      '<h2 class="sow-era__name" id="sow-era-name">' +
      esc(eraName(index, locale())) +
      "</h2>" +
      '<p class="sow-era__opener">' +
      renderHudIcon("city", "sow-era__opener-icon") +
      "<span>" +
      esc(opener) +
      "</span></p>" +
      '<p class="sow-era__prompt">' +
      esc(SOW_t("hud.era_choose")) +
      "</p>" +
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
      '<button type="button" class="sow-era__map">' +
      esc(SOW_t("hud.era_view_map")) +
      "</button>" +
      "</footer>" +
      "</div>";
  }

  function renderBadge(era: HudEra | null): void {
    const badge = hudRoot.querySelector<HTMLElement>("#sow-hud-era");
    if (!badge) return;
    const key = era
      ? [
          era.era,
          era.paused,
          era.has_automation,
          era.cards.map((c) => c.card).join(","),
          era.skill_points,
          era.skills_used,
          era.council ? [era.council.kind, era.council.level, era.council.cost].join(":") : "",
          locale(),
        ].join("|")
      : "";
    if (key === badgeKey) return;
    badgeKey = key;
    badge.hidden = !era || era.points === 0;
    if (!era || era.points === 0) {
      if (!era) lastEraId = "";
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
    const free = era.skill_points - era.skills_used;
    const pauseLabel = SOW_t(era.paused ? "hud.era_resume" : "hud.era_pause");
    badge.dataset.paused = String(era.paused);
    badge.innerHTML =
      '<span class="sow-era-badge__name" data-sow-tooltip="' +
      esc(SOW_t(era.paused ? "hud.era_paused" : "hud.era_manual_note")) +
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
      (free > 0 ? ' data-free="true"' : "") +
      ' data-sow-tooltip="' +
      esc(SOW_t("hud.era_skills")) +
      '" data-sow-tooltip-placement="bottom">' +
      esc(SOW_t("hud.era_points", { used: era.skills_used, total: era.skill_points })) +
      "</button>" +
      (era.council ? renderCouncil(era.council) : "") +
      (era.has_automation
        ? '<button type="button" class="sow-era-badge__pause" aria-pressed="' +
          String(era.paused) +
          '" aria-label="' +
          esc(pauseLabel) +
          '" data-sow-tooltip="' +
          esc(pauseLabel) +
          '" data-sow-tooltip-placement="bottom">' +
          (era.paused ? "▶" : "❚❚") +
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

  /** Policies tab: every era's three policies; a reached era's other two swap in for gold. */
  function renderPolicies(era: HudEra): string {
    return era.policies
      .map((row) => {
        const cards = row.cards
          .map((card, slot) => {
            const id = row.era + ":" + slot;
            const kept = row.kept === card;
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
              '<button type="button" class="sow-policy" data-era="' +
              row.era +
              '" data-slot="' +
              slot +
              '" data-state="' +
              state +
              '"' +
              (picked === id ? ' data-picked="true"' : "") +
              (state === "open" ? "" : " disabled") +
              '><span class="sow-policy__art"><img src="' +
              esc(asset("shell/policies/" + card + ".webp")) +
              '" alt="" loading="lazy" decoding="async"></span><span class="sow-policy__copy"><strong>' +
              esc(cardTitle(card)) +
              "</strong><span>" +
              esc(SOW_t("hud.era_card_" + card + "_body")) +
              '</span></span><span class="sow-policy__state">' +
              (row.once[slot] ? esc(SOW_t("hud.era_card_once")) + " · " : "") +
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
          "</h3>" +
          cards +
          "</section>"
        );
      })
      .join("");
  }

  function renderSkill(skill: HudEraSkill): string {
    const pips = Array.from({ length: skill.max }, (_, i) => '<i' + (i < skill.rank ? ' class="is-on"' : "") + "></i>").join("");
    const state = skill.rank > 0 ? "learned" : skill.can_learn ? "open" : "locked";
    return (
      '<div class="sow-skill" data-state="' +
      state +
      '"><button type="button" class="sow-skill__learn" data-skill="' +
      skill.skill +
      '"' +
      (skill.can_learn ? "" : " disabled") +
      ' data-sow-tooltip="' +
      esc(SOW_t("hud.era_skill_" + skill.skill + "_body")) +
      '" data-sow-tooltip-placement="bottom">' +
      renderHudIcon(SKILL_ICONS[skill.skill] || "upgrade", "sow-skill__icon") +
      '<span class="sow-skill__name">' +
      esc(SOW_t("hud.era_skill_" + skill.skill)) +
      '</span><span class="sow-skill__pips" aria-label="' +
      skill.rank +
      "/" +
      skill.max +
      '">' +
      pips +
      "</span></button>" +
      (skill.can_unlearn
        ? '<button type="button" class="sow-skill__refund" data-skill="' +
          skill.skill +
          '" aria-label="' +
          esc(SOW_t("hud.era_skill_refund", { cost: gold(skill.refund_cost) })) +
          '" data-sow-tooltip="' +
          esc(SOW_t("hud.era_skill_refund", { cost: gold(skill.refund_cost) })) +
          '" data-sow-tooltip-placement="bottom">−</button>'
        : "") +
      "</div>"
    );
  }

  /** Skills tab: five branches down eight era rows. */
  function renderSkills(era: HudEra): string {
    const head =
      '<span class="sow-skills__corner"></span>' +
      BRANCHES.map(
        (branch) =>
          '<h3 class="sow-skills__branch">' +
          renderHudIcon(BRANCH_ICONS[branch], "sow-skill__icon") +
          esc(SOW_t("hud.era_branch_" + branch)) +
          "</h3>",
      ).join("");
    const rows = ERA_ORDER.map((eraKey, index) => {
      const cells = BRANCHES.map(
        (branch) =>
          '<div class="sow-skills__cell">' +
          era.skills
            .filter((skill) => skill.era === eraKey && skill.branch === branch)
            .map(renderSkill)
            .join("") +
          "</div>",
      ).join("");
      return (
        '<h4 class="sow-skills__era"' +
        (index <= era.index ? ' data-reached="true"' : "") +
        ">" +
        esc(eraName(index, locale())) +
        "</h4>" +
        cells
      );
    }).join("");
    return (
      '<p class="sow-skills__note">' +
      esc(SOW_t("hud.era_skills_note")) +
      '</p><div class="sow-skills">' +
      head +
      rows +
      "</div>"
    );
  }

  function renderTree(): void {
    const era = current;
    if (tree.hidden || !era) return;
    const key = [JSON.stringify(era.policies), JSON.stringify(era.skills), tab, picked, locale()].join("|");
    if (key === treeKey) return;
    treeKey = key;
    const tabs = (["policies", "skills"] as const)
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
    tree.innerHTML =
      '<header class="sow-policies__head"><h2 id="sow-policies-title" class="sow-policies__tabs" role="tablist">' +
      tabs +
      '</h2><span class="sow-policies__points">' +
      (tab === "skills"
        ? esc(SOW_t("hud.era_points", { used: era.skills_used, total: era.skill_points }))
        : "") +
      "</span>" +
      '<button type="button" class="sow-policies__close" aria-label="' +
      esc(SOW_t("hud.era_close")) +
      '">×</button></header>' +
      (tab === "skills"
        ? '<div class="sow-policies__body">' + renderSkills(era) + "</div>"
        : '<div class="sow-policies__grid">' + renderPolicies(era) + "</div>");
  }

  function openTree(open: boolean, which?: "policies" | "skills"): void {
    tree.hidden = !open;
    if (which) tab = which;
    picked = "";
    treeKey = "";
    if (open) {
      playUiCue(AudioCue.UiModalOpen);
      renderTree();
    }
  }

  tree.addEventListener("click", (event) => {
    const target = event.target as Element;
    if (target.closest(".sow-policies__close")) return openTree(false);
    const tabButton = target.closest<HTMLButtonElement>(".sow-policies__tab");
    if (tabButton) return openTree(true, tabButton.dataset.tab === "skills" ? "skills" : "policies");
    const learn = target.closest<HTMLButtonElement>(".sow-skill__learn");
    const refund = target.closest<HTMLButtonElement>(".sow-skill__refund");
    if (learn || refund) {
      send("set_era_skill", { skill: (learn || refund)!.dataset.skill || "", unlearn: Boolean(refund) });
      return;
    }
    const policy = target.closest<HTMLButtonElement>(".sow-policy");
    if (!policy || policy.dataset.state !== "open") return;
    const id = policy.dataset.era + ":" + policy.dataset.slot;
    if (picked === id) {
      send("swap_era_policy", { era: policy.dataset.era || "", slot: Number(policy.dataset.slot) });
      picked = "";
    } else picked = id;
    treeKey = "";
    renderTree();
  });

  function render(era: HudEra | null | undefined): void {
    current = era || null;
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
      // Same offer in a new language: redraw the text and keep the running clock.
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
    if (target.closest(".sow-era__map") || !target.closest(".sow-era__stage")) hide(true);
  });
  chip.addEventListener("click", show);
  hudRoot.addEventListener("click", (event) => {
    const pause = (event.target as Element).closest(".sow-era-badge__pause");
    if (pause && current) send("set_era_automation_paused", { paused: !current.paused });
    const open = (event.target as Element).closest<HTMLElement>(".sow-era-badge [data-tab]");
    if (open) {
      const which = open.dataset.tab === "skills" ? "skills" : "policies";
      openTree(Boolean(tree.hidden) || tab !== which, which);
    }
  });
  document.addEventListener(
    "keydown",
    (event) => {
      if (!tree.hidden && event.key === "Escape") {
        if (picked) {
          picked = "";
          treeKey = "";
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

  return { render };
}

export const ERA_BADGE_MARKUP = '<div class="sow-era-badge" id="sow-hud-era" hidden></div>';
