import { renderHudIcon } from "./sow-icons.ts";
import { UI_TARGETS } from "./campaign/rules.ts";
import { hideMenuCue, revealMenuTarget, showMenuCue } from "./main_menu.guide-view.ts";
import type { TutorialAnchor } from "./campaign/tutorial-guides.ts";
import type {
    CampaignDefinition,
    CampaignMachineView,
    CampaignRecord,
    CampaignStep,
} from "./campaign/types.ts";

interface MenuGuideDependencies {
    root: HTMLElement;
    tr(key: string): string;
    asset(path: string): string;
    send(type: string, fields?: CampaignRecord): boolean;
    anchorFor?(step: CampaignStep | null, hud: CampaignRecord | null): TutorialAnchor | null;
    renderContext?(
        step: CampaignStep,
        hud: CampaignRecord | null,
        anchor: TutorialAnchor | null,
        machineView: CampaignMachineView,
    ): CampaignRecord;
}

interface MenuGuideController {
    readonly active: boolean;
    update(state: CampaignRecord, facts?: CampaignRecord): void;
    pause(): void;
}

interface GuideDescriptor {
    guideId: string;
    entryStep: string;
    endStep: string;
    targetKey: string;
    titleKey: string;
    hintKey: string;
    overrideTitle?: string;
    pose?: string;
    isBridge?: boolean;
}

interface PendingGuideSave {
    guide_id: string;
    completed_steps: string[];
    current_step: string | null;
    status: "active" | "completed" | "skipped";
    menu_tips_disabled?: boolean;
}

const POST_MATCH_ORDER = [
    "post_match_missions", "daily_ops_unlock", "public_entry", "custom_entry", "store_entry", "skins_entry",
];
const ALL_GUIDE_IDS = ["welcome", ...POST_MATCH_ORDER];

// Screens where each guided control is actually present. The render gate uses
// this per-target map instead of a blanket home-only check so the heroes and
// lobby-surface whispers can show on their own screen.
const GUIDE_TARGET_SCREENS: Record<string, string[]> = {
    menu_heroes: ["home"],
    menu_missions: ["home"],
    menu_lobby: ["home"],
    menu_store: ["home"],
    menu_create: ["browser", "create"],
    menu_skins: ["heroes"],
};

