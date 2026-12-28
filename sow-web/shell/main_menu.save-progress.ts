// Jest guests are asked once when the tutorial ends, then once after three
// later matches. Declining the first prompt or closing Jest's login dialog
// shows where Settings opens, then its login control. The three-match reminder is the last prompt.
// Registered players are never asked. Runs in the menu guide phase, after the
// match return sequence, and holds other menu guides while it is on screen.

import { MenuSfx } from "./audio/index.ts";
import { avatarBackgroundCss } from "./avatar-presentation.ts";
import { avatarImage, esc, menuUi, portalOffersSignIn, root } from "./main_menu.core.ts";
import { hideMenuCue, revealMenuTarget, showMenuCue } from "./main_menu.guide-view.ts";

type Prompt = "tutorial" | "third";
type Tour = "open" | "account" | "close";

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
    sync: () => void;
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
    let tour: Tour | null = null;
    let loginStarted = false;
    let wasGuest: boolean | null = null;
    let coach: HTMLElement | null = null;
    let highlighted: HTMLElement | null = null;
    let jestLogin: "pending" | "show-settings" | null = null;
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
            if (guest === false || (tour !== "open" && !menuUi.settingsOpen)) endTour();
            return;
        }
        if (prompt) {
            if (guest === false) closePrompt();
            return;
        }
        if (guest === null || jestLogin === "pending" || !deps.canPresent()) return;
        if (jestLogin === "show-settings") {
            jestLogin = null;
            if (guest) {
                startTour();
                return;
            }
        }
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
            if (event.props?.mode === "tutorial" || event.props?.mode === "campaign") return;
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
        root.querySelector<HTMLButtonElement>("[data-save-progress='accept']")?.focus({ preventScroll: true });
    }

    function closePrompt() {
        prompt = null;
        deps.sync();
    }

    async function accept() {
        const kind = prompt;
        if (!kind) return;
        loginStarted = true;
        if (!isJest()) {
            prompt = null;
            deps.openSignIn();
            return;
        }

        // Keep the other menu guides behind the platform dialog until it resolves.
        jestLogin = "pending";
        closePrompt();
        let registered = false;
        try {
            registered = Boolean(await window.SOW_jestLogin?.(kind === "third" ? "third_match" : "tutorial_end"));
        } catch {
            // A dismissed or unavailable dialog leaves the player a guest.
        }
        // Some portals restore visibility after the popup promise resolves.
        jestLogin = !registered && kind === "tutorial" ? "show-settings" : null;
        if (!registered) loginStarted = false;
        deps.sync();
    }

    function decline() {
        if (!prompt) return;
        MenuSfx.modalClose();
        if (prompt === "tutorial") {
            prompt = null;
            startTour();
        } else {
            closePrompt();
        }
    }

    function startTour() {
        tour = "open";
        deps.sync();
        if (!frame) frame = window.requestAnimationFrame(follow);
    }

    function showAccount() {
        tour = "account";
        const el = ensureCoach();
        el.dataset.mode = "tour";
        el.setAttribute("role", "region");
        el.setAttribute("aria-labelledby", "sow-save-coach-title");
        el.innerHTML =
            "<strong class='sow-save-coach__title' id='sow-save-coach-title'>" +
            esc(t("menu.save_progress_tour_account_title", "Log in anytime here")) +
            "</strong><div class='sow-save-coach__foot'>" +
            "<button type='button' class='sow-menu__primary sow-save-coach__next'>" +
            esc(t("menu.save_progress_got_it", "Got it")) + "</button></div>";
        el.querySelector("button")!.onclick = () => {
            tour = "close";
            el.hidden = true;
            root.querySelector<HTMLButtonElement>(".sow-menu__settings-close")?.focus({ preventScroll: true });
        };
        el.hidden = true;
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
        coach.hidden = true;
        root.appendChild(coach);
        return coach;
    }

    // Follow the Settings button, then the scrolling account row and the fixed Settings header.
    function follow() {
        frame = 0;
        if (tour === "open" && menuUi.settingsOpen) showAccount();
        if (!tour) return;
        if (root.hidden || (tour !== "open" && !menuUi.settingsOpen)) {
            endTour();
            return;
        }
        if (tour === "open") {
            const button = deps.canPresent() ? root.querySelector<HTMLElement>(".sow-menu__topbar-settings") : null;
            if (!button?.getClientRects().length) hideMenuCue("settings");
            else if (revealMenuTarget("settings", "settings_open", button))
                showMenuCue("settings", "settings_open", button,
                    t("menu.save_progress_tour_settings", "Open Settings here."), "pointing");
            frame = window.requestAnimationFrame(follow);
            return;
        }
        if (!coach) return;
        const closing = tour === "close";
        const selector = closing ? ".sow-menu__settings-close" : ".sow-menu__settings-signin";
        const target = root.querySelector<HTMLElement>(selector);
        if (!target?.getClientRects().length) {
            coach.hidden = true;
            hideMenuCue("settings");
            if (guestState() === false) return endTour();
        } else if (!revealMenuTarget("settings", closing ? "settings_close" : "settings_account", target)) {
            coach.hidden = true;
        } else if (closing) {
            showMenuCue("settings", "settings_close", target, t("hud.close_settings", "Close settings"), "pointing");
        } else {
            const entering = highlighted !== target || coach.hidden;
            if (entering) {
                highlighted = target;
                root.appendChild(coach);
                coach.hidden = false;
            }
            const rect = target.getBoundingClientRect();
            place(rect, coach);
            const next = coach.querySelector("button")!;
            showMenuCue("settings", "settings_account", next, "", "presenting", { focus: target, panel: coach });
            if (entering) next.focus({ preventScroll: true });
        }
        frame = window.requestAnimationFrame(follow);
    }

    function place(rect: DOMRect, el: HTMLElement) {
        const vw = window.innerWidth;
        const vh = window.innerHeight;
        const margin = 12;
        const gap = 18;
        const w = el.offsetWidth;
        const h = el.offsetHeight;
        const clamp = (value: number, size: number, limit: number) =>
            Math.min(Math.max(value, margin), Math.max(margin, limit - margin - size));
        // Slide along the control's edge to stay on screen, so a control near a
        // corner still gets a side where the bubble does not cover it.
        const centerX = clamp(rect.left + rect.width / 2 - w / 2, w, vw);
        const centerY = clamp(rect.top + rect.height / 2 - h / 2, h, vh);
        const below = { left: centerX, top: rect.bottom + gap };
        const above = { left: centerX, top: rect.top - gap - h };
        const right = { left: rect.right + gap, top: centerY };
        const left = { left: rect.left - gap - w, top: centerY };
        // Portrait stacks the bubble above or below; landscape keeps it beside
        // the control so it does not cover the rows the player is reading.
        const order = vh > vw ? [below, above, right, left] : [right, left, below, above];
        const fits = (p: { left: number; top: number }) =>
            p.left >= margin && p.top >= margin && p.left + w <= vw - margin && p.top + h <= vh - margin;
        const pick = order.find(fits) || (rect.top > vh - rect.bottom ? above : below);
        const x = Math.round(clamp(pick.left, w, vw));
        const y = Math.round(clamp(pick.top, h, vh));
        const vertical = pick === above || pick === below;
        const arrow = vertical ? rect.left + rect.width / 2 - x : rect.top + rect.height / 2 - y;
        const side = pick === above ? "bottom" : pick === below ? "top" : pick === left ? "right" : "left";
        if (el.dataset.arrow !== side) el.dataset.arrow = side;
        const offset = Math.round(arrow) + "px";
        if (el.style.getPropertyValue("--arrow-at") !== offset) el.style.setProperty("--arrow-at", offset);
        if (el.style.left !== x + "px") el.style.left = x + "px";
        if (el.style.top !== y + "px") el.style.top = y + "px";
    }

    function hideCoach() {
        if (frame) window.cancelAnimationFrame(frame);
        frame = 0;
        if (coach) coach.hidden = true;
        highlighted = null;
        hideMenuCue("settings");
    }

    function showToast(text: string) {
        if (tour) endTour();
        const el = ensureCoach();
        root.appendChild(el);
        el.dataset.mode = "toast";
        el.setAttribute("role", "status");
        el.removeAttribute("aria-labelledby");
        el.innerHTML = "<strong class='sow-save-coach__title'>" + esc(text) + "</strong>";
        el.style.left = "";
        el.style.top = "";
        el.hidden = false;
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
        const body = t("menu.save_progress_body", "Sign in to keep your heroes and gems.");
        const signIn = jest ? t("menu.save_progress_login_jest", "Log in with Jest") : t("menu.sign_in", "Log in");
        // Reuse the home portrait, including atlas placement and the random hero.
        const wing = `<svg viewBox="0 0 76 44" fill="currentColor">
            <path d="M76 7C51 11 21 9 0 1Q9 15 22 16L76 19Z"/>
            <path opacity=".78" d="M76 21 18 18Q26 29 40 29L76 31Z"/>
            <path opacity=".56" d="M76 33 36 31Q45 42 65 42H76Z"/>
        </svg>`;
        return `<div class="sow-menu__overlay sow-save-progress" data-menu-overlay="save-progress">
            <section class="sow-menu__modal sow-save-progress__card" role="dialog" aria-modal="true"
                aria-labelledby="sow-save-progress-title" aria-describedby="sow-save-progress-body">
                <div class="sow-save-progress__crest" aria-hidden="true">
                    ${wing}<span style="${avatarBackgroundCss(avatarImage())}"></span>${wing}
                </div>
                <h2 id="sow-save-progress-title">${esc(title)}</h2>
                <p id="sow-save-progress-body">${esc(body)}</p>
                <div class="sow-save-progress__actions">
                    <button type="button" class="sow-menu__primary" data-save-progress="accept">${esc(signIn)}</button>
                    <button type="button" class="sow-menu__secondary" data-save-progress="decline">${esc(t("menu.save_progress_not_now", "Not now"))}</button>
                </div>
            </section>
        </div>`;
    }

    root.addEventListener("keydown", function (event) {
        if (!prompt || !(event.target instanceof Element) || !event.target.closest(".sow-save-progress")) return;
        if (event.key === "Escape") {
            event.preventDefault();
            event.stopImmediatePropagation();
            decline();
        } else if (event.key === "Tab") {
            event.preventDefault();
            const next = event.target.closest("[data-save-progress='accept']") ? "decline" : "accept";
            root.querySelector<HTMLButtonElement>(`[data-save-progress='${next}']`)?.focus();
        }
    }, true);

    document.addEventListener("click", function (event) {
        const target = event.target instanceof Element ? event.target : null;
        const action = target && target.closest<HTMLElement>("[data-save-progress]");
        if (action) {
            event.preventDefault();
            const value = action.dataset.saveProgress;
            if (value === "accept") void accept();
            else if (value === "decline") decline();
            return;
        }
        // Tapping the highlighted login button ends the tour (the login opens).
        if (tour && target && target.closest(".sow-menu__settings-signin")) {
            loginStarted = true;
            endTour();
        }
    });

    window.addEventListener("resize", function () {
        if (tour && coach) coach.hidden = true;
    });

    return {
        update,
        note,
        render,
        /** Menu guides wait while the card or the tour is on screen. */
        holdsGuides: function () {
            return prompt !== null || jestLogin !== null || tour !== null;
        },
    };
}
