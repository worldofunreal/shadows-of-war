// Era overlay (new era, 3 cards, countdown) and the era badge with the Council's next step and
// its pause toggle.
// The sim owns the deadline; this view only counts down between HUD publishes.
import { AudioCue, playUiCue } from "./audio/index.ts";
import { buildingLine, eraName } from "./building-lines.ts";
import { esc } from "./main_menu.core.ts";
import type { HudEra } from "./main_menu.state.ts";
import { renderHudIcon } from "./sow-icons.ts";

type Send = (type: string, extra?: Record<string, string | number | boolean>) => boolean;

const CARD_ICONS: Record<string, string> = {
  bread_and_circuses: "gold",
  golden_mean: "city",
  iron_discipline: "troops",
  divine_right: "attack",
  hold_the_line: "defense",
  feudal_obligations: "troops",
  naval_blockade: "ring_fleet",
  printing_press: "trading_post",
  easy_credit: "gold",
  voluntary_conscription: "military_camp",
  invisible_hand: "gold",
  coal_and_steel: "upgrade",
  peaceful_atom: "nuke",
  peace_through_strength: "defense",
  peace_dividend: "ring_alliance",
  shock_and_awe: "ring_attack",
  military_industrial_complex: "upgrade",
  too_big_to_fail: "gold",
  mission_accomplished: "nuke",
  end_of_history: "attack",
  gunboat_diplomacy: "fleet",
  proudly_landlocked: "troops",
};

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
  hudRoot.append(overlay, chip);

  let offerKey = "";
  let offerLocale = "";
  let deadline = 0;
  let total = 1;
  let timer = 0;
  let restoreFocus: HTMLElement | null = null;
  let current: HudEra | null = null;
  let badgeKey = "";

  function secondsLeft(): number {
    return Math.max(0, Math.ceil((deadline - performance.now()) / 1000));
  }

  function tick(): void {
    const seconds = secondsLeft();
    const count = overlay.querySelector<HTMLElement>(".sow-era__count");
    if (count && count.textContent !== String(seconds)) count.textContent = String(seconds);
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
    return !overlay.classList.contains("hidden");
  }

  function show(): void {
    chip.hidden = true;
    overlay.classList.remove("hidden");
    hudRoot.dataset.eraOpen = "true";
    if (!(document.activeElement instanceof HTMLElement && overlay.contains(document.activeElement))) {
      restoreFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    }
    // Focus keeps map hotkeys from firing while the cards are up.
    const safe = overlay.querySelector<HTMLButtonElement>(".sow-era__card.is-safe");
    safe?.focus({ preventScroll: true });
  }

  function hide(minimize: boolean): void {
    const wasOpen = isOpen();
    overlay.classList.add("hidden");
    hudRoot.dataset.eraOpen = "false";
    chip.hidden = !minimize;
    if (wasOpen && overlay.contains(document.activeElement)) {
      (document.activeElement as HTMLElement).blur();
      if (restoreFocus && restoreFocus.isConnected) restoreFocus.focus({ preventScroll: true });
    }
  }

  function choose(slot: number): void {
    const offer = current && current.offer;
    if (!offer || overlay.dataset.chosen) return;
    overlay.dataset.chosen = String(slot);
    overlay.querySelectorAll<HTMLButtonElement>(".sow-era__card").forEach((button) => {
      button.classList.toggle("is-chosen", button.dataset.slot === String(slot));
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
    const tier = buildingLine(offer.kind, locale())[Math.max(1, offer.level) - 1];
    const building = tier ? tier.name : offer.kind;
    const opener = offer.opener_is_me
      ? SOW_t("hud.era_opened_by_you", { building, level: offer.level })
      : SOW_t("hud.era_opened_by", { name: offer.opener_name, building, level: offer.level });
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
          // Placeholder art: the era frame's gradient and the card's glyph until its painting ships.
          '<span class="sow-era__card-art" data-card="' +
          esc(card) +
          '">' +
          cardIcon(card, "sow-era__glyph") +
          "</span>" +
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
      renderHudIcon(offer.kind.toLowerCase(), "sow-era__opener-icon") +
      '<span style="--sow-era-opener:' +
      esc(offer.opener_color || "#d9b45a") +
      '">' +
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
          era.council ? [era.council.kind, era.council.level, era.council.cost].join(":") : "",
          locale(),
        ].join("|")
      : "";
    if (key === badgeKey) return;
    badgeKey = key;
    badge.hidden = !era || era.index === 0;
    if (!era || era.index === 0) return;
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
    const pauseLabel = SOW_t(era.paused ? "hud.era_resume" : "hud.era_pause");
    badge.dataset.paused = String(era.paused);
    badge.innerHTML =
      '<span class="sow-era-badge__name" data-sow-tooltip="' +
      esc(SOW_t(era.paused ? "hud.era_paused" : "hud.era_manual_note")) +
      '" data-sow-tooltip-placement="bottom">' +
      esc(name) +
      "</span>" +
      (cards ? '<span class="sow-era-badge__cards">' + cards + "</span>" : "") +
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
  }

  function render(era: HudEra | null | undefined): void {
    current = era || null;
    renderBadge(current);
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
  });
  document.addEventListener(
    "keydown",
    (event) => {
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
