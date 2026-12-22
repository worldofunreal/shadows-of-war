import { fillAvatarMarkup, setAvatarImage } from "./avatar-presentation.ts";
import { closeLayer, openLayer } from "./layer-motion.ts";
import { BUILDING_PICK_TARGETS, campaignBaseExpressions } from "./campaign/rules.ts";
import { AudioCue, installSurfaceHoverPressAudio, playUiCue, UiBattleLaunchSubtype } from "./audio/index.ts";
import {
    browserZoomInputMode,
    esc,
    leaderArtSlug,
    leaderArtUrl,
    leaderDisplayName,
    menuUi,
    renderHeroBriefing,
} from "./main_menu.core.ts";
import type { MenuLeader } from "./main_menu.state.ts";
// Campaign tutorial controller; shared guide calculations live in campaign/tutorial-guides.ts.
import { createMenuGuide } from "./main_menu.menu-guide.ts";
import {
    createTutorialGuides,
    usesPreciseAttackGuide,
    TUTORIAL_HOVER_RADIUS as HOVER_TARGET_RADIUS,
} from "./campaign/tutorial-guides.ts";
import type { TutorialAnchor } from "./campaign/tutorial-guides.ts";
import type {
    CampaignDefinition,
    CampaignMachine,
    CampaignMachineView,
    CampaignRecord,
    CampaignRoster,
    CampaignSchoolCelebration,
    CampaignStep,
    CampaignView,
} from "./campaign/types.ts";

const TUTORIAL_BUILDING_COST_KEYS: Record<string, { costKey: string; kind: string }> = {
    city: { costKey: "city", kind: "City" },
    tower: { costKey: "tower", kind: "Tower" },
    trading_post: { costKey: "trading_post", kind: "TradingPost" },
    port: { costKey: "port", kind: "Port" },
    military_camp: { costKey: "military_camp", kind: "MilitaryCamp" },
    farm: { costKey: "farm", kind: "Farm" },
    factory: { costKey: "factory", kind: "Factory" },
};
function formatLoanGold(amount: number): string {
    if (!Number.isFinite(amount) || amount <= 0) return "0";
    if (amount >= 1_000_000) return (amount / 1_000_000).toFixed(amount >= 10_000_000 ? 0 : 1).replace(/\.0$/, "") + "M";
    if (amount >= 1_000) return (amount / 1_000).toFixed(amount >= 10_000 ? 0 : 1).replace(/\.0$/, "") + "K";
    return String(Math.round(amount));
}
function tutorialGoldSpec(step: CampaignStep): {
    nuclearKind?: "AtomBomb" | "HydrogenBomb" | "MIRV";
    tierIdx?: number;
    buildingKind?: string;
    costKey?: string;
    upgradeKind?: string;
    targetLevel?: number | null;
} | null {
    const nuke = TUTORIAL_NUKE_GOLD_STEPS[step.id];
    if (nuke) return { nuclearKind: nuke.kind, tierIdx: nuke.tierIdx };
    const guideTarget = step.guide?.target;
    const triggerType = String(step.trigger?.type || "");
    if (guideTarget === "build_site" && TUTORIAL_BUILDING_COST_KEYS[triggerType]) {
        const entry = TUTORIAL_BUILDING_COST_KEYS[triggerType];
        return { buildingKind: entry.kind, costKey: entry.costKey };
    }
    if (guideTarget === "upgrade_structure") {
        const upgradeKind = String(step.trigger?.kind || "City");
        const targetLevel =
            triggerType === "structure_level" && Number(step.trigger?.value) > 0
                ? Number(step.trigger.value)
                : null;
        return { upgradeKind, targetLevel };
    }
    return null;
}
const TUTORIAL_NUKE_GOLD_STEPS: Record<
    string,
    { kind: "AtomBomb" | "HydrogenBomb" | "MIRV"; tierIdx: number }
> = {
    deploy_ffa_atom_select: { kind: "AtomBomb", tierIdx: 0 },
    deploy_ffa_atom_launch: { kind: "AtomBomb", tierIdx: 0 },
    deploy_ffa_hydrogen_select: { kind: "HydrogenBomb", tierIdx: 1 },
    deploy_ffa_hydrogen_launch: { kind: "HydrogenBomb", tierIdx: 1 },
    deploy_ffa_mirv_select: { kind: "MIRV", tierIdx: 2 },
    deploy_ffa_mirv_launch: { kind: "MIRV", tierIdx: 2 },
};

// Attacks on whichever tribe or hero touches the border: the marker follows that border.
// The hunts follow the border too: any tribe that touches it counts, and the step skips when none does.
const TUTORIAL_BORDER_ATTACK_STEPS = [
    "deploy_ffa_attack_tribe",
    "deploy_ffa_tribe_attack",
    "deploy_ffa_tribe_conquer",
    "deploy_ffa_tribe_hunt_2",
    "deploy_ffa_tribe_hunt_3",
    "deploy_ffa_dominate",
];

interface LoadedTutorialEpisode {
    definition: CampaignDefinition;
    roster: CampaignRoster;
}

interface TutorialExchangeCue {
    token: string | number;
    nativeToken: string;
    line: CampaignRecord;
    faction: string;
    session: number;
}

interface TutorialRuntime {
    generation: number;
    episodeId: string | null;
    roster: CampaignRoster | null;
    activating: string | null;
    definition: CampaignDefinition | null;
    machine: CampaignMachine | null;
    view: CampaignView | null;
    active: boolean;
    starting: string | null;
    loading: Record<string, Promise<LoadedTutorialEpisode> | undefined>;
    latestHud: CampaignRecord | null;
    uiCounts: Record<string, number>;
    councilConfigured: boolean;
    uiPaused: boolean | null;
    cameraOnly: boolean | null;
    pausedAction: string | null;
    hoverEvents: number;
    hoveredEntityId: number | null;
    hoverStepId: string | null;
    hoverStepRecorded: boolean;
    hoverPointerAway: boolean;
    mapUiStepRecorded: boolean;
    cameraStepId: string | null;
    cameraTargetKey: string | null;
    cameraShotStepId: string | null;
    // Faction the camera keeps in view across steps (`camera.follow`), until it leaves the map.
    cameraFollow: string | null;
    lastCameraFocusRetryAt: number;
    cameraFocusRetryTimer: number | null;
    actionFocusKey: string | null;
    cameraFocusTimer: number | null;
    cameraFocusToken: number;
    cameraFocusKey: string | null;
    cameraFocusOwnerStepId: string | null;
    cameraFocusSentStepId: string | null;
    cameraFocusSentAt: number;
    expandFocusStepId: string | null;
    guideAutoFocusStepId: string | null;
    guideAutoFocusKey: string | null;
    reactionHighlightPlayerId: number | null;
    stepRevealTimer: number | null;
    stepRevealStepId: string | null;
    stepRevealDeadlineMs: number | null;
    stepRevealToken: number;
    completionSent: boolean;
    analyticsStepId: string | null;
    analyticsStartedStepIds: Set<string>;
    analyticsCompletedStepIds: Set<string>;
    observingAfterDefeat: boolean;
    rewardedCues: Set<string>;
    lastActionStepId: string | null;
    lastNukeGoldTopUpAt: number;
    lastGoldTopUpAt: number;
    seenGoldLoanSeq: number | null;
    goldLoanCount: number;
    lastAllianceOfferAt: number;
    lastResourceOfferAt: number;
    resourceDecisionEnteredAt: number;
    answerRequestDueAt: number;
    panelClosedStepId: string | null;
    sawResourceOffer: boolean;
    resourceOfferDisappearedAt: number;
    expiredResourceOffers: Set<string>;
    resolvedReactions: Set<string>;
    priorChoices: CampaignRecord;
    failedEpisode: string | null;
    lastUnlockCommand: string | null;
    bootEpisode: string | null;
    lastPhase: string | null;
    modalObserver: MutationObserver | null;
    guidedScrollStepId: string | null;
    guidedControl: HTMLElement | null;
    guidedAmountControls: HTMLElement[];
    exchangeCues: Map<string, TutorialExchangeCue>;
    cameraCues: CampaignRecord[];
    menuClosedStepId: string | null;
    cueRetries: number;
    lastPreDefeatTargets: string | null;
    campaignSessionId: number;
    emoteSerial: number;
    lastAvatarExpressions?: string;
    markerId: number | null | undefined;
    markerFocus?: string;
    markerAction: "expand" | "attack" | null | undefined;
    modalOpen: boolean | undefined;
    cameraReactionTarget: string | null | undefined;
    dialogueResourceKey: string | null;
    dialogueGoldSnapshot: number | null;
    defeatModalOpen: boolean;
    defeatModalNode: HTMLElement | null;
    pendingNextEpisode: string | null;
    completedSessionId: number;
    draftLeaderId?: string | null;
    closeGuide?: { step: string; control: HTMLElement } | null;
}

