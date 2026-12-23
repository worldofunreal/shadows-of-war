// Jest guests are asked once when the tutorial ends, then once after three
// later matches. Declining the first prompt or closing Jest's login dialog
// shows the Settings login control. The third prompt is the final reminder.
// Registered players are never asked. Runs in the menu guide phase, after the
// match return sequence, and holds other menu guides while it is on screen.

import { MenuSfx } from "./audio/index.ts";
import { esc, menuUi, portalOffersSignIn } from "./main_menu.core.ts";

type Prompt = "tutorial" | "third";
type Tour = "account" | "settings";

interface SaveRecord {
    tutorialEnded?: boolean;
    tutorialAsked?: boolean;
    matches?: number;
    thirdAsked?: boolean;
}

interface Dependencies {
    /** True when the menu may show guidance now (home, nothing else open). */
    canPresent: () => boolean;
    openSignIn: () => void;
    openSettings: () => void;
    sync: () => void;
}

interface Stop {
    target: string;
    title: string;
    hint: string;
}

const STORAGE_PREFIX = "sow_save_progress_v1:";
const MATCHES_FOR_LAST_ASK = 3;

function t(key: string, fallback: string): string {
    const value = typeof SOW_t === "function" ? SOW_t(key) : "";
    return value && value !== key ? value : fallback;
}

function isJest(): boolean {
    return window.SOW_PORTAL === "jest";
}

/** Guests only; null while the platform has not said yet. */
function guestState(): boolean | null {
    if (isJest()) {
        const identity = window.SOW_PLATFORM_IDENTITY;
        if (!identity || identity.provider !== "jest") return null;
        return identity.registered !== true;
    }
    if (!portalOffersSignIn()) return null;
    if (typeof window.SOW_isAndroidTwa === "function" && window.SOW_isAndroidTwa()) return null;
    const auth = typeof window.SOW_getAuthState === "function" ? window.SOW_getAuthState() || {} : {};
    if (auth.pending) return null;
    return !auth.linked;
}

function storageKey(): string | null {
    const id = menuUi.state && menuUi.state.account_id;
    return id ? STORAGE_PREFIX + id : null;
}

function load(): SaveRecord {
    const key = storageKey();
    if (!key) return {};
    try {
        const parsed = JSON.parse(window.localStorage.getItem(key) || "{}");
        return parsed && typeof parsed === "object" ? parsed : {};
    } catch {
        return {};
    }
}

function save(record: SaveRecord) {
    const key = storageKey();
    if (!key) return;
    try {
        window.localStorage.setItem(key, JSON.stringify(record));
    } catch {}
}