function escHtml(value: unknown): string {
    return String(value == null ? "" : value)
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;")
        .replace(/"/g, "&quot;")
        .replace(/'/g, "&#39;");
}

function normalizedSteps(value: unknown): string[] {
    if (!Array.isArray(value)) return [];
    const seen = new Set<string>();
    value.forEach(function (step) {
        const id = String(step || "").trim();
        if (id) seen.add(id);
    });
    return Array.from(seen).sort();
}

export function createMenuGuide(dependencies: MenuGuideDependencies): MenuGuideController {
    const { tr, asset, send } = dependencies;
    let definition: CampaignDefinition | null = null;
    let loading: Promise<CampaignDefinition | null> | null = null;
    let latestState: CampaignRecord | null = null;
    let latestFacts: CampaignRecord = {};
    let accountId: string | null = null;
    let localTerminal: Record<string, boolean> = Object.create(null);
    let pendingSaves: Record<string, PendingGuideSave> = Object.create(null);
    let retryTimer: ReturnType<typeof setTimeout> | null = null;
    let activeWhisper: (GuideDescriptor & { speech: string }) | null = null;
    let sessionSuppressed = false;
    let lastMatchesPlayed: number | null = null;
    let wasInMainMenu = false;
    let whisperHost: HTMLElement | null = null;
    let highlightedTarget: HTMLElement | null = null;
    let followFrame = 0;
    let heroPicked = false;
    let nameDone: HTMLButtonElement | null = null;
    let publicQueue: HTMLElement | null = null;
    let equipRequestedFrom: CampaignRecord | null = null;
    let guidedClaim: string | null = null;
    let lastRenderedKey = "";

    function resetAccountTracking(nextAccountId: string | null) {
        accountId = nextAccountId;
        heroPicked = false;
        equipRequestedFrom = null;
        guidedClaim = null;
        localTerminal = Object.create(null);
        pendingSaves = Object.create(null);
        activeWhisper = null;
        sessionSuppressed = false;
        lastMatchesPlayed = null;
        wasInMainMenu = false;
        lastRenderedKey = "";
        if (retryTimer !== null) {
            clearTimeout(retryTimer);
            retryTimer = null;
        }
    }

    function menuRoot(): HTMLElement | null {
        return document.getElementById("sow-menu");
    }

    function hideWhisper() {
        if (nameDone) nameDone.hidden = true;
        if (publicQueue) publicQueue.hidden = true;
        activeWhisper = null;
        highlightedTarget = null;
        sizeObserver?.disconnect();
        if (followFrame) cancelAnimationFrame(followFrame);
        followFrame = 0;
        hideMenuCue("menu");
        if (whisperHost) whisperHost.hidden = true;
    }

    function loadDefinition(): Promise<CampaignDefinition | null> {
        if (definition) return Promise.resolve(definition);
        if (loading) return loading;
        loading = fetch(asset("guides/menu.triggers.json"), { cache: "no-store" })
            .then(function (response) {
                if (!response.ok) throw new Error("Menu guides are unavailable.");
                return response.json();
            })
            .then(function (parsed) {
                if (window.SOWCampaign && typeof window.SOWCampaign.validateMenuGuides === "function") {
                    const report = window.SOWCampaign.validateMenuGuides(parsed);
                    if (report && Array.isArray(report.errors) && report.errors.length) {
                        throw new Error(report.errors[0].message);
                    }
                }
                definition = parsed as CampaignDefinition;
                if (latestState) renderState();
                return definition;
            })
            .catch(function () {
                loading = null;
                return null;
            });
        return loading;
    }

    function descriptorFor(guideId: string): GuideDescriptor | null {
        if (!definition) return null;
        const guides = (definition.menu_guides || {}) as CampaignRecord;
        const meta = guides[guideId] as CampaignRecord | undefined;
        const entryStep = meta && typeof meta.entry === "string" ? meta.entry : "";
        const stepIds = meta && Array.isArray(meta.step_ids) ? (meta.step_ids as string[]) : [];
        const endStep = stepIds.length ? String(stepIds[stepIds.length - 1] || "") : "";
        const steps = Array.isArray(definition.steps) ? (definition.steps as CampaignStep[]) : [];
        const step = steps.find(function (candidate) {
            return candidate && candidate.id === entryStep;
        });
        if (!entryStep || !step) return null;
        const guideObj = (step.guide || {}) as CampaignRecord;
        const triggerObj = (step.trigger || {}) as CampaignRecord;
        const targetKey = String(guideObj.target || triggerObj.action || "");
        return {
            guideId,
            entryStep,
            endStep: endStep || entryStep,
            targetKey,
            titleKey: String(step.title_key || ""),
            hintKey: String(step.hint_key || ""),
        };
    }

    function whisperText(key: string): string {
        if (!key) return "";
        const strings = (definition && definition.strings) as Record<string, Record<string, string>> | undefined;
        if (strings) {
            const rawLocale =
                typeof window.SOW_getLocale === "function"
                    ? String(window.SOW_getLocale() || "en")
                    : "en";
            const lower = rawLocale.toLowerCase().replace(/_/g, "-");
            const base = lower.split("-")[0];
            const candidate =
                (strings[lower] && strings[lower][key]) ||
                (strings[base] && strings[base][key]) ||
                (strings.en && strings.en[key]);
            if (typeof candidate === "string" && candidate.trim()) {
                return candidate;
            }
        }
        const translated = tr(key);
        return translated && translated !== key ? translated : "";
    }

    function flushPendingSaves() {
        const keys = Object.keys(pendingSaves);
        if (!keys.length) return;
        for (const guideId of keys) {
            const payload = pendingSaves[guideId];
            if (!payload) continue;
            if (send("save_menu_guide_progress", { ...payload })) {
                delete pendingSaves[guideId];
            }
        }
        if (Object.keys(pendingSaves).length && retryTimer === null) {
            retryTimer = setTimeout(function () {
                retryTimer = null;
                flushPendingSaves();
            }, 800);
        }
    }

    function ownedSkins(state: CampaignRecord): CampaignRecord[] {
        const store = state.store as CampaignRecord | undefined;
        const skins = store && Array.isArray(store.skins) ? (store.skins as CampaignRecord[]) : [];
        return skins.filter((skin) => Boolean(skin?.owned));
    }

    function ownsMoonRabbit(state: CampaignRecord): boolean {
        return ownedSkins(state).some((skin) => skin?.id === "moon_rabbit");
    }

    function equippedSkin(state: CampaignRecord): string | null {
        return typeof state.selected_skin === "string" && state.selected_skin
            ? state.selected_skin
            : null;
    }

    function moonRabbitTitle(): string {
        const label = tr("store.skin_moon_rabbit");
        return label && label !== "store.skin_moon_rabbit" ? label : "";
    }

    function isEnrolledOnServer(state: CampaignRecord | null, guideId: string): boolean {
        if (!state || !state.profile_ready) return false;
        const guides = state.menu_guides as Record<string, CampaignRecord> | undefined;
        return Boolean(guides && Object.prototype.hasOwnProperty.call(guides, guideId));
    }

    function sendGuideSave(payload: PendingGuideSave) {
        const isGlobalToggle =
            payload.guide_id === "hide_all" ||
            (payload.guide_id === "settings" && payload.menu_tips_disabled !== undefined);
        if (!isGlobalToggle && !isEnrolledOnServer(latestState, payload.guide_id)) {
            if (payload.status === "completed" || payload.status === "skipped") {
                localTerminal[payload.guide_id] = true;
            }
            return;
        }
        pendingSaves[payload.guide_id] = payload;
        if (payload.status === "completed" || payload.status === "skipped") {
            localTerminal[payload.guide_id] = true;
        }
        if (latestState && payload.menu_tips_disabled !== undefined) {
            latestState.menu_tips_disabled = payload.menu_tips_disabled;
        }
        flushPendingSaves();
    }

    function completeGuide(desc: GuideDescriptor) {
        if (desc.isBridge) {
            hideWhisper();
            return;
        }
        const steps = [desc.entryStep, desc.endStep].filter(function (value, idx, arr) {
            return Boolean(value) && arr.indexOf(value) === idx;
        });
        sendGuideSave({
            guide_id: desc.guideId,
            completed_steps: steps,
            current_step: null,
            status: "completed",
        });
        if (activeWhisper?.guideId === desc.guideId) hideWhisper();
    }

    function dismissGuide(desc: GuideDescriptor, disableAll: boolean) {
        if (disableAll) {
            sendGuideSave({
                guide_id: "hide_all",
                completed_steps: [],
                current_step: null,
                status: "skipped",
                menu_tips_disabled: true,
            });
        } else {
            sendGuideSave({
                guide_id: desc.guideId,
                completed_steps: [],
                current_step: desc.entryStep,
                status: "skipped",
            });
        }
        sessionSuppressed = true;
        hideWhisper();
        if (disableAll) {
            const tipsInput = document.querySelector<HTMLInputElement>("[data-setting='menu_tips']");
            if (tipsInput) tipsInput.checked = false;
        }
    }

    function isGuideTerminal(state: CampaignRecord, desc: GuideDescriptor): boolean {
        if (localTerminal[desc.guideId]) return true;
        if (!state.profile_ready) return true;
        const guides = (state.menu_guides || {}) as Record<string, CampaignRecord>;
        const saved = guides[desc.guideId];
        if (!saved) return true;
        const status = String(saved.status || "").toLowerCase();
        if (status === "completed" || status === "skipped") return true;
        const completed = normalizedSteps(saved.completed_steps);
        return completed.includes(desc.entryStep) || completed.includes(desc.endStep);
    }

    function maybeAutoCompleteObservedOutcomes(state: CampaignRecord, facts: CampaignRecord) {
        const screen = String(facts.screen || "");
        const missionsOpen = Boolean(facts.missionsOpen);

        const storeOpen = Boolean(facts.storeOpen);
        for (const guideId of ALL_GUIDE_IDS) {
            const desc = descriptorFor(guideId);
            if (!desc || isGuideTerminal(state, desc)) continue;
            if (desc.targetKey === "menu_heroes" && screen === "heroes") {
                completeGuide(desc);
            } else if (desc.targetKey === "menu_missions" && missionsOpen &&
                (desc.guideId !== "daily_ops_unlock" || facts.missionsTab === "daily")) {
                completeGuide(desc);
            } else if (desc.targetKey === "menu_lobby" && Number(facts.matchesPlayed) > 0) {
                completeGuide(desc);
            } else if (desc.targetKey === "menu_create" && Number(facts.matchesPlayed) >= 2 &&
                (screen === "create" || (state.menu_return?.source === "multiplayer" && Number(facts.matchesPlayed) === 2))) {
                completeGuide(desc);
            } else if (desc.targetKey === "menu_store" && (screen === "store" || storeOpen)) {
                completeGuide(desc);
            } else if (desc.targetKey === "menu_skins" && equippedSkin(state) === "moon_rabbit") {
                if (equipRequestedFrom) sessionSuppressed = true;
                equipRequestedFrom = null;
                completeGuide(desc);
            }
        }
    }

    function pickEligibleGuide(
        state: CampaignRecord,
        matchesPlayed: number,
        screen: string,
    ): GuideDescriptor | null {
        const missions: CampaignRecord[] = Array.isArray(state.missions) ? state.missions : [];
        const pending = (id: string) => {
            const desc = descriptorFor(id);
            return desc && !isGuideTerminal(state, desc) ? desc : null;
        };
        const intro = missions.find(m => m.id === "onboarding_1_tutorial");
        const rabbit = missions.find(m => m.id === "onboarding_0_moon_rabbit");
        const claim = [intro, rabbit].find(m => m?.completed && !m.claimed && !m.locked);
        const skins = pending("skins_entry");
        const publicGame = pending("public_entry") || skins;
        const route = claim && claim === rabbit ? skins : pending("post_match_missions") || publicGame;
        const bridge = (desc: GuideDescriptor, targetKey: string, title: string, pose = "presenting") =>
            ({ ...desc, targetKey, overrideTitle: title, pose, isBridge: true });

        // Match participation is recorded before verified mission progress. Use
        // participation to choose the next lesson, and the mission to award the skin.
        const onTrack = skins && rabbit && !rabbit.locked && !rabbit.claimed;
        if (screen === "queue") {
            return onTrack && matchesPlayed === 1 && latestFacts.canStartRoom
                ? bridge(skins, "menu_start_room", tr("lobbies.start_game"), "pointing")
                : null;
        }

        // Only the active onboarding mission counts games. Claim directly from
        // Home when possible so the first public game counts for Moon Rabbit.
        if (latestFacts.missionsOpen && guidedClaim) {
            const earned = missions.find(m => m.id === guidedClaim);
            const guide = guidedClaim === rabbit?.id ? skins : publicGame;
            if (earned?.claimed && guide) return bridge(guide, "menu_close_missions", tr("menu.close"), "pointing");
        } else if (!latestFacts.missionsOpen) guidedClaim = null;
        if (claim && route && (screen === "home" || latestFacts.missionsOpen)) {
            if (state.store_busy) return null;
            guidedClaim = claim.id;
            const key = claim === rabbit ? "menu_claim_rabbit" : "menu_claim_intro";
            if (latestFacts.missionsOpen && latestFacts.missionsTab !== "onboarding") {
                return bridge(route, "menu_onboarding_tab", tr("missions.tab_onboarding"));
            }
            const title = tr(claim.title_key);
            if (!latestFacts.missionsOpen && !visibleTarget(key)) return bridge(route, "menu_missions", title);
            return bridge(route, key, tr("missions.claim") + " · " + title, "celebrate");
        }
        // Don't send a player into a fourth game while the third is being
        // verified. They can pick their next hero and check the pass meanwhile.
        const verifying = onTrack && matchesPlayed === 3 && !rabbit.completed &&
            state.reward_receipts?.some((r: CampaignRecord) => r.verification_status === "pending");
        if (latestFacts.missionsOpen) {
            if (verifying) return latestFacts.missionsTab === "onboarding" ? null
                : bridge(skins, "menu_onboarding_tab", tr("missions.tab_onboarding"));
            return onTrack && matchesPlayed < 3 ? bridge(skins, "menu_close_missions", tr("menu.close"), "pointing") : null;
        }
        const rabbitOwned = ownsMoonRabbit(state);
        if (matchesPlayed < 3 || (onTrack && !rabbitOwned && matchesPlayed === 3 && !verifying && !claim)) {
            if (!publicGame || latestFacts.skinPickerOpen) return null;
            const next = (key: string, label: string, pose = "presenting") =>
                bridge(publicGame, key, tr(label), pose);
            if (matchesPlayed === 1) {
                const identity = window.SOW_PLATFORM_IDENTITY;
                const jestName = identity?.provider === "jest" && identity.registered && identity.username?.trim();
                if (!jestName && (state.generated_player_name || state.name_save_pending)) {
                    if (screen !== "home") return next("menu_home", "menu.battle");
                    return bridge(publicGame, "menu_display_name", whisperText("menu.guide.welcome_name.title"), "thinking");
                }
                if (screen === "home") return next("menu_browser", "lobbies.custom_game");
                if (screen === "browser") return next("menu_create", "menu.create_game", "pointing");
                if (screen === "create") {
                    if (latestFacts.createOffline) return next("menu_online", "lobbies.online_lobby");
                    if (latestFacts.createPrivate) return next("menu_public_room", "lobbies.public");
                    return next("menu_create_room", "lobbies.create_lobby", "scheming");
                }
            }
            if (screen !== "home") return next("menu_home", "menu.battle");
            if (matchesPlayed === 2) {
                if (latestFacts.rankedPickerOpen) return next("menu_ranked_ffa", "lobbies.ranked_ffa", "pointing");
                if (latestFacts.rankedQueue !== "RankedFFA") return next("menu_ranked_picker", "profile.ranked_modes");
                return next("menu_ranked_play", "lobbies.ranked_ffa", "scheming");
            }
            // A replacement card may have arrived under the queue fallback.
            if (publicQueue && !publicQueue.hidden && document.querySelector(UI_TARGETS.menu_lobby)) {
                publicQueue.hidden = true;
            }
            const key = visibleTarget("menu_lobby") ? "menu_lobby" : "menu_public_queue";
            return bridge(publicGame, key, whisperText("menu.guide.public_match.title"));
        }

        if (skins && (rabbitOwned || verifying || (claim && claim === rabbit)) && equippedSkin(state) !== "moon_rabbit") {
            if (latestFacts.skinPickerOpen && rabbitOwned) {
                return bridge(skins, "menu_equip_rabbit", tr("store.equip") + " · " + moonRabbitTitle(), "celebrate");
            }
            if (screen === "home") {
                if (verifying && heroPicked) return bridge(skins, "menu_missions", tr(rabbit.title_key));
                return bridge(skins, "menu_heroes", tr("menu.heroes"));
            }
            if (screen === "heroes") {
                if (!heroPicked && visibleTarget("menu_available_hero")) {
                    return bridge(skins, "menu_available_hero", whisperText("menu.guide.welcome_heroes.title"), "thinking");
                }
                if (!rabbitOwned) return bridge(skins, "menu_home", tr("menu.battle"));
                return bridge(skins, "menu_skins", whisperText(skins.titleKey), "pointing");
            }
        }
        if (latestFacts.skinPickerOpen) return null;
        for (const id of POST_MATCH_ORDER) {
            if (id === "skins_entry") continue;
            const desc = pending(id);
            if (desc && GUIDE_TARGET_SCREENS[desc.targetKey]?.includes(screen)) return desc;
        }
        return null;
    }

    function ensureWhisperHost(menuEl: HTMLElement): HTMLElement {
        if (whisperHost && whisperHost.parentElement === menuEl) return whisperHost;
        const existing = menuEl.querySelector<HTMLElement>(".sow-menu-whisper");
        if (existing) {
            whisperHost = existing;
            return existing;
        }
        const el = document.createElement("aside");
        el.className = "sow-menu-whisper";
        el.setAttribute("aria-live", "polite");
        el.hidden = true;
        menuEl.appendChild(el);
        whisperHost = el;
        return el;
    }

    function usableTarget(el: HTMLElement, key: string): boolean {
        if (!el.getClientRects().length || el.matches(":disabled, [aria-disabled=true]")) return false;
        if (el.closest(".is-closing, .sow-screen-panel--leaving, [inert]")) return false;
        if (Boolean(el.closest("[data-menu-overlay='missions']")) !== Boolean(latestFacts.missionsOpen)) return false;
        return key !== "menu_lobby" || !el.querySelector(".sow-menu__lobby-lock");
    }

    function visibleTarget(key: string): HTMLElement | null {
        const selector = UI_TARGETS[key];
        if (!selector) return null;
        for (const el of document.querySelectorAll<HTMLElement>(selector)) {
            if (usableTarget(el, key)) return el;
        }
        return null;
    }

    // Keep the native name input and its change/Enter save path. The hand
    // moves to Done only once there is something to submit.
    function guideName(input: HTMLInputElement, speech: string) {
        const changed = input.value.trim() && input.value.trim() !== latestState?.player_name;
        if (!changed || document.activeElement !== input) {
            if (nameDone) nameDone.hidden = true;
            showMenuCue("menu", "menu_display_name", input, speech, "thinking");
            return;
        }
        if (!nameDone) {
            nameDone = document.createElement("button");
            nameDone.type = "button";
            nameDone.className = "sow-menu__primary sow-guide-name-done";
            nameDone.onpointerdown = e => e.preventDefault();
            nameDone.onclick = () => {
                if (highlightedTarget instanceof HTMLInputElement) highlightedTarget.blur();
            };
        }
        if (!nameDone.isConnected) menuRoot()?.appendChild(nameDone);
        const rect = input.getBoundingClientRect();
        nameDone.textContent = tr("menu.done");
        nameDone.hidden = false;
        nameDone.style.left = Math.max(8, Math.min(rect.left, window.innerWidth - nameDone.offsetWidth - 8)) + "px";
        const viewport = window.visualViewport;
        const top = (viewport?.offsetTop ?? 0) + 8;
        const bottom = top + (viewport?.height ?? window.innerHeight) - 16 - nameDone.offsetHeight;
        const y = rect.bottom + 16 <= bottom ? rect.bottom + 16 : rect.top - nameDone.offsetHeight - 16;
        nameDone.style.top = Math.max(top, Math.min(y, bottom)) + "px";
        showMenuCue("menu", "menu_name_done", nameDone, whisperText("menu.guide.welcome_name.hint"),
            "pointing", input, nameDone);
    }

    function followAction() {
        followFrame = 0;
        const guide = activeWhisper;
        const control = highlightedTarget;
        if (!guide || !control) return;
        if (!control.isConnected || !control.matches(UI_TARGETS[guide.targetKey]) ||
            !usableTarget(control, guide.targetKey)) {
            renderState();
            return;
        }
        if (!revealMenuTarget("menu", guide.targetKey, control, scheduleFollow)) {
            if (nameDone) nameDone.hidden = true;
            return;
        }
        if (guide.targetKey === "menu_display_name" && control instanceof HTMLInputElement) {
            guideName(control, guide.speech);
        } else {
            showMenuCue("menu", guide.targetKey, control, guide.speech, guide.pose || "presenting");
        }
        if (whisperHost && !whisperHost.hidden) {
            const rect = control.getBoundingClientRect();
            whisperHost.classList.toggle("is-left", rect.right > window.innerWidth / 2 && rect.top < 80);
        }
        if (control.closest(".sow-screen-panel--entering, .is-entering, .is-opening")) scheduleFollow();
    }

    // The campaign view animates the hand itself. Measure a stationary menu
    // only when its layout changes, including scroll inside a nested picker.
    function scheduleFollow() {
        if (activeWhisper && !followFrame) followFrame = requestAnimationFrame(followAction);
    }
    menuRoot()?.addEventListener("scroll", scheduleFollow, true);
    for (const type of ["input", "focusin", "focusout"]) {
        menuRoot()?.addEventListener(type, event => {
            if (activeWhisper?.targetKey !== "menu_display_name" || event.target !== highlightedTarget) return;
            if (type === "focusin" && highlightedTarget instanceof HTMLInputElement &&
                highlightedTarget.value === latestState?.player_name) highlightedTarget.select();
            scheduleFollow();
        });
    }
    window.addEventListener("resize", scheduleFollow);
    window.visualViewport?.addEventListener("resize", scheduleFollow);
    window.visualViewport?.addEventListener("scroll", scheduleFollow);
    const sizeObserver = typeof ResizeObserver === "function" ? new ResizeObserver(scheduleFollow) : null;

    function renderState() {
        const state = latestState;
        const facts = latestFacts;
        if (
            !state ||
            state.phase !== "MainMenu" ||
            state.first_run_onboarding_enabled === false ||
            Boolean(state.menu_tips_disabled)
        ) {
            hideWhisper();
            return;
        }
        if (window.SOW_menu_flow && typeof window.SOW_menu_flow.canGuide === "function") {
            if (!window.SOW_menu_flow.canGuide()) {
                hideWhisper();
                return;
            }
        }
        if (!definition) {
            void loadDefinition();
            hideWhisper();
            return;
        }
        maybeAutoCompleteObservedOutcomes(state, facts);
        if (
            facts.settingsOpen ||
            facts.passwordOpen ||
            facts.mapPickerOpen ||
            facts.heroInfoOpen ||
            facts.authModalOpen ||
            facts.skinPreviewOpen ||
            facts.profileOpen ||
            facts.storeOpen ||
            facts.purchaseModalOpen ||
            (state.waiting && !facts.canStartRoom) ||
            state.ranked_search_active ||
            state.ranked_ffa_search_active ||
            state.match_preparing
        ) {
            hideWhisper();
            return;
        }
        if (sessionSuppressed) {
            hideWhisper();
            return;
        }
        if (typeof window.SOW_saveProgressHoldsGuides === "function" && window.SOW_saveProgressHoldsGuides()) {
            hideWhisper();
            return;
        }

        const screen = String(facts.screen || "");
        const matchesPlayed = Number(facts.matchesPlayed || 0);
        const candidate = pickEligibleGuide(state, matchesPlayed, screen);
        if (!candidate) {
            hideWhisper();
            return;
        }

        const menuEl = menuRoot();
        if (nameDone && candidate.targetKey !== "menu_display_name") nameDone.hidden = true;
        publicQueue = document.querySelector<HTMLElement>(UI_TARGETS.menu_public_queue);
        if (publicQueue) publicQueue.hidden = candidate.targetKey !== "menu_public_queue";
        const target = visibleTarget(candidate.targetKey);
        // The picker closes synchronously. Wait for a fresh profile before
        // pointing back at it on failure, or finishing on confirmed equip.
        if (equipRequestedFrom && state !== equipRequestedFrom && !state.store_busy) equipRequestedFrom = null;
        if (!menuEl || !target || equipRequestedFrom) {
            hideWhisper();
            return;
        }
        const speech = candidate.overrideTitle || whisperText(candidate.hintKey) || whisperText(candidate.titleKey);
        activeWhisper = { ...candidate, speech };
        if (highlightedTarget !== target) {
            highlightedTarget = target;
            sizeObserver?.disconnect();
            for (let el: HTMLElement | null = target; el && el !== menuEl; el = el.parentElement) {
                sizeObserver?.observe(el);
            }
        }
        if (candidate.isBridge && matchesPlayed <= 3) {
            if (whisperHost) whisperHost.hidden = true;
            scheduleFollow();
            return;
        }
        const host = ensureWhisperHost(menuEl);
        const skip = whisperText("menu.guide.skip") || "Dismiss";
        const mute = whisperText("menu.guide.hide_all") || "Hide tips";
        const key = [candidate.guideId, skip, mute].join("|");
        if (lastRenderedKey !== key || !host.childElementCount) {
            lastRenderedKey = key;
            host.dataset.whisperGuide = candidate.guideId;
            host.innerHTML =
                "<button type='button' class='sow-menu-whisper__mute' data-whisper-action='hide-all'>" +
                escHtml(mute) + "</button>" +
                "<button type='button' class='sow-menu-whisper__close' data-whisper-action='dismiss' aria-label='" +
                escHtml(skip) + "'>" + renderHudIcon("close", "sow-close-icon") + "</button>";
        }
        host.hidden = false;
        scheduleFollow();
    }

    menuRoot()?.addEventListener("submit", event => {
        if (activeWhisper?.isBridge && latestFacts.matchesPlayed <= 3 &&
            activeWhisper.targetKey !== "menu_create_room" && event.target instanceof HTMLFormElement &&
            (event.target.dataset.form === "create" || event.target.dataset.form === "join")) {
            event.preventDefault();
            event.stopPropagation();
        }
    }, true);

    document.addEventListener(
        "click",
        function (event) {
            const eventTarget = event.target instanceof Element ? event.target : null;
            if (!eventTarget) return;

            const actionBtn = eventTarget.closest<HTMLElement>("[data-whisper-action]");
            if (actionBtn && whisperHost && whisperHost.contains(actionBtn)) {
                event.preventDefault();
                event.stopPropagation();
                if (!activeWhisper) {
                    hideWhisper();
                    return;
                }
                const action = actionBtn.dataset.whisperAction;
                if (action === "hide-all") {
                    dismissGuide(activeWhisper, true);
                } else {
                    dismissGuide(activeWhisper, false);
                }
                return;
            }

            if (!activeWhisper) return;
            const key = activeWhisper.targetKey;
            if (key === "menu_available_hero" && eventTarget.closest(UI_TARGETS[key])) {
                // Any playable alternative counts, including a free rotation hero.
                heroPicked = true;
                return;
            }
            if (!highlightedTarget?.contains(eventTarget)) {
                // Keep first-run navigation on the highlighted action. Account
                // controls, closing panels and leaving a queue remain available.
                if (!activeWhisper.isBridge || latestFacts.matchesPlayed > 3 || !highlightedTarget?.isConnected ||
                    !usableTarget(highlightedTarget, key) || !eventTarget.closest("#sow-menu") ||
                    eventTarget.closest(".sow-guide-name-done, .sow-menu__name, [data-menu-overlay='system-notice']")) return;
                const command = eventTarget.closest<HTMLElement>("[data-command]")?.dataset.command;
                if (command === "toggle_settings" || command === "leave_lobby" || command?.startsWith("close_")) return;
                if (command || eventTarget.closest("button, [role=button]")) {
                    event.preventDefault();
                    event.stopPropagation();
                    scheduleFollow();
                }
                return;
            }
            if (key === "menu_equip_rabbit") equipRequestedFrom = latestState;
            else if (!activeWhisper.isBridge) completeGuide(activeWhisper);
        },
        true,
    );

    return {
        get active() { return activeWhisper !== null; },
        update(state: CampaignRecord, facts?: CampaignRecord) {
            if (!state) return;
            const nextAccount = typeof state.account_id === "string" ? state.account_id : null;
            if (accountId !== nextAccount) {
                resetAccountTracking(nextAccount);
            }
            const nextPhase = String(state.phase || "");
            if (nextPhase !== "MainMenu") {
                if (wasInMainMenu) {
                    sessionSuppressed = false;
                }
                wasInMainMenu = false;
                latestState = state;
                latestFacts = facts || {};
                hideWhisper();
                return;
            }
            if (!wasInMainMenu) {
                sessionSuppressed = false;
                wasInMainMenu = true;
            }
            const nextMatchesPlayed =
                facts && facts.matchesPlayed != null
                    ? Number(facts.matchesPlayed)
                    : Number((state.profile_stats as CampaignRecord | undefined)?.matches_played || 0);
            if (lastMatchesPlayed !== null && nextMatchesPlayed !== lastMatchesPlayed) {
                sessionSuppressed = false;
            }
            lastMatchesPlayed = nextMatchesPlayed;
            latestState = state;
            latestFacts = facts || {};

            // Sync pending retries once server echoes terminal state.
            const guides = (state.menu_guides || {}) as Record<string, CampaignRecord>;
            Object.keys(pendingSaves).forEach(function (guideId) {
                const pending = pendingSaves[guideId];
                const saved = guides[guideId];
                if (!pending || !saved) return;
                const statusMatches = String(saved.status || "") === pending.status;
                const tipsMatch =
                    pending.menu_tips_disabled === undefined ||
                    Boolean(state.menu_tips_disabled) === pending.menu_tips_disabled;
                if (statusMatches && tipsMatch) {
                    delete pendingSaves[guideId];
                }
            });
            flushPendingSaves();
            renderState();
        },
        pause() {
            hideWhisper();
        },
    };
}