(function () {
    "use strict";

    const hudRoot = document.getElementById("sow-hud");
    const root = document.createElement("div");
    root.id = "sow-story";
    root.hidden = true;
    document.body.appendChild(root);
    let heroDraftModal: HTMLElement | null = null;
    let draftLaunch: { update(state: CampaignRecord): void; cancel(): void } | null = null;

    const runtime: TutorialRuntime = {
        generation: 0,
        episodeId: null,
        roster: null,
        activating: null,
        definition: null,
        machine: null,
        view: null,
        active: false,
        starting: null,
        loading: Object.create(null),
        latestHud: null,
        uiCounts: Object.create(null),
        councilConfigured: false,
        uiPaused: false,
        cameraOnly: false,
        pausedAction: null,
        hoverEvents: 0,
        hoveredEntityId: null,
        hoverStepId: null,
        hoverStepRecorded: false,
        hoverPointerAway: false,
        mapUiStepRecorded: false,
        cameraStepId: null,
        cameraTargetKey: null,
        cameraShotStepId: null,
        cameraFollow: null,
        lastCameraFocusRetryAt: 0,
        cameraFocusRetryTimer: null,
        actionFocusKey: null,
        cameraFocusTimer: null,
        cameraFocusToken: 0,
        cameraFocusKey: null,
        cameraFocusOwnerStepId: null,
        cameraFocusSentStepId: null,
        cameraFocusSentAt: 0,
        expandFocusStepId: null,
        guideAutoFocusStepId: null,
        guideAutoFocusKey: null,
        reactionHighlightPlayerId: null,
        stepRevealTimer: null,
        stepRevealStepId: null,
        stepRevealDeadlineMs: null,
        stepRevealToken: 0,
        completionSent: false,
        analyticsStepId: null,
        analyticsStartedStepIds: new Set(),
        analyticsCompletedStepIds: new Set(),
        observingAfterDefeat: false,
        rewardedCues: new Set(),
        lastActionStepId: null,
        lastNukeGoldTopUpAt: 0,
        lastGoldTopUpAt: 0,
        seenGoldLoanSeq: null,
        goldLoanCount: 0,
        lastAllianceOfferAt: 0,
        lastResourceOfferAt: 0,
        resourceDecisionEnteredAt: 0,
        answerRequestDueAt: 0,
        panelClosedStepId: null,
        sawResourceOffer: false,
        resourceOfferDisappearedAt: 0,
        expiredResourceOffers: new Set(),
        resolvedReactions: new Set(),
        priorChoices: Object.create(null),
        failedEpisode: null,
        lastUnlockCommand: null,
        bootEpisode: null,
        lastPhase: null,
        modalObserver: null,
        guidedScrollStepId: null,
        guidedControl: null,
        guidedAmountControls: [],
        exchangeCues: new Map(),
        cameraCues: [],
        menuClosedStepId: null,
        cueRetries: 0,
        lastPreDefeatTargets: null,
        campaignSessionId: 0,
        emoteSerial: 0,
        markerId: undefined as number | null | undefined,
        markerAction: undefined as "expand" | "attack" | null | undefined,
        modalOpen: undefined as boolean | undefined,
        cameraReactionTarget: null,
        dialogueResourceKey: null as string | null,
        dialogueGoldSnapshot: null as number | null,
        defeatModalOpen: false,
        defeatModalNode: null,
        pendingNextEpisode: null,
        completedSessionId: 0,
        draftLeaderId: null,
    };

    function removeDefeatModal() {
        runtime.defeatModalOpen = false;
        const node = runtime.defeatModalNode;
        if (node) closeLayer(node, () => node.remove());
        runtime.defeatModalNode = null;
    }

    function restartEpisodeInPlace() {
        const episodeId = runtime.episodeId;
        const roster = runtime.roster;
        const definition = runtime.definition;
        if (!episodeId || !roster || !definition) {
            if (episodeId) startEpisode(episodeId, false);
            return;
        }
        removeDefeatModal();
        clearTutorialCameraMove();
        clearStepRevealTimer();
        menuGuide.pause();
        if (runtime.machine) {
            runtime.machine.dispose();
            runtime.machine = null;
        }
        runtime.generation++;
        runtime.active = false;
        runtime.uiCounts = Object.create(null);
        runtime.uiPaused = null;
        runtime.cameraOnly = null;
        runtime.pausedAction = null;
        runtime.observingAfterDefeat = false;
        runtime.completionSent = false;
        runtime.rewardedCues.clear();
        runtime.lastActionStepId = null;
        runtime.lastNukeGoldTopUpAt = 0;
        runtime.lastGoldTopUpAt = 0;
        runtime.seenGoldLoanSeq = null;
        runtime.goldLoanCount = 0;
        runtime.lastResourceOfferAt = 0;
        runtime.resourceDecisionEnteredAt = 0;
        runtime.answerRequestDueAt = 0;
        runtime.panelClosedStepId = null;
        runtime.sawResourceOffer = false;
        runtime.resourceOfferDisappearedAt = 0;
        runtime.expiredResourceOffers.clear();
        runtime.lastUnlockCommand = null;
        runtime.resolvedReactions = new Set();
        runtime.priorChoices = Object.create(null);
        runtime.markerId = undefined;
        runtime.markerAction = undefined;
        runtime.dialogueResourceKey = null;
        runtime.dialogueGoldSnapshot = null;
        send("restart_campaign_episode", {
            episode_id: episodeId,
            roster: roster,
            match: definition.settings,
        });
    }

    function showDefeatModal(hud: CampaignRecord, tutorial: CampaignRecord) {
        if (runtime.defeatModalOpen) return;
        runtime.defeatModalOpen = true;
        const streak = Number(tutorial.conquest_streak) || 0;

        const txt = (key: string, fallback: string, vars?: CampaignRecord) =>
            window.SOW_hasText?.(key) ? String(window.SOW_t(key, vars)) : fallback;

        const backdrop = document.createElement("div");
        backdrop.className = "sow-story__defeat-backdrop sow-layer";
        const card = document.createElement("section");
        card.className = "sow-story__defeat-card sow-hud__endgame-card";
        card.dataset.result = "defeat";
        card.setAttribute("role", "dialog");
        card.setAttribute("aria-modal", "true");
        card.setAttribute("aria-labelledby", "sow-story-defeat-title");

        const rawSlug = String(hud.player_art_slug || "");
        const safeSlug = /^[a-z0-9_]+$/.test(rawSlug) ? rawSlug : "";
        if (safeSlug) {
            card.style.setProperty(
                "--sow-endgame-hero-landscape",
                'url("' + leaderArtUrl(safeSlug, "desktop") + '")',
            );
            card.style.setProperty(
                "--sow-endgame-hero-portrait",
                'url("' + leaderArtUrl(safeSlug, "mobile") + '")',
            );
        }

        const crest = document.createElement("div");
        crest.className = "sow-hud__endgame-crest";
        crest.setAttribute("aria-hidden", "true");
        crest.innerHTML =
            "<span class='sow-hud__endgame-ribbon is-left'></span>" +
            "<svg class='sow-hud__endgame-emblem is-defeat' viewBox='0 0 64 40' fill='none'>" +
            "<path d='M10 15C16 18 21 22 23 28C18 24 14 20 10 18Z' fill='currentColor' opacity='0.75'/>" +
            "<path d='M54 15C48 18 43 22 41 28C46 24 50 20 54 18Z' fill='currentColor' opacity='0.75'/>" +
            "<path d='M22 8H42L40 23L32 33L24 23Z' stroke='currentColor' stroke-width='2' fill='currentColor' fill-opacity='0.18'/>" +
            "<path d='M34 9L29 18L35 22L30 31' stroke='currentColor' stroke-width='1.8' stroke-linecap='round'/>" +
            "</svg>" +
            "<span class='sow-hud__endgame-ribbon is-right'></span>";

        const hero = document.createElement("div");
        hero.className = "sow-hud__endgame-hero";
        const portraitWrap = document.createElement("div");
        portraitWrap.className = "sow-hud__endgame-portrait-wrap";
        const portrait = document.createElement("img");
        portrait.className = "sow-hud__endgame-portrait";
        setAvatarImage(portrait, asset("gameplay/avatars/" + (safeSlug || "null") + ".webp"));
        portrait.alt = txt("hud.leader_avatar", "Leader avatar");
        portraitWrap.appendChild(portrait);
        const heroCopy = document.createElement("div");
        heroCopy.className = "sow-hud__endgame-hero-copy";
        const title = document.createElement("h2");
        title.id = "sow-story-defeat-title";
        title.className = "sow-hud__endgame-banner";
        title.textContent = txt("hud.defeat", "Defeat");
        heroCopy.appendChild(title);
        hero.append(portraitWrap, heroCopy);

        const actions = document.createElement("div");
        actions.className = "sow-hud__endgame-actions";
        const retry = document.createElement("button");
        retry.type = "button";
        retry.className = "sow-hud__endgame-primary";
        retry.dataset.defeatAction = "retry";
        retry.textContent = txt("tutorial.retry", "Retry lesson");
        const exit = document.createElement("button");
        exit.type = "button";
        exit.className = "sow-hud__endgame-secondary";
        exit.dataset.defeatAction = "exit";
        exit.textContent = txt("hud.back_to_menu", "Back to menu");
        actions.append(retry, exit);
        card.append(crest, hero, actions);

        card.addEventListener("click", function (ev) {
            const btn = (ev.target as HTMLElement | null)?.closest<HTMLButtonElement>(
                "[data-defeat-action]",
            );
            if (!btn || btn.disabled) return;
            const action = btn.dataset.defeatAction;
            if (action === "retry") {
                if (streak >= 1) send("reset_conquest_streak");
                restartEpisodeInPlace();
            } else if (action === "exit") {
                if (streak >= 1) send("reset_conquest_streak");
                removeDefeatModal();
                send("leave_lobby");
            }
        });

        backdrop.appendChild(card);
        root.hidden = false;
        root.appendChild(backdrop);
        openLayer(backdrop);
        runtime.defeatModalNode = backdrop;
        retry.focus({ preventScroll: true });
    }

    const {
        targetPlayer,
        targetMapMenuOpen,
        cameraTargetDistance,
        cameraTargetAnchor,
        renderContext,
        anchorFor,
        revealGuidedUiTarget,
        syncTransferGuide,
        campaignPlayer,
        onMap,
        syncCameraShot,
        markerTargetFor,
    } = createTutorialGuides({
        window,
        document,
        runtime,
        scheduleCameraMove: scheduleTutorialCameraMove,
        tr,
        hasText,
        stepTextKey,
        zoomMode: browserZoomInputMode,
        scheduleWake: scheduleCampaignWake,
    });

    function clearStepRevealTimer() {
        runtime.stepRevealToken++;
        if (runtime.stepRevealTimer !== null && typeof window.clearTimeout === "function")
            window.clearTimeout(runtime.stepRevealTimer);
        runtime.stepRevealTimer = null;
        runtime.stepRevealStepId = null;
        runtime.stepRevealDeadlineMs = null;
    }

    function scheduleCampaignWake(stepId: string, delayMs: number) {
        if (runtime.stepRevealStepId !== stepId) clearStepRevealTimer();
        if (typeof window.setTimeout !== "function") return;
        const now = typeof performance !== "undefined" && performance.now ? performance.now() : Date.now();
        const deadlineMs = now + Math.max(1, delayMs);
        if (runtime.stepRevealTimer !== null) {
            if (runtime.stepRevealDeadlineMs !== null && runtime.stepRevealDeadlineMs <= deadlineMs) return;
            clearStepRevealTimer();
        }
        const waitingMachine = runtime.machine,
            waitingToken = ++runtime.stepRevealToken;
        runtime.stepRevealStepId = stepId;
        const timerId = window.setTimeout(
            function () {
                if (runtime.stepRevealToken !== waitingToken || runtime.stepRevealTimer !== timerId) return;
                runtime.stepRevealTimer = null;
                runtime.stepRevealStepId = null;
                runtime.stepRevealDeadlineMs = null;
                if (
                    runtime.machine === waitingMachine &&
                    runtime.latestHud &&
                    !runtime.modalOpen &&
                    waitingMachine!.view().step.id === stepId
                )
                    update(runtime.latestHud);
            },
            Math.max(1, deadlineMs - now),
        );
        runtime.stepRevealTimer = timerId;
        runtime.stepRevealDeadlineMs = deadlineMs;
    }

    function asset(path: string) {
        const base = String(window.SOW_ASSETS_URL || "/assets").replace(/\/$/, "");
        const url = base + "/" + path.split("/").map(encodeURIComponent).join("/");
        return window.SOW_assetUrl ? window.SOW_assetUrl(url) : url;
    }

    function send(type: string, fields?: CampaignRecord) {
        if (typeof window.SOW_menu_command !== "function") return false;
        window.SOW_menu_command(JSON.stringify(Object.assign({ type: type }, fields || {})));
        return true;
    }

    function introHeroDraftPool(): MenuLeader[] | null {
        const state = menuUi.state;
        const ids = state?.campaign?.intro_hero_draft_pool;
        if (!state || !Array.isArray(ids) || ids.length !== 8) return null;
        const bySlug = new Map(
            state.leaders.map((leader) => [leader.slug, leader] as const),
        );
        const pool = ids.map((id) => bySlug.get(id));
        if (
            pool.some(
                (leader) =>
                    !leader ||
                    (leader.gender !== "female" && leader.gender !== "male"),
            )
        )
            return null;
        const validPool = pool as MenuLeader[];
        return new Set(validPool.map((leader) => leader.slug)).size === 8 &&
            validPool.filter((leader) => leader.gender === "female").length === 4 &&
            validPool.filter((leader) => leader.gender === "male").length === 4
            ? validPool
            : null;
    }

    function shuffled<T>(items: T[]): T[] {
        const result = [...items];
        for (let i = result.length - 1; i > 0; i--) {
            const j = Math.floor(Math.random() * (i + 1));
            [result[i], result[j]] = [result[j], result[i]];
        }
        return result;
    }

    function drawHeroOffer(
        pool: MenuLeader[],
        femaleCount: number,
        excluded: Set<string>,
    ): MenuLeader[] {
        const females = shuffled(
            pool.filter((leader) => leader.gender === "female" && !excluded.has(leader.slug)),
        );
        const males = shuffled(
            pool.filter((leader) => leader.gender === "male" && !excluded.has(leader.slug)),
        );
        if (females.length < femaleCount || males.length < 3 - femaleCount) return [];
        return shuffled([...females.slice(0, femaleCount), ...males.slice(0, 3 - femaleCount)]);
    }

    function introFinished() {
        const campaign = menuUi.state?.campaign;
        return Boolean(campaign?.tutorial_completed || campaign?.tutorial_skipped);
    }

    function openIntroHeroDraft(episodeId: string, fromBoot: boolean) {
        if (heroDraftModal) return;
        window.SOW_TUTORIAL_FAST_BOOT = false;
        window.SOW_TUTORIAL_INTRO_CONTINUED = true;
        window.SOW_TUTORIAL_RENDERER_UPGRADE_READY = true;
        const pool = introHeroDraftPool();
        if (!pool) {
            showError(
                "Intro hero draft pool is missing or invalid.",
                episodeId,
                () => openIntroHeroDraft(episodeId, fromBoot),
                undefined,
            );
            return;
        }

        const firstFemaleCount = Math.random() < 0.5 ? 1 : 2;
        const firstOffer = drawHeroOffer(pool, firstFemaleCount, new Set());
        if (firstOffer.length !== 3) {
            showError("Intro hero draft could not be dealt.", episodeId);
            return;
        }
        let currentOffer = firstOffer;

        const HERO_DRAFT_VERTICAL_MEDIA = "(orientation: portrait)";
        const focusBefore = document.activeElement;
        // The campaign view replaces #sow-story as soon as gameplay starts.
        // Keep the deal on its own layer until the chosen card finishes its exit.
        const draft = document.createElement("div");
        draft.id = "sow-story-root";
        draft.className = "sow-story has-hero-draft";
        const backdrop = document.createElement("div");
        backdrop.className = "sow-story__hero-draft-backdrop";
        draft.appendChild(backdrop);
        const panel = document.createElement("section");
        panel.className = "sow-story__hero-draft-panel";
        panel.setAttribute("role", "dialog");
        panel.setAttribute("aria-modal", "true");
        panel.setAttribute("aria-labelledby", "sow-story-hero-draft-title");
        panel.setAttribute("aria-describedby", "sow-story-hero-draft-copy");
        panel.tabIndex = -1;

        const head = document.createElement("header");
        head.className = "sow-story__hero-draft-head";
        const heading = document.createElement("h1");
        heading.id = "sow-story-hero-draft-title";
        heading.className = "sow-story__hero-draft-title";
        heading.textContent = draftText("tutorial.hero_draft_title", "Choose your hero");
        const copy = document.createElement("p");
        copy.id = "sow-story-hero-draft-copy";
        copy.hidden = true;
        copy.textContent = draftText(
            "tutorial.hero_draft_body",
            "Choose one of three Common heroes for this match. You can reroll once; the new offer will be different.",
        );

        const cancel = document.createElement("button");
        cancel.type = "button";
        cancel.className = "sow-story__hero-draft-close";
        cancel.setAttribute("aria-label", draftText("menu.close", "Close"));
        cancel.innerHTML =
            "<svg viewBox='0 0 24 24' width='18' height='18' fill='none' stroke='currentColor' stroke-width='2.4' stroke-linecap='round' aria-hidden='true'><line x1='18' y1='6' x2='6' y2='18'/><line x1='6' y1='6' x2='18' y2='18'/></svg>";

        const cards = document.createElement("div");
        cards.className = "sow-story__hero-draft-cards";
        cards.setAttribute("role", "listbox");
        cards.setAttribute("aria-label", draftText("tutorial.hero_draft_title", "Choose your hero"));

        let rerollUsed = false;
        const reroll = document.createElement("button");
        reroll.type = "button";
        reroll.className = "sow-story__hero-draft-reroll";
        reroll.innerHTML =
            "<svg viewBox='0 0 24 24' width='24' height='24' fill='none' stroke='currentColor' stroke-width='2.4' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'>" +
            "<path d='M3 10a9 9 0 0 1 15.4-4.4L21 8m0-5v5h-5M21 14a9 9 0 0 1-15.4 4.4L3 16m0 5v-5h5'/></svg>" +
            "<span aria-hidden='true'>1</span>";
        const updateReroll = () => {
            reroll.disabled = rerollUsed;
            reroll.title = draftText(
                rerollUsed ? "tutorial.hero_draft_reroll_used" : "tutorial.hero_draft_reroll",
                rerollUsed ? "Reroll used" : "Reroll once",
            );
            reroll.setAttribute("aria-label", reroll.title);
            reroll.querySelector("span")!.textContent = rerollUsed ? "0" : "1";
        };
        head.append(reroll, heading, cancel);
        panel.append(head, copy, cards);
        installSurfaceHoverPressAudio(panel);
        backdrop.appendChild(panel);

        let draftClosed = false;
        let prewarmSent = false;
        let prewarmData: LoadedTutorialEpisode | null = null;
        let selectedSlug: string | null = null;
        const prefersReducedMotion = () =>
            Boolean(
                menuUi.state?.settings?.reduced_motion ||
                    window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ||
                    document.documentElement.dataset.sowGpuTier === "low",
            );
        draft.classList.toggle("is-reduced", prefersReducedMotion());
        const closeDraft = (launch: boolean) => {
            if (draftClosed) return;
            draftClosed = true;
            document.removeEventListener("keydown", onDraftKeyDown);
            panel.inert = true;
            if (!launch) draft.removeAttribute("id"); // Release the draft music cue on cancel.
            const reduced = draft.classList.contains("is-reduced") || prefersReducedMotion();
            const loader = launch ? document.getElementById("web-loader") : null;
            let timer = 0;
            let observer: ResizeObserver | undefined;
            const finish = () => {
                window.clearTimeout(timer);
                observer?.disconnect();
                loader?.classList.remove("is-draft-loading", "is-draft-waiting", "is-draft-pending");
                loader?.style.removeProperty("--draft-bar-bottom");
                draft.remove();
                if (draftLaunch?.cancel === finish) draftLaunch = null;
                if (heroDraftModal === backdrop) heroDraftModal = null;
                if (!launch && focusBefore instanceof HTMLElement && focusBefore.isConnected)
                    focusBefore.focus({ preventScroll: true });
            };
            const exit = () => {
                if (reduced) {
                    // Let the loader consume this same Playing payload before releasing its draft mode.
                    queueMicrotask(finish);
                    return;
                }
                const duration = launch ? 230 : 160;
                backdrop.style.setProperty("--draft-exit", duration + "ms");
                backdrop.classList.add(launch ? "is-revealing" : "is-closing");
                timer = window.setTimeout(finish, duration + 100);
                backdrop.addEventListener("animationend", (event) => {
                    if (event.target === backdrop && event.animationName === "sow-draft-exit") finish();
                });
            };
            if (!launch) {
                exit();
                return;
            }

            const chosen = cards.querySelector<HTMLElement>(".sow-story__hero-draft-card.is-selected")!;
            const bar = document.getElementById("loader-bar-wrap");
            loader?.classList.add("is-draft-loading", "is-draft-pending");
            backdrop.classList.add("is-launching");
            const center = () => {
                // Center the card and the real loader bar as a unit, independent of hover/deal transforms.
                const bounds = backdrop.getBoundingClientRect();
                const grid = cards.getBoundingClientRect();
                const barHeight = bar?.offsetHeight ?? 0;
                if (!chosen.offsetHeight || bounds.height <= barHeight + 32) return;
                const scale = Math.min(1.04, (bounds.height - barHeight - 32) / chosen.offsetHeight);
                const x = bounds.left + bounds.width / 2 - grid.left - chosen.offsetLeft - chosen.offsetWidth / 2;
                const y = bounds.top + (bounds.height - barHeight) / 2 - grid.top
                    - chosen.offsetTop - chosen.offsetHeight / 2;
                chosen.style.setProperty("--draft-x", x + "px");
                chosen.style.setProperty("--draft-y", y + "px");
                chosen.style.setProperty("--draft-scale", String(scale));
                const bottom = (bounds.height - chosen.offsetHeight * scale - barHeight) / 2;
                loader?.style.setProperty("--draft-bar-bottom", bottom + "px");
            };
            center();
            observer = new ResizeObserver(center);
            observer.observe(backdrop);
            observer.observe(chosen);
            if (bar) observer.observe(bar);

            // The card and the engine can arrive in either order. Only Playing releases the cover.
            let centered = reduced;
            let ready = false;
            let entering = menuUi.state?.intro_draft_prewarm === true;
            const advance = () => {
                if (!centered) return;
                loader?.classList.toggle("is-draft-waiting", !ready);
                if (ready) {
                    draftLaunch = null;
                    exit();
                }
            };
            draftLaunch = {
                cancel: finish,
                update(state) {
                    const error = state.error?.key;
                    if (
                        error === "tutorial.invalid" ||
                        error === "tutorial.unavailable" ||
                        error === "menu.campaign_episode_locked"
                    ) {
                        showError(error, episodeId, undefined, undefined, error);
                        return;
                    }
                    if (entering && (state.loader_job === "ExitGame" || state.phase === "MainMenu")) {
                        finish();
                        return;
                    }
                    if (state.loader_job !== "EnterGame") return;
                    entering = true;
                    if (!state.intro_draft_prewarm) loader?.classList.remove("is-draft-pending");
                    if (state.phase === "Playing" && state.loader_done === true) {
                        ready = true;
                        advance();
                    }
                },
            };
            if (reduced) advance();
            else {
                const arrive = () => {
                    if (centered || !draft.isConnected) return;
                    window.clearTimeout(timer);
                    centered = true;
                    advance();
                };
                chosen.addEventListener("animationend", (event) => {
                    if (event.target === chosen && event.animationName === "sow-draft-center") arrive();
                });
                // A suspended tab or a change to reduced motion can cancel animationend.
                timer = window.setTimeout(arrive, 390);
            }
        };
        const cancelDraft = () => {
            if (draftClosed) return;
            if (fromBoot) {
                if (!send("cancel_intro_draft")) return;
            } else if (prewarmSent) {
                send("cancel_intro_draft");
            }
            playUiCue(AudioCue.UiModalClose, 0, 0.35);
            closeDraft(false);
        };
        const choose = (hero: MenuLeader) => {
            if (draftClosed || !currentOffer.some((offered) => offered.slug === hero.slug)) return;
            selectHero(hero, false);
            playUiCue(AudioCue.UiBattleLaunch, UiBattleLaunchSubtype.Launch, 0.8);
            closeDraft(true);
            runtime.draftLeaderId = hero.slug;
            trackExperience("tutorial_hero_selected", {
                episode_id: episodeId,
                hero_id: hero.slug,
            });
            if (prewarmSent && prewarmData) {
                const chosenDefinition: CampaignDefinition = {
                    ...prewarmData.definition,
                    settings: {
                        ...(prewarmData.definition.settings || {}),
                        player_leader: hero.slug,
                    },
                };
                clearTutorialCameraMove();
                menuGuide.pause();
                runtime.priorChoices = Object.create(null);
                runtime.lastUnlockCommand = null;
                runtime.dialogueResourceKey = null;
                runtime.dialogueGoldSnapshot = null;
                runtime.generation++;
                runtime.starting = null;
                runtime.failedEpisode = null;
                runtime.episodeId = episodeId;
                runtime.roster = prewarmData.roster;
                runtime.definition = chosenDefinition;
                runtime.machine = null;
                runtime.active = false;
                runtime.uiCounts = Object.create(null);
                runtime.councilConfigured = false;
                runtime.uiPaused = null;
                runtime.cameraOnly = null;
                runtime.pausedAction = null;
                runtime.observingAfterDefeat = false;
                runtime.hoverEvents = 0;
                runtime.cameraStepId = null;
                runtime.cameraTargetKey = null;
                runtime.cameraShotStepId = null;
                runtime.cameraFollow = null;
                clearCameraFocusRetry();
                runtime.cameraCues = [];
                runtime.cameraReactionTarget = null;
                runtime.expandFocusStepId = null;
                runtime.guideAutoFocusStepId = null;
                runtime.guideAutoFocusKey = null;
                runtime.hoveredEntityId = null;
                runtime.hoverStepId = null;
                runtime.hoverStepRecorded = false;
                runtime.markerId = undefined;
                runtime.markerAction = undefined;
                runtime.completionSent = false;
                runtime.analyticsStepId = null;
                runtime.analyticsStartedStepIds = new Set();
                runtime.analyticsCompletedStepIds = new Set();
                runtime.rewardedCues.clear();
                runtime.lastActionStepId = null;
                runtime.lastNukeGoldTopUpAt = 0;
                runtime.resolvedReactions = new Set();
                if (fromBoot) runtime.bootEpisode = episodeId;
                if (!send("commit_intro_draft_hero", { episode_id: episodeId, player_leader: hero.slug }))
                    showError("Campaign could not reach the game.", episodeId);
                return;
            }
            startEpisode(episodeId, fromBoot, hero.slug, preparedEpisode);
        };
        const syncSelectionUi = () => {
            const selectedHero =
                currentOffer.find((offered) => offered.slug === selectedSlug) || null;
            cards.classList.toggle("has-selection", Boolean(selectedHero));
            for (const cardEl of Array.from(
                cards.querySelectorAll<HTMLElement>(".sow-story__hero-draft-card"),
            )) {
                const isSelected = Boolean(selectedHero && cardEl.dataset.heroSlug === selectedHero.slug);
                cardEl.classList.toggle("is-selected", isSelected);
                cardEl.setAttribute("aria-selected", isSelected ? "true" : "false");
            }
        };
        const selectHero = (hero: MenuLeader, playCue: boolean) => {
            if (draftClosed || !currentOffer.some((offered) => offered.slug === hero.slug)) return;
            const changed = selectedSlug !== hero.slug;
            selectedSlug = hero.slug;
            syncSelectionUi();
            void window.SOW_prepareLeaderArt?.(leaderArtSlug(hero), "high", true);
            if (playCue && changed) playUiCue(AudioCue.UiHeroBrowse, 0, 0.35);
        };
        const onDraftKeyDown = (event: KeyboardEvent) => {
            if (event.key === "Escape") {
                event.preventDefault();
                cancelDraft();
            } else if (
                (event.key === "1" || event.key === "2" || event.key === "3") &&
                !event.ctrlKey &&
                !event.metaKey &&
                !event.altKey
            ) {
                const idx = Number(event.key) - 1;
                const hero = currentOffer[idx];
                if (!hero) return;
                event.preventDefault();
                selectHero(hero, true);
                cards
                    .querySelectorAll<HTMLElement>(".sow-story__hero-draft-card")
                    [idx]?.focus({ preventScroll: true });
            } else if (event.key === "ArrowRight" || event.key === "ArrowDown") {
                if (currentOffer.length === 0) return;
                event.preventDefault();
                const currentIdx = currentOffer.findIndex((offered) => offered.slug === selectedSlug);
                const nextIdx = currentIdx >= 0 ? (currentIdx + 1) % currentOffer.length : 0;
                const hero = currentOffer[nextIdx];
                if (!hero) return;
                selectHero(hero, true);
                cards
                    .querySelectorAll<HTMLElement>(".sow-story__hero-draft-card")
                    [nextIdx]?.focus({ preventScroll: true });
            } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
                if (currentOffer.length === 0) return;
                event.preventDefault();
                const currentIdx = currentOffer.findIndex((offered) => offered.slug === selectedSlug);
                const prevIdx =
                    currentIdx >= 0
                        ? (currentIdx + currentOffer.length - 1) % currentOffer.length
                        : currentOffer.length - 1;
                const hero = currentOffer[prevIdx];
                if (!hero) return;
                selectHero(hero, true);
                cards
                    .querySelectorAll<HTMLElement>(".sow-story__hero-draft-card")
                    [prevIdx]?.focus({ preventScroll: true });
            } else if (event.key === "Enter") {
                const selected = currentOffer.find((offered) => offered.slug === selectedSlug);
                const active = document.activeElement;
                const onInteractive =
                    active === cancel ||
                    active === reroll ||
                    Boolean(active instanceof Element && active.closest(".sow-story__hero-draft-card"));
                if (selected && !onInteractive) {
                    event.preventDefault();
                    choose(selected);
                }
            } else if (event.key === "Tab") {
                const focusable = Array.from(
                    panel.querySelectorAll<HTMLElement>("[tabindex='0'], button:not(:disabled)"),
                );
                const first = focusable[0];
                const last = focusable[focusable.length - 1];
                if (!first || !last) return;
                if (event.shiftKey && document.activeElement === first) {
                    event.preventDefault();
                    last.focus();
                } else if (!event.shiftKey && document.activeElement === last) {
                    event.preventDefault();
                    first.focus();
                }
            }
        };
        const renderOffer = () => {
            selectedSlug = null;
            cards.classList.remove("has-selection");
            cards.replaceChildren();
            currentOffer.forEach((hero, index) => {
                const artSlug = leaderArtSlug(hero);
                const displayName = leaderDisplayName(hero);
                const card = document.createElement("article");
                card.className = "sow-heroes__featured sow-story__hero-draft-card is-loading";
                card.dataset.rarity = hero.rarity || "common";
                card.dataset.heroSlug = hero.slug;
                card.style.setProperty("--draft-card-index", String(index));
                card.style.setProperty(
                    "--sow-hero-featured-placeholder",
                    "url(" + JSON.stringify(asset("gameplay/avatars/" + artSlug + ".webp")) + ")",
                );
                card.setAttribute("role", "option");
                card.tabIndex = 0;
                card.setAttribute("aria-selected", "false");
                card.setAttribute(
                    "aria-label",
                    draftText("menu.select_leader", "Select leader") + " " + displayName,
                );
                const badgeMarkup =
                    "<span class='sow-story__hero-draft-badge' aria-hidden='true'>" +
                    "<span class='sow-story__hero-draft-badge-key'>" +
                    (index + 1) +
                    "</span>" +
                    "<svg class='sow-story__hero-draft-badge-check' viewBox='0 0 24 24' width='14' height='14' fill='none' stroke='currentColor' stroke-width='3' stroke-linecap='round' stroke-linejoin='round'><polyline points='20 6 9 17 4 12'/></svg>" +
                    "</span>";
                const artMarkup =
                    "<picture>" +
                    "<source media='" +
                    HERO_DRAFT_VERTICAL_MEDIA +
                    "' width='1920' height='1080' srcset='" +
                    esc(leaderArtUrl(artSlug, "desktop")) +
                    "'>" +
                    "<img src='" +
                    esc(leaderArtUrl(artSlug, "mobile")) +
                    "' alt='' width='1080' height='1920' decoding='async' fetchpriority='high'>" +
                    "</picture>";
                const copyMarkup =
                    "<div class='sow-heroes__featured-copy sow-story__hero-draft-card-copy'>" +
                    renderHeroBriefing(hero, "draft") +
                    "</div>";
                card.innerHTML = badgeMarkup + artMarkup + copyMarkup;
                const img = card.querySelector<HTMLImageElement>("picture img");
                if (img) {
                    if (img.complete && img.naturalWidth > 0) {
                        card.classList.remove("is-loading", "is-unavailable");
                    } else {
                        img.addEventListener(
                            "load",
                            () => card.classList.remove("is-loading", "is-unavailable"),
                            { once: true },
                        );
                        img.addEventListener(
                            "error",
                            () => {
                                card.classList.remove("is-loading");
                                card.classList.add("is-unavailable");
                            },
                            { once: true },
                        );
                    }
                }
                card.addEventListener("click", () => choose(hero));
                card.addEventListener("keydown", (event) => {
                    if (event.key === "Enter" || event.key === " ") {
                        event.preventDefault();
                        if (!event.repeat) choose(hero);
                    }
                });
                cards.appendChild(card);
            });
            fillAvatarMarkup(cards);
            updateReroll();
        };
        reroll.addEventListener("click", () => {
            if (draftClosed || rerollUsed) return;
            const offerIds = new Set(firstOffer.map((hero) => hero.slug));
            const nextOffer = drawHeroOffer(pool, 3 - firstFemaleCount, offerIds);
            if (nextOffer.length !== 3) return;
            currentOffer = nextOffer;
            rerollUsed = true;
            playUiCue(AudioCue.UiCelebrationFly, 0, 0.5);
            cards.classList.add("is-redealt");
            renderOffer();
            panel.focus({ preventScroll: true });
        });
        cancel.addEventListener("click", cancelDraft);
        backdrop.addEventListener("click", (event) => {
            if (event.target === backdrop) event.preventDefault();
        });
        document.addEventListener("keydown", onDraftKeyDown);
        heroDraftModal = backdrop;
        document.body.appendChild(draft);
        renderOffer();
        // Prewarm the intro episode (map, engine, GPU pipelines) immediately while
        // the player reads cards; committing their choice swaps player_leader in <1ms.
        const preparedEpisode = loadEpisode(episodeId)
            .then((data) => {
                if (!draftClosed && heroDraftModal === backdrop && data) {
                    prewarmData = data;
                    if (
                        send("prewarm_intro_episode", {
                            episode_id: episodeId,
                            roster: data.roster,
                            match: data.definition.settings,
                        })
                    ) {
                        prewarmSent = true;
                    }
                }
                return data;
            })
            .catch(() => null);
        if (!fromBoot) send("prefetch_world_map");
        void window.SOW_loadTextAtlases?.();
        playUiCue(AudioCue.UiModalOpen, 0, 0.35);
        panel.focus({ preventScroll: true });
    }

    function draftText(
        key: string,
        fallback: string,
        values?: Record<string, unknown>,
    ): string {
        const value =
            typeof window.SOW_t === "function" ? window.SOW_t(key, values) : null;
        return value && value !== key && value !== "[" + key + "]" ? String(value) : fallback;
    }

    const TUTORIAL_CAMERA_MOVE_DELAY_MS = 110;
    const WARSHIP_SELECT_CAMERA_DELAY_MS = 360;
    const CAMERA_FOCUS_ACK_MS = 280;

    function clearCameraFocusRetry() {
        runtime.lastCameraFocusRetryAt = 0;
        if (runtime.cameraFocusRetryTimer !== null && typeof window.clearTimeout === "function") {
            window.clearTimeout(runtime.cameraFocusRetryTimer);
            runtime.cameraFocusRetryTimer = null;
        }
    }

    function clearTutorialCameraMove(keyPrefix?: string) {
        if (keyPrefix && !runtime.cameraFocusKey?.startsWith(keyPrefix)) return;
        runtime.cameraFocusToken++;
        if (runtime.cameraFocusTimer !== null && typeof window.clearTimeout === "function")
            window.clearTimeout(runtime.cameraFocusTimer);
        runtime.cameraFocusTimer = null;
        runtime.cameraFocusKey = null;
        runtime.cameraFocusOwnerStepId = null;
        if (!keyPrefix) {
            runtime.cameraFocusSentStepId = null;
            runtime.cameraFocusSentAt = 0;
        }
    }

    function scheduleTutorialCameraMove(
        key: string,
        stepId: string,
        fields: CampaignRecord,
        isCurrent?: () => boolean,
        delayMs = TUTORIAL_CAMERA_MOVE_DELAY_MS,
    ) {
        if (runtime.cameraFocusKey === key) return true;
        clearTutorialCameraMove();
        if (typeof window.setTimeout !== "function") return false;
        const generation = runtime.generation;
        const token = ++runtime.cameraFocusToken;
        runtime.cameraFocusKey = key;
        runtime.cameraFocusOwnerStepId = stepId;
        const timer = window.setTimeout(function () {
            if (runtime.cameraFocusToken !== token || runtime.cameraFocusTimer !== timer) return;
            runtime.cameraFocusTimer = null;
            runtime.cameraFocusKey = null;
            runtime.cameraFocusOwnerStepId = null;
            if (
                runtime.generation !== generation ||
                !runtime.active ||
                !runtime.latestHud ||
                cameraInputActive(runtime.latestHud) ||
                String((runtime.machine && runtime.machine.state.id) || "") !== stepId ||
                (isCurrent && !isCurrent())
            ) {
                // If FocusPanel was held for this canceled move, reveal it immediately.
                if (
                    runtime.generation === generation &&
                    runtime.active &&
                    runtime.latestHud &&
                    String((runtime.machine && runtime.machine.state.id) || "") === stepId
                ) {
                    redrawCampaign();
                }
                return;
            }
            runtime.cameraFocusSentStepId = stepId;
            runtime.cameraFocusSentAt = Date.now();
            window.setTimeout(function () {
                if (
                    runtime.generation === generation &&
                    runtime.active &&
                    runtime.cameraFocusSentStepId === stepId &&
                    runtime.latestHud
                ) {
                    redrawCampaign();
                }
            }, CAMERA_FOCUS_ACK_MS + 16);
            send("focus_world", fields);
        }, fields.shot?.machinima ? 0 : delayMs);
        runtime.cameraFocusTimer = timer;
        return true;
    }

    function cameraInputActive(hud: CampaignRecord) {
        return Boolean(
            hud.tutorial?.camera?.user_interacting ||
            hud.building_placement ||
            hud.map_menu ||
            hud.transfer,
        );
    }

    // On screen and inside the middle of the view.
    function anchorIsCentered(anchor: TutorialAnchor | null, hud: CampaignRecord) {
        if (!anchor || anchor.offscreen) return false;
        const camera = hud.tutorial?.camera || {};
        const scale = Math.max(Number(camera.scale) || 1, 0.01);
        const width = Number(camera.width) / scale;
        const height = Number(camera.height) / scale;
        return (
            Number.isFinite(width) &&
            Number.isFinite(height) &&
            Math.abs(anchor.x - width * 0.5) <= width * 0.28 &&
            Math.abs(anchor.y - height * 0.5) <= height * 0.28
        );
    }

    function warshipGuideAnchorIsFramed(anchor: TutorialAnchor | null, hud: CampaignRecord) {
        const zoom = Number(hud.tutorial?.camera?.zoom);
        return Number.isFinite(zoom) && zoom >= 9.5 && anchorIsCentered(anchor, hud);
    }

    function focusWorldFields(x: number, y: number, readable = false) {
        return {
            x,
            y,
            shot: { kind: "link", from_x: x, from_y: y, seconds: 2.0 },
            // The native side zooms in until districts draw (build and upgrade targets).
            ...(readable ? { readable: true } : {}),
        };
    }

    function homeReturnFields(x: number, y: number) {
        return {
            x,
            y,
            shot: { kind: "link", from_x: x, from_y: y, seconds: 1.0, swift: true },
        };
    }

    function scheduleContextCameraMove(
        key: string,
        stepId: string,
        x: number,
        y: number,
        isCurrent: () => boolean,
        readable = false,
    ) {
        return scheduleTutorialCameraMove(key, stepId, focusWorldFields(x, y, readable), isCurrent);
    }

    function trackExperience(name: string, props?: CampaignRecord) {
        if (typeof window.SOW_trackExperienceEvent === "function") {
            window.SOW_trackExperienceEvent(JSON.stringify({ name: name, props: props || null }));
        }
    }

    function trackTutorialStep(action: string, stepId: string) {
        const steps = (runtime.definition && runtime.definition.steps) || [];
        const index = steps.findIndex(function (step) {
            return step.id === stepId;
        });
        if (index < 0 || index >= 512 || !runtime.episodeId) return;
        trackExperience("tutorial_step", {
            episode_id: runtime.episodeId,
            step_id: stepId,
            step_index: index,
            action: action,
        });
    }

    function tutorialExitContext(episodeId: string) {
        if (!runtime.active || runtime.episodeId !== episodeId) return null;
        if (runtime.completionSent || (runtime.machine && runtime.machine.view().done)) return false;
        const stepId = runtime.analyticsStepId;
        if (
            !stepId ||
            !runtime.analyticsStartedStepIds.has(stepId) ||
            runtime.analyticsCompletedStepIds.has(stepId)
        )
            return {};
        const steps = (runtime.definition && runtime.definition.steps) || [];
        const stepIndex = steps.findIndex(function (step) {
            return step.id === stepId;
        });
        const completed = (runtime.machine && runtime.machine.state && runtime.machine.state.completed) || [];
        if (stepIndex < 0 || stepIndex >= 512 || completed.includes(stepId)) return {};
        return { step_id: stepId, step_index: stepIndex, action: "fail" };
    }

    function availableGold(hud: CampaignRecord | null) {
        const gold = Number(hud && hud.gold);
        return Number.isFinite(gold) ? Math.max(0, gold) : 0;
    }

    function tr(key: string, values?: Record<string, unknown>) {
        const definition = runtime.definition;
        const value = typeof window.SOW_t === "function" ? window.SOW_t(key, values) : "[" + key + "]";
        if (!value || value === "[" + key + "]") return key;
        return window.SOWCampaign && definition && runtime.roster
            ? window.SOWCampaign.replaceFactionStoryNames(value, definition, runtime.roster)
            : value;
    }

    function stepTextKey(step: CampaignStep, suffix: string) {
        const namespace = runtime.definition && runtime.definition.text_namespace;
        return (typeof namespace === "string" ? namespace : "tutorial.") + step.id + suffix;
    }

    function fetchJson(path: string): Promise<CampaignRecord> {
        return fetch(asset(path), { cache: "no-store", credentials: "same-origin" }).then(
            function (response) {
                if (!response.ok) throw new Error(path + " returned " + response.status);
                return response.json() as Promise<CampaignRecord>;
            },
        );
    }

    function hasText(key: string) {
        return typeof window.SOW_hasText === "function" && window.SOW_hasText(key);
    }

    function loadEpisode(episodeId: string): Promise<LoadedTutorialEpisode> {
        if (runtime.loading[episodeId]) return runtime.loading[episodeId];
        const request = Promise.all([
            fetchJson("campaign/" + episodeId + ".json"),
            fetchJson("campaign/" + episodeId + ".triggers.json"),
        ]).then(function (files) {
            const roster = files[0] as CampaignRoster,
                definition = files[1] as CampaignDefinition;
            if (!window.SOWCampaign || !window.SOWCampaignView)
                throw new Error("Campaign runtime is missing.");
            if (definition.episode_id !== episodeId)
                throw new Error("Campaign filename and episode ID do not match.");
            const result = window.SOWCampaign.validate(definition, roster, {
                hasText: hasText,
                getText: function (key: string) {
                    const value = typeof window.SOW_t === "function" ? window.SOW_t(key) : null;
                    if (!hasText(key) || !value || value === key || value === "[" + key + "]") return null;
                    return window.SOWCampaign.replaceFactionStoryNames(value, definition, roster);
                },
            });
            const describe = function (issue: { step?: string | null; field?: string; message: string }) {
                return (issue.step ? issue.step + (issue.field ? "." + issue.field : "") + ": " : "") + issue.message;
            };
            const blocking = result.errors.filter(window.SOWCampaign.blocksLoad);
            const advice = result.errors.filter(function (issue) {
                return !blocking.includes(issue);
            });
            if (advice.length) console.warn("[SOW CAMPAIGN] " + episodeId + " validator notes (not blocking):\n" + advice.map(describe).join("\n"));
            if (blocking.length) throw new Error(blocking.map(describe).join("\n"));
            return { roster: roster, definition: definition };
        });
        runtime.loading[episodeId] = request;
        function releaseRequest() {
            if (runtime.loading[episodeId] === request) delete runtime.loading[episodeId];
        }
        request.then(releaseRequest, releaseRequest);
        return request;
    }

    function showError(
        error: { message?: string } | string | null,
        episodeId: string,
        retryAction?: () => void,
        dismissAction?: () => void,
        messageKey = "tutorial.unavailable",
    ) {
        draftLaunch?.cancel();
        console.error("[SOW CAMPAIGN]", error);
        if (runtime.latestHud && runtime.latestHud.tutorial && runtime.latestHud.tutorial.active) {
            runtime.uiPaused = true;
            runtime.pausedAction = null;
            send("set_tutorial_paused", {
                paused: true,
                camera_only: runtime.cameraOnly,
                paused_action: null,
            });
        }
        const previous = document.getElementById("sow-campaign-error");
        if (previous) previous.remove();
        const focusBefore = document.activeElement;
        const panel = document.createElement("section");
        panel.id = "sow-campaign-error";
        panel.className = "sow-campaign-error";
        panel.setAttribute("role", "alertdialog");
        const message = document.createElement("p");
        message.textContent = tr(messageKey);
        const retry = document.createElement("button");
        retry.type = "button";
        retry.textContent = tr("tutorial.retry");
        retry.addEventListener("click", function () {
            panel.remove();
            runtime.failedEpisode = null;
            delete runtime.loading[episodeId];
            if (retryAction) {
                retryAction();
                return;
            }
            if (
                runtime.latestHud &&
                runtime.latestHud.tutorial &&
                runtime.latestHud.tutorial.active &&
                runtime.latestHud.tutorial.episode_id === episodeId
            ) {
                runtime.activating = null;
                activate(runtime.latestHud.tutorial, runtime.latestHud);
            } else startEpisode(episodeId, runtime.bootEpisode === episodeId);
        });
        panel.append(message, retry);
        if (dismissAction) {
            const dismiss = document.createElement("button");
            dismiss.type = "button";
            dismiss.textContent = tr("tutorial.continue");
            dismiss.addEventListener("click", function () {
                panel.remove();
                dismissAction();
                if (focusBefore instanceof HTMLElement && focusBefore.isConnected)
                    focusBefore.focus({ preventScroll: true });
            });
            panel.appendChild(dismiss);
        }
        document.body.appendChild(panel);
        retry.focus({ preventScroll: true });
    }

    function makeView() {
        if (runtime.view) runtime.view.destroy();
        if (!root.isConnected) document.body.appendChild(root);
        runtime.view = window.SOWCampaignView.mount(root, {
            translate: tr,
            asset: asset,
            roster: function () {
                return runtime.roster;
            },
            reducedMotion: function () {
                return Boolean(
                    runtime.latestHud &&
                    runtime.latestHud.settings &&
                    runtime.latestHud.settings.reduced_motion,
                );
            },
            onContinue: function () {
                runtime.pendingNextEpisode = null;
                continueScene();
            },
            onContinueNext: function (nextEpisodeId) {
                runtime.pendingNextEpisode = nextEpisodeId;
                continueScene();
            },
            onChoice: choose,
            onFocus: focusMarker,
            onHostCue: function (kind) {
                if (kind === "enter") playUiCue(AudioCue.UiModalOpen, 0, 0.35);
                else if (kind === "poke") playUiCue(AudioCue.UiClick, 0, 0.4);
                else if (kind === "nudge") playUiCue(AudioCue.UiToast, 0, 0.35);
                else if (kind === "celebrate") playUiCue(AudioCue.Victory, 0, 0.45);
                else if (kind === "say") playUiCue(AudioCue.Emote, 0, 0.5);
            },
        });
    }

    function startEpisode(
        episodeId: string,
        fromBoot: boolean,
        selectedHeroId?: string,
        preparedEpisode?: Promise<LoadedTutorialEpisode | null>,
    ) {
        episodeId = String(episodeId || "");
        const introDraftEpisode =
            menuUi.state?.campaign?.intro_hero_draft_episode || "deploy_ffa";
        if (episodeId === introDraftEpisode && !selectedHeroId) {
            if (fromBoot) runtime.bootEpisode = episodeId;
            openIntroHeroDraft(episodeId, fromBoot);
            return;
        }
        if (selectedHeroId) {
            runtime.draftLeaderId = selectedHeroId;
        }
        if (
            !/^[a-z][a-z0-9_]{0,63}$/.test(episodeId) ||
            runtime.starting === episodeId ||
            (runtime.active && runtime.episodeId === episodeId)
        )
            return;
        const deferAtlases = fromBoot && episodeId !== introDraftEpisode;
        window.SOW_TUTORIAL_FAST_BOOT = deferAtlases;
        window.SOW_TUTORIAL_INTRO_CONTINUED = !deferAtlases;
        window.SOW_TUTORIAL_RENDERER_UPGRADE_READY = !deferAtlases;
        clearTutorialCameraMove();
        menuGuide.pause();
        runtime.priorChoices = Object.create(null);
        runtime.lastUnlockCommand = null;
        runtime.dialogueResourceKey = null;
        runtime.dialogueGoldSnapshot = null;
        const generation = ++runtime.generation;
        runtime.starting = episodeId;
        runtime.failedEpisode = null;
        const error = document.getElementById("sow-campaign-error");
        if (error) error.remove();
        const episode = preparedEpisode
            ? preparedEpisode.then((data) => data ?? loadEpisode(episodeId))
            : loadEpisode(episodeId);
        episode
            .then(function (data) {
                if (generation !== runtime.generation) return;
                if (selectedHeroId) {
                    const pool = menuUi.state?.campaign?.intro_hero_draft_pool || [];
                    if (!pool.includes(selectedHeroId))
                        throw new Error("Selected hero is not in the intro draft pool.");
                    data.definition.settings = {
                        ...(data.definition.settings || {}),
                        player_leader: selectedHeroId,
                    };
                }
                runtime.episodeId = episodeId;
                runtime.roster = data.roster;
                runtime.definition = data.definition;
                runtime.machine = null;
                runtime.active = false;
                runtime.uiCounts = Object.create(null);
                runtime.councilConfigured = false;
                runtime.uiPaused = null;
                runtime.cameraOnly = null;
                runtime.pausedAction = null;
                runtime.observingAfterDefeat = false;
                runtime.hoverEvents = 0;
                runtime.cameraStepId = null;
                runtime.cameraTargetKey = null;
                runtime.cameraShotStepId = null;
                runtime.cameraFollow = null;
                clearCameraFocusRetry();
                runtime.cameraCues = [];
                runtime.cameraReactionTarget = null;
                runtime.expandFocusStepId = null;
                runtime.guideAutoFocusStepId = null;
                runtime.guideAutoFocusKey = null;
                runtime.hoveredEntityId = null;
                runtime.hoverStepId = null;
                runtime.hoverStepRecorded = false;
                runtime.markerId = undefined;
                runtime.markerAction = undefined;
                runtime.completionSent = false;
                runtime.analyticsStepId = null;
                runtime.analyticsStartedStepIds = new Set();
                runtime.analyticsCompletedStepIds = new Set();
                runtime.rewardedCues.clear();
                runtime.lastActionStepId = null;
                runtime.lastNukeGoldTopUpAt = 0;
                runtime.resolvedReactions = new Set();
                if (
                    !send("start_campaign_episode", {
                        episode_id: episodeId,
                        roster: data.roster,
                        match: data.definition.settings,
                    })
                ) {
                    throw new Error("Campaign could not reach the game.");
                }
            })
            .catch(function (reason) {
                if (generation === runtime.generation) {
                    runtime.completedSessionId = 0;
                    runtime.failedEpisode = episodeId;
                    showError(reason, episodeId);
                }
            })
            .then(function () {
                if (generation === runtime.generation) runtime.starting = null;
            });
        if (fromBoot) runtime.bootEpisode = episodeId;
    }

    function activate(tutorial: CampaignRecord, hud: CampaignRecord) {
        if (runtime.machine && runtime.episodeId === tutorial.episode_id) {
            runtime.latestHud = hud;
            update(hud);
            return;
        }
        const episodeId = String(tutorial.episode_id || "");
        if (runtime.failedEpisode === episodeId) return;
        if (runtime.activating === episodeId) return;
        runtime.activating = episodeId;
        const generation = runtime.generation;
        const episode =
            runtime.episodeId === episodeId && runtime.definition
                ? Promise.resolve({ definition: runtime.definition, roster: runtime.roster })
                : loadEpisode(episodeId);
        episode
            .then(function (data) {
                if (
                    generation !== runtime.generation ||
                    !runtime.latestHud ||
                    !runtime.latestHud.tutorial ||
                    runtime.latestHud.tutorial.episode_id !== episodeId
                )
                    return;
                if (runtime.machine && runtime.episodeId === episodeId) {
                    update(runtime.latestHud);
                    return;
                }
                runtime.episodeId = episodeId;
                runtime.roster = data.roster;
                runtime.definition = data.definition;
                runtime.lastPreDefeatTargets = null;
                runtime.campaignSessionId = Number(runtime.latestHud.tutorial.campaign_session_id) || 0;
                if (runtime.machine) runtime.machine.dispose();
                clearTutorialCameraMove();
                runtime.cameraCues = [];
                runtime.cameraReactionTarget = null;
                runtime.machine = window.SOWCampaign.create(
                    data.definition,
                    undefined,
                    data.roster,
                    undefined,
                    {
                        onStepComplete: applyStepEmote,
                        onSchoolComplete: function (celebration: CampaignSchoolCelebration) {
                            runtime.view?.celebrateSchool?.(celebration);
                            playUiCue(AudioCue.UiCelebrationFanfare, 0, 0.5);
                        },
                        onCameraCue: function (cue: CampaignRecord) {
                            runtime.cameraCues.push({
                                ...cue,
                                generation: runtime.generation,
                                session: runtime.campaignSessionId,
                            });
                        },
                        onExchangeLine: playExchangeLine,
                        onExchangeClear: clearExchangeLine,
                        onReactionComplete: completeCampaignReaction,
                    },
                );
                runtime.active = true;
                runtime.lastUnlockCommand = null;
                runtime.uiCounts = Object.create(null);
                runtime.councilConfigured = false;
                runtime.uiPaused = null;
                runtime.cameraOnly = null;
                runtime.pausedAction = null;
                runtime.hoverEvents = 0;
                runtime.cameraStepId = null;
                runtime.cameraTargetKey = null;
                runtime.cameraShotStepId = null;
                runtime.cameraFollow = null;
                clearCameraFocusRetry();
                runtime.expandFocusStepId = null;
                runtime.guideAutoFocusStepId = null;
                runtime.guideAutoFocusKey = null;
                const hovered = runtime.latestHud.hovered;
                runtime.hoveredEntityId =
                    hovered && !hovered.is_me && Number.isInteger(Number(hovered.id))
                        ? Number(hovered.id)
                        : null;
                runtime.hoverStepId = null;
                runtime.hoverStepRecorded = false;
                runtime.markerId = undefined;
                runtime.markerAction = undefined;
                runtime.completionSent = false;
                runtime.analyticsStepId = null;
                runtime.analyticsStartedStepIds = new Set();
                runtime.analyticsCompletedStepIds = new Set();
                runtime.rewardedCues.clear();
                runtime.lastActionStepId = null;
                runtime.lastNukeGoldTopUpAt = 0;
                runtime.resolvedReactions = new Set();
                makeView();
                update(runtime.latestHud);
                if (runtime.bootEpisode === episodeId) {
                    window.dispatchEvent(new CustomEvent("sow:boot-mark", { detail: "tutorial-ready" }));
                }
            })
            .catch(function (error) {
                if (generation === runtime.generation) {
                    runtime.failedEpisode = episodeId;
                    showError(error, episodeId);
                }
            })
            .then(function () {
                if (runtime.activating === episodeId) runtime.activating = null;
            });
    }

    function waitingForEmoteGuide(model: CampaignMachineView) {
        return Boolean(
            model &&
            model.waiting &&
            model.exchange &&
            model.exchange.presentation !== "dialogue" &&
            model.step &&
            ["objective", "guide"].includes(model.step.type),
        );
    }

    // After deployment, deploy_ffa_camera_focus sends the same action as Home and waits for
    // the camera to settle before the camera lesson begins. The lesson then asks the player
    // to zoom out, pan, zoom in, and press Home. Other automatic moves only frame a target
    // the player needs to act on. Rules and numbers: docs/campaign-authoring.md.
    function awayFromHome(target: string | null): target is string {
        return Boolean(target && target !== "player");
    }

    function resolveTutorialCamera(
        machineView: CampaignMachineView,
        hud: CampaignRecord,
        targetStep: CampaignStep,
        mainlineTarget: string | null,
        markerId: number | null,
        markerAction: "expand" | "attack" | null,
        precomputedAnchor?: TutorialAnchor | null,
    ) {
        const tutorial = hud.tutorial;
        const stepId = String(runtime.machine!.state.id || targetStep.id);
        if (runtime.cameraStepId === "deploy_ffa_expand" && stepId === "deploy_ffa_expand_watch") {
            // The first expansion order advances the lesson while its old target focus can
            // still be easing in native code. Stop that move as soon as the attack is issued.
            send("cancel_tutorial_camera_move");
        }
        runtime.cameraStepId = stepId;
        const cues = runtime.cameraCues;
        runtime.cameraCues = [];
        const session = Number(tutorial.campaign_session_id) || 0;
        const currentCues = cues.filter(
            (cue) => cue.generation === runtime.generation && cue.session === session,
        );
        const camera = tutorial.camera || {};
        const moving = camera.motion_active === true;
        // A step that asks for another hero's menu starts with every menu closed: an open building
        // card or panel counts as the player using the screen and would hold the camera back.
        if (
            targetStep.trigger?.type === "ui" &&
            targetStep.trigger.action === "map_menu_open" &&
            hud.map_menu?.open &&
            !targetMapMenuOpen(targetStep, hud) &&
            runtime.menuClosedStepId !== stepId
        ) {
            runtime.menuClosedStepId = stepId;
            send("close_map_context_menu");
        }
        const inputBusy = cameraInputActive(hud);
        if (typeof targetStep.camera?.follow === "boolean")
            runtime.cameraFollow = targetStep.camera.follow ? String(targetStep.camera.to || "") : null;
        if (stepId === "deploy_ffa_camera_focus") {
            runtime.cameraTargetKey = null;
            runtime.expandFocusStepId = null;
            runtime.guideAutoFocusKey = null;
            const atHome = hud.tutorial?.facts?.camera_home === true;
            if (!atHome && !moving && !inputBusy) {
                const now = Date.now();
                const elapsed = now - runtime.lastCameraFocusRetryAt;
                if (elapsed >= 250) {
                    if (send("center_camera")) {
                        runtime.cameraShotStepId = stepId;
                        runtime.lastCameraFocusRetryAt = now;
                    }
                } else if (
                    runtime.cameraFocusRetryTimer === null &&
                    typeof window.setTimeout === "function"
                ) {
                    const generation = runtime.generation;
                    runtime.cameraFocusRetryTimer = window.setTimeout(function () {
                        runtime.cameraFocusRetryTimer = null;
                        if (
                            runtime.generation === generation &&
                            runtime.active &&
                            runtime.machine?.state.id === "deploy_ffa_camera_focus" &&
                            runtime.latestHud
                        )
                            update(runtime.latestHud);
                    }, Math.max(20, 255 - elapsed));
                }
            }
            return;
        }
        clearCameraFocusRetry();
        const dialogueReaction = machineView.reactionData;
        const exchangeDialogue = machineView.exchange_phase === "dialogue" && machineView.exchange;
        const line = machineView.line || targetStep;
        const speaker = runtime.definition?.speakers?.[line.speaker || targetStep.speaker];
        const sceneDialogue = Boolean(
            targetStep.type === "scene" &&
            (targetStep.title_key ||
                targetStep.body_key ||
                targetStep.lines ||
                ["dialogue", "chapter", "celebration"].includes(targetStep.presentation || "")),
        );
        const dialogueTarget = dialogueReaction
            ? machineView.reactionTarget
            : exchangeDialogue
              ? speaker?.faction || "player"
              : sceneDialogue || targetStep.type === "choice"
                ? speaker?.faction || "player"
                : null;
        const dialogueActive = Boolean(
            dialogueReaction || exchangeDialogue || sceneDialogue || targetStep.type === "choice",
        );
        if (dialogueActive) {
            const dialogueStepCue = currentCues.find(
                (cue) => cue.kind === "step" && cue.stepId === stepId && cue.camera,
            );
            if (targetStep.camera && (dialogueStepCue || runtime.cameraShotStepId === stepId)) {
                runtime.cameraReactionTarget = stepId + ":camera";
                if (dialogueStepCue && !inputBusy)
                    syncCameraShot({ ...targetStep, camera: dialogueStepCue.camera }, hud);
            } else if (
                awayFromHome(dialogueTarget) &&
                runtime.cameraReactionTarget !== stepId + ":" + dialogueTarget
            ) {
                runtime.cameraReactionTarget = stepId + ":" + dialogueTarget;
                const anchor = cameraTargetAnchor({ marker: { target: dialogueTarget } }, hud);
                if (!inputBusy && anchor?.offscreen) {
                    const player = campaignPlayer(hud, dialogueTarget);
                    if (onMap(player)) {
                        const x = Number(player.centroid_x) + 0.5;
                        const y = Number(player.centroid_y) + 0.5;
                        const stillCurrent = function () {
                            const machine = runtime.machine;
                            const current = machine?.view();
                            return Boolean(
                                current &&
                                machine?.state.id === stepId &&
                                (dialogueReaction
                                    ? current.reactionInstance === machineView.reactionInstance &&
                                      current.reactionTarget === dialogueTarget
                                    : exchangeDialogue
                                      ? current.exchange_phase === "dialogue" &&
                                        current.exchange_token === machineView.exchange_token
                                      : current.step.id === targetStep.id),
                            );
                        };
                        scheduleContextCameraMove(
                            "dialogue:" + stepId + ":" + dialogueTarget,
                            stepId,
                            x,
                            y,
                            stillCurrent,
                        );
                    }
                }
            }
            runtime.cameraTargetKey = mainlineTarget ? stepId + ":" + mainlineTarget : null;
            runtime.expandFocusStepId = null;
            runtime.guideAutoFocusKey = null;
            return;
        }
        runtime.cameraReactionTarget = null;
        clearTutorialCameraMove("dialogue:");

        // `camera.follow` keeps the camera on `camera.to` across steps: `true` starts it, `false`
        // ends it, no key leaves it as it was. Pulled away by the player or by an order, the camera
        // eases back once their hands are off the map. It replaces the one-off shots and the
        // off-screen hand moves, and ends for good when the subject leaves the map.
        const followId = runtime.cameraFollow || "";
        const followed = followId ? campaignPlayer(hud, followId) : null;
        if (followId && !onMap(followed)) runtime.cameraFollow = null;
        else if (followed) {
            runtime.cameraTargetKey = null;
            runtime.expandFocusStepId = null;
            runtime.guideAutoFocusKey = null;
            const sentRecently =
                runtime.cameraFocusSentStepId === stepId &&
                Date.now() - runtime.cameraFocusSentAt < CAMERA_FOCUS_ACK_MS;
            if (
                !inputBusy &&
                !moving &&
                !sentRecently &&
                !anchorIsCentered(cameraTargetAnchor({ marker: { target: followId } }, hud), hud)
            ) {
                scheduleTutorialCameraMove(
                    "follow:" + stepId,
                    stepId,
                    homeReturnFields(Number(followed.centroid_x) + 0.5, Number(followed.centroid_y) + 0.5),
                    () => onMap(campaignPlayer(runtime.latestHud, followId)),
                );
            }
            return;
        }

        // Back from an interruption (an era offer): the lesson resumes, the camera stays where the
        // player left it.
        if (machineView.resumed === true) return;

        const currentStepCue = currentCues.find(
            (cue) => cue.kind === "step" && cue.stepId === stepId && cue.camera,
        );
        if (currentStepCue?.camera) {
            const radialTarget = [
                "map_request",
                "map_transfer",
                "map_alliance",
                "map_attack",
                "map_fleet",
                "emote_help",
                "emote_threat",
            ].includes(String(targetStep.guide?.target || ""));
            const shotAlreadyOpen = radialTarget ? targetMapMenuOpen(targetStep, hud) : false;
            if (!shotAlreadyOpen) {
                const shotPending =
                    runtime.cameraFocusTimer !== null &&
                    runtime.cameraFocusOwnerStepId === stepId &&
                    Boolean(runtime.cameraFocusKey?.startsWith("shot:"));
                if (!inputBusy && !shotPending) {
                    syncCameraShot({ ...targetStep, camera: currentStepCue.camera }, hud);
                }
                if (runtime.cameraShotStepId === stepId) {
                    runtime.cueRetries = 0;
                    runtime.cameraTargetKey = mainlineTarget ? stepId + ":" + mainlineTarget : null;
                    runtime.expandFocusStepId = null;
                    runtime.guideAutoFocusKey = null;
                    return;
                }
                if (shotPending || runtime.cueRetries++ < 60) {
                    runtime.cameraCues.push(currentStepCue);
                    return;
                }
                // Retries exhausted: fall through to marker/guide auto-focus instead of
                // dropping the camera move and stamping cameraTargetKey.
                runtime.cueRetries = 0;
            }
        }

        const passedStepCue = currentCues.find(
            (cue) => cue.kind === "step" && cue.camera && cue.target === mainlineTarget,
        );
        if (passedStepCue?.camera && !inputBusy && !moving && mainlineTarget) {
            syncCameraShot({ ...targetStep, camera: passedStepCue.camera }, hud);
            if (runtime.cameraShotStepId === stepId) {
                runtime.cameraTargetKey = stepId + ":" + mainlineTarget;
                runtime.expandFocusStepId = null;
                runtime.guideAutoFocusKey = null;
                return;
            }
        }

        const currentMarker = mainlineTarget && campaignPlayer(hud, mainlineTarget);
        const markerIsCurrent = Boolean(
            markerId !== null &&
            Number(tutorial.marker_player_id) === markerId &&
            currentMarker &&
            Number(currentMarker.id) === markerId,
        );
        const targetIsAlly = Boolean(
            currentMarker?.is_allied ||
                (mainlineTarget &&
                    Array.isArray(tutorial.facts?.live_allies) &&
                    tutorial.facts.live_allies.includes(mainlineTarget)),
        );
        if (
            !targetIsAlly &&
            usesPreciseAttackGuide(targetStep) &&
            window.matchMedia?.("(hover: none) and (pointer: coarse)")?.matches
        ) {
            // Wait for the current marker's actual legal tile, not an edge-clamped portrait.
            const action = markerIsCurrent ? tutorial.target_action_precise : null;
            if (action && ["attack", "expand", "attack_path"].includes(tutorial.target_action_mode)) {
                // The frontier can move during the pan. Focus the opponent once per step.
                const focusKey = "action:" + session + ":" + stepId + ":" + markerId;
                if (!action.offscreen) {
                    clearTutorialCameraMove("action:");
                } else if (!inputBusy && !moving && runtime.actionFocusKey !== focusKey) {
                    const x = Number(action.world_x);
                    const y = Number(action.world_y);
                    if (Number.isFinite(x) && Number.isFinite(y))
                        scheduleTutorialCameraMove(
                            focusKey,
                            stepId,
                            { x, y, shot: { kind: "tutorial_action", from_x: x, from_y: y, seconds: 1 } },
                            function () {
                                const latest = runtime.latestHud;
                                const current = latest?.tutorial?.target_action_precise;
                                if (!latest || latest.tutorial?.camera?.motion_active ||
                                    Number(latest.tutorial?.marker_player_id) !== markerId ||
                                    current?.tile_idx !== action.tile_idx || current?.offscreen !== true ||
                                    !["attack", "expand", "attack_path"].includes(latest.tutorial?.target_action_mode))
                                    return false;
                                runtime.actionFocusKey = focusKey;
                                return true;
                            },
                        );
                }
            }
            return;
        }
        runtime.actionFocusKey = null;
        clearTutorialCameraMove("action:");
        const isActiveBorderStep = [
            "deploy_ffa_expand_watch",
            "deploy_ffa_attack_tribe",
            "deploy_ffa_tribe_conquer",
            "deploy_ffa_dominate",
        ].includes(stepId);
        const isGuidedExpandStep = stepId === "deploy_ffa_expand";
        const expansionAction = Boolean(
            targetStep.guide?.kind === "world" && targetStep.guide.target === "expand" ||
            (markerIsCurrent &&
                ((markerAction === "expand" && tutorial.target_action_mode === "expand") ||
                    tutorial.target_action_mode === "attack_path")),
        );
        if (expansionAction && isActiveBorderStep) {
            // Never yank the camera while the player is actively watching or fighting along their border.
            runtime.expandFocusStepId = stepId;
            clearTutorialCameraMove("expand:");
            runtime.cameraTargetKey = mainlineTarget ? stepId + ":" + mainlineTarget : null;
            return;
        }
        if (expansionAction) {
            const target = tutorial.expand_target;
            // "Tap here to expand" takes the camera to the hand once per step, at Home's
            // scale at least: the camera school ends zoomed out on the whole world.
            const framed = function (latest: CampaignRecord | null | undefined) {
                const view = latest?.tutorial?.camera || {};
                const point = latest?.tutorial?.expand;
                if (!point || point.offscreen || !Number.isFinite(Number(point.x))) return false;
                if (!isGuidedExpandStep) return true;
                // Anchors are CSS pixels; the camera reports device pixels.
                const scale = Number(view.scale) || 1;
                const w = Number(view.width) / scale || window.innerWidth || 0;
                const h = Number(view.height) / scale || window.innerHeight || 0;
                return (
                    Number(view.zoom) >= 9.5 &&
                    Math.abs(Number(point.x) - w * 0.5) <= w * 0.28 &&
                    Math.abs(Number(point.y) - h * 0.5) <= h * 0.28
                );
            };
            if (framed(hud)) runtime.expandFocusStepId = stepId;
            else if (
                runtime.expandFocusStepId !== stepId &&
                !inputBusy &&
                !moving &&
                target &&
                Number.isFinite(Number(target.x)) &&
                Number.isFinite(Number(target.y))
            ) {
                const x = Number(target.x);
                const y = Number(target.y);
                scheduleTutorialCameraMove(
                    "expand:" + stepId,
                    stepId,
                    isGuidedExpandStep ? { x, y, readable: true } : focusWorldFields(x, y),
                    function () {
                        if (runtime.machine?.state.id !== stepId || framed(runtime.latestHud)) return false;
                        runtime.expandFocusStepId = stepId;
                        return true;
                    },
                );
            }
            runtime.cameraTargetKey = mainlineTarget ? stepId + ":" + mainlineTarget : null;
            return;
        }
        runtime.expandFocusStepId = null;
        clearTutorialCameraMove("expand:");

        const targetKey = mainlineTarget ? stepId + ":" + mainlineTarget : null;
        if (targetKey !== runtime.cameraTargetKey) {
            const anchor = mainlineTarget
                ? cameraTargetAnchor({ marker: { target: mainlineTarget } }, hud)
                : null;
            const player = mainlineTarget ? campaignPlayer(hud, mainlineTarget) : null;
            if (!anchor?.offscreen || isActiveBorderStep || !awayFromHome(mainlineTarget) || !onMap(player)) {
                runtime.cameraTargetKey = targetKey;
            } else if (!inputBusy && !moving) {
                scheduleContextCameraMove(
                    "marker:" + targetKey,
                    stepId,
                    Number(player.centroid_x) + 0.5,
                    Number(player.centroid_y) + 0.5,
                    function () {
                        const current = runtime.machine?.view();
                        const ok = Boolean(
                            runtime.machine?.state.id === stepId &&
                            current &&
                            !current.reactionData &&
                            current.exchange_phase !== "dialogue" &&
                            markerTargetFor(current.step) === mainlineTarget &&
                            cameraTargetAnchor(
                                { marker: { target: mainlineTarget } },
                                runtime.latestHud,
                            )?.offscreen,
                        );
                        if (ok) runtime.cameraTargetKey = targetKey;
                        return ok;
                    },
                );
            }
        }

        if (runtime.guideAutoFocusStepId !== stepId) {
            runtime.guideAutoFocusStepId = stepId;
            runtime.guideAutoFocusKey = null;
            clearTutorialCameraMove("guide:");
        }
        const isCameraLesson =
            targetStep.camera_only === true ||
            ["zoom_in", "zoom_out", "drag", "hover"].includes(targetStep.guide?.gesture || "") ||
            [
                "deploy_ffa_spawn",
                "deploy_ffa_countdown",
                "deploy_ffa_era_offer",
                "deploy_ffa_dominate",
            ].includes(stepId);
        // Placing a building is the moment to get close: the preview alone must not hold the camera back.
        const buildPlacing =
            Boolean(hud.building_placement) &&
            !hud.tutorial?.camera?.user_interacting &&
            !hud.map_menu &&
            !hud.transfer;
        if (!isCameraLesson && (!inputBusy || buildPlacing) && !moving) {
            const guideAnchor =
                precomputedAnchor !== undefined ? precomputedAnchor : anchorFor(targetStep, hud);
            const isWarshipSelectionGuide =
                stepId === "deploy_ffa_warship_select" &&
                targetStep.guide?.kind === "world" &&
                targetStep.guide.target === "warship";
            // The sailing wait tracks the hull: it is a waiting anchor, so it needs the same
            // framing pass as the selection guide to keep the ship on screen while it moves.
            const isWarshipSailGuide =
                stepId === "deploy_ffa_warship_arrive" &&
                targetStep.trigger?.type === "warship_arrived";
            const isWarshipGuide = isWarshipSelectionGuide || isWarshipSailGuide;
            const needsWarshipFrame =
                isWarshipGuide && !warshipGuideAnchorIsFramed(guideAnchor, hud);
            // Build and upgrade lessons take the camera to the building once, on screen or not,
            // and zoom in until districts draw (the native side picks the zoom from the LOD).
            const buildGuide =
                !guideAnchor?.conquestWhileWaiting &&
                ["build_site", "upgrade_building", "upgrade_structure"].includes(
                    String(targetStep.guide?.target),
                );
            const buildFocusKey =
                buildGuide &&
                guideAnchor &&
                Number.isFinite(Number(guideAnchor.worldX)) &&
                Number.isFinite(Number(guideAnchor.worldY))
                    ? buildPlacing
                        ? stepId + ":placing"
                        : stepId +
                      ":" +
                      Math.round(Number(guideAnchor.worldX) / 24) +
                      "," +
                      Math.round(Number(guideAnchor.worldY) / 24)
                    : null;
            const buildFocusPending = Boolean(buildFocusKey && runtime.guideAutoFocusKey !== buildFocusKey);
            if (guideAnchor && !guideAnchor.offscreen && !buildGuide && !isWarshipGuide) {
                runtime.guideAutoFocusKey = null;
            }
            if (
                guideAnchor &&
                (guideAnchor.offscreen || needsWarshipFrame || buildFocusPending) &&
                (!guideAnchor.waiting || isWarshipSailGuide) &&
                (!guideAnchor.control || isWarshipSailGuide) &&
                Number.isFinite(Number(guideAnchor.worldX)) &&
                Number.isFinite(Number(guideAnchor.worldY))
            ) {
                const wx = Number(guideAnchor.worldX);
                const wy = Number(guideAnchor.worldY);
                // A moving ship re-keys on a finer cell so the camera keeps up with it.
                const focusCell = isWarshipGuide ? 6 : 24;
                const baseGuideFocusKey =
                    buildGuide && buildPlacing
                        ? stepId + ":placing"
                        : stepId + ":" + Math.round(wx / focusCell) + "," + Math.round(wy / focusCell);
                const guideFocusKey =
                    buildGuide && guideAnchor.offscreen && !buildPlacing
                        ? baseGuideFocusKey + ":offscreen"
                        : baseGuideFocusKey;
                if (runtime.guideAutoFocusKey !== guideFocusKey || guideAnchor.refocus) {
                    if (isWarshipGuide) {
                        scheduleTutorialCameraMove(
                            "guide:" + guideFocusKey,
                            stepId,
                            { x: wx, y: wy, readable: true },
                            function () {
                                const latest = runtime.latestHud;
                                const current = runtime.machine?.view();
                                if (
                                    !latest ||
                                    !current ||
                                    latest.tutorial?.camera?.motion_active ||
                                    runtime.machine?.state.id !== stepId
                                ) {
                                    return false;
                                }
                                const liveAnchor = anchorFor(current.step, latest);
                                if (
                                    !liveAnchor ||
                                    warshipGuideAnchorIsFramed(liveAnchor, latest)
                                ) {
                                    return false;
                                }
                                runtime.guideAutoFocusKey = guideFocusKey;
                                return true;
                            },
                            WARSHIP_SELECT_CAMERA_DELAY_MS,
                        );
                    } else {
                        scheduleContextCameraMove(
                            "guide:" + guideFocusKey,
                            stepId,
                            wx,
                            wy,
                            function () {
                                const latest = runtime.latestHud;
                                const current = runtime.machine?.view();
                                if (
                                    !latest ||
                                    !current ||
                                    latest.tutorial?.camera?.motion_active ||
                                    runtime.machine?.state.id !== stepId
                                ) {
                                    return false;
                                }
                                const liveAnchor = anchorFor(current.step, latest);
                                // On screen, a build target is focused once per spot, not on every `refocus` tick.
                                if (
                                    !liveAnchor?.offscreen &&
                                    !(buildGuide && runtime.guideAutoFocusKey !== guideFocusKey)
                                )
                                    return false;
                                runtime.guideAutoFocusKey = guideFocusKey;
                                return true;
                            },
                            buildGuide,
                        );
                    }
                }
            }
        }

        if (inputBusy || moving || !mainlineTarget) return;
        const contactCue = currentCues.find(
            (cue) => cue.kind === "contact" && cue.target === mainlineTarget,
        );
        if (!contactCue) return;
        const anchor = cameraTargetAnchor({ marker: { target: mainlineTarget } }, hud);
        const player = campaignPlayer(hud, mainlineTarget);
        if (!anchor?.offscreen || !onMap(player)) return;
        scheduleContextCameraMove(
            "contact:" + contactCue.id,
            stepId,
            Number(player.centroid_x) + 0.5,
            Number(player.centroid_y) + 0.5,
            function () {
                const current = runtime.machine?.view();
                return Boolean(
                    runtime.machine?.state.id === stepId &&
                    current &&
                    !current.reactionData &&
                    current.exchange_phase !== "dialogue" &&
                    markerTargetFor(current.step) === mainlineTarget &&
                    cameraTargetAnchor(
                        { marker: { target: mainlineTarget } },
                        runtime.latestHud,
                    )?.offscreen,
                );
            },
        );
    }

    function update(hud: CampaignRecord | null) {
        if (
            !runtime.machine ||
            runtime.modalOpen ||
            document.hidden ||
            !hud ||
            !hud.tutorial ||
            !hud.tutorial.active
        )
            return;
        if (!root.isConnected) document.body.appendChild(root);
        const tutorial = hud.tutorial;
        const currentStep = runtime.machine.view().step;
        // Once the hand asks for a close, don't replace the button under the
        // player's finger with a dialogue when a building finishes.
        const closeGuide = runtime.closeGuide;
        if (closeGuide) {
            const button = closeGuide.control;
            if (closeGuide.step === currentStep.id && button.isConnected &&
                button.getClientRects().length && !button.closest(".hidden, .is-closing") &&
                !document.querySelector(".sow-era:not(.hidden)") && !tutorial.facts?.match_end &&
                !tutorial.facts?.eliminated_faction_ids?.includes("player") && window.SOWCampaignView) {
                redrawCampaign(runtime.machine.view(), {
                    ...window.SOWCampaignView.resolveUiAnchor(button), control: button, closePanel: true,
                });
                return;
            }
            runtime.closeGuide = null;
        }
        const stepChanged = runtime.hoverStepId !== currentStep.id;
        if (stepChanged) {
            runtime.hoverStepId = currentStep.id;
            runtime.hoverStepRecorded = false;
            runtime.hoverPointerAway = false;
            runtime.mapUiStepRecorded = false;
        }
        const hoveredEntityId =
            hud.hovered && !hud.hovered.is_me && Number.isInteger(Number(hud.hovered.id))
                ? Number(hud.hovered.id)
                : null;
        const hoverTarget =
            currentStep.trigger && currentStep.trigger.type === "hover" && currentStep.trigger.target;
        const tutorialTargetHovered = Boolean(tutorial.facts && tutorial.facts.tutorial_target_hovered);
        const nameplate = tutorial.nameplate;
        const hoverAnchor: TutorialAnchor | null =
            hoverTarget &&
            nameplate &&
            Number.isFinite(Number(nameplate.x)) &&
            Number.isFinite(Number(nameplate.y))
                ? { x: Number(nameplate.x), y: Number(nameplate.y) }
                : hoverTarget
                  ? cameraTargetAnchor(currentStep, hud)
                  : null;
        const pointer = tutorial.pointer;
        const pointerNearTarget = Boolean(
            hoverAnchor &&
            !hoverAnchor.offscreen &&
            pointer &&
            Number.isFinite(Number(pointer.x)) &&
            Number.isFinite(Number(pointer.y)) &&
            Math.hypot(Number(pointer.x) - hoverAnchor.x, Number(pointer.y) - hoverAnchor.y) <=
                HOVER_TARGET_RADIUS,
        );
        const hoverMatchesTarget =
            tutorialTargetHovered ||
            !hoverTarget ||
            (hud.players || []).some(function (player: CampaignRecord) {
                return (
                    player &&
                    Number(player.id) === hoveredEntityId &&
                    (hoverTarget === "player" ? player.is_me : player.campaign_faction_id === hoverTarget)
                );
            }) ||
            pointerNearTarget;
        const hoverDetected =
            tutorialTargetHovered || (hoveredEntityId !== null && hoverMatchesTarget) || pointerNearTarget;
        const machinimaMoving = Boolean(tutorial.facts && tutorial.facts.machinima_active);
        // The lesson is the player's gesture: a pointer already resting on the target when the step
        // opens must leave it and come back before the hover counts.
        if (!hoverDetected) runtime.hoverPointerAway = true;
        if (
            currentStep.trigger &&
            currentStep.trigger.type === "hover" &&
            !runtime.hoverStepRecorded &&
            !machinimaMoving &&
            hoverDetected &&
            runtime.hoverPointerAway
        ) {
            runtime.hoverStepRecorded = true;
            runtime.hoverEvents++;
        }
        runtime.hoveredEntityId = hoveredEntityId;
        const mapMenu = hud.map_menu;
        const selectedBuildingKind =
            mapMenu && mapMenu.view === "building_details" && mapMenu.building
                ? String(mapMenu.building.kind || "")
                : "";
        const outgoingAttacks: CampaignRecord[] = (Array.isArray(hud.operations) ? hud.operations : []).filter(
            (operation: CampaignRecord) => operation?.kind === "attack" && operation.direction === "outgoing",
        );
        const roleFor = (id: number | undefined) => id == null ? null :
            hud.players?.find((player: CampaignRecord) => player.id === id)?.campaign_faction_id;
        const facts = Object.assign({}, tutorial.facts || {}, {
            ready: tutorial.upgrade_buildings,
            busy: tutorial.upgrading_buildings,
            selected_building_id: selectedBuildingKind ? mapMenu.building.building_id : null,
            selected_nuke: hud.selected_nuke,
            menu_attack_enabled: Array.isArray(mapMenu?.actions)
                ? mapMenu.actions.includes("attack") &&
                    !mapMenu.items?.some((item: CampaignRecord) => item.action === "attack" && item.disabled)
                : undefined,
            betrayal_prompt: Boolean(hud.betrayal),
            menu_role: mapMenu?.open && mapMenu.view === "radial" ? roleFor(mapMenu.target_player_id) : null,
            transfer_role: roleFor(hud.transfer?.target_id),
            can_expand: !!tutorial.expand,
            placing: !!hud.building_placement,
            landing: !!tutorial.landing,
            strike_target: !!tutorial.rank_target_city,
            hover_events: runtime.hoverEvents,
            touch_controls: browserZoomInputMode() === "pinch" ? 1 : 0,
            selected_building_kind: selectedBuildingKind,
            attack_ratio: Number(hud.attack_ratio),
            council_mask: hud.era?.council_mask,
            target_action_mode: tutorial.target_action_mode,
            camera_motion_active: Boolean(tutorial.camera?.motion_active),
            rankings_second_clicked: Number(runtime.uiCounts.rankings_second || 0) > 0,
            council_open: Boolean(document.querySelector("#sow-hud .sow-policies:not(.hidden)")),
            council_configured: runtime.councilConfigured,
            // The player's own wilderness pushes, for the lesson that calls them back.
            expanding: outgoingAttacks.filter((operation) => operation.neutral && !operation.retreating).length,
            troops_returning: outgoingAttacks.filter((operation) => operation.retreating).length,
        });
        facts.resources_available = availableGold(hud) >= 1 || Number(facts.troops || 0) >= 1 ? 1 : 0;
        if (currentStep.trigger?.type === "ui" && !runtime.mapUiStepRecorded) {
            const mapAction = currentStep.trigger.action;
            const buildKind = BUILDING_PICK_TARGETS[mapAction];
            let mapActionComplete = Boolean(buildKind && hud.building_placement?.kind === buildKind);
            if (currentStep.marker?.target) {
                if (mapAction === "map_menu_open") mapActionComplete = targetMapMenuOpen(currentStep, hud);
                else if (mapAction === "map_transfer" || mapAction === "map_request") {
                    const transferTarget = targetPlayer(currentStep, hud);
                    mapActionComplete = Boolean(
                        transferTarget && hud.transfer &&
                        Number(hud.transfer.target_id) === Number(transferTarget.id),
                    );
                }
            } else if (mapAction === "hud_inbox" && hud.inbox_open === true) {
                mapActionComplete = true;
            }
            if (mapActionComplete) {
                runtime.uiCounts[mapAction] = (Number(runtime.uiCounts[mapAction]) || 0) + 1;
                runtime.mapUiStepRecorded = true;
            }
        }
        if (runtime.expiredResourceOffers.size > 0) {
            facts.resource_requests_expired_faction_ids = Array.from(runtime.expiredResourceOffers);
        }
        if (
            currentStep.trigger &&
            (currentStep.trigger.type === "camera_target" ||
                (currentStep.trigger.type === "zoom_in_complete" && currentStep.trigger.target))
        ) {
            const targetDistance = cameraTargetDistance(currentStep, hud);
            if (Number.isFinite(targetDistance)) facts.camera_target_distance = targetDistance;
        }
        const machineView = runtime.machine.update(facts, runtime.uiCounts);
        if (machineView.required_target_lost && !(facts.eliminated_faction_ids || []).includes("player")) {
            if (!document.getElementById("sow-campaign-error")) {
                showError(
                    "Required campaign target is no longer available.",
                    runtime.episodeId!,
                    () => restartEpisodeInPlace(),
                    undefined,
                    "tutorial.campaign_practice_retry",
                );
            }
            return;
        }
        const activeStepId = String(runtime.machine.state.id || machineView.step.id);
        if (runtime.cameraFocusTimer !== null && runtime.cameraFocusOwnerStepId !== activeStepId)
            clearTutorialCameraMove();
        const campaignSessionId = Number(tutorial.campaign_session_id) || 0;
        const preDefeatTargets = Array.isArray(machineView.pre_defeat_targets)
            ? machineView.pre_defeat_targets
            : [];
        const preDefeatKey = campaignSessionId + ":" + preDefeatTargets.slice().sort().join(",");
        if (
            campaignSessionId > 0 &&
            runtime.lastPreDefeatTargets !== preDefeatKey &&
            send("set_campaign_pre_defeat_targets", {
                faction_ids: preDefeatTargets,
                campaign_session_id: campaignSessionId,
            })
        ) {
            runtime.lastPreDefeatTargets = preDefeatKey;
        }
        const unlockCommandKey =
            campaignSessionId + ":" + JSON.stringify(machineView.unlocks || { buildings: {}, actions: [] });
        if (
            campaignSessionId > 0 &&
            runtime.lastUnlockCommand !== unlockCommandKey &&
            send("set_campaign_unlocks", {
                campaign_session_id: campaignSessionId,
                unlocks: machineView.unlocks || { buildings: {}, actions: [] },
            })
        ) {
            runtime.lastUnlockCommand = unlockCommandKey;
        }
        if (machineView.step) {
            const visibleStep = runtime.definition!.steps.find(function (step) {
                return step.id === machineView.step.id;
            });
            if (visibleStep && runtime.analyticsStepId !== visibleStep.id) {
                const previousStepId = runtime.analyticsStepId;
                if (!previousStepId) {
                    trackExperience("tutorial_start", { episode_id: runtime.episodeId });
                }
                if (
                    previousStepId &&
                    runtime.machine.state.completed.includes(previousStepId) &&
                    !runtime.analyticsCompletedStepIds.has(previousStepId)
                ) {
                    runtime.analyticsCompletedStepIds.add(previousStepId);
                    trackTutorialStep("complete", previousStepId);
                }
                runtime.analyticsStepId = visibleStep.id;
                if (!runtime.analyticsStartedStepIds.has(visibleStep.id)) {
                    runtime.analyticsStartedStepIds.add(visibleStep.id);
                    trackTutorialStep("start", visibleStep.id);
                }
            }
            if (
                machineView.done &&
                visibleStep &&
                runtime.machine.state.completed.includes(visibleStep.id) &&
                !runtime.analyticsCompletedStepIds.has(visibleStep.id)
            ) {
                runtime.analyticsCompletedStepIds.add(visibleStep.id);
                trackTutorialStep("complete", visibleStep.id);
            }
        }
        if (machineView.reactionData && machineView.reactionData.outcome) {
            resolveReaction(machineView.reactionData, machineView.reactionTarget, null, hud);
        }
        if (machineView.reactionData) {
            const faction = (hud.players || []).find(function (item: CampaignRecord) {
                return item && item.campaign_faction_id === machineView.reactionTarget;
            });
            if (faction) {
                const highlightId = Number(faction.id);
                if (Number.isInteger(highlightId) && runtime.reactionHighlightPlayerId !== highlightId) {
                    runtime.reactionHighlightPlayerId = highlightId;
                    send("set_dialog_border_highlight", { player_id: highlightId });
                }
            }
        } else {
            if (runtime.reactionHighlightPlayerId !== null) {
                runtime.reactionHighlightPlayerId = null;
                send("set_dialog_border_highlight", { player_id: null });
            }
        }
        if (machineView.choices && machineView.choices.length) {
            const hasResourceCosts = machineView.choices.some(function (choice: CampaignRecord) {
                return Number(choice.gold_cost || 0) > 0;
            });
            if (hasResourceCosts) {
                const choiceKey = machineView.reactionData
                    ? "reaction:" +
                      machineView.reactionData.id +
                      ":" +
                      String(machineView.reactionTarget || "")
                    : "step:" + String(machineView.step && machineView.step.id);
                if (runtime.dialogueResourceKey !== choiceKey || runtime.dialogueGoldSnapshot === null) {
                    runtime.dialogueResourceKey = choiceKey;
                    runtime.dialogueGoldSnapshot = Math.floor(Math.max(0, availableGold(hud)));
                }
                const gold = runtime.dialogueGoldSnapshot;
                machineView.choices = machineView.choices.map(function (choice: CampaignRecord) {
                    if (Number(choice.gold_cost || 0) <= 0) return choice;
                    return Object.assign({}, choice, {
                        gold_available: gold,
                        gold_insufficient: Number(choice.gold_cost || 0) > gold,
                    });
                });
            } else {
                runtime.dialogueResourceKey = null;
                runtime.dialogueGoldSnapshot = null;
            }
        } else {
            runtime.dialogueResourceKey = null;
            runtime.dialogueGoldSnapshot = null;
        }
        runtime.priorChoices = Object.assign(Object.create(null), runtime.machine.state.choices);
        if (machineView.step.id !== runtime.lastActionStepId) {
            runtime.lastActionStepId = machineView.step.id;
            if (Number.isFinite(machineView.step.attack_ratio_on_enter))
                send("set_attack_ratio", { ratio: machineView.step.attack_ratio_on_enter });
            if (machineView.step.campaign_attack_on_enter) {
                send("set_campaign_attack_permission", machineView.step.campaign_attack_on_enter);
            }
            if (machineView.step.campaign_halt_on_enter) {
                send("halt_campaign_faction", machineView.step.campaign_halt_on_enter);
            }
            // The faction answers the player's request after the delay the step sets, never on its own.
            const answer = machineView.step.campaign_answer_request;
            runtime.answerRequestDueAt = answer ? Date.now() + answer.after_ms : 0;
            if (answer) scheduleCampaignWake(machineView.step.id, answer.after_ms);
            if (machineView.step.campaign_offer_alliance_on_enter) runtime.lastAllianceOfferAt = 0;
            if (machineView.step.campaign_offer_resource_request_on_enter) {
                runtime.lastResourceOfferAt = 0;
                runtime.resourceDecisionEnteredAt = Date.now();
                runtime.sawResourceOffer = false;
                runtime.resourceOfferDisappearedAt = 0;
                scheduleCampaignWake(machineView.step.id, 15500);
            }
            if (machineView.step.campaign_nuke_on_enter) {
                const strike = machineView.step.campaign_nuke_on_enter;
                send("activate_campaign_nuke", {
                    attacker_faction_id: strike.attacker_faction_id,
                    covered: strike.covered === true,
                });
            }
            if (machineView.step.campaign_assault_on_enter) {
                const assault = machineView.step.campaign_assault_on_enter;
                send("activate_campaign_assault", {
                    ...(assault.attacker_faction_id
                        ? { attacker_faction_id: assault.attacker_faction_id }
                        : { attacker_team: assault.attacker_team }),
                    target_faction_id: assault.target,
                    preserve_relation: assault.preserve_relation === true,
                    reinforcement: assault.reinforcement || null,
                    hold_last_tile: assault.hold_last_tile === true,
                });
            }
            const goldSpec = tutorialGoldSpec(machineView.step);
            if (goldSpec) {
                runtime.lastNukeGoldTopUpAt = Date.now();
                runtime.lastGoldTopUpAt = Date.now();
                const shownUpgradePrice =
                    goldSpec.upgradeKind &&
                    hud.map_menu?.open &&
                    hud.map_menu.view === "building_details"
                        ? Number(hud.map_menu.upgrade?.cost)
                        : NaN;
                send("grant_campaign_gold", {
                    ...(goldSpec.nuclearKind ? { nuclear_kind: goldSpec.nuclearKind } : {}),
                    ...(goldSpec.buildingKind ? { building_kind: goldSpec.buildingKind } : {}),
                    ...(goldSpec.upgradeKind
                        ? {
                              upgrade_kind: goldSpec.upgradeKind,
                              ...(goldSpec.targetLevel ? { target_level: goldSpec.targetLevel } : {}),
                          }
                        : {}),
                    ...(Number.isFinite(shownUpgradePrice) && shownUpgradePrice > 0
                        ? { price: shownUpgradePrice }
                        : {}),
                    campaign_session_id: Number(tutorial.campaign_session_id),
                });
                scheduleCampaignWake(machineView.step.id, 1500);
            }
            const goldGrant = Number(machineView.step.grant_gold_on_enter);
            if (Number.isFinite(goldGrant) && goldGrant > 0 && !runtime.rewardedCues.has(machineView.step.id)) {
                if (machineView.objective) runtime.rewardedCues.add(machineView.step.id);
                send("grant_campaign_gold", {
                    amount: goldGrant,
                    campaign_session_id: Number(tutorial.campaign_session_id),
                });
            }
        }
        // An upgrade order is running: the card did its job, so the lesson sends the player back to the map.
        const waitKind =
            machineView.step.trigger?.type === "structure_level" ? machineView.step.trigger.kind : null;
        const waitCard = hud.map_menu;
        if (
            waitKind &&
            facts.busy?.[waitKind] &&
            waitCard?.open &&
            waitCard.view === "building_details" &&
            waitCard.building?.kind === waitKind &&
            runtime.panelClosedStepId !== machineView.step.id
        ) {
            runtime.panelClosedStepId = machineView.step.id;
            send("close_map_context_menu");
        }
        const offer = machineView.step.campaign_offer_alliance_on_enter;
        // The request card can expire or be dismissed; the faction asks again.
        if (
            offer &&
            !(facts.alliance_offer_faction_ids || []).includes(offer.faction_id) &&
            !(facts.live_allies || []).includes(offer.faction_id) &&
            Date.now() - runtime.lastAllianceOfferAt > 3000
        ) {
            runtime.lastAllianceOfferAt = Date.now();
            send("offer_campaign_alliance", {
                faction_id: offer.faction_id,
                campaign_session_id: Number(tutorial.campaign_session_id),
            });
        }
        const answerRequest = machineView.step.campaign_answer_request;
        if (answerRequest && runtime.answerRequestDueAt > 0) {
            if (Date.now() >= runtime.answerRequestDueAt) {
                runtime.answerRequestDueAt = 0;
                send("answer_campaign_request", {
                    faction_id: answerRequest.faction_id,
                    kind: answerRequest.kind,
                    accept: answerRequest.answer === "accept",
                    campaign_session_id: Number(tutorial.campaign_session_id),
                });
            } else scheduleCampaignWake(machineView.step.id, runtime.answerRequestDueAt - Date.now());
        }
        const resourceOffer = machineView.step.campaign_offer_resource_request_on_enter;
        if (
            resourceOffer &&
            !(facts.resource_requests_rejected_faction_ids || []).includes(resourceOffer.faction_id) &&
            !(facts.resource_requests_accepted_faction_ids || []).includes(resourceOffer.faction_id) &&
            !runtime.expiredResourceOffers.has(resourceOffer.faction_id) &&
            (facts.live_allies || []).includes(resourceOffer.faction_id)
        ) {
            const nowMs = Date.now();
            const activeOffer = (facts.resource_offer_faction_ids || []).includes(resourceOffer.faction_id);
            if (activeOffer) {
                runtime.sawResourceOffer = true;
                runtime.resourceOfferDisappearedAt = 0;
            } else if (runtime.sawResourceOffer) {
                if (!runtime.resourceOfferDisappearedAt) {
                    runtime.resourceOfferDisappearedAt = nowMs;
                    scheduleCampaignWake(machineView.step.id, 500);
                } else if (nowMs - runtime.resourceOfferDisappearedAt >= 450) {
                    runtime.expiredResourceOffers.add(resourceOffer.faction_id);
                    scheduleCampaignWake(machineView.step.id, 16);
                }
            } else if (
                runtime.resourceDecisionEnteredAt > 0 &&
                nowMs - runtime.resourceDecisionEnteredAt < 9000 &&
                nowMs - runtime.lastResourceOfferAt > 3000
            ) {
                runtime.lastResourceOfferAt = nowMs;
                send("offer_campaign_resource_request", {
                    faction_id: resourceOffer.faction_id,
                    campaign_session_id: Number(tutorial.campaign_session_id),
                });
            }
            if (
                !runtime.modalOpen &&
                runtime.resourceDecisionEnteredAt > 0 &&
                nowMs - runtime.resourceDecisionEnteredAt >= 15500
            ) {
                runtime.expiredResourceOffers.add(resourceOffer.faction_id);
                scheduleCampaignWake(machineView.step.id, 16);
            }
        }
        const liveLoanSeq = Number(tutorial.gold_loan_seq);
        if (Number.isFinite(liveLoanSeq)) {
            if (runtime.seenGoldLoanSeq === null) {
                runtime.seenGoldLoanSeq = liveLoanSeq;
            } else if (liveLoanSeq > runtime.seenGoldLoanSeq) {
                runtime.seenGoldLoanSeq = liveLoanSeq;
                const loanAmount = Number(tutorial.gold_loan_amount);
                if (Number.isFinite(loanAmount) && loanAmount >= 1) {
                    const lineIdx = runtime.goldLoanCount++ % 4;
                    runtime.view?.showGoldLoan?.(
                        tr("tutorial.campaign_gold_loan_" + lineIdx, {
                            gold: formatLoanGold(loanAmount),
                        }),
                    );
                }
            }
        }
        const liveGoldSpec = tutorialGoldSpec(machineView.step);
        if (liveGoldSpec && Date.now() - runtime.lastGoldTopUpAt >= 1500) {
            const liveGold = Number(hud.gold);
            let livePrice = NaN;
            if (liveGoldSpec.nuclearKind && liveGoldSpec.tierIdx != null) {
                livePrice = Number(hud.nuclear_prices?.[liveGoldSpec.tierIdx]);
            } else if (liveGoldSpec.costKey) {
                const placing = hud.building_placement;
                livePrice =
                    placing && placing.kind === liveGoldSpec.buildingKind && Number.isFinite(Number(placing.cost))
                        ? Number(placing.cost)
                        : Number(hud.building_costs?.[liveGoldSpec.costKey]);
            } else if (liveGoldSpec.upgradeKind && hud.map_menu?.open && hud.map_menu.view === "building_details") {
                const upgradeCost = Number(hud.map_menu.upgrade?.cost);
                if (Number.isFinite(upgradeCost)) livePrice = upgradeCost;
            }
            if (
                Number.isFinite(livePrice) &&
                livePrice > 0 &&
                Number.isFinite(liveGold) &&
                liveGold < livePrice
            ) {
                runtime.lastGoldTopUpAt = Date.now();
                runtime.lastNukeGoldTopUpAt = Date.now();
                send("grant_campaign_gold", {
                    price: livePrice,
                    ...(liveGoldSpec.nuclearKind ? { nuclear_kind: liveGoldSpec.nuclearKind } : {}),
                    ...(liveGoldSpec.buildingKind ? { building_kind: liveGoldSpec.buildingKind } : {}),
                    ...(liveGoldSpec.upgradeKind
                        ? {
                              upgrade_kind: liveGoldSpec.upgradeKind,
                              ...(liveGoldSpec.targetLevel ? { target_level: liveGoldSpec.targetLevel } : {}),
                          }
                        : {}),
                    campaign_session_id: Number(tutorial.campaign_session_id),
                });
            }
        }
        if (!runtime.observingAfterDefeat && (facts.eliminated_faction_ids || []).includes("player")) {
            runtime.observingAfterDefeat = true;
            send("continue_observing");
            showDefeatModal(hud, tutorial);
        }
        const targetStep = machineView.step;
        const freeExploration =
            targetStep.camera_only === true ||
            (targetStep.trigger && ["camera_target", "hover"].includes(targetStep.trigger.type));
        const mainlineTarget = freeExploration ? null : markerTargetFor(targetStep);
        const expressions = campaignBaseExpressions(runtime.definition!, tutorial.facts || {});
        const currentView = machineView;
        const line = currentView.line || currentView.step;
        const portraitExpression = line.portrait_expression || currentView.step.portrait_expression;
        const portraitSpeaker = (runtime.definition!.speakers || {})[
            line.speaker || currentView.step.speaker
        ];
        if (portraitExpression && portraitSpeaker)
            expressions[portraitSpeaker.faction || "player"] = portraitExpression;
        const expressionsKey = JSON.stringify([tutorial.campaign_session_id, expressions]);
        if (runtime.lastAvatarExpressions !== expressionsKey) {
            runtime.lastAvatarExpressions = expressionsKey;
            send("set_campaign_avatar_expressions", {
                expressions,
                campaign_session_id: Number(tutorial.campaign_session_id),
            });
        }
        let markerId = null;
        const exchangeSpeaker =
            machineView.exchange && runtime.definition!.speakers[machineView.exchange.speaker];
        const markerTarget =
            machineView.exchange_phase === "dialogue" && exchangeSpeaker
                ? exchangeSpeaker.faction || "player"
                : markerTargetFor(machineView.step);
        if (markerTarget) {
            const marked = campaignPlayer(hud, markerTarget);
            if (marked && Number.isInteger(Number(marked.id))) markerId = Number(marked.id);
        }
        const borderAttack =
            TUTORIAL_BORDER_ATTACK_STEPS.includes(machineView.step.id) && !machineView.exchange;
        if (borderAttack && Number(tutorial.assault_owner) > 0) markerId = Number(tutorial.assault_owner);
        const guideTarget = machineView.step.guide;
        const guideTrigger = machineView.step.trigger;
        const markerAction =
            markerId !== null &&
            machineView.exchange_phase !== "dialogue" &&
            guideTarget?.kind === "world" &&
            (borderAttack || ["target_action", "nameplate", "player", "expand"].includes(guideTarget.target)) &&
            guideTrigger &&
            ["attack", "contact", "defeated", "eliminated"].includes(guideTrigger.type)
                ? guideTrigger.type === "contact"
                    ? "expand"
                    : "attack"
                : null;
        const focus = machineView.focus || "";
        if (markerId !== runtime.markerId || markerAction !== runtime.markerAction || focus !== runtime.markerFocus) {
            runtime.markerFocus = focus;
            runtime.markerId = markerId;
            runtime.markerAction = markerAction;
            send("set_tutorial_marker", { player_id: markerId, action: markerAction, focus });
        }
        const resolvedAnchor = !runtime.modalOpen ? anchorFor(targetStep, hud) : null;
        if (
            runtime.episodeId === "deploy_ffa" &&
            // A wait never sticks to a close button: the panel closes on its own when the
            // order lands (patrol), so the hand must keep following the real objective.
            targetStep.guide &&
            resolvedAnchor?.closePanel &&
            resolvedAnchor.control
        ) {
            runtime.closeGuide = { step: targetStep.id, control: resolvedAnchor.control };
        }
        resolveTutorialCamera(
            machineView,
            hud,
            targetStep,
            mainlineTarget,
            markerId,
            markerAction,
            resolvedAnchor,
        );
        syncTutorialPause(machineView);
        syncTransferGuide(machineView.step);
        if (!runtime.modalOpen) {
            redrawCampaign(machineView, resolvedAnchor);
            if (machineView.waiting) {
                scheduleCampaignWake(
                    machineView.step.id,
                    Number.isFinite(machineView.timer_remaining_ms)
                        ? Math.min(machineView.wait_remaining_ms, machineView.timer_remaining_ms)
                        : machineView.wait_remaining_ms,
                );
            } else if (!resolvedAnchor?.cityPendingAdvance) {
                clearStepRevealTimer();
            }
            if (!machineView.waiting && Number.isFinite(machineView.timer_remaining_ms))
                scheduleCampaignWake(machineView.step.id, machineView.timer_remaining_ms);
        }
        if (machineView.done && !runtime.completionSent) {
            runtime.completionSent = true;
            const nextEpisodeId = runtime.pendingNextEpisode;
            runtime.pendingNextEpisode = null;
            try {
                window.CrazyGames?.SDK?.game?.happytime?.();
            } catch {}
            trackExperience("campaign_episode_complete", { episode_id: runtime.episodeId });
            send("complete_campaign_episode", {
                episode_id: runtime.episodeId,
                stay_in_campaign: Boolean(nextEpisodeId),
            });
            if (nextEpisodeId) {
                runtime.completedSessionId =
                    Number(tutorial.campaign_session_id) || runtime.campaignSessionId || 0;
                runtime.active = false;
                runtime.cameraCues = [];
                runtime.latestHud = null;
                if (runtime.view) runtime.view.render(null);
                if (runtime.machine) {
                    runtime.machine.dispose();
                    runtime.machine = null;
                }
                clearStepRevealTimer();
                syncTransferGuide(null);
                startEpisode(nextEpisodeId, false);
                return;
            }
        }
    }

    const menuGuide = createMenuGuide({ root, tr, asset, send, anchorFor, renderContext });
    window.SOW_menu_guide = menuGuide;

    // One emote path for every line: a named emote is shown over the speaker (the player, or the faction the
    // speaker plays) with its own line (pinned when emote_pinned), and "clear" releases the current one.
    // A step's or response's emote runs when it completes; exchange lines run as they play.
    function applyStepEmote(step: CampaignStep) {
        if (step.emote) applyEmote(step);
    }

    function applyEmote(step: CampaignStep) {
        const kind = step.emote === "clear" ? null : step.emote;
        const speaker =
            runtime.definition && runtime.definition.speakers && runtime.definition.speakers[step.speaker];
        const factionId = speaker && speaker.faction;
        const tutorial = runtime.latestHud && runtime.latestHud.tutorial;
        const fields = {
            kind: kind,
            pinned: step.emote_pinned === true,
            ...(factionId ? { faction_id: factionId } : {}),
        };
        if (kind && tutorial)
            Object.assign(fields, {
                token: "story:" + runtime.generation + ":" + ++runtime.emoteSerial,
                campaign_session_id: Number(tutorial.campaign_session_id) || 0,
                message: step.emote_text_key ? tr(step.emote_text_key) : undefined,
            });
        send("tutorial_emote", fields);
    }

    function playExchangeLine(line: CampaignRecord, token: string | number) {
        const hud = runtime.latestHud,
            tutorial = hud && hud.tutorial;
        const nativeToken = (Number(runtime.generation) || 0) + ":" + token;
        const speaker = runtime.definition && runtime.definition.speakers[line.speaker];
        const faction = (speaker && speaker.faction) || "player";
        const player = hud && campaignPlayer(hud, faction);
        if (!player || !onMap(player) || player.manual_emote_active) return "unavailable";
        if ((tutorial!.emote_tokens || []).includes(nativeToken)) return true;
        const existing = runtime.exchangeCues.get(faction);
        if (existing && existing.token === token) return "pending";
        if (existing) clearExchangeLine(existing.line, existing.token);
        const cue = {
            token: token,
            nativeToken: nativeToken,
            line: line,
            faction: faction,
            session: Number(tutorial!.campaign_session_id),
        };
        runtime.exchangeCues.set(faction, cue);
        if (
            !send("tutorial_emote", {
                kind: line.emote,
                token: nativeToken,
                campaign_session_id: cue.session,
                message: line.emote_text_key ? tr(line.emote_text_key) : undefined,
                ...(faction !== "player" ? { faction_id: faction } : {}),
            })
        ) {
            if (runtime.exchangeCues.get(faction) === cue) runtime.exchangeCues.delete(faction);
            return "unavailable";
        }
        return false;
    }

    function clearExchangeLine(_line: CampaignRecord, token: string | number) {
        for (const [faction, cue] of runtime.exchangeCues) {
            if (cue.token !== token) continue;
            send("tutorial_emote", {
                kind: null,
                token: cue.nativeToken,
                campaign_session_id: cue.session,
                ...(cue.faction !== "player" ? { faction_id: cue.faction } : {}),
            });
            runtime.exchangeCues.delete(faction);
            return;
        }
    }

    function completeCampaignReaction(reaction: CampaignRecord, target: string) {
        if (reaction.when.type === "pre_defeat")
            send("continue_campaign_pre_defeat", {
                faction_id: target,
                campaign_session_id: runtime.campaignSessionId,
            });
    }

    function continueScene() {
        if (!runtime.machine) return;
        const step = runtime.machine.view().step;
        if (runtime.machine.advance(null, step.id)) {
            if (
                window.SOW_TUTORIAL_FAST_BOOT &&
                !window.SOW_TUTORIAL_INTRO_CONTINUED &&
                runtime.bootEpisode === runtime.episodeId
            ) {
                window.SOW_TUTORIAL_INTRO_CONTINUED = true;
                window.SOW_TUTORIAL_FAST_BOOT = false;
                void window.SOW_loadTextAtlases?.();
                const generation = runtime.generation;
                const episodeId = runtime.episodeId;
                window.setTimeout(function () {
                    if (generation === runtime.generation && runtime.bootEpisode === episodeId)
                        window.SOW_TUTORIAL_RENDERER_UPGRADE_READY = true;
                }, 120);
            }
            playUiCue(AudioCue.UiCampaignStep);
            update(runtime.latestHud);
        }
    }

    function choose(choiceId: string) {
        if (!runtime.machine) return;
        runtime.dialogueResourceKey = null;
        runtime.dialogueGoldSnapshot = null;
        const model = runtime.machine.view();
        const step = model.step;
        const isDialogChoice = Boolean(model.reactionData || (step && step.type === "choice"));
        if (model.reactionData) {
            let answer = (model.reactionData.choices || []).find(function (choice: CampaignRecord) {
                return choice.id === choiceId;
            });
            if (!answer) return;
            if (
                answer.relation === "allied" &&
                Number(answer.gold_cost || 0) > availableGold(runtime.latestHud)
            ) {
                answer = (model.reactionData.choices || []).find(function (choice: CampaignRecord) {
                    return choice.relation !== "allied" && Number(choice.gold_cost || 0) === 0;
                });
                if (!answer) return;
                choiceId = answer.id;
            }
            if (!resolveReaction(model.reactionData, model.reactionTarget, answer, runtime.latestHud)) return;
        }
        if (runtime.machine.advance(choiceId, step.id)) {
            playUiCue(AudioCue.UiCampaignStep);
            if (isDialogChoice) trackExperience("tutorial_dialog_choice");
            update(runtime.latestHud);
        }
    }

    function resolveReaction(
        reaction: CampaignRecord,
        targetName: string,
        choice: CampaignRecord | null,
        hud: CampaignRecord | null,
    ) {
        const outcome = choice ? choice.relation : reaction.outcome;
        if (!outcome) return true;
        const key = reaction.id + "@" + targetName;
        if (runtime.resolvedReactions.has(key)) return true;
        const target = ((hud && hud.players) || []).find(function (player: CampaignRecord) {
            return player && player.campaign_faction_id === targetName;
        });
        const human = ((hud && hud.players) || []).find(function (player: CampaignRecord) {
            return player && player.is_me;
        });
        const goldCost = Number(choice ? choice.gold_cost || 0 : reaction.gold_cost || 0);
        if (!target || !human || availableGold(hud) < goldCost) return false;
        if (
            !send("resolve_campaign_diplomacy", {
                target_player_id: Number(target.id),
                relation: outcome,
                gold_cost: goldCost,
            })
        )
            return false;
        runtime.resolvedReactions.add(key);
        return true;
    }

    function focusMarker() {
        const hud = runtime.latestHud;
        if (!hud || !runtime.machine) return;
        clearTutorialCameraMove();
        const step = runtime.machine.view().step;
        const anchor = anchorFor(step, hud);
        if (anchor && Number.isFinite(Number(anchor.worldX)) && Number.isFinite(Number(anchor.worldY))) {
            send("focus_world", { x: Number(anchor.worldX), y: Number(anchor.worldY) });
            return;
        }
        const target = markerTargetFor(step);
        const player =
            target === "player"
                ? (hud.players || []).find(function (item: CampaignRecord) {
                      return item && item.is_me;
                  })
                : (hud.players || []).find(function (item: CampaignRecord) {
                      return item && item.campaign_faction_id === target;
                  });
        if (player) send("focus_player", { player_id: Number(player.id) });
    }

    function syncTutorialPause(machineView: CampaignMachineView | null) {
        const paused = Boolean(machineView && machineView.paused);
        const cameraOnly = Boolean(paused && machineView && machineView.step.camera_only === true);
        const pausedAction = paused && machineView ? machineView.paused_action || null : null;
        if (
            paused !== runtime.uiPaused ||
            cameraOnly !== runtime.cameraOnly ||
            pausedAction !== runtime.pausedAction
        ) {
            runtime.uiPaused = paused;
            runtime.cameraOnly = cameraOnly;
            runtime.pausedAction = pausedAction;
            send("set_tutorial_paused", {
                paused: paused,
                camera_only: cameraOnly,
                paused_action: pausedAction,
            });
        }
    }

    function modalChanged() {
        const modal = document.getElementById("sow-hud-surrender-modal");
        const open = Boolean(modal && !modal.classList.contains("hidden"));
        if (open === runtime.modalOpen) return;
        runtime.modalOpen = open;
        if (runtime.machine) runtime.machine.setPaused(open || Boolean(document.hidden));
        if (open) {
            runtime.cameraCues = [];
            clearStepRevealTimer();
            runtime.uiPaused = true;
            runtime.pausedAction = null;
            send("set_tutorial_paused", {
                paused: true,
                camera_only: runtime.cameraOnly,
                paused_action: null,
            });
            root.hidden = true;
        } else if (runtime.machine) {
            if (runtime.latestHud) update(runtime.latestHud);
        }
    }

    // A guided control inside a panel that is still animating in is measured mid-transform, since
    // getBoundingClientRect() includes it. Only a HUD or pointer update measures again, so once the
    // animations above the control end, run one more update to land the hand on the settled control.
    function redrawWhenAnimationsEnd(control: Element | null | undefined) {
        if (!control || typeof control.getAnimations !== "function") return;
        const running: Animation[] = [];
        for (let node: Element | null = control; node; node = node.parentElement) {
            for (const animation of node.getAnimations()) {
                // Infinite pulses never end, and a finished fill is no longer running.
                const infinite = animation.effect?.getComputedTiming().iterations === Infinity;
                if (animation.playState === "running" && !infinite) running.push(animation);
            }
        }
        if (!running.length) return;
        Promise.all(running.map((animation) => animation.finished.catch(() => undefined))).then(() => {
            if (runtime.latestHud) update(runtime.latestHud);
        });
    }

    // Single owner keeping FocusPanel + hand locked to moving or resizing guided controls
    // (placement panel shifts, image/font loads, sheet resizes) without per-step special cases.
    let guidedResizeObserver: ResizeObserver | null = null;
    let guidedObservedKey = "";
    let guidedObservedRectKey = "";
    function rectSignature(el: Element): string {
        const r = el.getBoundingClientRect();
        return `${Math.round(r.left * 2)},${Math.round(r.top * 2)},${Math.round(r.width * 2)},${Math.round(r.height * 2)}`;
    }
    function observeGuidedControl(control: Element | null | undefined) {
        if (!control || typeof ResizeObserver !== "function") {
            if (guidedResizeObserver) guidedResizeObserver.disconnect();
            guidedObservedKey = "";
            guidedObservedRectKey = "";
            return;
        }
        const host = control.closest("#sow-hud-placement-panel, .sow-hud__sheet, .sow-era");
        const targets = host && host !== control ? [control, host] : [control];
        const key = targets.map((el) => el.tagName + "#" + el.id + "." + el.className).join("|");
        if (guidedObservedControlRef === control && guidedObservedKey === key) {
            guidedObservedRectKey = rectSignature(control);
            return;
        }
        if (!guidedResizeObserver) {
            guidedResizeObserver = new ResizeObserver(() => {
                const liveControl = guidedObservedControlRef;
                if (!liveControl || !liveControl.isConnected || !runtime.latestHud) return;
                const nextRect = rectSignature(liveControl);
                if (nextRect === guidedObservedRectKey) return;
                guidedObservedRectKey = nextRect;
                redrawCampaign();
            });
        } else {
            guidedResizeObserver.disconnect();
        }
        guidedObservedControlRef = control;
        guidedObservedKey = key;
        guidedObservedRectKey = rectSignature(control);
        targets.forEach((el) => guidedResizeObserver!.observe(el));
    }
    let guidedObservedControlRef: Element | null = null;

    function redrawCampaign(currentView?: CampaignMachineView, precomputedAnchor?: TutorialAnchor | null) {
        if (!runtime.machine || !runtime.view || runtime.modalOpen) return;
        if (!runtime.latestHud) return;
        const model = currentView || runtime.machine.view();
        if (model.waiting && !model.holding && !waitingForEmoteGuide(model)) {
            observeGuidedControl(null);
            runtime.view.render(null);
        } else {
            revealGuidedUiTarget(model.step);
            const anchor =
                precomputedAnchor !== undefined
                    ? precomputedAnchor
                    : anchorFor(model.step, runtime.latestHud);
            const context = renderContext(model.step, runtime.latestHud, anchor, model);
            const camera = runtime.latestHud.tutorial?.camera;
            const motionActive = camera?.motion_active === true;
            if (motionActive && runtime.cameraFocusSentStepId) {
                runtime.cameraFocusSentStepId = null;
                runtime.cameraFocusSentAt = 0;
            }
            const cameraMovePending = Boolean(
                runtime.cameraFocusTimer !== null &&
                runtime.cameraFocusOwnerStepId === model.step.id,
            );
            const cameraMoveAwaitingStart = Boolean(
                runtime.cameraFocusSentStepId === model.step.id &&
                Date.now() - runtime.cameraFocusSentAt < CAMERA_FOCUS_ACK_MS &&
                !camera?.user_interacting,
            );
            if (
                anchor &&
                !anchor.control &&
                (motionActive || cameraMovePending || cameraMoveAwaitingStart)
            ) {
                context.deferFocus = true;
            }
            runtime.view.render(model, context);
            observeGuidedControl(anchor?.control);
            redrawWhenAnimationsEnd(anchor?.control);
        }
    }
    window.addEventListener(
        "resize",
        function () {
            runtime.guidedScrollStepId = null;
            redrawCampaign();
        },
        { passive: true },
    );
    hudRoot?.addEventListener("scroll", (event) => {
        if (event.target instanceof Element && event.target.matches(".sow-hud__building-sheet-body"))
            redrawCampaign();
    }, { capture: true, passive: true });
    // A refresh or closed tab runs no game code. Leave a flag the next boot reads as "exited the tutorial".
    const abandonKey = "sow_tutorial_abandoned";
    const flagAbandoned = function (on: boolean) {
        try {
            if (on && runtime.active && runtime.episodeId === "deploy_ffa" && !introFinished())
                window.localStorage?.setItem(abandonKey, "1");
            else if (!on) window.localStorage?.removeItem(abandonKey);
        } catch {}
    };
    window.addEventListener("pagehide", function () { flagAbandoned(true); });
    window.addEventListener("pageshow", function () { flagAbandoned(false); });
    document.addEventListener("visibilitychange", function () {
        if (!runtime.machine) return;
        if (document.hidden) runtime.cameraCues = [];
        runtime.machine.setPaused(Boolean(document.hidden) || Boolean(runtime.modalOpen));
        clearStepRevealTimer();
        if (!document.hidden && !runtime.modalOpen && runtime.latestHud) update(runtime.latestHud);
    });

    if (hudRoot && typeof MutationObserver !== "undefined") {
        runtime.modalObserver = new MutationObserver(modalChanged);
        runtime.modalObserver!.observe(hudRoot, {
            subtree: true,
            attributes: true,
            attributeFilter: ["class"],
        });
    }

    function rememberAttackRatioGuidePosition(event: Event) {
        if (!runtime.machine) return;
        const step = runtime.machine.view().step;
        if (
            step.guide?.kind !== "ui" ||
            step.guide.target !== "attack_ratio" ||
            step.trigger?.type !== "ui" ||
            step.trigger.action !== "attack_ratio"
        )
            return;
        const slider = window.SOWCampaignView.resolveUiTarget(
            "attack_ratio",
            document,
            runtime.episodeId || undefined,
        );
        if (!(slider instanceof HTMLInputElement) || slider !== event.target) return;
        slider.dataset.tutorialAttackRatioStep = step.id;
        slider.dataset.tutorialAttackRatioPrevious = slider.value;
    }

    function recordUiAction(event: Event) {
        if (!runtime.machine) return;
        const eventTarget = event.target;
        if (eventTarget instanceof Node && root.contains(eventTarget)) return;
        let changed = false;
        const currentStep = runtime.machine.view().step;
        if (currentStep.id.startsWith("deploy_ffa_betrayal_attack_") && event.type === "click" &&
            eventTarget instanceof Element) {
            const command = eventTarget.closest<HTMLElement>("[data-command]")?.dataset.command;
            if (command === "cancel_betrayal") runtime.uiCounts.betrayal_cancelled = 1;
            if (command === "confirm_betrayal") runtime.uiCounts.betrayal_confirmed = 1;
        }
        const attackRatioGuide =
            currentStep.guide?.kind === "ui" &&
            currentStep.guide.target === "attack_ratio" &&
            currentStep.trigger?.type === "ui" &&
            currentStep.trigger.action === "attack_ratio";
        const candidateKeys = new Set<string>();
        [
            currentStep.guide?.target,
            currentStep.trigger?.action,
            "rankings",
            "rankings_second",
            "hud_council",
            "hud_council_nukes_on",
            "hud_council_close",
            "attack_ratio",
        ].forEach(function (candidate) {
            if (candidate && window.SOWCampaign.UI_TARGETS[candidate]) candidateKeys.add(candidate);
        });
        candidateKeys.forEach(function (key) {
            // Placement and targeted map actions count only after the HUD confirms them.
            if (
                BUILDING_PICK_TARGETS[key] ||
                key === "map_menu_open" ||
                ((key === "map_transfer" || key === "map_request") &&
                    currentStep &&
                    currentStep.marker &&
                    currentStep.trigger &&
                    currentStep.trigger.type === "ui" &&
                    currentStep.trigger.action === key)
            )
                return;
            const control = window.SOWCampaignView.resolveUiTarget(
                key,
                document,
                runtime.episodeId || undefined,
                runtime.latestHud?.tutorial?.facts,
            );
            const actionEvent =
                key === "attack_ratio" ? "input" : control?.matches("input") ? "change" : "click";
            if (
                key === "attack_ratio" &&
                attackRatioGuide &&
                event.type === "input" &&
                control instanceof HTMLInputElement &&
                eventTarget === control
            ) {
                const targetRatio = Number(currentStep.trigger.value);
                const targetValue = targetRatio * 100;
                const min = Number(control.min);
                const max = Number(control.max);
                const stepSize = Number(control.step) || 1;
                const snappedValue = min + Math.round((targetValue - min) / stepSize) * stepSize;
                const currentValue = Number(control.value);
                const previousValue =
                    control.dataset.tutorialAttackRatioStep === currentStep.id
                        ? Number(control.dataset.tutorialAttackRatioPrevious)
                        : NaN;
                const nearTarget = Math.abs(currentValue - targetValue) <= Math.max(3, stepSize);
                const movingToward =
                    Number.isFinite(previousValue) &&
                    Math.abs(currentValue - targetValue) < Math.abs(previousValue - targetValue);
                const crossedTarget =
                    Number.isFinite(previousValue) &&
                    previousValue !== targetValue &&
                    ((previousValue < targetValue && currentValue >= targetValue) ||
                        (previousValue > targetValue && currentValue <= targetValue));
                const targetReachable =
                    targetValue >= min &&
                    targetValue <= max &&
                    Math.abs(snappedValue / 100 - targetRatio) < 0.005;
                const shouldSnap =
                    currentStep.id !== "deploy_ffa_ratio" &&
                    ((nearTarget &&
                        (!Number.isFinite(previousValue) ||
                            movingToward ||
                            currentValue === snappedValue)) ||
                        crossedTarget);
                if (
                    targetReachable &&
                    shouldSnap
                ) {
                    control.value = String(snappedValue);
                }
                control.dataset.tutorialAttackRatioStep = currentStep.id;
                control.dataset.tutorialAttackRatioPrevious = control.value;
            }
            const nameplateCenterClick =
                key === "hud_center_camera" &&
                event.type === "click" &&
                eventTarget instanceof Element &&
                Boolean(eventTarget.closest('#sow-hud-nameplate[data-command="center_camera"]'));
            if (
                event.type === actionEvent &&
                ((control &&
                    !control.matches(":disabled") &&
                    control.getClientRects().length &&
                    eventTarget instanceof Node &&
                    (control === eventTarget || control.contains(eventTarget))) ||
                    nameplateCenterClick)
            ) {
                runtime.uiCounts[key] = (runtime.uiCounts[key] || 0) + 1;
                changed = true;
            }
        });
        if (
            currentStep.id === "deploy_ffa_automator_config" &&
            event.type === "click" &&
            eventTarget instanceof Element &&
            eventTarget.closest("#sow-hud .sow-policies .sow-council__preset")
        ) {
            runtime.councilConfigured = true;
            changed = true;
        }
        if (
            event.type === "click" &&
            eventTarget instanceof Element &&
            eventTarget.closest(".sow-hud__era-entry, .sow-policies__close, .sow-policies")
        ) {
            window.requestAnimationFrame(function () {
                if (runtime.active && runtime.latestHud) update(runtime.latestHud);
            });
        }
        if (changed && runtime.active && runtime.latestHud) {
            if (currentStep.id === "deploy_ffa_home") {
                // The capture listener runs before the HUD sends CenterCamera.
                // Let the next game frame publish its motion, even when already centered.
                scheduleCampaignWake(currentStep.id, 80);
            } else update(runtime.latestHud);
        }
    }
    document.addEventListener("pointerdown", rememberAttackRatioGuidePosition, true);
    document.addEventListener("keydown", function (event: KeyboardEvent) {
        rememberAttackRatioGuidePosition(event);
        if (
            event.key === "Escape" &&
            runtime.active &&
            document.querySelector("#sow-hud .sow-policies:not(.hidden)")
        ) {
            window.requestAnimationFrame(function () {
                if (runtime.active && runtime.latestHud) update(runtime.latestHud);
            });
        }
    }, true);
    ["click", "input", "change"].forEach(function (type) {
        document.addEventListener(type, recordUiAction, true);
    });

    window.SOW_startCampaignEpisode = function (episodeId: string) {
        startEpisode(episodeId, false);
    };
    window.SOW_tutorial_exit_context = tutorialExitContext;
    window.SOW_tutorial_menu_state_update = function (state: CampaignRecord) {
        const phase = state && state.phase;
        if (phase !== "MainMenu") menuGuide.pause();
        if (phase === "MainMenu" && runtime.lastPhase !== "MainMenu" && !(state && state.boot_campaign)) {
            const nextEpisodeId = runtime.pendingNextEpisode;
            runtime.pendingNextEpisode = null;
            reset();
            if (nextEpisodeId) {
                draftLaunch?.cancel();
                runtime.lastPhase = phase;
                startEpisode(nextEpisodeId, false);
                return;
            }
        }
        runtime.lastPhase = phase;
        if (state) draftLaunch?.update(state);
        if (state && state.boot_campaign && runtime.bootEpisode !== state.boot_campaign)
            startEpisode(state.boot_campaign, true);
    };
    window.SOW_tutorial_mover_update = function () {
        if (!runtime.active || runtime.modalOpen || !runtime.machine || !runtime.latestHud) return;
        const step = runtime.machine.view().step;
        const tutorial = runtime.latestHud.tutorial;
        const guide = step?.guide;
        if (!tutorial || !guide) return;
        if (
            runtime.latestHud.building_placement &&
            !runtime.latestHud.building_placement.pending
        ) {
            redrawCampaign();
            return;
        }
        if (guide.kind !== "world") return;
        let point: CampaignRecord | null = null;
        if (guide.target === "landing" && Number(tutorial.facts?.boats_in_flight || 0) > 0) {
            point = tutorial.active_boat;
        } else if (guide.target === "warship") {
            point = tutorial.warship;
        } else if (guide.target === "second_place_city" && step.trigger?.type === "nuke_landed") {
            point = tutorial.active_nuke;
        } else {
            return;
        }
        if (
            point &&
            Number.isFinite(Number(point.x)) &&
            Number.isFinite(Number(point.y)) &&
            runtime.view?.repositionGuide?.(Number(point.x), Number(point.y))
        ) {
            return;
        }
        redrawCampaign();
    };
    window.SOW_tutorial_state_update = function (state: CampaignRecord) {
        if (!state || state.phase !== "MainMenu") menuGuide.pause();
        const hud = state && state.phase === "Playing" ? state.hud : null;
        const tutorial = hud && hud.tutorial;
        if (!tutorial || !tutorial.active) {
            runtime.cameraCues = [];
            runtime.latestHud = null;
            if (runtime.view) runtime.view.render(null);
            if (runtime.machine && state && state.phase === "MainMenu") reset();
            return;
        }
        if (
            runtime.completedSessionId &&
            Number(tutorial.campaign_session_id) === runtime.completedSessionId
        ) {
            return;
        }
        if (
            runtime.completedSessionId &&
            Number(tutorial.campaign_session_id) !== runtime.completedSessionId
        ) {
            runtime.completedSessionId = 0;
        }
        if (state.settings) hud.settings = state.settings;
        runtime.latestHud = hud;
        if (!runtime.machine || runtime.episodeId !== tutorial.episode_id) activate(tutorial, hud);
        else update(hud);
    };
    window.addEventListener("sow:locale-change", function () {
        if (runtime.machine && runtime.latestHud) update(runtime.latestHud);
    });

    function reset() {
        window.SOW_TUTORIAL_FAST_BOOT = false;
        window.SOW_TUTORIAL_INTRO_CONTINUED = true;
        window.SOW_TUTORIAL_RENDERER_UPGRADE_READY = true;
        if (runtime.campaignSessionId > 0)
            send("set_campaign_pre_defeat_targets", {
                faction_ids: [],
                campaign_session_id: runtime.campaignSessionId,
            });
        runtime.generation++;
        clearTutorialCameraMove();
        if (runtime.machine) runtime.machine.dispose();
        clearStepRevealTimer();
        observeGuidedControl(null);
        guidedObservedControlRef = null;
        syncTransferGuide(null);
        runtime.priorChoices = Object.create(null);
        removeDefeatModal();
        runtime.episodeId = null;
        runtime.closeGuide = null;
        runtime.draftLeaderId = null;
        runtime.roster = null;
        runtime.definition = null;
        runtime.machine = null;
        runtime.exchangeCues.clear();
        runtime.lastPreDefeatTargets = null;
        runtime.campaignSessionId = 0;
        runtime.completedSessionId = 0;
        runtime.pendingNextEpisode = null;
        runtime.active = false;
        runtime.starting = null;
        runtime.activating = null;
        runtime.bootEpisode = null;
        runtime.cameraReactionTarget = null;
        if (runtime.reactionHighlightPlayerId !== null) {
            runtime.reactionHighlightPlayerId = null;
            send("set_dialog_border_highlight", { player_id: null });
        }
        runtime.latestHud = null;
        runtime.uiPaused = false;
        runtime.councilConfigured = false;
        runtime.cameraOnly = false;
        runtime.pausedAction = null;
        runtime.cameraStepId = null;
        runtime.cameraTargetKey = null;
        runtime.cameraShotStepId = null;
        runtime.cameraFollow = null;
        clearCameraFocusRetry();
        runtime.cameraCues = [];
        runtime.expandFocusStepId = null;
        runtime.guideAutoFocusStepId = null;
        runtime.guideAutoFocusKey = null;
        runtime.hoverEvents = 0;
        runtime.hoveredEntityId = null;
        runtime.hoverStepId = null;
        runtime.hoverStepRecorded = false;
        runtime.modalOpen = false;
        runtime.completionSent = false;
        runtime.resolvedReactions = new Set();
        runtime.rewardedCues.clear();
        runtime.lastActionStepId = null;
        runtime.lastNukeGoldTopUpAt = 0;
        runtime.lastGoldTopUpAt = 0;
        runtime.seenGoldLoanSeq = null;
        runtime.goldLoanCount = 0;
        runtime.lastResourceOfferAt = 0;
        runtime.resourceDecisionEnteredAt = 0;
        runtime.sawResourceOffer = false;
        runtime.resourceOfferDisappearedAt = 0;
        runtime.expiredResourceOffers.clear();
        runtime.failedEpisode = null;
        runtime.lastUnlockCommand = null;
        runtime.markerId = undefined;
        runtime.markerAction = undefined;
        if (runtime.view) {
            runtime.view.destroy();
            runtime.view = null;
        }
        const error = document.getElementById("sow-campaign-error");
        if (error) error.remove();
    }
})();