export function createSaveProgress(deps: Dependencies) {
    let prompt: Prompt | null = null;
    let tour: { kind: Tour; stops: Stop[]; index: number } | null = null;
    let loginStarted = false;
    let wasGuest: boolean | null = null;
    let coach: HTMLElement | null = null;
    let ring: HTMLElement | null = null;
    let frame = 0;
    let toastTimer = 0;

    function update() {
        if (waiting.length && storageKey()) waiting.splice(0).forEach(note);
        const guest = guestState();
        if (wasGuest === true && guest === false && loginStarted) {
            loginStarted = false;
            showToast(t("menu.save_progress_saved", "Progress saved"));
        }
        if (guest !== null) wasGuest = guest;
        if (tour) {
            if (!menuUi.settingsOpen) endTour();
            return;
        }
        if (prompt) {
            if (guest === false) closePrompt();
            return;
        }
        if (guest === null || !deps.canPresent()) return;
        const record = load();
        if (guest && record.tutorialEnded && !record.tutorialAsked) {
            openPrompt("tutorial");
        } else if ((record.matches || 0) >= MATCHES_FOR_LAST_ASK && !record.thirdAsked) {
            if (guest) openPrompt("third");
            else {
                record.thirdAsked = true;
                save(record);
            }
        }
    }

    // Events can arrive before the account is known; keep them until it is.
    const waiting: { name: string; props: { [key: string]: unknown } | null }[] = [];

    function note(event: { name: string; props: { [key: string]: unknown } | null }) {
        if (!storageKey()) {
            if (waiting.length < 16) waiting.push(event);
            return;
        }
        if (event.name === "campaign_episode_complete" || event.name === "tutorial_exit_early") {
            const record = load();
            if (record.tutorialEnded) return;
            record.tutorialEnded = true;
            save(record);
        } else if (event.name === "match_ended_client") {
            if (event.props && event.props.mode === "tutorial") return;
            const record = load();
            if (record.thirdAsked) return;
            record.matches = (record.matches || 0) + 1;
            save(record);
        }
    }

    function openPrompt(kind: Prompt) {
        prompt = kind;
        const record = load();
        if (kind === "tutorial") record.tutorialAsked = true;
        else record.thirdAsked = true;
        save(record);
        MenuSfx.modalOpen();
        deps.sync();
    }

    function closePrompt() {
        prompt = null;
        deps.sync();
    }

    function accept() {
        const kind = prompt;
        closePrompt();
        loginStarted = true;
        if (isJest() && typeof window.SOW_jestLogin === "function") {
            void Promise.resolve()
                .then(() => window.SOW_jestLogin!(kind === "third" ? "third_match" : "tutorial_end"))
                .then((registered) => {
                    if (registered || kind !== "tutorial") return;
                    loginStarted = false;
                    startTour("account", accountStops());
                })
                .catch(() => {
                    if (kind === "tutorial") {
                        loginStarted = false;
                        startTour("account", accountStops());
                    }
                });
        } else {
            deps.openSignIn();
        }
    }

    function decline() {
        const kind = prompt;
        MenuSfx.modalClose();
        closePrompt();
        if (kind === "tutorial") startTour("account", accountStops());
        // The third-match reminder is the last nudge. "Not now" simply closes it.
    }

    function accountStops(): Stop[] {
        return [
            {
                target: ".sow-menu__settings-signin",
                title: t("menu.save_progress_tour_account_title", "Log in anytime here"),
                hint: t("menu.save_progress_tour_account_hint", "Your progress stays on this account."),
            },
        ];
    }

    function startTour(kind: Tour, stops: Stop[]) {
        tour = { kind, stops, index: 0 };
        if (!menuUi.settingsOpen) deps.openSettings();
        window.requestAnimationFrame(renderCoach);
    }

    function nextStop() {
        if (!tour) return;
        tour.index += 1;
        if (tour.index >= tour.stops.length) endTour();
        else renderCoach();
    }

    function endTour() {
        tour = null;
        hideCoach();
    }

    // ── Coach bubble (Settings tour) and toast ──
    function ensureCoach(): HTMLElement {
        if (coach && coach.isConnected) return coach;
        coach = document.createElement("aside");
        coach.className = "sow-save-coach";
        coach.setAttribute("role", "status");
        coach.hidden = true;
        ring = document.createElement("div");
        ring.className = "sow-save-coach__ring";
        ring.setAttribute("aria-hidden", "true");
        ring.hidden = true;
        document.body.append(ring, coach);
        return coach;
    }

    function renderCoach() {
        if (!tour) return;
        const stop = tour.stops[tour.index];
        const el = ensureCoach();
        const last = tour.index === tour.stops.length - 1;
        el.dataset.mode = "tour";
        el.innerHTML =
            "<strong class='sow-save-coach__title'>" +
            esc(stop.title) +
            "</strong><p class='sow-save-coach__hint'>" +
            esc(stop.hint) +
            "</p><div class='sow-save-coach__foot'>" +
            (tour.stops.length > 1
                ? "<span class='sow-save-coach__count'>" + (tour.index + 1) + " / " + tour.stops.length + "</span>"
                : "") +
            "<button type='button' class='sow-menu__primary sow-save-coach__next' data-save-progress='next'>" +
            esc(last ? t("menu.save_progress_got_it", "Got it") : t("menu.save_progress_next", "Next")) +
            "</button></div>";
        // follow() shows it once the control is on screen.
        el.hidden = true;
        if (!frame) frame = window.requestAnimationFrame(follow);
    }

    // Re-place every frame: Settings scrolls and re-renders, and the layout
    // changes between portrait, compact landscape and full landscape.
    function follow() {
        frame = 0;
        if (!tour || !coach || !ring) return;
        const stop = tour.stops[tour.index];
        const target = document.querySelector<HTMLElement>(stop.target);
        if (target && target.getClientRects().length) {
            if (coach.hidden) target.scrollIntoView({ block: "center", inline: "nearest" });
            coach.hidden = false;
            place(target.getBoundingClientRect(), coach, ring);
        } else {
            // Settings can redraw without the control for a moment: wait for it.
            // Once the player is logged in it is gone for good.
            if (guestState() === false) {
                endTour();
                return;
            }
            coach.hidden = true;
            ring.hidden = true;
        }
        frame = window.requestAnimationFrame(follow);
    }

    function place(rect: DOMRect, el: HTMLElement, outline: HTMLElement) {
        const vw = window.innerWidth;
        const vh = window.innerHeight;
        const margin = 12;
        const gap = 12;
        const pad = 6;
        outline.style.left = Math.round(rect.left - pad) + "px";
        outline.style.top = Math.round(rect.top - pad) + "px";
        outline.style.width = Math.round(rect.width + pad * 2) + "px";
        outline.style.height = Math.round(rect.height + pad * 2) + "px";
        outline.hidden = false;
        const w = el.offsetWidth;
        const h = el.offsetHeight;
        const clamp = (value: number, size: number, limit: number) =>
            Math.min(Math.max(value, margin), Math.max(margin, limit - margin - size));
        // Slide along the control's edge to stay on screen, so a control near a
        // corner still gets a side where the bubble does not cover it.
        const centerX = clamp(rect.left + rect.width / 2 - w / 2, w, vw);
        const centerY = clamp(rect.top + rect.height / 2 - h / 2, h, vh);
        const below = { left: centerX, top: rect.bottom + pad + gap };
        const above = { left: centerX, top: rect.top - pad - gap - h };
        const right = { left: rect.right + pad + gap, top: centerY };
        const left = { left: rect.left - pad - gap - w, top: centerY };
        // Portrait stacks the bubble above or below; landscape keeps it beside
        // the control so it does not cover the rows the player is reading.
        const order = vh > vw ? [below, above, right, left] : [right, left, below, above];
        const fits = (p: { left: number; top: number }) =>
            p.left >= margin && p.top >= margin && p.left + w <= vw - margin && p.top + h <= vh - margin;
        const pick = order.find(fits) || order[0];
        el.style.left = Math.round(clamp(pick.left, w, vw)) + "px";
        el.style.top = Math.round(clamp(pick.top, h, vh)) + "px";
    }

    function hideCoach() {
        if (frame) window.cancelAnimationFrame(frame);
        frame = 0;
        if (coach) coach.hidden = true;
        if (ring) ring.hidden = true;
    }

    function showToast(text: string) {
        if (tour) endTour();
        const el = ensureCoach();
        el.dataset.mode = "toast";
        el.innerHTML = "<strong class='sow-save-coach__title'>" + esc(text) + "</strong>";
        el.style.left = "";
        el.style.top = "";
        el.hidden = false;
        if (ring) ring.hidden = true;
        window.clearTimeout(toastTimer);
        toastTimer = window.setTimeout(function () {
            if (coach && coach.dataset.mode === "toast") coach.hidden = true;
        }, 2800);
    }

    // ── Card ──
    function render(): string {
        if (!prompt) return "";
        const jest = isJest();
        const third = prompt === "third";
        const title = third
            ? t("menu.save_progress_last_title", "Don't lose your progress")
            : t("menu.save_progress_title", "Save your progress");
        const body = jest
            ? t("menu.save_progress_body_jest", "Log in with Jest to keep your heroes, gems and campaign.")
            : t("menu.save_progress_body", "Log in to keep your heroes, gems and campaign.");
        // A login can land on an account that already plays; that account's game is
        // the one kept. A new account just keeps this guest's game.
        const note =
            "<p class='sow-save-progress__note'>" +
            esc(
                t(
                    "menu.save_progress_existing_note",
                    "If your account already has a game, that game is kept and this guest progress is replaced.",
                ),
            ) +
            "</p>";
        const last = third
            ? "<p class='sow-save-progress__note'>" +
              esc(t("menu.save_progress_last_note", "We won't ask again. You can log in from Settings.")) +
              "</p>"
            : "";
        return (
            "<div class='sow-menu__overlay sow-save-progress' data-menu-overlay='save-progress'>" +
            "<section class='sow-menu__modal sow-save-progress__card' role='dialog' aria-modal='true' aria-labelledby='sow-save-progress-title'>" +
            "<span class='sow-save-progress__badge' aria-hidden='true'><svg viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'><path d='M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z'/><path d='M17 21v-8H7v8'/><path d='M7 3v5h8'/></svg></span>" +
            "<h2 id='sow-save-progress-title'>" +
            esc(title) +
            "</h2><p class='sow-save-progress__body'>" +
            esc(body) +
            "</p>" +
            note +
            last +
            "<div class='sow-save-progress__actions'>" +
            "<button type='button' class='sow-menu__secondary' data-save-progress='decline'>" +
            esc(t("menu.save_progress_not_now", "Not now")) +
            "</button><button type='button' class='sow-menu__primary' data-save-progress='accept'>" +
            esc(jest ? t("menu.save_progress_login_jest", "Log in with Jest") : t("menu.sign_in", "Log in")) +
            "</button></div></section></div>"
        );
    }

    document.addEventListener("click", function (event) {
        const target = event.target instanceof Element ? event.target : null;
        const action = target && target.closest<HTMLElement>("[data-save-progress]");
        if (action) {
            event.preventDefault();
            const value = action.dataset.saveProgress;
            if (value === "accept") accept();
            else if (value === "decline") decline();
            else if (value === "next") nextStop();
            return;
        }
        // Tapping the highlighted login button ends the tour (the login opens).
        if (tour && target && target.closest(".sow-menu__settings-signin")) {
            loginStarted = true;
            endTour();
        }
    });

    window.addEventListener("resize", function () {
        if (tour) renderCoach();
    });

    return {
        update,
        note,
        render,
        /** Menu guides wait while the card or the tour is on screen. */
        holdsGuides: function () {
            return prompt !== null || tour !== null;
        },
    };
}
