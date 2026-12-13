import { rankEmblem, rankLabel, rankTier, renderRankedDuel } from "./main_menu.ranked.ts";
import { avatarBackgroundCss, avatarImageAttribute, setAvatarImage } from "./avatar-presentation.ts";
import {
    asset,
    avatarImage,
    currentLeaderSelection,
    esc,
    findLobby,
    formatMapName,
    leaderArtSlug,
    leaderArtUrl,
    leaderById,
    leaderDisplayName,
    lobbyThumb,
    localizedText,
    mapInfo,
    mapRegion,
    menuIcon,
    menuUi,
    openCustomRoomsCount,
    renderHeroBriefing,
    renderRegionFilterDropdown,
    root,
    send,
    teamDisplayName,
} from "./main_menu.core.ts";
import {
    isLowEndGpuTier,
    normalizeLobbyModeTone,
    pickLobbyTransitionFx,
    planLobbyCardTransition,
    predecodeImageUrl,
    renderKineticText,
    splitStatusCountdownParts,
    syncOdometerValue,
    tokenizeKineticMapTitle,
    triggerChipFlipLock,
    type LobbyCardSnapshot,
    type LobbyCardTransitionPlan,
    type LobbyTransitionFx,
} from "./main_menu.motion.ts";
import { activeScreenPanel } from "./main_menu.shell.ts";
import type {
    MenuCampaignEpisode,
    MenuCustomGameConfig,
    MenuLobby,
    MenuLobbyPlayer,
    MenuState,
} from "./main_menu.state.ts";
import { renderCommandPanel, renderFeedback } from "./main_menu.surfaces.ts";

// Lobby-facing screens: Home, Browser, Create, and Queue.

function publicLobbies(includeMatchmaking: boolean) {
    return (menuUi.state!.lobbies || []).filter(function (lobby) {
        if (includeMatchmaking) return lobby.kind === "Matchmaking";
        return lobby.kind === "Custom" && !lobby.is_private;
    });
}

export function lobbyStatusText(lobby: MenuLobby) {
    return lobby.is_counting_down
        ? SOW_t("lobbies.starting_in", { seconds: Math.ceil(lobby.timer_secs || 0) })
        : SOW_t("lobbies.waiting_for_players");
}

function gameModeLabel(mode: string) {
    const keys: Record<string, string> = {
        FFA: "lobbies.free_for_all",
        Teams: "lobbies.teams_two",
        Coop: "lobbies.coop",
        PvE: "lobbies.coop",
        HumansVsNations: "lobbies.coop",
        hvn: "lobbies.coop",
        hnv: "lobbies.coop",
        Matchmaking: "lobbies.matchmaking",
    };
    const key = keys[mode];
    return key ? SOW_t(key) : String(mode || "");
}

const lobbyThumbnailCache: Record<string, Promise<string> | undefined> = Object.create(null);

interface LobbyThumbnailTask {
    url: string;
    image: HTMLImageElement;
    resolve: (url: string) => void;
    reject: (error: Event) => void;
}

const lobbyThumbnailQueue: LobbyThumbnailTask[] = [];
let lobbyThumbnailLoading = false;
const lobbyArtObserverByRoot = new WeakMap<Element, IntersectionObserver>();
const lobbyArtObserverByImage = new WeakMap<HTMLImageElement, IntersectionObserver>();
let lobbyViewportArtObserver: IntersectionObserver | null = null;

function pumpLobbyThumbnailQueue() {
    if (lobbyThumbnailLoading) return;
    const task = lobbyThumbnailQueue.shift();
    if (!task) return;
    lobbyThumbnailLoading = true;
    let settled = false;
    const finish = (error?: Event) => {
        if (settled) return;
        settled = true;
        let decoded = Promise.resolve();
        if (!error && typeof task.image.decode === "function") {
            try {
                decoded = task.image.decode().catch(() => undefined);
            } catch {
                decoded = Promise.resolve();
            }
        }
        decoded.then(() => {
            task.image.onload = null;
            task.image.onerror = null;
            lobbyThumbnailLoading = false;
            if (error) task.reject(error);
            else task.resolve(task.url);
            window.setTimeout(pumpLobbyThumbnailQueue, 16);
        });
    };
    task.image.onload = () => finish();
    task.image.onerror = () => finish(new Event("error"));
    task.image.decoding = "async";
    task.image.loading = "eager";
    task.image.src = task.url;
    if (task.image.complete && task.image.naturalWidth > 0) {
        Promise.resolve().then(() => finish());
    }
}

function preloadLobbyThumbnailUrl(url: string): Promise<string> {
    const cached = lobbyThumbnailCache[url];
    if (cached) return cached;
    const image = new Image();
    const preload = new Promise<string>(function (resolve, reject) {
        lobbyThumbnailQueue.push({ url, image, resolve, reject });
        pumpLobbyThumbnailQueue();
    });
    lobbyThumbnailCache[url] = preload;
    void preload.catch(() => {
        if (lobbyThumbnailCache[url] === preload) delete lobbyThumbnailCache[url];
    });
    return preload;
}

function preloadLobbyThumbnail(lobby: MenuLobby) {
    return preloadLobbyThumbnailUrl(lobbyThumb(lobby));
}

function loadLobbyCardArt(image: HTMLImageElement) {
    const url = image.dataset.thumbSrc;
    if (!url || image.dataset.thumbState) return;
    image.dataset.thumbState = "loading";
    image.dataset.thumbLoadingUrl = url;
    preloadLobbyThumbnailUrl(url)
        .then(() => {
            if (
                !image.isConnected ||
                image.dataset.thumbSrc !== url ||
                image.dataset.thumbLoadingUrl !== url
            ) return;
            image.loading = "eager";
            image.src = url;
            image.dataset.thumbState = "loaded";
            delete image.dataset.thumbLoadingUrl;
        })
        .catch(() => {
            if (
                !image.isConnected ||
                image.dataset.thumbSrc !== url ||
                image.dataset.thumbLoadingUrl !== url
            ) return;
            image.dataset.thumbState = "error";
            delete image.dataset.thumbLoadingUrl;
            image.classList.add("is-art-missing");
        });
}

function observeLobbyCardArt(card: HTMLElement) {
    const image = card.querySelector<HTMLImageElement>(".sow-menu__lobby-art--current");
    if (!image || image.dataset.thumbState || !image.dataset.thumbSrc || lobbyArtObserverByImage.has(image)) return;
    if (typeof IntersectionObserver === "undefined") {
        loadLobbyCardArt(image);
        return;
    }

    const scrollRoot = image.closest<HTMLElement>(".sow-browser__public");
    let observer: IntersectionObserver;
    if (scrollRoot) {
        observer = lobbyArtObserverByRoot.get(scrollRoot) || new IntersectionObserver(
            (entries, currentObserver) => {
                entries.forEach((entry) => {
                    if (!entry.isIntersecting) return;
                    const target = entry.target as HTMLImageElement;
                    currentObserver.unobserve(target);
                    lobbyArtObserverByImage.delete(target);
                    loadLobbyCardArt(target);
                });
            },
            { root: scrollRoot, rootMargin: "160px 0px", threshold: 0.01 },
        );
        lobbyArtObserverByRoot.set(scrollRoot, observer);
    } else {
        if (!lobbyViewportArtObserver) {
            lobbyViewportArtObserver = new IntersectionObserver(
                (entries, currentObserver) => {
                    entries.forEach((entry) => {
                        if (!entry.isIntersecting) return;
                        const target = entry.target as HTMLImageElement;
                        currentObserver.unobserve(target);
                        lobbyArtObserverByImage.delete(target);
                        loadLobbyCardArt(target);
                    });
                },
                { rootMargin: "160px 0px", threshold: 0.01 },
            );
        }
        observer = lobbyViewportArtObserver;
    }
    lobbyArtObserverByImage.set(image, observer);
    observer.observe(image);
}

function unobserveLobbyCardArt(card: HTMLElement) {
    const image = card.querySelector<HTMLImageElement>(".sow-menu__lobby-art--current");
    const observer = image ? lobbyArtObserverByImage.get(image) : undefined;
    if (!image || !observer) return;
    observer.unobserve(image);
    lobbyArtObserverByImage.delete(image);
}

function lobbyLabel(snapshot: LobbyCardSnapshot) {
    return (
        `${snapshot.modeLabel} ${snapshot.mapLabel} ${snapshot.numPlayers}/${snapshot.maxPlayers}` +
        ` ${snapshot.statusText}`
    );
}

const THUMB_SYNC_TIMEOUT_MS = 240;
const MATCHMAKING_VACANCY_GRACE_MS = 1800;
const FX_SETTLE_MS = 520;
const SLOT_CLEANUP_MS = 340;
const LOBBY_ENTER_STAGGER_MS = 64;
const LOBBY_ENTER_STAGGER_CAP = 21;
const LOBBY_EXIT_DURATION_MS = 210;

interface LobbyCardState {
    snapshot: LobbyCardSnapshot;
    transitionGen: number;
    etaGen: number;
    countGen: number;
    fxIndex: number;
    timers: Set<number>;
    vacancyTimer: number | null;
}

const lobbyCardStates = new WeakMap<HTMLElement, LobbyCardState>();
const leavingCardTimers = new WeakMap<HTMLElement, number>();
const pendingEmptyTimers = new WeakMap<HTMLElement, number>();

function isLobbyMotionReduced(): boolean {
    if (menuUi.state && menuUi.state.settings && menuUi.state.settings.reduced_motion) return true;
    if (root && root.dataset && root.dataset.reducedMotion === "true") return true;
    if (typeof window !== "undefined" && typeof window.matchMedia === "function") {
        return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    }
    return false;
}

function shouldAnimateCard(): boolean {
    return !isLobbyMotionReduced() && !(typeof document !== "undefined" && document.hidden);
}

function scheduleCardTimer(state: LobbyCardState, fn: () => void, ms: number): number {
    const id = window.setTimeout(function () {
        state.timers.delete(id);
        fn();
    }, Math.max(0, ms));
    state.timers.add(id);
    return id;
}

function cancelCardTimer(state: LobbyCardState, id: number): void {
    window.clearTimeout(id);
    state.timers.delete(id);
}

function clearCardTimers(state: LobbyCardState): void {
    state.timers.forEach(function (id) {
        window.clearTimeout(id);
    });
    state.timers.clear();
}

function clearVacancyTimer(card: HTMLElement, state?: LobbyCardState): void {
    const cardState = state || lobbyCardStates.get(card);
    if (cardState && cardState.vacancyTimer !== null) {
        window.clearTimeout(cardState.vacancyTimer);
        cardState.vacancyTimer = null;
    }
    if (card.dataset.lobbyVacancy === "1") {
        delete card.dataset.lobbyVacancy;
    }
}

function buildLobbySnapshot(lobby: MenuLobby): LobbyCardSnapshot {
    const gameMode = String(lobby.game_mode || "FFA");
    const statusText = lobbyStatusText(lobby);
    const statusParts = splitStatusCountdownParts(statusText);
    return {
        id: Number(lobby.id) || 0,
        kind: String(lobby.kind || "Custom"),
        mapName: String(lobby.map_name || "world"),
        mapLabel: String(lobby.title || formatMapName(lobby)),
        mapDetail: formatMapName(lobby),
        gameMode,
        modeTone: normalizeLobbyModeTone(gameMode),
        modeLabel: gameModeLabel(gameMode),
        statusText,
        statusNumeric: statusParts ? statusParts.numeric : null,
        isCountingDown: Boolean(lobby.is_counting_down),
        timerSecs: Math.ceil(Number(lobby.timer_secs) || 0),
        numPlayers: Math.max(0, Number(lobby.num_players) || 0),
        maxPlayers: Math.max(0, Number(lobby.max_players) || 0),
        hasPassword: Boolean(lobby.has_password),
    };
}

function readSnapshotFromDom(card: HTMLElement): LobbyCardSnapshot {
    const modeText = card.querySelector("[data-lobby-mode]")?.textContent?.trim() || "";
    const mapLabel = card.querySelector("[data-lobby-map]")?.textContent?.trim() || "";
    const mapDetail = card.querySelector("[data-lobby-map-detail]")?.textContent?.trim() || mapLabel;
    const statusEl = card.querySelector<HTMLElement>("[data-lobby-status-for]");
    const statusText = statusEl?.textContent?.trim() || "";
    const statusParts = splitStatusCountdownParts(statusText);
    const curRaw = card.querySelector("[data-count-cur]")?.textContent;
    const maxRaw = card.querySelector("[data-count-max]")?.textContent;
    let numPlayers = 0;
    let maxPlayers = 0;
    if (curRaw !== undefined && maxRaw !== undefined) {
        numPlayers = Math.max(0, Number(curRaw.trim()) || 0);
        maxPlayers = Math.max(0, Number(maxRaw.trim()) || 0);
    } else {
        const parts = (card.querySelector("[data-lobby-count]")?.textContent || "").split("/");
        numPlayers = Math.max(0, Number(parts[0]?.trim()) || 0);
        maxPlayers = Math.max(0, Number(parts[1]?.trim()) || 0);
    }
    const numericSecs = statusParts ? parseInt(statusParts.numeric, 10) || 0 : 0;
    return {
        id: Number(card.dataset.lobbyId) || 0,
        kind: String(card.dataset.lobbyKind || "Custom"),
        mapName: String(card.dataset.mapName || "world"),
        mapLabel,
        mapDetail,
        gameMode: modeText,
        modeTone: normalizeLobbyModeTone(card.dataset.lobbyModeTone || modeText),
        modeLabel: modeText,
        statusText,
        statusNumeric: statusParts ? statusParts.numeric : null,
        isCountingDown: statusParts !== null,
        timerSecs: numericSecs,
        numPlayers,
        maxPlayers,
        hasPassword: Boolean(card.querySelector(".sow-menu__lobby-lock")),
    };
}

function ensureLobbyCardState(card: HTMLElement): LobbyCardState {
    let state = lobbyCardStates.get(card);
    if (!state) {
        state = {
            snapshot: readSnapshotFromDom(card),
            transitionGen: 0,
            etaGen: 0,
            countGen: 0,
            fxIndex: 0,
            timers: new Set<number>(),
            vacancyTimer: null,
        };
        lobbyCardStates.set(card, state);
    }
    return state;
}

function renderSlotMarkup(text: string, extraAttrs = ""): string {
    return (
        "<span class='sow-lobby-slot'" +
        (extraAttrs ? " " + extraAttrs : "") +
        "><span class='sow-lobby-slot__val'>" +
        esc(text) +
        "</span></span>"
    );
}

function renderEtaInnerMarkup(statusText: string): string {
    const parts = splitStatusCountdownParts(statusText);
    if (!parts) {
        return renderSlotMarkup(statusText, "data-slot-track");
    }
    return (
        "<span class='sow-lobby-eta'>" +
        "<span class='sow-lobby-eta__pre'>" +
        esc(parts.prefix) +
        "</span>" +
        "<span class='sow-lobby-slot sow-lobby-eta__num' data-eta-num><span class='sow-lobby-slot__val'>" +
        esc(parts.numeric) +
        "</span></span>" +
        "<span class='sow-lobby-eta__post'>" +
        esc(parts.suffix) +
        "</span>" +
        "</span>"
    );
}

function renderLobbyCard(lobby: MenuLobby, snap: LobbyCardSnapshot) {
    const etaUrgent = snap.isCountingDown && snap.timerSecs > 0 && snap.timerSecs <= 5;
    const nearFull = snap.maxPlayers > 0 && snap.numPlayers / snap.maxPlayers >= 0.8;
    const isFull = snap.maxPlayers > 0 && snap.numPlayers >= snap.maxPlayers;
    const interactionAttrs = isFull
        ? "role='group' tabindex='-1' aria-disabled='true'"
        : "role='button' tabindex='0' data-command='join_lobby'";
    const lock = lobby.has_password
        ? "<span class='sow-menu__lobby-lock' aria-label='" +
          esc(SOW_t("lobbies.password_protected")) +
          "'>" +
          menuIcon("lock") +
          "</span>"
        : "";
    return (
        "" +
        "<article class='sow-menu__lobby' " +
        interactionAttrs +
        " aria-label='" +
        esc(lobbyLabel(snap)) +
        "' data-lobby-card data-lobby-id='" +
        snap.id +
        "' data-lobby-kind='" +
        esc(snap.kind) +
        "' data-lobby-mode-tone='" +
        esc(snap.modeTone) +
        "' data-map-name='" +
        esc(snap.mapName) +
        "'>" +
        "<div class='sow-menu__lobby-media' aria-hidden='true'>" +
        "<img class='sow-menu__lobby-art sow-menu__lobby-art--current' data-thumb-src='" +
        esc(lobbyThumb(lobby)) +
        "' alt='' loading='lazy' decoding='async'>" +
        "<img class='sow-menu__lobby-art sow-menu__lobby-art--incoming' alt='' decoding='async' hidden>" +
        "<span class='sow-menu__lobby-vfx-blade'></span>" +
        "<span class='sow-menu__lobby-vfx-flash'></span>" +
        "</div>" +
        "<span class='sow-menu__lobby-rim' aria-hidden='true'></span>" +
        "<div class='sow-menu__lobby-top'><span class='sow-menu__lobby-chip sow-menu__lobby-chip--mode' data-lobby-mode>" +
        "<span class='sow-lobby-slot' data-slot-track><span class='sow-lobby-slot__val'>" +
        esc(snap.modeLabel) +
        "</span></span>" +
        "</span><span class='sow-menu__lobby-chip sow-menu__lobby-chip--status" +
        (etaUrgent ? " is-urgent" : "") +
        "' data-lobby-status-for='" +
        snap.id +
        "'>" +
        renderEtaInnerMarkup(snap.statusText) +
        "</span>" +
        lock +
        "</div>" +
        "<div class='sow-menu__lobby-bottom'><div class='sow-lobby-map-stage'><h3 data-lobby-map>" +
        esc(snap.mapLabel) +
        "</h3><small class='sow-lobby-map__detail' data-lobby-map-detail>" +
        esc(snap.mapDetail || snap.mapLabel) +
        "</small><span class='sow-lobby-map__rule' aria-hidden='true'></span></div><span class='sow-menu__lobby-count" +
        (nearFull ? " is-near-full" : "") +
        "' data-lobby-count><span class='sow-lobby-slot sow-lobby-count__slot' data-count-cur><span class='sow-lobby-slot__val'>" +
        snap.numPlayers +
        "</span></span><span class='sow-lobby-count__sep' aria-hidden='true'>/</span><span class='sow-lobby-slot sow-lobby-count__slot' data-count-max><span class='sow-lobby-slot__val'>" +
        snap.maxPlayers +
        "</span></span></span></div>" +
        "</article>"
    );
}

export function renderPublicPanel(listName: string) {
    const safeList = esc(listName || "home");
    return (
        "" +
        "<section class='sow-menu__public'>" +
        "<div class='sow-menu__lobbies' data-lobby-list='" +
        safeList +
        "' data-patch-preserve='lobby-list-" +
        safeList +
        "'></div>" +
        "</section>"
    );
}

function filteredBrowserLobbies() {
    const lobbies = publicLobbies(false);
    if (!menuUi.browserSearchQuery) return lobbies;
    const q = menuUi.browserSearchQuery.toLowerCase().trim();
    return lobbies.filter(function (lobby) {
        return (
            (lobby.map_name && lobby.map_name.toLowerCase().indexOf(q) !== -1) ||
            (lobby.host_name && lobby.host_name.toLowerCase().indexOf(q) !== -1) ||
            (lobby.game_mode && lobby.game_mode.toLowerCase().indexOf(q) !== -1) ||
            (lobby.title && lobby.title.toLowerCase().indexOf(q) !== -1)
        );
    });
}

function rollSlotValue(
    slot: HTMLElement | null,
    state: LobbyCardState,
    prevText: string,
    nextText: string,
    dir: "up" | "down",
    delayMs: number,
    animate: boolean,
): void {
    if (!slot) return;
    const currentVal = slot.querySelector<HTMLElement>(".sow-lobby-slot__val");
    if (!animate || prevText === nextText) {
        slot.querySelectorAll(".sow-lobby-slot__out").forEach(function (node) {
            node.remove();
        });
        if (currentVal) {
            currentVal.classList.remove("sow-lobby-slot__in", "is-dir-up", "is-dir-down");
            currentVal.style.removeProperty("--sow-slot-delay");
            currentVal.textContent = nextText;
        } else {
            const valSpan = document.createElement("span");
            valSpan.className = "sow-lobby-slot__val";
            valSpan.textContent = nextText;
            slot.appendChild(valSpan);
        }
        return;
    }

    slot.querySelectorAll(".sow-lobby-slot__out").forEach(function (node) {
        node.remove();
    });

    let outSpan: HTMLElement | null = null;
    if (currentVal) {
        currentVal.className = "sow-lobby-slot__out is-dir-" + dir;
        currentVal.setAttribute("aria-hidden", "true");
        if (delayMs > 0) currentVal.style.setProperty("--sow-slot-delay", `${delayMs}ms`);
        else currentVal.style.removeProperty("--sow-slot-delay");
        outSpan = currentVal;
    }

    const nextSpan = document.createElement("span");
    nextSpan.className = "sow-lobby-slot__val sow-lobby-slot__in is-dir-" + dir;
    if (delayMs > 0) nextSpan.style.setProperty("--sow-slot-delay", `${delayMs}ms`);
    nextSpan.textContent = nextText;
    slot.appendChild(nextSpan);

    scheduleCardTimer(
        state,
        function () {
            if (outSpan && outSpan.isConnected) outSpan.remove();
            if (nextSpan.isConnected && nextSpan.classList.contains("sow-lobby-slot__val")) {
                nextSpan.classList.remove("sow-lobby-slot__in", "is-dir-up", "is-dir-down");
                nextSpan.style.removeProperty("--sow-slot-delay");
            }
        },
        delayMs + SLOT_CLEANUP_MS,
    );
}

function triggerTransientClass(
    el: HTMLElement | null,
    state: LobbyCardState,
    className: string,
    durationMs: number,
    delayMs: number,
    guardGen?: number,
): void {
    if (!el) return;
    const arm = function () {
        if (!el.isConnected) return;
        if (guardGen !== undefined && state.transitionGen !== guardGen) return;
        el.classList.remove(className);
        requestAnimationFrame(function () {
            if (!el.isConnected) return;
            if (guardGen !== undefined && state.transitionGen !== guardGen) return;
            el.classList.add(className);
            scheduleCardTimer(
                state,
                function () {
                    if (guardGen !== undefined && state.transitionGen !== guardGen) return;
                    el.classList.remove(className);
                },
                durationMs,
            );
        });
    };
    if (delayMs > 0) {
        scheduleCardTimer(state, arm, delayMs);
    } else {
        arm();
    }
}

function runModeChipTransition(
    card: HTMLElement,
    state: LobbyCardState,
    prev: LobbyCardSnapshot,
    next: LobbyCardSnapshot,
    delayMs: number,
    gen: number,
    animate: boolean,
): void {
    const modeChip = card.querySelector<HTMLElement>("[data-lobby-mode]");
    if (!modeChip) return;
    let slot = modeChip.querySelector<HTMLElement>("[data-slot-track]");
    if (!slot) {
        modeChip.innerHTML = renderSlotMarkup(prev.modeLabel, "data-slot-track");
        slot = modeChip.querySelector<HTMLElement>("[data-slot-track]");
    }
    if (animate && delayMs > 0) {
        scheduleCardTimer(
            state,
            function () {
                if (!card.isConnected || state.transitionGen !== gen) return;
                card.dataset.lobbyModeTone = next.modeTone;
            },
            delayMs,
        );
    } else {
        card.dataset.lobbyModeTone = next.modeTone;
    }
    rollSlotValue(slot, state, prev.modeLabel, next.modeLabel, "up", delayMs, animate);
    if (animate) {
        triggerTransientClass(modeChip, state, "is-swapping", 380, delayMs, gen);
    }
}

function runKineticMapTitleTransition(
    card: HTMLElement,
    state: LobbyCardState,
    prevLabel: string,
    nextLabel: string,
    delayMs: number,
    gen: number,
    animate: boolean,
): void {
    const stage = card.querySelector<HTMLElement>(".sow-lobby-map-stage");
    const heading = card.querySelector<HTMLElement>("[data-lobby-map]");
    if (!heading) return;

    const clearStageFx = function () {
        if (stage) {
            stage.querySelectorAll(".sow-lobby-map__ghost").forEach(function (node) {
                node.remove();
            });
            stage.classList.remove("is-kinetic", "is-rule-sweeping");
        }
    };

    if (!animate || !stage || prevLabel === nextLabel) {
        clearStageFx();
        heading.textContent = nextLabel;
        return;
    }

    clearStageFx();
    const ghost = document.createElement("span");
    ghost.className = "sow-lobby-map__ghost";
    ghost.setAttribute("aria-hidden", "true");
    ghost.textContent = prevLabel;
    ghost.style.setProperty("--sow-map-delay", `${Math.max(0, delayMs - 30)}ms`);
    stage.appendChild(ghost);

    const isRtl = typeof document !== "undefined" && document.documentElement?.dir === "rtl";
    const tokenized = tokenizeKineticMapTitle(nextLabel, {
        isRtl,
        lowGpu: isLowEndGpuTier(),
    });

    const stepMs = tokenized.mode === "word" ? 36 : tokenized.mode === "glyph" ? 18 : 0;
    const frag = document.createDocumentFragment();
    let visibleIndex = 0;

    if (tokenized.mode === "line") {
        const clip = document.createElement("span");
        clip.className = "sow-lobby-glyph-clip";
        const span = document.createElement("span");
        span.className = "sow-lobby-glyph";
        span.style.setProperty("--i", "0");
        span.style.setProperty("--sow-map-delay", `${delayMs}ms`);
        span.style.setProperty("--sow-glyph-step", "0ms");
        span.textContent = nextLabel;
        clip.appendChild(span);
        frag.appendChild(clip);
    } else {
        for (let i = 0; i < tokenized.tokens.length; i++) {
            const token = tokenized.tokens[i];
            if (/^\s+$/.test(token)) {
                const space = document.createElement("span");
                space.className = "sow-lobby-glyph-space";
                space.textContent = token;
                frag.appendChild(space);
            } else {
                const clip = document.createElement("span");
                clip.className = "sow-lobby-glyph-clip";
                const span = document.createElement("span");
                span.className = "sow-lobby-glyph";
                span.style.setProperty("--i", String(visibleIndex));
                span.style.setProperty("--sow-map-delay", `${delayMs}ms`);
                span.style.setProperty("--sow-glyph-step", `${stepMs}ms`);
                span.textContent = token;
                clip.appendChild(span);
                frag.appendChild(clip);
                visibleIndex += 1;
            }
        }
    }

    heading.textContent = "";
    heading.appendChild(frag);
    stage.style.setProperty("--sow-map-delay", `${delayMs}ms`);
    stage.classList.add("is-kinetic");

    requestAnimationFrame(function () {
        if (!stage.isConnected || state.transitionGen !== gen) return;
        stage.classList.add("is-rule-sweeping");
    });

    const settleMs = delayMs + Math.max(0, visibleIndex - 1) * stepMs + 390;
    scheduleCardTimer(
        state,
        function () {
            if (!card.isConnected || state.transitionGen !== gen) return;
            clearStageFx();
            heading.textContent = nextLabel;
        },
        settleMs,
    );
}

function runEtaTransition(
    card: HTMLElement,
    state: LobbyCardState,
    prev: LobbyCardSnapshot,
    next: LobbyCardSnapshot,
    plan: LobbyCardTransitionPlan,
    gen: number,
    animate: boolean,
): void {
    const statusEl = card.querySelector<HTMLElement>("[data-lobby-status-for]");
    if (!statusEl) return;
    const myEtaGen = ++state.etaGen;
    statusEl.dataset.lobbyStatusFor = String(next.id);

    const prevParts = splitStatusCountdownParts(prev.statusText);
    const nextParts = splitStatusCountdownParts(next.statusText);

    if (plan.etaTickOnly && prevParts && nextParts) {
        statusEl.classList.toggle("is-urgent", plan.etaUrgent);
        const preEl = statusEl.querySelector<HTMLElement>(".sow-lobby-eta__pre");
        const postEl = statusEl.querySelector<HTMLElement>(".sow-lobby-eta__post");
        let numSlot = statusEl.querySelector<HTMLElement>("[data-eta-num]");
        if (
            !numSlot ||
            !preEl ||
            !postEl ||
            preEl.textContent !== nextParts.prefix ||
            postEl.textContent !== nextParts.suffix
        ) {
            statusEl.innerHTML = renderEtaInnerMarkup(prev.statusText);
            numSlot = statusEl.querySelector<HTMLElement>("[data-eta-num]");
        }
        rollSlotValue(numSlot, state, prevParts.numeric, nextParts.numeric, "up", 0, animate);
        if (plan.etaUrgent && animate) {
            triggerTransientClass(statusEl, state, "is-tick-pulse", 360, 0);
        }
        return;
    }

    if (!animate) {
        statusEl.classList.toggle("is-urgent", plan.etaUrgent);
        statusEl.classList.remove("is-tick-pulse", "is-eta-reset");
        statusEl.innerHTML = renderEtaInnerMarkup(next.statusText);
        return;
    }

    const applyEtaSwap = function () {
        if (!statusEl.isConnected || state.transitionGen !== gen || state.etaGen !== myEtaGen) return;
        statusEl.classList.toggle("is-urgent", plan.etaUrgent);
        statusEl.classList.remove("is-tick-pulse");
        if (
            !plan.isRotation &&
            prevParts &&
            nextParts &&
            prevParts.prefix === nextParts.prefix &&
            prevParts.suffix === nextParts.suffix
        ) {
            let numSlot = statusEl.querySelector<HTMLElement>("[data-eta-num]");
            if (!numSlot) {
                statusEl.innerHTML = renderEtaInnerMarkup(prev.statusText);
                numSlot = statusEl.querySelector<HTMLElement>("[data-eta-num]");
            }
            rollSlotValue(numSlot, state, prevParts.numeric, nextParts.numeric, "up", 0, true);
        } else {
            statusEl.innerHTML = renderEtaInnerMarkup(next.statusText);
            triggerTransientClass(statusEl, state, "is-eta-reset", 360, 0, gen);
        }
    };

    if (plan.etaDelayMs > 0) {
        scheduleCardTimer(state, applyEtaSwap, plan.etaDelayMs);
    } else {
        applyEtaSwap();
    }
}

function runPlayerCountTransition(
    card: HTMLElement,
    state: LobbyCardState,
    prev: LobbyCardSnapshot,
    next: LobbyCardSnapshot,
    plan: LobbyCardTransitionPlan,
    gen: number,
    animate: boolean,
): void {
    const countEl = card.querySelector<HTMLElement>("[data-lobby-count]");
    if (!countEl) return;
    const myCountGen = ++state.countGen;

    let curSlot = countEl.querySelector<HTMLElement>("[data-count-cur]");
    let maxSlot = countEl.querySelector<HTMLElement>("[data-count-max]");
    if (!curSlot || !maxSlot) {
        countEl.innerHTML =
            renderSlotMarkup(String(prev.numPlayers), "data-count-cur") +
            "<span class='sow-lobby-count__sep' aria-hidden='true'>/</span>" +
            renderSlotMarkup(String(prev.maxPlayers), "data-count-max");
        curSlot = countEl.querySelector<HTMLElement>("[data-count-cur]");
        maxSlot = countEl.querySelector<HTMLElement>("[data-count-max]");
    }

    if (animate && plan.isRotation && plan.countDelayMs > 0) {
        scheduleCardTimer(
            state,
            function () {
                if (!countEl.isConnected || state.transitionGen !== gen || state.countGen !== myCountGen) return;
                countEl.classList.toggle("is-near-full", plan.nearFull);
            },
            plan.countDelayMs,
        );
    } else {
        countEl.classList.toggle("is-near-full", plan.nearFull);
    }

    if (plan.playersDelta !== 0 || plan.isRotation) {
        const dir: "up" | "down" = plan.isRotation || plan.playersDelta > 0 ? "up" : "down";
        rollSlotValue(
            curSlot,
            state,
            String(prev.numPlayers),
            String(next.numPlayers),
            dir,
            plan.countDelayMs,
            animate,
        );
        if (animate) {
            if (plan.isRotation) {
                triggerTransientClass(countEl, state, "is-count-reset", 380, plan.countDelayMs, gen);
            } else if (plan.playersDelta > 0) {
                triggerTransientClass(countEl, state, "is-delta-up", 360, 0);
            } else {
                triggerTransientClass(countEl, state, "is-delta-down", 280, 0);
            }
        }
    }

    if (plan.maxPlayersChanged) {
        rollSlotValue(
            maxSlot,
            state,
            String(prev.maxPlayers),
            String(next.maxPlayers),
            "up",
            plan.maxCountDelayMs,
            animate,
        );
    }
}

function runThumbnailCapCutTransition(
    card: HTMLElement,
    state: LobbyCardState,
    nextUrl: string,
    fx: LobbyTransitionFx,
    gen: number,
    animate: boolean,
): void {
    const artCurrent =
        card.querySelector<HTMLImageElement>(".sow-menu__lobby-art--current") ||
        card.querySelector<HTMLImageElement>(".sow-menu__lobby-art");
    const artIncoming = card.querySelector<HTMLImageElement>(".sow-menu__lobby-art--incoming");
    if (!artCurrent) return;

    if (!animate || !artIncoming) {
        artCurrent.src = nextUrl;
        artCurrent.classList.remove("is-art-missing");
        if (artIncoming) {
            artIncoming.hidden = true;
            artIncoming.removeAttribute("src");
        }
        card.classList.remove("is-fx-active");
        delete card.dataset.lobbyFx;
        return;
    }

    if (card.classList.contains("is-fx-active") && artIncoming.getAttribute("src")) {
        artCurrent.src = artIncoming.src;
        artCurrent.classList.remove("is-art-missing");
    }

    card.classList.remove("is-fx-active");
    artIncoming.src = nextUrl;
    artIncoming.hidden = false;
    card.dataset.lobbyFx = fx;

    requestAnimationFrame(function () {
        if (!card.isConnected || state.transitionGen !== gen) return;
        card.classList.add("is-fx-active");
    });

    scheduleCardTimer(
        state,
        function () {
            if (!card.isConnected || state.transitionGen !== gen) return;
            artCurrent.src = nextUrl;
            artCurrent.classList.remove("is-art-missing");
            artIncoming.hidden = true;
            artIncoming.removeAttribute("src");
            card.classList.remove("is-fx-active");
            delete card.dataset.lobbyFx;
        },
        FX_SETTLE_MS,
    );
}

function syncLockIcon(card: HTMLElement, hasPassword: boolean, animate: boolean): void {
    const lock = card.querySelector(".sow-menu__lobby-lock");
    if (hasPassword && !lock) {
        const top = card.querySelector(".sow-menu__lobby-top");
        if (!top) return;
        top.insertAdjacentHTML(
            "beforeend",
            "<span class='sow-menu__lobby-lock" +
                (animate ? " is-lock-entering" : "") +
                "' aria-label='" +
                esc(SOW_t("lobbies.password_protected")) +
                "'>" +
                menuIcon("lock") +
                "</span>",
        );
        if (animate) {
            const added = top.querySelector<HTMLElement>(".sow-menu__lobby-lock");
            if (added) {
                const state = ensureLobbyCardState(card);
                scheduleCardTimer(
                    state,
                    function () {
                        added.classList.remove("is-lock-entering");
                    },
                    240,
                );
            }
        }
    } else if (!hasPassword && lock) {
        lock.remove();
    }
}

function updateLobbyCard(card: HTMLElement, lobby: MenuLobby, browser: boolean) {
    const state = ensureLobbyCardState(card);
    const prev = state.snapshot;
    const next = buildLobbySnapshot(lobby);
    const isFull = next.maxPlayers > 0 && next.numPlayers >= next.maxPlayers;
    if (isFull && card.dataset.command) {
        card.removeAttribute("data-command");
        card.setAttribute("role", "group");
        card.setAttribute("aria-disabled", "true");
        card.tabIndex = -1;
    } else if (!isFull && !card.dataset.command) {
        card.dataset.command = "join_lobby";
        card.setAttribute("role", "button");
        card.removeAttribute("aria-disabled");
        card.tabIndex = 0;
    }

    if (prev.id !== next.id) {
        card.dataset.lobbyId = String(next.id);
        const statusEl = card.querySelector<HTMLElement>("[data-lobby-status-for]");
        if (statusEl) statusEl.dataset.lobbyStatusFor = String(next.id);
    }
    if (prev.kind !== next.kind) card.dataset.lobbyKind = next.kind;
    if (prev.mapName !== next.mapName) card.dataset.mapName = next.mapName;
    if (prev.mapDetail !== next.mapDetail) {
        const mapDetail = card.querySelector<HTMLElement>("[data-lobby-map-detail]");
        if (mapDetail) mapDetail.textContent = next.mapDetail || next.mapLabel;
    }

    const plan = planLobbyCardTransition(prev, next);
    const prevUrgent = prev.isCountingDown && prev.timerSecs > 0 && prev.timerSecs <= 5;
    if (
        prev.modeLabel !== next.modeLabel ||
        plan.mapLabelChanged ||
        plan.statusChanged ||
        plan.playersDelta !== 0 ||
        plan.maxPlayersChanged
    ) {
        card.setAttribute("aria-label", lobbyLabel(next));
    }
    state.snapshot = next;
    const animate = !browser && shouldAnimateCard();
    if (prev.hasPassword !== next.hasPassword) syncLockIcon(card, next.hasPassword, animate);
    if (
        !plan.isRotation &&
        !plan.mapChanged &&
        !plan.mapLabelChanged &&
        !plan.modeChanged &&
        !plan.statusChanged &&
        plan.playersDelta === 0 &&
        !plan.maxPlayersChanged &&
        plan.etaUrgent === prevUrgent
    ) {
        return;
    }

    if (!plan.isRotation && !plan.mapChanged && !plan.modeChanged) {
        const gen = state.transitionGen;
        if (plan.mapLabelChanged) {
            runKineticMapTitleTransition(card, state, prev.mapLabel, next.mapLabel, 0, gen, animate);
        }
        if (plan.statusChanged || plan.etaUrgent !== prevUrgent) {
            runEtaTransition(card, state, prev, next, plan, gen, animate);
        }
        if (plan.playersDelta !== 0 || plan.maxPlayersChanged) {
            runPlayerCountTransition(card, state, prev, next, plan, gen, animate);
        }
        return;
    }

    const gen = ++state.transitionGen;
    const nextUrl = lobbyThumb(lobby);
    const currentArt = card.querySelector<HTMLImageElement>(".sow-menu__lobby-art--current");
    if (plan.mapChanged && currentArt) {
        if (browser) currentArt.removeAttribute("src");
        currentArt.dataset.thumbSrc = nextUrl;
        delete currentArt.dataset.thumbState;
        delete currentArt.dataset.thumbLoadingUrl;
    }
    const fireHudTransitions = function () {
        if (!card.isConnected || state.transitionGen !== gen) return;
        if (plan.isRotation && animate) {
            triggerTransientClass(card, state, "is-chassis-pulse", 480, 0, gen);
        }
        if (plan.modeChanged) {
            runModeChipTransition(card, state, prev, next, plan.modeDelayMs, gen, animate);
        }
        if (plan.mapLabelChanged || plan.isRotation) {
            runKineticMapTitleTransition(
                card,
                state,
                prev.mapLabel,
                next.mapLabel,
                plan.mapDelayMs,
                gen,
                animate,
            );
        }
        if (plan.statusChanged || plan.isRotation) {
            runEtaTransition(card, state, prev, next, plan, gen, animate);
        }
        if (plan.playersDelta !== 0 || plan.maxPlayersChanged || plan.isRotation) {
            runPlayerCountTransition(card, state, prev, next, plan, gen, animate);
        }
    };

    if (browser || !plan.mapChanged) {
        fireHudTransitions();
        return;
    }

    const fx = pickLobbyTransitionFx(state.fxIndex++, plan.modeChanged, plan.mapChanged);
    if (!animate) {
        fireHudTransitions();
        preloadLobbyThumbnail(lobby)
            .then(function () {
                if (state.transitionGen !== gen || !card.isConnected) return;
                runThumbnailCapCutTransition(card, state, nextUrl, fx, gen, false);
            })
            .catch(function () {
                if (state.transitionGen !== gen || !card.isConnected) return;
                runThumbnailCapCutTransition(card, state, nextUrl, fx, gen, false);
            });
        return;
    }

    let hudFired = false;
    const fallbackTimer = scheduleCardTimer(
        state,
        function () {
            if (hudFired || state.transitionGen !== gen || !card.isConnected) return;
            hudFired = true;
            fireHudTransitions();
        },
        THUMB_SYNC_TIMEOUT_MS,
    );

    preloadLobbyThumbnail(lobby)
        .then(function () {
            cancelCardTimer(state, fallbackTimer);
            if (state.transitionGen !== gen || !card.isConnected) return;
            if (!hudFired) {
                hudFired = true;
                fireHudTransitions();
            }
            runThumbnailCapCutTransition(card, state, nextUrl, fx, gen, true);
        })
        .catch(function () {
            cancelCardTimer(state, fallbackTimer);
            if (state.transitionGen !== gen || !card.isConnected) return;
            if (!hudFired) {
                hudFired = true;
                fireHudTransitions();
            }
            runThumbnailCapCutTransition(card, state, nextUrl, fx, gen, false);
        });
}

function makeLobbyCard(lobby: MenuLobby) {
    const template = document.createElement("template");
    const snapshot = buildLobbySnapshot(lobby);
    template.innerHTML = renderLobbyCard(lobby, snapshot).trim();
    const card = template.content.querySelector<HTMLElement>("[data-lobby-card]")!;
    lobbyCardStates.set(card, {
        snapshot,
        transitionGen: 0,
        etaGen: 0,
        countGen: 0,
        fxIndex: 0,
        timers: new Set<number>(),
        vacancyTimer: null,
    });
    const art = card.querySelector<HTMLImageElement>(".sow-menu__lobby-art--current");
    if (art) {
        art.addEventListener("error", function () {
            art.classList.add("is-art-missing");
        });
        art.addEventListener("load", function () {
            art.classList.remove("is-art-missing");
        });
    }
    return card;
}

function clearLeavingCardState(card: HTMLElement): void {
    const timer = leavingCardTimers.get(card);
    if (timer !== undefined) {
        window.clearTimeout(timer);
        leavingCardTimers.delete(card);
    }
    if (card.dataset.lobbyLeaving === "1") {
        delete card.dataset.lobbyLeaving;
        card.classList.remove("is-leaving");
        if (!card.hasAttribute("aria-disabled")) {
            card.dataset.command = "join_lobby";
            card.tabIndex = 0;
        }
        card.removeAttribute("aria-hidden");
    }
}

function clearPendingEmptyTimer(container: HTMLElement): void {
    const timer = pendingEmptyTimers.get(container);
    if (timer !== undefined) {
        window.clearTimeout(timer);
        pendingEmptyTimers.delete(container);
    }
}

function renderEmptyState(
    container: HTMLElement,
    emptyMessage: string,
    showCreateAction: boolean,
    animate: boolean,
): void {
    clearPendingEmptyTimer(container);
    container.classList.add("is-empty");
    let empty = container.querySelector<HTMLElement>(".sow-menu__empty");
    if (!empty) {
        empty = document.createElement("div");
        empty.className = "sow-menu__empty";
        if (animate && showCreateAction) empty.classList.add("is-entering");
        container.appendChild(empty);
    }
    if (showCreateAction) {
        empty.classList.add("sow-browser__empty");
        empty.innerHTML =
            "<span class='sow-browser__empty-icon' aria-hidden='true'>" +
            createTacticalIcon("map") +
            "</span>" +
            "<p class='sow-browser__empty-copy'>" +
            esc(emptyMessage) +
            "</p>" +
            "<button class='sow-menu__primary sow-browser__empty-cta' type='button' data-command='open_create'>" +
            createTacticalIcon("plus") +
            " <span>" +
            esc(SOW_t("menu.create_game")) +
            "</span></button>";
    } else {
        empty.classList.remove("sow-browser__empty", "is-entering");
        empty.textContent = emptyMessage;
    }
}

function animateLobbyCardEnter(card: HTMLElement, orderIndex: number): void {
    card.classList.remove("is-leaving");
    card.style.setProperty(
        "--sow-lobby-enter-delay",
        `${Math.min(orderIndex, LOBBY_ENTER_STAGGER_CAP) * LOBBY_ENTER_STAGGER_MS}ms`,
    );
    card.classList.add("is-entering");
    const onEnd = (event: Event) => {
        if (event.target !== card) return;
        card.removeEventListener("animationend", onEnd);
        card.classList.remove("is-entering");
        card.style.removeProperty("--sow-lobby-enter-delay");
    };
    card.addEventListener("animationend", onEnd);
}

function cleanupCardOnRemoval(card: HTMLElement): void {
    unobserveLobbyCardArt(card);
    const state = lobbyCardStates.get(card);
    if (state) {
        clearCardTimers(state);
        clearVacancyTimer(card, state);
    }
}

function dismissLobbyCard(card: HTMLElement, reducedMotion: boolean, onSettled?: () => void): void {
    clearVacancyTimer(card);
    if (reducedMotion || !card.isConnected) {
        cleanupCardOnRemoval(card);
        clearLeavingCardState(card);
        card.remove();
        onSettled?.();
        return;
    }
    if (card.dataset.lobbyLeaving === "1") return;
    card.dataset.lobbyLeaving = "1";
    card.classList.remove("is-entering");
    card.style.removeProperty("--sow-lobby-enter-delay");
    delete card.dataset.command;
    card.setAttribute("aria-hidden", "true");
    card.tabIndex = -1;
    card.classList.add("is-leaving");

    const finish = () => {
        card.removeEventListener("animationend", onAnimEnd);
        const timer = leavingCardTimers.get(card);
        if (timer !== undefined) {
            window.clearTimeout(timer);
            leavingCardTimers.delete(card);
        }
        if (card.dataset.lobbyLeaving !== "1") return;
        delete card.dataset.lobbyLeaving;
        cleanupCardOnRemoval(card);
        card.remove();
        onSettled?.();
    };
    const onAnimEnd = (event: Event) => {
        if (event.target !== card) return;
        finish();
    };
    card.addEventListener("animationend", onAnimEnd);
    leavingCardTimers.set(card, window.setTimeout(finish, LOBBY_EXIT_DURATION_MS));
}

function armMatchmakingVacancyGrace(
    container: HTMLElement,
    card: HTMLElement,
    emptyMessage: string,
    showCreateAction: boolean,
): void {
    const state = ensureLobbyCardState(card);
    clearLeavingCardState(card);
    card.dataset.lobbyVacancy = "1";
    if (state.vacancyTimer !== null) return;
    state.vacancyTimer = window.setTimeout(function () {
        state.vacancyTimer = null;
        delete card.dataset.lobbyVacancy;
        if (!card.isConnected) return;
        dismissLobbyCard(card, false, function () {
            if (!container.isConnected) return;
            if (container.querySelector("[data-lobby-card]")) return;
            renderEmptyState(container, emptyMessage, showCreateAction, true);
        });
    }, MATCHMAKING_VACANCY_GRACE_MS);
}

function syncLobbyList(
    container: HTMLElement,
    lobbies: MenuLobby[],
    emptyMessage: string,
    showCreateAction = false,
) {
    const browser = container.dataset.lobbyList === "browser";
    const reducedMotion = browser || isLobbyMotionReduced();
    const isHomeList = container.dataset.lobbyList === "home";
    const cards = new Map<number, HTMLElement>();
    let existingMatchmakingCard: HTMLElement | null = null;
    container.querySelectorAll<HTMLElement>("[data-lobby-card]").forEach(function (card) {
        const id = Number(card.dataset.lobbyId);
        if (cards.has(id)) {
            cleanupCardOnRemoval(card);
            clearLeavingCardState(card);
            card.remove();
            return;
        }
        cards.set(id, card);
        if (isHomeList && !existingMatchmakingCard && card.dataset.lobbyKind === "Matchmaking") {
            existingMatchmakingCard = card;
        }
    });

    if (!lobbies.length) {
        if (isHomeList && existingMatchmakingCard && !reducedMotion) {
            const mmCard: HTMLElement = existingMatchmakingCard;
            cards.forEach(function (card) {
                if (card !== mmCard) {
                    dismissLobbyCard(card, false);
                }
            });
            armMatchmakingVacancyGrace(container, mmCard, emptyMessage, showCreateAction);
            return;
        }
        const expiring = Array.from(cards.values());
        if (!expiring.length || reducedMotion) {
            expiring.forEach((card) => dismissLobbyCard(card, true));
            renderEmptyState(container, emptyMessage, showCreateAction, !reducedMotion);
            return;
        }
        const existingEmpty = container.querySelector(".sow-menu__empty");
        if (existingEmpty) existingEmpty.remove();
        let remaining = expiring.length;
        clearPendingEmptyTimer(container);
        const mountEmptyIfIdle = () => {
            if (!container.isConnected) return;
            if (container.querySelector("[data-lobby-card]")) return;
            renderEmptyState(container, emptyMessage, showCreateAction, true);
        };
        pendingEmptyTimers.set(
            container,
            window.setTimeout(mountEmptyIfIdle, LOBBY_EXIT_DURATION_MS + 20),
        );
        expiring.forEach(function (card) {
            dismissLobbyCard(card, false, () => {
                remaining -= 1;
                if (remaining <= 0) {
                    mountEmptyIfIdle();
                }
            });
        });
        return;
    }

    clearPendingEmptyTimer(container);
    container.classList.remove("is-empty");
    const empty = container.querySelector(".sow-menu__empty");
    if (empty) empty.remove();

    if (browser) {
        // Keep the grid in DOM order. A new room takes the vacated cell before
        // we append anything, so a rotation doesn't move the surviving cards.
        const incoming = new Map(lobbies.map((lobby) => [lobby.id, lobby]));
        const replacements = lobbies.filter((lobby) => !cards.has(lobby.id)).values();
        const ordered: MenuLobby[] = [];
        for (const [id, card] of Array.from(cards)) {
            const lobby = incoming.get(id) ?? replacements.next().value;
            cards.delete(id);
            if (!lobby) {
                dismissLobbyCard(card, true);
                continue;
            }
            if (id !== lobby.id && card === document.activeElement) card.blur();
            cards.set(lobby.id, card);
            incoming.delete(lobby.id);
            ordered.push(lobby);
        }
        lobbies = ordered.concat(Array.from(incoming.values()));
    }

    const seen = new Set<number>();
    let enterIndex = 0;
    let cursor = container.firstElementChild;
    lobbies.forEach(function (lobby) {
        const id = lobby.id;
        if (seen.has(id)) return;
        seen.add(id);
        while (cursor && cursor.classList.contains("is-leaving")) {
            cursor = cursor.nextElementSibling;
        }
        let card = cards.get(id);
        if (!card && isHomeList && lobby.kind === "Matchmaking" && existingMatchmakingCard) {
            const reusedCard: HTMLElement = existingMatchmakingCard;
            const oldId = Number(reusedCard.dataset.lobbyId);
            card = reusedCard;
            existingMatchmakingCard = null;
            cards.delete(oldId);
        } else if (card === existingMatchmakingCard) {
            existingMatchmakingCard = null;
        }

        const isNew = !card;
        if (!card) {
            card = makeLobbyCard(lobby);
        } else {
            clearLeavingCardState(card);
            clearVacancyTimer(card);
            updateLobbyCard(card, lobby, browser);
        }
        if (card !== cursor) {
            container.insertBefore(card, cursor);
        } else if (cursor) {
            cursor = cursor.nextElementSibling;
        }
        observeLobbyCardArt(card);
        if (isNew && !reducedMotion) {
            animateLobbyCardEnter(card, enterIndex);
            enterIndex += 1;
        }
        cards.delete(id);
    });
    cards.forEach(function (leftover) {
        if (isHomeList && leftover.dataset.lobbyKind === "Matchmaking" && !reducedMotion) {
            armMatchmakingVacancyGrace(container, leftover, emptyMessage, showCreateAction);
        } else {
            dismissLobbyCard(leftover, reducedMotion);
        }
    });
}

export function updateLobbyViews() {
    const panel = activeScreenPanel();
    if (!panel) return;
    panel.querySelectorAll<HTMLElement>("[data-lobby-list]").forEach(function (container) {
        const browser = container.dataset.lobbyList === "browser";
        const hasSearch = browser && Boolean(menuUi.browserSearchQuery && menuUi.browserSearchQuery.trim());
        syncLobbyList(
            container,
            browser ? filteredBrowserLobbies() : publicLobbies(true),
            browser
                ? hasSearch
                    ? SOW_t("lobbies.no_search_matches")
                    : SOW_t("lobbies.no_active_lobbies")
                : SOW_t("lobbies.no_active_lobbies"),
            browser && !hasSearch,
        );
    });
    const badges = panel.querySelectorAll<HTMLElement>("[data-custom-hub-count]");
    const browserBtn = panel.querySelector<HTMLElement>(".sow-menu__browser-btn");
    if (!badges.length && !browserBtn) return;
    const openRooms = openCustomRoomsCount();
    const count = String(openRooms);
    badges.forEach(function (badge) {
        if (badge.textContent !== count) badge.textContent = count;
        badge.hidden = openRooms <= 0;
    });
    if (browserBtn) {
        let badge = browserBtn.querySelector<HTMLElement>("[data-custom-rooms-badge]");
        if (openRooms > 0) {
            if (!badge) {
                badge = document.createElement("span");
                badge.className = "sow-menu__rooms-badge";
                badge.setAttribute("data-custom-rooms-badge", "");
                browserBtn.appendChild(badge);
            }
            const label = SOW_t("menu.open_rooms_count", { count: openRooms });
            if (badge.textContent !== count) badge.textContent = count;
            if (badge.title !== label) badge.title = label;
        } else if (badge) {
            badge.remove();
        }
    }
}

export function renderHome() {
    const selection = currentLeaderSelection();
    const leader = selection.prefer_random_leader ? "random" : leaderById(selection.selected_leader);
    return (
        "<main class='sow-menu__main sow-home' data-screen-panel='home'>" +
        renderCommandPanel() +
        "<section class='sow-menu__battlefield sow-home__showcase'>" +
        "<div class='sow-menu__leader-copy'>" +
        renderHeroBriefing(leader, "home", "sow-home-selected") +
        "</div>" +
        "</section>" +
        "</main>"
    );
}

export function campaignEpisodeHeroSlug(episodeId: string): string {
    const id = String(episodeId || "").trim();
    const featuredSlug = menuUi.state?.campaign?.episodes?.find((episode) => episode.id === id)?.hero_slug;
    if (typeof featuredSlug === "string" && /^[a-z0-9_]+$/.test(featuredSlug)) return featuredSlug;
    if (id === "boudica") return "boudica";
    if (id === "deploy_ffa" || id === "deploy_tvt") return "lady_six_sky";
    if (id.startsWith("tactics_") || id.startsWith("adv_tactics_")) return "sun_tzu";
    if (id.startsWith("blitz_")) return "caesar";
    if (id.startsWith("six_sky")) return "lady_six_sky";
    const prefixMatch = id.match(/^([a-z0-9_]+)_(?:ep\d+|\d+)$/);
    const candidate = prefixMatch ? prefixMatch[1] : id;
    if (candidate === "six_sky") return "lady_six_sky";
    if (/^[a-z0-9_]+$/.test(candidate)) return candidate;
    const leader = leaderById(candidate);
    if (leader) return leaderArtSlug(leader);
    return "boudica";
}

function campaignEpisodeHeroName(episodeId: string, heroSlug: string): string {
    const featuredName = menuUi.state?.campaign?.episodes?.find((episode) => episode.id === episodeId)?.hero_name;
    if (typeof featuredName === "string" && featuredName.trim()) return featuredName;
    const leader = leaderById(heroSlug);
    return leader ? leaderDisplayName(leader) : heroSlug;
}

const BLITZ_MAP_ROTATION = ["europe", "bajacalifornia", "southeastasia", "africa", "northamerica"];

function blitzNodeNumber(episodeId: string): number | null {
    const m = episodeId.match(/^blitz_(\d+)$/);
    return m ? Number(m[1]) : null;
}

function blitzArchetypeTag(episodeId: string): { label: string; kind: string } | null {
    const n = blitzNodeNumber(episodeId);
    if (n === null) return null;
    if (n % 5 === 0) return { label: "Boss", kind: "boss" };
    const slot = n % 5;
    if (slot === 1) return { label: "Cascade", kind: "cascade" };
    if (slot === 2) return { label: "Flank", kind: "flank" };
    if (slot === 3) return { label: "Eco Rush", kind: "eco" };
    return { label: "High Stakes", kind: "tense" };
}

export function campaignEpisodeMapName(episodeId: string): string {
    const id = String(episodeId || "").trim();
    if (id === "boudica") return "eastanglia";
    if (id === "tactics_01_economy" || id === "tactics_03_amphibious") return "europe";
    if (id === "tactics_02_defense") return "bajacalifornia";
    if (id === "adv_tactics_01_naval") return "southeastasia";
    if (id === "adv_tactics_02_atomic") return "northamerica";
    if (id === "adv_tactics_03_skirmish") return "africa";
    const blitzMatch = id.match(/^blitz_(\d+)$/);
    if (blitzMatch) {
        const idx = Math.max(0, Number(blitzMatch[1]) - 5) % BLITZ_MAP_ROTATION.length;
        return BLITZ_MAP_ROTATION[idx];
    }
    if (id === "six_sky_maya_01") return "peten_clearing";
    if (id === "six_sky_peten" || id === "six_sky_modern") return "peten_relief";
    if (id === "six_sky_maya_03") return "peten_yellow_rabbit";
    if (id === "six_sky_maya_04") return "peten_komkom";
    if (id === "six_sky_maya_05") return "peten_bahlam_jol";
    if (id === "six_sky_maya_06") return "peten_ucanal";
    if (id === "six_sky_maya_07") return "peten_dos_pilas";
    if (id === "six_sky_tikal") return "peten_tikal";
    if (id.startsWith("six_sky")) return "peten_clearing";
    return "world";
}

export function campaignEpisodeSagaId(episodeId: string): string {
    const id = String(episodeId || "").trim();
    if (id === "boudica") return "boudica";
    if (id === "deploy_ffa" || id === "deploy_tvt") return "deployment_practice";
    if (id.startsWith("tactics_")) return "tactics";
    if (id.startsWith("adv_tactics_")) return "advanced_tactics";
    if (id.startsWith("blitz_")) return "conquest_blitz";
    if (id.startsWith("six_sky")) return "six_sky";
    const prefixMatch = id.match(/^([a-z0-9_]+)_(?:ep\d+|\d+)$/);
    return prefixMatch ? prefixMatch[1] : id;
}

export function campaignSagaTitle(sagaId: string): string {
    if (sagaId === "all") return SOW_t("lobbies.the_saga") || "The Saga";
    if (sagaId === "deployment_practice")
        return SOW_t("lobbies.campaign_deployment_practice_title") || "Match Practice";
    if (sagaId === "boudica") return SOW_t("lobbies.campaign_boudica_title") || "Rise of the Iceni";
    if (sagaId === "tactics") return SOW_t("lobbies.campaign_tactics_title") || "Tactics";
    if (sagaId === "advanced_tactics")
        return SOW_t("lobbies.campaign_advanced_tactics_title") || "Advanced Tactics";
    if (sagaId === "conquest_blitz") return SOW_t("lobbies.campaign_blitz_title") || "Conquest Blitz";
    if (sagaId === "six_sky") {
        return leaderDisplayName(leaderById("lady_six_sky")) || "Lady Six Sky";
    }
    const leader = leaderById(sagaId);
    if (leader) return leaderDisplayName(leader);
    return sagaId.charAt(0).toUpperCase() + sagaId.slice(1).replace(/_/g, " ");
}

export function campaignEpisodeHeroArt(heroSlug: string) {
    return {
        band: leaderArtUrl(leaderArtSlug(heroSlug), "desktop"),
        column: leaderArtUrl(leaderArtSlug(heroSlug), "mobile"),
    };
}

export function campaignBackdropArt() {
    const episode = menuUi.selectedCampaignEpisode || "blitz_05";
    return campaignEpisodeHeroArt(campaignEpisodeHeroSlug(episode));
}

const campaignShowcaseSeq = new WeakMap<HTMLElement, number>();
const campaignHeroCutTimers = new WeakMap<HTMLElement, number>();
const campaignMapThumbTimers = new WeakMap<HTMLElement, number>();
const campaignCopyTimers = new WeakMap<HTMLElement, number>();

function campaignMotionReduced(): boolean {
    return (
        Boolean(menuUi.state?.settings?.reduced_motion) ||
        (typeof document !== "undefined" &&
            (document.hidden || root.dataset.reducedMotion === "true")) ||
        (typeof window !== "undefined" &&
            typeof window.matchMedia === "function" &&
            window.matchMedia("(prefers-reduced-motion: reduce)").matches)
    );
}

export function updateCampaignSelection(episodeId: string): boolean {
    const campaign = menuUi.state && menuUi.state.campaign;
    const episodes = campaign && Array.isArray(campaign.episodes) ? campaign.episodes : [];
    const episode = episodes.find((e) => e.id === episodeId);
    if (!episode) return false;

    const panel = activeScreenPanel() || root;
    const campaignPanel = panel.classList.contains("sow-campaign")
        ? panel
        : panel.querySelector<HTMLElement>(".sow-campaign");
    if (!campaignPanel) return false;

    const cards = Array.from(campaignPanel.querySelectorAll<HTMLElement>(".sow-campaign__episode"));
    const prevIdx = cards.findIndex((c) => c.classList.contains("is-selected"));
    const nextIdx = cards.findIndex((c) => c.dataset.episodeId === episodeId);
    const isRtl = typeof document !== "undefined" && document.documentElement?.dir === "rtl";
    const rawDir: -1 | 1 =
        prevIdx >= 0 && nextIdx >= 0 && prevIdx !== nextIdx ? (nextIdx > prevIdx ? 1 : -1) : 1;
    const travelDir: -1 | 1 = isRtl ? (-rawDir as -1 | 1) : rawDir;

    // Update active selection on episode cards
    cards.forEach((card) => {
        const isSelected = card.dataset.episodeId === episodeId;
        card.classList.toggle("is-selected", isSelected);
        card.setAttribute("aria-pressed", isSelected ? "true" : "false");
    });

    // Update the featured hero showcase
    const featured = campaignPanel.querySelector<HTMLElement>(".sow-campaign__featured");
    if (!featured) return false;
    const prevEpisodeId = featured.dataset.episodeId || "";
    featured.dataset.episodeId = episodeId;
    const reduced = campaignMotionReduced();

    const heroSlug = campaignEpisodeHeroSlug(episodeId);
    const heroArt = campaignEpisodeHeroArt(heroSlug);
    const heroName = campaignEpisodeHeroName(episodeId, heroSlug);
    const backdrop = featured.querySelector<HTMLElement>(".sow-campaign__hero-backdrop");
    const picture = featured.querySelector<HTMLPictureElement>(".sow-campaign__hero-picture");
    const source = picture && picture.querySelector<HTMLSourceElement>("source");
    const img = picture && picture.querySelector<HTMLImageElement>("img");
    const seq = (campaignShowcaseSeq.get(featured) || 0) + 1;
    campaignShowcaseSeq.set(featured, seq);

    if (img && img.dataset.heroSlug !== heroSlug) {
        if (reduced || !backdrop || !picture || !prevEpisodeId) {
            img.dataset.heroSlug = heroSlug;
            img.alt = heroName;
            if (source) source.srcset = heroArt.band;
            img.src = heroArt.column;
        } else {
            const useBand =
                typeof window.matchMedia === "function" &&
                window.matchMedia("(max-width: 900px), (orientation: portrait)").matches;
            const targetHeroUrl = useBand ? heroArt.band : heroArt.column;
            predecodeImageUrl(targetHeroUrl, 90).then(() => {
                if (campaignShowcaseSeq.get(featured) !== seq || !featured.isConnected) return;
                if (img.dataset.heroSlug === heroSlug) return;
                const prevTimer = campaignHeroCutTimers.get(featured);
                if (prevTimer !== undefined) {
                    window.clearTimeout(prevTimer);
                    campaignHeroCutTimers.delete(featured);
                }
                backdrop.querySelectorAll(".sow-campaign__hero-picture--outgoing").forEach((n) => n.remove());
                const outgoing = picture.cloneNode(true) as HTMLPictureElement;
                outgoing.classList.remove("sow-campaign__hero-picture");
                outgoing.classList.add("sow-campaign__hero-picture--outgoing");
                outgoing.setAttribute("aria-hidden", "true");
                backdrop.insertBefore(outgoing, picture);

                featured.dataset.cutDir = travelDir > 0 ? "next" : "prev";
                featured.classList.remove("is-hero-cutting");
                img.dataset.heroSlug = heroSlug;
                img.alt = heroName;
                if (source) source.srcset = heroArt.band;
                img.src = heroArt.column;

                const cleanCut = () => {
                    const activeTimer = campaignHeroCutTimers.get(featured);
                    if (activeTimer !== undefined) {
                        window.clearTimeout(activeTimer);
                        campaignHeroCutTimers.delete(featured);
                    }
                    if (outgoing.isConnected) outgoing.remove();
                    featured.classList.remove("is-hero-cutting");
                    delete featured.dataset.cutDir;
                };
                if (typeof window.requestAnimationFrame === "function") {
                    window.requestAnimationFrame(() => {
                        if (campaignShowcaseSeq.get(featured) === seq && featured.isConnected) {
                            featured.classList.add("is-hero-cutting");
                        }
                    });
                } else {
                    featured.classList.add("is-hero-cutting");
                }
                campaignHeroCutTimers.set(featured, window.setTimeout(cleanCut, 400));
            });
        }
    }

    const nextTitle = localizedText(episode.title);
    const titleNode = featured.querySelector<HTMLElement>(".sow-campaign__featured-title");
    if (titleNode && titleNode.textContent !== nextTitle) {
        if (prevEpisodeId && prevEpisodeId !== episodeId) {
            renderKineticText(titleNode, nextTitle, { dir: travelDir, delayMs: 65, reduced });
        } else {
            titleNode.textContent = nextTitle;
        }
    }

    const nextSubtitle = localizedText(episode.subtitle);
    const subtitleNode = featured.querySelector<HTMLElement>(".sow-campaign__featured-subtitle");
    if (subtitleNode && subtitleNode.textContent !== nextSubtitle) {
        subtitleNode.textContent = nextSubtitle;
        if (!reduced && prevEpisodeId && prevEpisodeId !== episodeId) {
            const prevSubTimer = campaignCopyTimers.get(subtitleNode);
            if (prevSubTimer !== undefined) window.clearTimeout(prevSubTimer);
            subtitleNode.classList.remove("is-copy-entering");
            const armSub = () => {
                if (subtitleNode.isConnected) subtitleNode.classList.add("is-copy-entering");
            };
            if (typeof window.requestAnimationFrame === "function") window.requestAnimationFrame(armSub);
            else armSub();
            campaignCopyTimers.set(
                subtitleNode,
                window.setTimeout(() => {
                    campaignCopyTimers.delete(subtitleNode);
                    subtitleNode.classList.remove("is-copy-entering");
                }, 320),
            );
        }
    }

    const chapterTag = featured.querySelector<HTMLElement>(".sow-campaign__chapter-tag");
    const nextChapter = campaignSagaTitle(campaignEpisodeSagaId(episode.id));
    if (chapterTag && chapterTag.textContent !== nextChapter) {
        chapterTag.textContent = nextChapter;
        if (prevEpisodeId && prevEpisodeId !== episodeId) {
            triggerChipFlipLock(chapterTag, { delayMs: 40, reduced });
        }
    }

    const continueId = (campaign && campaign.continue_episode) || "";
    const completed = !!episode.completed;
    const unlocked = !!episode.unlocked;
    const isNext = unlocked && !completed && episode.id === continueId;
    const statusLabel = completed
        ? SOW_t("lobbies.completed")
        : unlocked
          ? isNext
              ? SOW_t("lobbies.next")
              : SOW_t("lobbies.available")
          : SOW_t("lobbies.locked");
    const statusClass = completed
        ? "is-complete"
        : unlocked
          ? isNext
              ? "is-next"
              : "is-unlocked"
          : "is-locked";

    const statusNode = featured.querySelector<HTMLElement>(".sow-campaign__featured-status");
    if (statusNode) {
        const statusChanged = statusNode.textContent !== statusLabel;
        statusNode.textContent = statusLabel;
        statusNode.className = "sow-campaign__episode-status sow-campaign__featured-status " + statusClass;
        if (statusChanged && prevEpisodeId && prevEpisodeId !== episodeId) {
            triggerChipFlipLock(statusNode, { delayMs: 55, reduced });
        }
    }

    const mapName = episode.map_name || campaignEpisodeMapName(episodeId);
    const nextMapSrc = lobbyThumb({ map_name: mapName });
    const mapThumb = featured.querySelector<HTMLImageElement>(".sow-campaign__map-thumb");
    if (mapThumb && mapThumb.getAttribute("src") !== nextMapSrc) {
        const thumbWrap = mapThumb.closest<HTMLElement>(".sow-campaign__map-thumb-wrap");
        if (reduced || !thumbWrap || !prevEpisodeId) {
            mapThumb.src = nextMapSrc;
        } else {
            predecodeImageUrl(nextMapSrc, 90).then(() => {
                if (campaignShowcaseSeq.get(featured) !== seq || !mapThumb.isConnected) return;
                if (mapThumb.getAttribute("src") === nextMapSrc) return;
                const prevThumbTimer = campaignMapThumbTimers.get(thumbWrap);
                if (prevThumbTimer !== undefined) {
                    window.clearTimeout(prevThumbTimer);
                    campaignMapThumbTimers.delete(thumbWrap);
                }
                thumbWrap.querySelectorAll(".sow-campaign__map-thumb--outgoing").forEach((n) => n.remove());
                const outgoingThumb = mapThumb.cloneNode(false) as HTMLImageElement;
                outgoingThumb.classList.add("sow-campaign__map-thumb--outgoing");
                thumbWrap.appendChild(outgoingThumb);
                mapThumb.src = nextMapSrc;
                campaignMapThumbTimers.set(
                    thumbWrap,
                    window.setTimeout(() => {
                        campaignMapThumbTimers.delete(thumbWrap);
                        if (outgoingThumb.isConnected) outgoingThumb.remove();
                    }, 280),
                );
            });
        }
    }
    const mapLabel = featured.querySelector<HTMLElement>(".sow-campaign__meta-map strong");
    const nextMapLabel = formatMapName(mapName);
    if (mapLabel && mapLabel.textContent !== nextMapLabel) {
        mapLabel.textContent = nextMapLabel;
        if (prevEpisodeId && prevEpisodeId !== episodeId) {
            triggerChipFlipLock(mapLabel, { delayMs: 90, reduced });
        }
    }

    const advisorAvatar = featured.querySelector<HTMLImageElement>(".sow-campaign__advisor-avatar");
    if (advisorAvatar) setAvatarImage(advisorAvatar, asset("gameplay/avatars/" + leaderArtSlug(heroSlug) + ".webp"));
    const advisorName = featured.querySelector<HTMLElement>(".sow-campaign__meta-advisor strong");
    if (advisorName && advisorName.textContent !== heroName) {
        advisorName.textContent = heroName;
        if (prevEpisodeId && prevEpisodeId !== episodeId) {
            triggerChipFlipLock(advisorName, { delayMs: 75, reduced });
        }
    }

    const playBtn = featured.querySelector<HTMLButtonElement>(".sow-campaign__action-play");
    if (playBtn) {
        const wasDisabled = playBtn.disabled;
        const prevLabel = playBtn.querySelector("span")?.textContent || "";
        playBtn.dataset.episodeId = episode.id;
        playBtn.disabled = !unlocked;
        const labelText = completed
            ? SOW_t("lobbies.replay")
            : isNext
              ? SOW_t("lobbies.continue")
              : SOW_t("lobbies.play");
        const span = playBtn.querySelector("span");
        const iconNode = playBtn.querySelector("i");
        if (span && iconNode) {
            span.textContent = labelText;
            if (!unlocked) iconNode.innerHTML = menuIcon("lock");
            else iconNode.textContent = completed ? "↺" : "▶";
        } else {
            const actionIcon = !unlocked ? menuIcon("lock") : completed ? "↺" : "▶";
            playBtn.innerHTML = `<span>${esc(labelText)}</span> <i>${actionIcon}</i>`;
        }
        if ((wasDisabled !== !unlocked || prevLabel !== labelText) && prevEpisodeId && prevEpisodeId !== episodeId) {
            triggerChipFlipLock(playBtn, { delayMs: 110, reduced });
        }
    }

    return true;
}

function renderCampaignEpisode(
    episode: MenuCampaignEpisode,
    continueId: string,
    isSelected: boolean = false,
) {
    const completed = !!episode.completed;
    const unlocked = !!episode.unlocked;
    const isNext = unlocked && !completed && episode.id === continueId;
    const title = localizedText(episode.title);
    const subtitle = localizedText(episode.subtitle);
    const mapName = episode.map_name || campaignEpisodeMapName(episode.id);
    const mapArt = lobbyThumb({ map_name: mapName });
    const heroSlug = campaignEpisodeHeroSlug(episode.id);
    const avatar = asset("gameplay/avatars/" + leaderArtSlug(heroSlug) + ".webp");
    const status = completed
        ? SOW_t("lobbies.completed")
        : unlocked
          ? isNext
              ? SOW_t("lobbies.next")
              : SOW_t("lobbies.available")
          : SOW_t("lobbies.locked");
    const label = completed
        ? SOW_t("lobbies.replay")
        : isNext
          ? SOW_t("lobbies.continue")
          : SOW_t("lobbies.play");
    const action = unlocked
        ? "<button class='sow-menu__secondary sow-campaign__play' type='button' data-command='start_campaign_episode' data-episode-id='" +
          esc(episode.id) +
          "'>" +
          esc(label) +
          " <span>" +
          (completed ? "↺" : "↗") +
          "</span></button>"
        : "<button class='sow-menu__secondary sow-campaign__play' type='button' disabled>" +
          esc(SOW_t("lobbies.locked")) +
          "</button>";
    const archetype = blitzArchetypeTag(episode.id);
    const archetypeHtml = archetype
        ? `<span class='sow-campaign__archetype-tag is-${esc(archetype.kind)}'>${esc(archetype.label)}</span>`
        : "";
    return (
        "<article class='sow-campaign__episode" +
        (completed ? " is-complete" : unlocked ? " is-unlocked" : " is-locked") +
        (isNext ? " is-next" : "") +
        (isSelected ? " is-selected" : "") +
        "' data-command='select_campaign_episode' data-episode-id='" +
        esc(episode.id) +
        "' role='button' tabindex='0' aria-pressed='" +
        isSelected +
        "'>" +
        "<div class='sow-campaign__episode-art' aria-hidden='true'><img class='sow-campaign__map-art' src='" +
        esc(mapArt) +
        "' alt='' loading='lazy' decoding='async'><img class='sow-campaign__leader-art' " +
        avatarImageAttribute(avatar) +
        " alt='' loading='lazy' decoding='async'></div>" +
        "<div class='sow-campaign__episode-copy'><div class='sow-campaign__episode-status'>" +
        esc(status) +
        archetypeHtml +
        "</div>" +
        "<h2>" +
        esc(title) +
        "</h2>" +
        "<p>" +
        esc(subtitle) +
        "</p>" +
        "<div class='sow-campaign__episode-actions'>" +
        action +
        "</div>" +
        "</div>" +
        "</article>"
    );
}

export function renderCampaign() {
    const campaign = menuUi.state && menuUi.state.campaign;
    const episodes = campaign && Array.isArray(campaign.episodes) ? campaign.episodes : [];
    const continueId = (campaign && campaign.continue_episode) || "";

    // Determine selected episode
    let selectedId = menuUi.selectedCampaignEpisode || "";
    if (!selectedId || !episodes.some((e) => e.id === selectedId)) {
        if (continueId && episodes.some((e) => e.id === continueId)) {
            selectedId = continueId;
        } else {
            const firstAvailable = episodes.find((e) => e.unlocked && !e.completed);
            selectedId = firstAvailable ? firstAvailable.id : episodes[0] ? episodes[0].id : "";
        }
    }
    menuUi.selectedCampaignEpisode = selectedId;
    const selectedEpisode = episodes.find((e) => e.id === selectedId) || episodes[0] || null;

    // Group into Sagas
    const sagasMap = new Map<
        string,
        { id: string; title: string; count: number; completed: number; heroSlug: string }
    >();
    episodes.forEach((ep) => {
        const sagaId = campaignEpisodeSagaId(ep.id);
        let s = sagasMap.get(sagaId);
        if (!s) {
            s = {
                id: sagaId,
                title: campaignSagaTitle(sagaId),
                count: 0,
                completed: 0,
                heroSlug: campaignEpisodeHeroSlug(ep.id),
            };
            sagasMap.set(sagaId, s);
        }
        s.count++;
        if (ep.completed) s.completed++;
    });

    const totalCompleted = episodes.filter((e) => e.completed).length;
    const tacticsDone = Boolean(campaign && campaign.tactics_completed);
    const defaultSaga = sagasMap.has("deployment_practice") ? "deployment_practice" : "all";
    const requestedSaga = menuUi.selectedCampaignSaga || (!tacticsDone ? defaultSaga : "all");
    const activeSaga =
        requestedSaga === "all" || sagasMap.has(requestedSaga)
            ? requestedSaga
            : !tacticsDone
              ? defaultSaga
              : "all";
    menuUi.selectedCampaignSaga = activeSaga;

    const filteredEpisodes =
        activeSaga === "all"
            ? episodes
            : episodes.filter((ep) => campaignEpisodeSagaId(ep.id) === activeSaga);

    let featuredHtml = "";
    if (selectedEpisode) {
        const heroSlug = campaignEpisodeHeroSlug(selectedEpisode.id);
        const heroArt = campaignEpisodeHeroArt(heroSlug);
        const heroName = campaignEpisodeHeroName(selectedEpisode.id, heroSlug);
        const mapName = selectedEpisode.map_name || campaignEpisodeMapName(selectedEpisode.id);
        const mapThumb = lobbyThumb({ map_name: mapName });
        const mapDisplayName = formatMapName(mapName);
        const avatar = asset("gameplay/avatars/" + leaderArtSlug(heroSlug) + ".webp");
        const completed = !!selectedEpisode.completed;
        const unlocked = !!selectedEpisode.unlocked;
        const isNext = unlocked && !completed && selectedEpisode.id === continueId;
        const statusLabel = completed
            ? SOW_t("lobbies.completed")
            : unlocked
              ? isNext
                  ? SOW_t("lobbies.next")
                  : SOW_t("lobbies.available")
              : SOW_t("lobbies.locked");
        const statusClass = completed
            ? "is-complete"
            : unlocked
              ? isNext
                  ? "is-next"
                  : "is-unlocked"
              : "is-locked";
        const chapterTitle = campaignSagaTitle(campaignEpisodeSagaId(selectedEpisode.id));
        const playLabel = completed
            ? SOW_t("lobbies.replay")
            : isNext
              ? SOW_t("lobbies.continue")
              : SOW_t("lobbies.play");
        const playIcon = completed ? "↺" : "▶";

        const playAction = unlocked
            ? "<button class='sow-menu__primary sow-campaign__action-play' type='button' data-command='start_campaign_episode' data-episode-id='" +
              esc(selectedEpisode.id) +
              "'><span>" +
              esc(playLabel) +
              "</span> <i>" +
              playIcon +
              "</i></button>"
            : "<button class='sow-menu__primary sow-campaign__action-play' type='button' disabled><span>" +
              esc(SOW_t("lobbies.locked")) +
              "</span> <i>" + menuIcon("lock") + "</i></button>";

        featuredHtml =
            "<section class='sow-campaign__featured' data-episode-id='" +
            esc(selectedEpisode.id) +
            "' aria-labelledby='sow-campaign-selected-title'>" +
            "<div class='sow-campaign__hero-backdrop' aria-hidden='true'>" +
            "<picture class='sow-campaign__hero-picture'>" +
            "<source media='(max-width: 900px), (orientation: portrait)' srcset='" +
            esc(heroArt.band) +
            "'>" +
            "<img class='sow-campaign__hero-img' src='" +
            esc(heroArt.column) +
            "' alt='" +
            esc(heroName) +
            "' data-campaign-hero-art data-hero-slug='" +
            esc(heroSlug) +
            "' fetchpriority='high'>" +
            "</picture>" +
            "<div class='sow-campaign__hero-vignette'></div>" +
            "<div class='sow-campaign__hero-glow'></div>" +
            "</div>" +
            "<div class='sow-campaign__featured-content'>" +
            "<div class='sow-campaign__featured-badges'>" +
            "<span class='sow-campaign__chapter-tag'>" +
            esc(chapterTitle) +
            "</span>" +
            "<div class='sow-campaign__episode-status sow-campaign__featured-status " +
            statusClass +
            "'>" +
            esc(statusLabel) +
            "</div>" +
            "</div>" +
            "<div class='sow-campaign__featured-titles'>" +
            "<h2 class='sow-campaign__featured-title' id='sow-campaign-selected-title'>" +
            esc(localizedText(selectedEpisode.title)) +
            "</h2>" +
            "<p class='sow-campaign__featured-subtitle'>" +
            esc(localizedText(selectedEpisode.subtitle)) +
            "</p>" +
            "</div>" +
            "<div class='sow-campaign__featured-meta'>" +
            "<div class='sow-campaign__meta-item sow-campaign__meta-advisor'>" +
            "<img class='sow-campaign__advisor-avatar' " +
            avatarImageAttribute(avatar) +
            " alt='' loading='lazy'>" +
            "<div><small class='sow-campaign__meta-label'>" +
            esc(SOW_t("menu.heroes")) +
            "</small><strong>" +
            esc(heroName) +
            "</strong></div>" +
            "</div>" +
            "<div class='sow-campaign__meta-item sow-campaign__meta-map'>" +
            "<span class='sow-campaign__map-thumb-wrap'><img class='sow-campaign__map-thumb' src='" +
            esc(mapThumb) +
            "' alt='' loading='lazy'></span>" +
            "<div><small class='sow-campaign__meta-label'>" +
            esc(SOW_t("lobbies.map")) +
            "</small><strong>" +
            esc(mapDisplayName) +
            "</strong></div>" +
            "</div>" +
            "</div>" +
            "<div class='sow-campaign__featured-actions'>" +
            playAction +
            "</div>" +
            "</div>" +
            "</section>";
    }

    const sagaTabsHtml =
        "<button class='sow-campaign__saga-tab" +
        (activeSaga === "all" ? " is-active" : "") +
        "' type='button' data-command='select_campaign_saga' data-saga-id='all'>" +
        "<span class='sow-campaign__saga-name'>" +
        esc(SOW_t("lobbies.the_saga")) +
        "</span>" +
        "<span class='sow-campaign__saga-count'>" +
        totalCompleted +
        "/" +
        episodes.length +
        "</span></button>" +
        Array.from(sagasMap.values())
            .map(
                (saga) =>
                    "<button class='sow-campaign__saga-tab" +
                    (activeSaga === saga.id ? " is-active" : "") +
                    "' type='button' data-command='select_campaign_saga' data-saga-id='" +
                    esc(saga.id) +
                    "'>" +
                    "<img class='sow-campaign__saga-avatar' " +
                    avatarImageAttribute(asset("gameplay/avatars/" + leaderArtSlug(saga.heroSlug) + ".webp")) +
                    " alt='' loading='lazy'>" +
                    "<span class='sow-campaign__saga-name'>" +
                    esc(saga.title) +
                    "</span>" +
                    "<span class='sow-campaign__saga-count'>" +
                    saga.completed +
                    "/" +
                    saga.count +
                    "</span></button>",
            )
            .join("");

    const isSagaComplete = episodes.length > 0 && totalCompleted === episodes.length;

    const continueButton = continueId
        ? "<button class='sow-menu__primary' type='button' data-command='start_campaign_episode' data-episode-id='" +
          esc(continueId) +
          "'>" +
          esc(SOW_t("lobbies.continue_campaign")) +
          " <span>↗</span></button>"
        : isSagaComplete
          ? "<div class='sow-campaign__complete'>" + esc(SOW_t("lobbies.saga_complete")) + "</div>"
          : "";

    const optText = (key: string, fallback: string, vars?: Record<string, unknown>) =>
        window.SOW_hasText?.(key) ? String(SOW_t(key, vars)) : fallback;
    const streak = Number(campaign && campaign.conquest_streak) || 0;
    const bestStreak = Number(campaign && campaign.best_conquest_streak) || 0;
    const superTier = Math.min(3, Number(campaign && campaign.supercharger_tier) || streak);
    const superchargerTitle = optText("lobbies.supercharger_title", "Warlord Supercharger");
    const superchargerCount =
        (streak > 0
            ? optText("lobbies.supercharger_streak", `Streak x${streak}`, { streak })
            : optText("lobbies.supercharger_ignite", "Win 1 match to ignite")) +
        (bestStreak > 1
            ? " · " + optText("lobbies.supercharger_best", `Best x${bestStreak}`, { best: bestStreak })
            : "");
    const superchargerBar =
        "<section class='sow-campaign__supercharger' aria-label='" +
        esc(superchargerTitle) +
        "'>" +
        "<div class='sow-supercharger__head'>" +
        "<span class='sow-supercharger__title'>" +
        "<svg class='sow-supercharger__icon' viewBox='0 0 24 24' width='15' height='15' fill='currentColor' aria-hidden='true'><path d='M13.5 2.2c.2 2.4-1 4.2-2.6 5.6C9.4 9.1 8 10.6 8 13.1c0 2.1 1.6 3.9 3.9 4.2-.8-.7-1.2-1.6-1.2-2.7 0-1.6 1-2.8 2.2-3.9.9-.8 1.7-1.6 2-2.9 1.9 1.4 3.1 3.5 3.1 5.9 0 3.7-2.8 6.5-6.6 6.5-3.9 0-6.9-2.9-6.9-6.9 0-3.3 2.1-6 4.7-8.2 1.6-1.3 3.2-2.6 4.3-4.9Z'/></svg>" +
        "<span>" +
        esc(superchargerTitle) +
        "</span></span>" +
        "<span class='sow-supercharger__count'>" +
        esc(superchargerCount) +
        "</span>" +
        "</div>" +
        "<div class='sow-supercharger__tiers'>" +
        `<div class='sow-supercharger__tier${superTier >= 1 ? " is-active" : ""}'><b>T1</b><span>${esc(optText("lobbies.supercharger_t1", "+15% Troops"))}</span></div>` +
        `<div class='sow-supercharger__tier${superTier >= 2 ? " is-active" : ""}'><b>T2</b><span>${esc(optText("lobbies.supercharger_t2", "+25% + City Lv1"))}</span></div>` +
        `<div class='sow-supercharger__tier${superTier >= 3 ? " is-active" : ""}'><b>T3</b><span>${esc(optText("lobbies.supercharger_t3", "+35% +30% Atk + Tower"))}</span></div>` +
        "</div>" +
        "</section>";

    const heroChoicePool =
        campaign && Array.isArray(campaign.hero_choice_pool) && campaign.hero_choice_pool.length
            ? campaign.hero_choice_pool
            : ["joan_of_arc", "lakshmibai", "alexander"];
    const advCompleted = Boolean(campaign && campaign.advanced_tactics_completed);
    const heroClaimed = (campaign && campaign.advanced_tactics_hero_claimed) || "";
    const rewardBanner =
        activeSaga === "tactics" || (!tacticsDone && activeSaga === "all")
            ? "<section class='sow-campaign__tier-banner'>" +
              "<strong>" +
              esc(SOW_t("lobbies.campaign_tactics_reward_title") || "Tactics Rewards") +
              "</strong>" +
              "<span>" +
              esc(
                  SOW_t("lobbies.campaign_tactics_reward_desc") ||
                      "Unlocks Daily & Weekly Ops + Sun Tzu + Gems & Hero XP",
              ) +
              (tacticsDone ? " · ✓" : "") +
              "</span></section>"
            : activeSaga === "advanced_tactics" || advCompleted
              ? "<section class='sow-campaign__reward-claim" +
                (advCompleted && !heroClaimed ? " is-claimable" : "") +
                "'>" +
                "<div class='sow-campaign__reward-head'>" +
                "<img class='sow-campaign__reward-skin' src='" +
                esc(asset("gameplay/skins/imperial_vanguard.svg")) +
                "' alt='' width='42' height='42'>" +
                "<div><strong>" +
                esc(SOW_t("lobbies.campaign_adv_reward_title") || "Advanced Tactics Grand Prize") +
                "</strong><p>" +
                esc(
                    SOW_t("lobbies.campaign_adv_reward_desc") ||
                        "Imperial Vanguard Skin + Grand Tactician Achievement + Choose 1 of 3 Common Heroes",
                ) +
                "</p></div></div>" +
                "<div class='sow-campaign__hero-choices'>" +
                heroChoicePool
                    .map((slug) => {
                        const leader = leaderById(slug);
                        const artSlug = leaderArtSlug(leader || slug);
                        const name = leader ? leaderDisplayName(leader) : slug;
                        const avatarSrc = asset("gameplay/avatars/" + artSlug + ".webp");
                        const isChosen = heroClaimed === slug;
                        const isClaimable = advCompleted && !heroClaimed;
                        const disabled = !isClaimable;
                        const badgeText = isChosen
                            ? SOW_t("missions.claimed") || "Claimed"
                            : isClaimable
                              ? SOW_t("missions.claim") || "Claim"
                              : SOW_t("lobbies.locked") || "Locked";
                        return (
                            "<button type='button' class='sow-heroes__featured sow-campaign__hero-choice" +
                            (isChosen ? " is-chosen" : "") +
                            (isClaimable ? " is-claimable" : "") +
                            "' data-command='claim_campaign_hero' data-leader-id='" +
                            esc(slug) +
                            "' data-rarity='" +
                            esc((leader && leader.rarity) || "common") +
                            "' aria-label='" +
                            esc(name + " · " + badgeText) +
                            "' style='--sow-hero-featured-placeholder:url(" +
                            esc(JSON.stringify(avatarSrc)) +
                            ")'" +
                            (disabled ? " disabled" : "") +
                            ">" +
                            "<picture>" +
                            "<source media='(orientation: portrait)' width='1920' height='1080' srcset='" +
                            esc(leaderArtUrl(artSlug, "desktop")) +
                            "'>" +
                            "<img src='" +
                            esc(leaderArtUrl(artSlug, "mobile")) +
                            "' alt='' width='1080' height='1920' loading='lazy' decoding='async'>" +
                            "</picture>" +
                            "<span class='sow-campaign__hero-choice-badge" +
                            (isChosen ? " is-chosen" : isClaimable ? " is-claimable" : "") +
                            "'>" +
                            esc(badgeText) +
                            "</span>" +
                            "<div class='sow-heroes__featured-copy sow-campaign__hero-choice-copy'>" +
                            renderHeroBriefing(leader || slug, "draft") +
                            "</div></button>"
                        );
                    })
                    .join("") +
                "</div></section>"
              : "";

    return (
        "<main class='sow-menu__main sow-campaign' data-screen-panel='campaign'>" +
        "<header class='sow-campaign__intro'>" +
        "<button class='sow-menu__secondary sow-campaign__back-btn' type='button' data-command='close_campaign'>← " +
        esc(SOW_t("lobbies.back")) +
        "</button>" +
        "<div class='sow-campaign__header-group'>" +
        "<p class='sow-menu__eyebrow'>" +
        esc(SOW_t("lobbies.single_player")) +
        "</p>" +
        "<h1>" +
        esc(SOW_t("lobbies.campaign_chronicles")).replace("\n", " ") +
        "</h1>" +
        "</div>" +
        "</header>" +
        "<nav class='sow-campaign__sagas-nav'><div class='sow-campaign__sagas-rail'>" +
        sagaTabsHtml +
        "</div></nav>" +
        "<div class='sow-campaign__workspace'>" +
        featuredHtml +
        "<section class='sow-menu__battlefield sow-campaign__battlefield sow-campaign__roster'>" +
        "<div class='sow-campaign__heading'><div><p class='sow-menu__eyebrow'>" +
        esc(campaignSagaTitle(activeSaga)) +
        "</p><h2>" +
        esc(SOW_t("lobbies.episodes")) +
        "</h2></div>" +
        continueButton +
        "</div>" +
        rewardBanner +
        superchargerBar +
        "<div class='sow-campaign__episodes'>" +
        (filteredEpisodes.length
            ? filteredEpisodes
                  .map((episode) => renderCampaignEpisode(episode, continueId, episode.id === selectedId))
                  .join("")
            : "<p class='sow-menu__empty'>" + esc(SOW_t("lobbies.campaign_unavailable")) + "</p>") +
        "</div>" +
        "</section>" +
        "</div>" +
        "</main>"
    );
}

function renderCustomHubLiveLabel(): string {
    return (
        "<span class='sow-custom-hub__live-label'>" +
        "<span class='sow-custom-hub__live-dot' aria-hidden='true'></span>" +
        "<span>" +
        esc(SOW_t("lobbies.active_matches")).replace("\n", " ") +
        "</span></span>"
    );
}

function renderCustomHubTabs(activeTab: "browser" | "create"): string {
    const openRooms = openCustomRoomsCount();
    const isBrowser = activeTab === "browser";
    const isCreate = activeTab === "create";
    return (
        "<div class='sow-custom-hub__tabs' role='tablist' aria-label='" +
        esc(SOW_t("lobbies.custom_game")) +
        "'>" +
        "<button type='button' role='tab' aria-selected='" +
        String(isBrowser) +
        "' class='sow-custom-hub__tab" +
        (isBrowser ? " is-active" : "") +
        "' data-command='open_browser'>" +
        renderCustomHubLiveLabel() +
        "<span class='sow-custom-hub__count' data-custom-hub-count" +
        (openRooms > 0 ? "" : " hidden") +
        ">" +
        openRooms +
        "</span>" +
        "</button>" +
        "<button type='button' role='tab' aria-selected='" +
        String(isCreate) +
        "' class='sow-custom-hub__tab sow-custom-hub__tab--create" +
        (isCreate ? " is-active" : "") +
        "' data-command='open_create'>" +
        createTacticalIcon("plus") +
        "<span>" +
        esc(SOW_t("menu.create_game")) +
        "</span>" +
        "</button>" +
        "</div>"
    );
}

export function renderBrowser() {
    return (
        "<main class='sow-menu__main sow-browser sow-custom-hub' data-screen-panel='browser'>" +
        "<section class='sow-menu__command sow-browser__header sow-custom-hub__header'>" +
        "<div class='sow-browser__title-bar'>" +
        "<button class='sow-menu__secondary sow-browser__back-btn' type='button' data-command='close_overlay'>← <span>" +
        esc(SOW_t("lobbies.back")) +
        "</span></button>" +
        "</div>" +
        renderCustomHubTabs("browser") +
        "<div class='sow-browser__toolbar'>" +
        "<div class='sow-menu__browser-search'>" +
        "<span class='sow-browser__search-icon' aria-hidden='true'>" +
        createTacticalIcon("search") +
        "</span>" +
        "<input data-role='browser-search' type='search' placeholder='" +
        esc(SOW_t("lobbies.search_map_host")) +
        "' value=\"" +
        esc(menuUi.browserSearchQuery) +
        "\" aria-label='" +
        esc(SOW_t("lobbies.search_map_host")) +
        "'>" +
        "</div>" +
        "<form class='sow-menu__join sow-browser__join' data-form='join'>" +
        "<input name='code' inputmode='numeric' autocomplete='off' placeholder='" +
        esc(SOW_t("menu.lobby_code")) +
        "' aria-label='" +
        esc(SOW_t("menu.lobby_code")) +
        "'>" +
        "<button type='submit'>" +
        esc(SOW_t("menu.join")) +
        "</button>" +
        "</form>" +
        "</div>" +
        renderFeedback() +
        "</section>" +
        "<section class='sow-menu__battlefield sow-browser__workspace'>" +
        "<section class='sow-menu__public sow-browser__public'>" +
        "<div class='sow-menu__lobbies' data-lobby-list='browser' data-patch-preserve='lobby-list-browser'></div>" +
        "</section>" +
        "</section>" +
        "</main>"
    );
}

const CREATE_TACTICAL_ICONS: Record<string, string> = {
    ffa: "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='m14.5 17.5-11-11V3h3.5l11 11'/><path d='m13 19 6-6'/><path d='m16 16 4 4'/><path d='m19 21 2-2'/><path d='m9.5 17.5 11-11V3H17L6 14'/><path d='m11 19-6-6'/><path d='m8 16-4 4'/><path d='m5 21-2-2'/></svg>",
    teams: "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10Z'/><path d='M12 4v17'/><path d='M5 10h14'/></svg>",
    coop: "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='m2 4 3 12h14l3-12-6 7-4-7-4 7-6-7zm3 16h14'/></svg>",
    vanilla:
        "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M12 22s7-3.5 7-9.5V6l-7-3-7 3v6.5C5 18.5 12 22 12 22Z'/><path d='m9 12 2 2 4-4'/></svg>",
    terminator:
        "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M13 2 4 14h7l-1 8 9-12h-7l1-8Z'/></svg>",
    spawn_random:
        "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><rect x='3' y='3' width='18' height='18' rx='3'/><circle cx='8.5' cy='8.5' r='1' fill='currentColor'/><circle cx='15.5' cy='8.5' r='1' fill='currentColor'/><circle cx='12' cy='12' r='1' fill='currentColor'/><circle cx='8.5' cy='15.5' r='1' fill='currentColor'/><circle cx='15.5' cy='15.5' r='1' fill='currentColor'/></svg>",
    spawn_preset:
        "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M12 21s-6-5.3-6-10a6 6 0 1 1 12 0c0 4.7-6 10-6 10Z'/><circle cx='12' cy='11' r='2.5'/></svg>",
    public: "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><circle cx='12' cy='12' r='9'/><path d='M3 12h18'/><path d='M12 3a14 14 0 0 1 0 18'/><path d='M12 3a14 14 0 0 0 0 18'/></svg>",
    private:
        "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><rect x='5' y='11' width='14' height='10' rx='2'/><path d='M8 11V7a4 4 0 0 1 8 0v4'/></svg>",
    solo: "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><circle cx='12' cy='8' r='4'/><path d='M5 20a7 7 0 0 1 14 0'/></svg>",
    players:
        "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2'/><circle cx='9' cy='7' r='4'/><path d='M22 21v-2a4 4 0 0 0-3-3.87'/><path d='M16 3.13a4 4 0 0 1 0 7.75'/></svg>",
    tribes: "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M3 20h18L12 4 3 20Z'/><path d='m9.5 20 2.5-6 2.5 6'/></svg>",
    nations:
        "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M4 21h16'/><path d='M6 21V8l3 2 3-4 3 4 3-2v13'/><path d='M10 21v-5h4v5'/></svg>",
    seed: "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M10 3 8 21'/><path d='M16 3l-2 18'/><path d='M4 9h17'/><path d='M3 15h17'/></svg>",
    map: "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><polygon points='3 6 9 3 15 6 21 3 21 18 15 21 9 18 3 21'/><line x1='9' y1='3' x2='9' y2='18'/><line x1='15' y1='6' x2='15' y2='21'/></svg>",
    roster: "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M8 6h13'/><path d='M8 12h13'/><path d='M8 18h13'/><path d='M3 6h.01'/><path d='M3 12h.01'/><path d='M3 18h.01'/></svg>",
    prev: "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2.5' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='m15 18-6-6 6-6'/></svg>",
    next: "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2.5' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='m9 18 6-6-6-6'/></svg>",
    down: "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2.5' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='m6 9 6 6 6-6'/></svg>",
    plus: "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2.5' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M12 5v14M5 12h14'/></svg>",
    minus: "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2.5' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M5 12h14'/></svg>",
    search: "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><circle cx='11' cy='11' r='7'/><path d='m20 20-3.5-3.5'/></svg>",
    campaign:
        "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H20v20H6.5a2.5 2.5 0 0 1 0-5H20'/></svg>",
    play: "<svg class='sow-create__svg-icon' viewBox='0 0 24 24' fill='currentColor' aria-hidden='true'><path d='M8 5v14l11-7z'/></svg>",
};

export function createTacticalIcon(name: string): string {
    return CREATE_TACTICAL_ICONS[name] || menuIcon(name) || "";
}

let createMapAnimDirection: -1 | 0 | 1 = 0;

function availableMapCatalog() {
    const catalog = (menuUi.state && menuUi.state.map_catalog) || [];
    if (catalog.length) return catalog;
    return [mapInfo((menuUi.createDraft && menuUi.createDraft.map_name) || "world")];
}

function applyCreateMapSelection(mapKey: string, direction: -1 | 1) {
    if (!menuUi.createDraft) menuUi.createDraft = cloneConfig();
    const draft = menuUi.createDraft;
    const map = mapInfo(mapKey);
    if (!map) return;
    draft.map_name = map.key;
    draft.map_width = map.width;
    draft.map_height = map.height;
    if (map.key === "world") send("prefetch_world_map");
    const presets = Array.isArray(map.roster_presets) ? map.roster_presets : [];
    if (!presets.some((preset) => preset.id === draft.map_roster_preset)) {
        draft.map_roster_preset = map.default_roster || (presets[0] && presets[0].id) || null;
    }
    createMapAnimDirection = direction;
}

export function cycleCreateMap(direction: number) {
    const catalog = availableMapCatalog();
    if (!catalog.length) return;
    if (!menuUi.createDraft) menuUi.createDraft = cloneConfig();
    const currentKey = menuUi.createDraft.map_name || "world";
    const currentIndex = Math.max(
        0,
        catalog.findIndex((m) => m.key === currentKey),
    );
    const step = direction < 0 ? -1 : 1;
    const nextIndex = (currentIndex + step + catalog.length) % catalog.length;
    applyCreateMapSelection(catalog[nextIndex].key, step);
}

export function selectCreateMap(mapKey: string) {
    if (!mapKey) return;
    menuUi.createMapPickerOpen = false;
    const catalog = availableMapCatalog();
    if (!menuUi.createDraft) menuUi.createDraft = cloneConfig();
    const currentKey = menuUi.createDraft.map_name || "world";
    if (currentKey === mapKey) {
        if (mapKey === "world") send("prefetch_world_map");
        return;
    }
    const prevIdx = catalog.findIndex((m) => m.key === currentKey);
    const nextIdx = catalog.findIndex((m) => m.key === mapKey);
    const dir: -1 | 1 = nextIdx >= prevIdx ? 1 : -1;
    applyCreateMapSelection(mapKey, dir);
}

// Custom matches support up to 1024 human seats; teams remain capped at 32.
const CUSTOM_MAX_PLAYERS = 1024;
const MAX_TEAMS = 32;

/** Most teams a custom match can hold: every team keeps at least one seat. */
function maxCustomTeams(maxPlayers: number): number {
    return Math.max(2, Math.min(MAX_TEAMS, maxPlayers));
}

function clampTeamCount(draft: MenuCustomGameConfig) {
    const most = maxCustomTeams(Number(draft.max_players) || 8);
    draft.team_count = Math.max(2, Math.min(most, Number(draft.team_count) || 2));
}

export function stepCreateSlider(field: string, delta: number) {
    if (!menuUi.createDraft) menuUi.createDraft = cloneConfig();
    const draft = menuUi.createDraft;
    if (field === "max_players") {
        const cur = Number(draft.max_players) || 8;
        draft.max_players = Math.max(2, Math.min(CUSTOM_MAX_PLAYERS, cur + delta));
        clampTeamCount(draft);
    } else if (field === "team_count") {
        draft.team_count = (Number(draft.team_count) || 2) + delta;
        clampTeamCount(draft);
    } else if (field === "bot_count") {
        const maxTribes = botLimit("tribes", 400);
        const cur = draft.bot_count != null ? Number(draft.bot_count) : 128;
        draft.bot_count = Math.max(0, Math.min(maxTribes, cur + delta));
    } else if (field === "nation_count") {
        const maxNations = botLimit("nations", 129);
        const cur = draft.nation_count != null ? Number(draft.nation_count) : 0;
        draft.nation_count = Math.max(0, Math.min(maxNations, cur + delta));
    } else if (field === "seed") {
        const cur = Number(draft.seed) || 42;
        draft.seed = Math.max(1, Math.min(9999, cur + delta));
    }
}

function sliderFillPercent(val: number, min: number, max: number): number {
    if (max <= min) return 0;
    return Math.max(0, Math.min(100, Math.round(((val - min) / (max - min)) * 100)));
}

// One bot per catalog character: the sliders stop at the catalog size.
function botLimit(role: keyof MenuState["bot_limits"], fallback: number) {
    const limit = menuUi.state!.bot_limits && Number(menuUi.state!.bot_limits[role]);
    return limit > 0 ? limit : fallback;
}

export function cloneConfig(): MenuCustomGameConfig {
    const config = JSON.parse(JSON.stringify(menuUi.state!.custom_game_config || {}));
    config.auto_start_when_full = config.auto_start_when_full !== false;
    if (["coop", "co-op", "pve", "humansvsnations", "humans vs nations", "hvn", "hnv"].includes(
        String(config.game_mode || "").toLowerCase(),
    )) {
        config.game_mode = "Coop";
    }
    return config;
}

export function syncCreateDraft(form: HTMLFormElement) {
    if (!menuUi.createDraft) menuUi.createDraft = cloneConfig();
    const draft = menuUi.createDraft;
    const prevMap = draft.map_name || "world";
    Array.prototype.forEach.call(form.elements, function (field: Element) {
        if (!(field instanceof HTMLInputElement) || !field.name) return;
        if (field.name === "session_mode") {
            menuUi.createOffline = field.value === "offline";
        } else if (field.name === "visibility") {
            menuUi.createPrivate = field.value === "private";
        } else if (field.name === "password") {
            menuUi.createPassword = field.value;
        } else if (field.name === "auto_start_when_full") {
            draft.auto_start_when_full = field.checked;
        } else if (
            field.name === "bot_count" ||
            field.name === "nation_count" ||
            field.name === "max_players" ||
            field.name === "team_count" ||
            field.name === "seed" ||
            field.name === "global_speed_multiplier"
        ) {
            draft[field.name] = Number(field.value);
        } else if (field.name === "map_name") {
            if (field.value && field.value !== prevMap) {
                const catalog = availableMapCatalog();
                const prevIdx = catalog.findIndex((m) => m.key === prevMap);
                const nextIdx = catalog.findIndex((m) => m.key === field.value);
                createMapAnimDirection = nextIdx >= prevIdx ? 1 : -1;
            }
            draft.map_name = field.value;
            const map = mapInfo(field.value);
            if (map) {
                draft.map_width = map.width;
                draft.map_height = map.height;
            }
        } else if (field.name !== "visibility") {
            draft[field.name] = field.value;
        }
    });
    const selected = mapInfo(draft.map_name || "world");
    const presets = Array.isArray(selected.roster_presets) ? selected.roster_presets : [];
    if (
        !presets.some(function (preset) {
            return preset.id === draft.map_roster_preset;
        })
    ) {
        draft.map_roster_preset = selected.default_roster || null;
    }
    clampTeamCount(draft);
    const teamRange = form.querySelector<HTMLInputElement>("input[name='team_count']");
    if (teamRange) {
        teamRange.max = String(maxCustomTeams(Number(draft.max_players) || 8));
        teamRange.value = String(draft.team_count);
        const badge = form.querySelector<HTMLElement>("[data-val-for='team_count']");
        if (badge) badge.textContent = String(draft.team_count);
    }
}

export function renderPasswordModal() {
    if (menuUi.passwordLobbyId == null) return "";
    const lobby = findLobby(menuUi.passwordLobbyId);
    const title = lobby ? formatMapName(lobby) : SOW_t("lobbies.private_lobby");
    const error = menuUi.state!.error
        ? "<div class='sow-menu__status sow-menu__status--error'>" +
          esc(localizedText(menuUi.state!.error)) +
          "</div>"
        : "";
    return (
        "<div class='sow-menu__overlay' data-menu-overlay='password'><form class='sow-menu__modal sow-menu__password-modal' data-form='password' novalidate>" +
        "<div class='sow-menu__modal-head'><div><p class='sow-menu__panel-label'>" +
        esc(SOW_t("lobbies.password_required")) +
        "</p><h2>" +
        esc(title) +
        "</h2></div>" +
        "<button class='sow-menu__icon-button' type='button' data-command='close_password' aria-label='" +
        esc(SOW_t("menu.close")) +
        "'><svg viewBox='0 0 24 24' width='18' height='18' fill='none' stroke='currentColor' stroke-width='2.4' stroke-linecap='round' aria-hidden='true'><line x1='18' y1='6' x2='6' y2='18'/><line x1='6' y1='6' x2='18' y2='18'/></svg></button></div>" +
        "<p class='sow-menu__tagline'>" +
        esc(SOW_t("lobbies.private_lobby_hint")) +
        "</p>" +
        "<label class='sow-menu__form-field'>" +
        esc(SOW_t("lobbies.password")) +
        "<input class='sow-menu__field' name='password' type='password' autocomplete='current-password' value='" +
        esc(menuUi.passwordDraft) +
        "' autofocus></label>" +
        error +
        "<div class='sow-menu__modal-actions'><button class='sow-menu__secondary' type='button' data-command='close_password'>" +
        esc(SOW_t("lobbies.cancel")) +
        "</button><button class='sow-menu__primary' type='submit'>" +
        esc(SOW_t("lobbies.join_lobby")) +
        " <span>↗</span></button></div></form></div>"
    );
}

const createMapStageSeq = new WeakMap<HTMLElement, number>();
const createMapCutTimers = new WeakMap<HTMLElement, number>();
const createDimsTimers = new WeakMap<HTMLElement, number>();

export function syncCreateMapStage() {
    const panel = activeScreenPanel();
    if (!panel || panel.dataset.screenPanel !== "create") return;
    const stage = panel.querySelector<HTMLElement>("[data-create-map-stage]");
    if (!stage) return;

    const dir = createMapAnimDirection;
    createMapAnimDirection = 0;

    const config = menuUi.createDraft || cloneConfig();
    const selectedMap = mapInfo(config.map_name || "world");
    const mapThumbUrl = lobbyThumb({ map_name: selectedMap.key });
    const customPreviewUrl = lobbyThumb({ map_name: selectedMap.key }, "custom-preview.webp");
    const catalog = availableMapCatalog();
    const mapIndex = Math.max(
        0,
        catalog.findIndex((m) => m.key === selectedMap.key),
    );
    const currentMode = config.game_mode || "FFA";
    const maxPlayersVal = Number(config.max_players) || 8;
    const botCountVal = config.bot_count != null ? Number(config.bot_count) : 128;
    const nationCountVal = config.nation_count != null ? Number(config.nation_count) : 0;
    const totalEntities = maxPlayersVal + botCountVal + nationCountVal;
    const reduced = campaignMotionReduced();
    const isRtl = typeof document !== "undefined" && document.documentElement?.dir === "rtl";
    const rawDir: -1 | 1 = dir < 0 ? -1 : 1;
    const travelDir: -1 | 1 = isRtl ? (-rawDir as -1 | 1) : rawDir;

    const prevMapKey = stage.dataset.mapKey || "";
    const mapChanged = prevMapKey !== selectedMap.key;
    if (mapChanged) {
        stage.dataset.mapKey = selectedMap.key;
        const seq = (createMapStageSeq.get(stage) || 0) + 1;
        createMapStageSeq.set(stage, seq);
        const img = stage.querySelector<HTMLImageElement>(".sow-create__map-art:not(.sow-create__map-art--outgoing)");
        if (img) {
            const swapMapImg = (resolvedSrc: string, keepFallback: boolean) => {
                if (createMapStageSeq.get(stage) !== seq || !stage.isConnected) return;
                if (!reduced && prevMapKey) {
                    const prevCut = createMapCutTimers.get(stage);
                    if (prevCut !== undefined) {
                        window.clearTimeout(prevCut);
                        createMapCutTimers.delete(stage);
                    }
                    stage.querySelectorAll(".sow-create__map-art--outgoing").forEach((n) => n.remove());
                    const outgoing = img.cloneNode(false) as HTMLImageElement;
                    outgoing.classList.add("sow-create__map-art--outgoing");
                    outgoing.removeAttribute("data-map-preview-fallback");
                    outgoing.setAttribute("aria-hidden", "true");
                    stage.insertBefore(outgoing, img.nextSibling);
                    stage.dataset.cutDir = travelDir > 0 ? "next" : "prev";
                    stage.classList.remove("is-map-cutting");
                    const cleanCut = () => {
                        const t = createMapCutTimers.get(stage);
                        if (t !== undefined) {
                            window.clearTimeout(t);
                            createMapCutTimers.delete(stage);
                        }
                        if (outgoing.isConnected) outgoing.remove();
                        stage.classList.remove("is-map-cutting");
                        delete stage.dataset.cutDir;
                    };
                    if (typeof window.requestAnimationFrame === "function") {
                        window.requestAnimationFrame(() => {
                            if (createMapStageSeq.get(stage) === seq && stage.isConnected) {
                                stage.classList.add("is-map-cutting");
                            }
                        });
                    } else {
                        stage.classList.add("is-map-cutting");
                    }
                    createMapCutTimers.set(stage, window.setTimeout(cleanCut, 380));
                }
                delete img.dataset.patchFailedSrc;
                if (keepFallback) img.dataset.mapPreviewFallback = mapThumbUrl;
                else img.removeAttribute("data-map-preview-fallback");
                img.src = resolvedSrc;
                img.alt = formatMapName(selectedMap);
            };
            if (!prevMapKey || reduced) {
                swapMapImg(customPreviewUrl, true);
            } else {
                predecodeImageUrl(customPreviewUrl, 90).then((ok) => {
                    if (createMapStageSeq.get(stage) !== seq || !stage.isConnected) return;
                    if (ok) {
                        swapMapImg(customPreviewUrl, true);
                    } else {
                        predecodeImageUrl(mapThumbUrl, 90).then(() => {
                            swapMapImg(mapThumbUrl, false);
                        });
                    }
                });
            }
        }

        const titleEl = stage.querySelector<HTMLElement>("[data-create-map-title]");
        const nextTitle = formatMapName(selectedMap);
        if (titleEl && titleEl.textContent !== nextTitle) {
            renderKineticText(titleEl, nextTitle, { dir: travelDir, delayMs: 40, reduced });
        }
        const counterEl = stage.querySelector<HTMLElement>("[data-create-map-counter]");
        if (counterEl && catalog.length > 1) {
            syncOdometerValue(counterEl, `${mapIndex + 1} / ${catalog.length}`, { dir: rawDir, reduced });
        }
        const dimsEl = stage.querySelector<HTMLElement>("[data-create-map-dims]");
        const nextDims = SOW_t("lobbies.tiles", { width: selectedMap.width, height: selectedMap.height });
        if (dimsEl && dimsEl.textContent !== nextDims) {
            dimsEl.textContent = nextDims;
            if (!reduced && prevMapKey) {
                const prevDT = createDimsTimers.get(dimsEl);
                if (prevDT !== undefined) window.clearTimeout(prevDT);
                dimsEl.classList.remove("is-copy-entering");
                if (typeof window.requestAnimationFrame === "function") {
                    window.requestAnimationFrame(() => {
                        if (dimsEl.isConnected) dimsEl.classList.add("is-copy-entering");
                    });
                } else {
                    dimsEl.classList.add("is-copy-entering");
                }
                createDimsTimers.set(
                    dimsEl,
                    window.setTimeout(() => {
                        createDimsTimers.delete(dimsEl);
                        dimsEl.classList.remove("is-copy-entering");
                    }, 300),
                );
            }
        }
    }

    const modeChip = stage.querySelector<HTMLElement>(".sow-create__hud-chip--mode");
    const prevModeKey = stage.dataset.modeKey || "";
    if (modeChip && prevModeKey !== currentMode) {
        stage.dataset.modeKey = currentMode;
        const modeMeta: Record<string, { label: string; icon: string }> = {
            FFA: { label: SOW_t("lobbies.free_for_all"), icon: createTacticalIcon("ffa") },
            Teams: { label: SOW_t("lobbies.teams_two"), icon: createTacticalIcon("teams") },
            Coop: { label: SOW_t("lobbies.coop"), icon: createTacticalIcon("coop") },
        };
        const activeModeMeta = modeMeta[currentMode] || modeMeta.FFA;
        modeChip.dataset.modeTone = normalizeLobbyModeTone(currentMode);
        modeChip.innerHTML = activeModeMeta.icon + "<span>" + esc(activeModeMeta.label) + "</span>";
        if (prevModeKey) triggerChipFlipLock(modeChip, { reduced });
    }

    const forcesEl = stage.querySelector<HTMLElement>("[data-create-total-forces] b");
    if (forcesEl) {
        syncOdometerValue(forcesEl, String(totalEntities), { reduced });
    }
}

// Map picker: a head bar that slides a drawer down under the stage (search, region filter, map cards).
function foldSearchText(value: string): string {
    return value.toLocaleLowerCase().normalize("NFD").replace(/\p{M}/gu, "").trim();
}

function filteredCreateMaps() {
    const query = foldSearchText(menuUi.createMapSearchQuery);
    const region = menuUi.createMapRegionFilter || "all";
    return availableMapCatalog().filter(function (m) {
        if (region !== "all" && mapRegion(m.key) !== region) return false;
        return !query || foldSearchText(formatMapName(m) + " " + m.key).indexOf(query) >= 0;
    });
}

function createMapCardsHtml(maps: ReturnType<typeof availableMapCatalog>, activeKey: string): string {
    if (!maps.length) return "<p class='sow-create__map-empty'>" + esc(SOW_t("lobbies.no_maps_found")) + "</p>";
    return maps
        .map(function (m) {
            const active = m.key === activeKey;
            return (
                "<button type='button' class='sow-create__map-card" +
                (active ? " is-active" : "") +
                "' data-command='select_create_map' data-map-key='" +
                esc(m.key) +
                "' aria-pressed='" +
                String(active) +
                "'><img src='" +
                esc(lobbyThumb({ map_name: m.key })) +
                "' alt='' loading='lazy' decoding='async'><span class='sow-create__map-card-name'>" +
                esc(formatMapName(m)) +
                "</span></button>"
            );
        })
        .join("");
}

/** The map chooser: a panel opened from the map stage, with the drawer's search, filter and cards. */
export function renderCreateMapPanel(): string {
    if (!menuUi.createMapPickerOpen) return "";
    const selectedKey = (menuUi.createDraft && menuUi.createDraft.map_name) || "world";
    const title = esc(SOW_t("lobbies.select_map"));
    return (
        "<div class='sow-menu__overlay' data-menu-overlay='create-map'>" +
        "<section class='sow-menu__modal sow-create__map-modal' role='dialog' aria-modal='true' aria-label='" +
        title +
        "'><div class='sow-menu__modal-head'><h2>" +
        title +
        "</h2><button class='sow-menu__icon-button' type='button' data-command='close_create_map' aria-label='" +
        esc(SOW_t("menu.close")) +
        "'>×</button></div>" +
        "<div class='sow-create__map-filters'>" +
        "<label class='sow-control-search sow-create__map-search'>" +
        "<span class='sow-control-search__icon' aria-hidden='true'>" +
        createTacticalIcon("search") +
        "</span>" +
        "<input class='sow-control-search__input' data-role='create-map-search' type='search' placeholder='" +
        esc(SOW_t("lobbies.search_maps")) +
        "' aria-label='" +
        esc(SOW_t("lobbies.search_maps")) +
        "' value='" +
        esc(menuUi.createMapSearchQuery) +
        "' autocomplete='off' spellcheck='false'></label>" +
        renderRegionFilterDropdown({
            key: "create-map-region",
            label: SOW_t("lobbies.filter_maps_region"),
            name: "map_region",
            value: menuUi.createMapRegionFilter,
        }) +
        "</div>" +
        "<div class='sow-create__map-grid' data-create-map-grid>" +
        createMapCardsHtml(filteredCreateMaps(), selectedKey) +
        "</div>" +
        "</section></div>"
    );
}

/** Re-renders only the map cards, so the search field keeps focus while typing. */
export function refreshCreateMapGrid() {
    const grid = root.querySelector<HTMLElement>("[data-create-map-grid]");
    if (!grid) return;
    const selectedKey = (menuUi.createDraft && menuUi.createDraft.map_name) || "world";
    grid.innerHTML = createMapCardsHtml(filteredCreateMaps(), selectedKey);
}

export function renderCreate() {
    const config = menuUi.createDraft || cloneConfig();
    menuUi.createDraft = config;
    const isSp = menuUi.createOffline;
    const autoStartWhenFull = config.auto_start_when_full !== false;
    const autoStartControl = isSp
        ? ""
        : "<label class='sow-create__auto-start'><input type='checkbox' name='auto_start_when_full'" +
          (autoStartWhenFull ? " checked" : "") +
          "><span>" +
          esc(SOW_t("lobbies.auto_start_when_full")) +
          "</span></label>";
    const selectedMap = mapInfo(config.map_name || "world");
    const mapThumbUrl = lobbyThumb({ map_name: selectedMap.key });
    const customPreviewUrl = lobbyThumb({ map_name: selectedMap.key }, "custom-preview.webp");
    const catalog = availableMapCatalog();
    const mapIndex = Math.max(
        0,
        catalog.findIndex((m) => m.key === selectedMap.key),
    );
    const animClass = "";

    const modeMeta: Record<string, { label: string; icon: string }> = {
        FFA: { label: SOW_t("lobbies.free_for_all"), icon: createTacticalIcon("ffa") },
        Teams: { label: SOW_t("lobbies.teams_two"), icon: createTacticalIcon("teams") },
        Coop: { label: SOW_t("lobbies.coop"), icon: createTacticalIcon("coop") },
    };

    const currentMode = config.game_mode || "FFA";
    const modeOptionsHtml = ["FFA", "Teams", "Coop"]
        .map(function (mode) {
            const meta = modeMeta[mode] || { label: mode, icon: "" };
            const isSelected = currentMode === mode;
            return (
                "<button type='button' class='sow-menu__pill sow-create__mode-card" +
                (isSelected ? " active" : "") +
                "' data-command='set_create_mode' data-mode='" +
                mode +
                "' aria-pressed='" +
                String(isSelected) +
                "'>" +
                "<span class='sow-create__mode-icon'>" +
                meta.icon +
                "</span>" +
                "<span class='sow-create__mode-label'>" +
                esc(meta.label) +
                "</span>" +
                "</button>"
            );
        })
        .join("");

    const currentDiff = config.bot_difficulty || "Vanilla";
    const diffDropdown = SOW_renderDropdown({
        key: "create-bot-difficulty",
        name: "bot_difficulty",
        value: currentDiff,
        label: SOW_t("lobbies.bot_difficulty"),
        className: "sow-create__difficulty-dropdown",
        options: [
            { value: "Vanilla", label: SOW_t("lobbies.vanilla") },
            { value: "Terminator", label: SOW_t("lobbies.terminator") },
        ],
    });

    const currentSpawn = config.random_spawn !== false;
    const spawnOptionsHtml = [true, false]
        .map(function (val) {
            const isSelected = currentSpawn === val;
            const icon = createTacticalIcon(val ? "spawn_random" : "spawn_preset");
            const label = val ? SOW_t("lobbies.random_on") : SOW_t("lobbies.preset_off");
            return (
                "<button type='button' class='sow-menu__pill sow-create__toggle-pill" +
                (isSelected ? " active" : "") +
                "' data-command='set_create_spawn' data-spawn='" +
                String(val) +
                "' aria-pressed='" +
                String(isSelected) +
                "'>" +
                icon +
                "<span>" +
                esc(label) +
                "</span>" +
                "</button>"
            );
        })
        .join("");

    const visOptionsHtml = [false, true]
        .map(function (val) {
            const isSelected = menuUi.createPrivate === val;
            const icon = createTacticalIcon(val ? "private" : "public");
            const label = val ? SOW_t("lobbies.private_code") : SOW_t("lobbies.public");
            return (
                "<button type='button' class='sow-menu__pill sow-create__toggle-pill" +
                (isSelected ? " active" : "") +
                "' data-command='set_create_private' data-private='" +
                String(val) +
                "' aria-pressed='" +
                String(isSelected) +
                "'>" +
                icon +
                "<span>" +
                esc(label) +
                "</span>" +
                "</button>"
            );
        })
        .join("");

    const rosterPresets = Array.isArray(selectedMap.roster_presets) ? selectedMap.roster_presets : [];
    if (
        !rosterPresets.some(function (preset) {
            return preset.id === config.map_roster_preset;
        })
    ) {
        config.map_roster_preset =
            selectedMap.default_roster || (rosterPresets[0] && rosterPresets[0].id) || null;
    }
    const rosterControl = rosterPresets.length
        ? "<label class='sow-menu__form-field sow-create__map-select sow-create__roster-select'>" +
          "<span class='sow-create__field-chip'>" +
          createTacticalIcon("roster") +
          "<span>Roster</span></span>" +
          SOW_renderDropdown({
              key: "create-map-roster",
              name: "map_roster_preset",
              value: config.map_roster_preset || selectedMap.default_roster || "",
              options: rosterPresets.map(function (preset) {
                  return {
                      value: preset.id,
                      label: preset.name + (preset.id === selectedMap.default_roster ? " *" : ""),
                  };
              }),
          }) +
          "</label>"
        : "";

    const speedPresets = Array.isArray(menuUi.state!.game_speed_presets)
        ? menuUi.state!.game_speed_presets
        : [];
    const speedValue =
        Number(config.global_speed_multiplier) ||
        Number(speedPresets.find((preset) => preset.key === "normal")?.value);
    const speedControl =
        "<label class='sow-menu__form-field sow-create__map-select'>" +
        "<span class='sow-create__field-chip'><span>" +
        esc(SOW_t("lobbies.game_speed")) +
        "</span></span>" +
        SOW_renderDropdown({
            key: "create-game-speed",
            name: "global_speed_multiplier",
            value: speedValue,
            label: SOW_t("lobbies.game_speed"),
            options: speedPresets.map((preset) => ({
                value: preset.value,
                label: SOW_t("lobbies.speed_" + preset.key),
            })),
        }) +
        "</label>";

    const seedVal = Number(config.seed) || 42;
    const seedPct = sliderFillPercent(seedVal, 1, 9999);

    const spControls = isSp
        ? "<div class='sow-create__session-bar sow-create__session-bar--seed'>" +
          "<div class='sow-create__force-header'>" +
          "<span class='sow-create__force-title'>" +
          createTacticalIcon("seed") +
          "<span>" +
          esc(SOW_t("lobbies.procedural_seed")) +
          "</span></span>" +
          "<b class='sow-create__force-val' data-val-for='seed'>" +
          esc(seedVal) +
          "</b>" +
          "</div>" +
          "<div class='sow-menu__slider-row sow-create__seed-row'>" +
          "<input class='sow-menu__range' name='seed' type='range' min='1' max='9999' step='1' value='" +
          esc(seedVal) +
          "' style='--sow-slider-fill:" +
          seedPct +
          "%'>" +
          "<button class='sow-menu__ghost-mini sow-create__dice-btn' type='button' data-command='randomize_seed' aria-label='" +
          esc(SOW_t("lobbies.randomize_seed")) +
          "' data-sow-tooltip='" +
          esc(SOW_t("lobbies.randomize_seed")) +
          "' data-sow-tooltip-tone='gold'>" +
          menuIcon("dice") +
          createTacticalIcon("spawn_random") +
          "</button>" +
          "</div>" +
          "</div>"
        : "<div class='sow-create__session-bar sow-create__session-bar--online'>" +
          "<div class='sow-create__rule-block'>" +
          "<span class='sow-create__rule-label'>" +
          createTacticalIcon(menuUi.createPrivate ? "private" : "public") +
          "<span>" +
          esc(SOW_t("lobbies.visibility")) +
          "</span></span>" +
          "<div class='sow-menu__pill-group sow-create__segmented'>" +
          visOptionsHtml +
          "</div>" +
          "</div>" +
          (menuUi.createPrivate
              ? "<label class='sow-menu__form-field sow-create__password-inline'>" +
                "<span class='sow-create__password-icon'>" +
                createTacticalIcon("private") +
                "</span>" +
                "<input class='sow-menu__field' name='password' type='password' autocomplete='new-password' value='" +
                esc(menuUi.createPassword) +
                "' placeholder='" +
                esc(SOW_t("lobbies.password_optional")) +
                "' aria-label='" +
                esc(SOW_t("lobbies.password_optional")) +
                "'>" +
                "</label>"
              : "") +
          "</div>";

    const maxPlayersVal = Number(config.max_players) || 8;
    const maxPlayersPct = sliderFillPercent(maxPlayersVal, 2, CUSTOM_MAX_PLAYERS);
    const teamCountMax = maxCustomTeams(maxPlayersVal);
    const teamCountVal = Math.max(2, Math.min(teamCountMax, Number(config.team_count) || 2));
    const teamCountControl =
        currentMode === "Teams"
            ? "<div class='sow-menu__slider-field sow-create__force-row sow-create__force-row--players'>" +
              "<div class='sow-menu__slider-label sow-create__force-header'>" +
              "<span class='sow-create__force-title'>" +
              "<i class='sow-create__force-badge sow-create__force-badge--players'>" +
              createTacticalIcon("players") +
              "</i>" +
              "<span>" +
              esc(SOW_t("lobbies.team_count")) +
              "</span></span>" +
              "<b class='sow-create__force-val' data-val-for='team_count'>" +
              teamCountVal +
              "</b></div>" +
              "<div class='sow-create__slider-control'>" +
              "<button type='button' class='sow-create__step-btn' data-command='step_create_slider' data-field='team_count' data-step='-1' aria-label='-'>" +
              createTacticalIcon("minus") +
              "</button>" +
              "<input class='sow-menu__range' name='team_count' type='range' min='2' max='" +
              teamCountMax +
              "' step='1' value='" +
              teamCountVal +
              "' style='--sow-slider-fill:" +
              sliderFillPercent(teamCountVal, 2, teamCountMax) +
              "%'>" +
              "<button type='button' class='sow-create__step-btn' data-command='step_create_slider' data-field='team_count' data-step='1' aria-label='+'>" +
              createTacticalIcon("plus") +
              "</button>" +
              "</div>" +
              "</div>"
            : "";

    const maxTribesLimit = botLimit("tribes", 400);
    const botCountVal = config.bot_count != null ? Number(config.bot_count) : 128;
    const botCountPct = sliderFillPercent(botCountVal, 0, maxTribesLimit);

    const maxNationsLimit = botLimit("nations", 129);
    const nationCountVal = config.nation_count != null ? Number(config.nation_count) : 0;
    const nationCountPct = sliderFillPercent(nationCountVal, 0, maxNationsLimit);

    const totalEntities = maxPlayersVal + botCountVal + nationCountVal;
    const activeModeMeta = modeMeta[currentMode] || modeMeta.FFA;

    return (
        "<main class='sow-menu__main sow-menu__main--custom sow-create sow-custom-hub' data-screen-panel='create'>" +
        "<section class='sow-menu__command sow-create__rail sow-custom-hub__header'>" +
        "<div class='sow-create__header-left'>" +
        "<button class='sow-menu__secondary sow-create__back-btn' type='button' data-command='close_overlay' aria-label='" +
        esc(SOW_t("lobbies.back")) +
        "'>← <span>" +
        esc(SOW_t("lobbies.back")) +
        "</span></button>" +
        "<div class='sow-create__title-group'>" +
        "<p class='sow-menu__eyebrow'>" +
        esc(SOW_t("lobbies.custom_game")) +
        "</p>" +
        "<h1>" +
        esc(SOW_t("lobbies.match_settings")).replace("\n", " ") +
        "</h1>" +
        "</div>" +
        "</div>" +
        renderCustomHubTabs("create") +
        "<div class='sow-create__header-right'>" +
        "<div class='sow-menu__mode-switcher' role='tablist' aria-label='" +
        esc(SOW_t("lobbies.custom_game")) +
        "'>" +
        "<button type='button' role='tab' aria-selected='" +
        String(isSp) +
        "' class='sow-menu__mode-tab" +
        (isSp ? " active" : "") +
        "' data-command='set_session_mode' data-mode='offline'>" +
        createTacticalIcon("solo") +
        " <span>" +
        esc(SOW_t("lobbies.solo_practice")) +
        "</span></button>" +
        "<button type='button' role='tab' aria-selected='" +
        String(!isSp) +
        "' class='sow-menu__mode-tab" +
        (!isSp ? " active" : "") +
        "' data-command='set_session_mode' data-mode='online'>" +
        createTacticalIcon("public") +
        " <span>" +
        esc(SOW_t("lobbies.online_lobby")) +
        "</span></button>" +
        "</div>" +
        "</div>" +
        "</section>" +
        "<section class='sow-menu__battlefield sow-create__workspace'>" +
        "<form class='sow-create__form' data-form='create'>" +
        "<div class='sow-create__scroll'>" +
        "<div class='sow-create__columns'>" +
        "<div class='sow-create__column sow-create__column--stage'>" +
        "<section class='sow-menu__custom-card sow-create__map-panel'>" +
        "<div class='sow-menu__map-preview-wrap" +
        animClass +
        "' data-create-map-stage data-patch-preserve='create-map-stage' data-map-key='" +
        esc(selectedMap.key) +
        "' data-mode-key='" +
        esc(currentMode) +
        "'>" +
        "<img class='sow-create__map-art' src='" +
        esc(customPreviewUrl) +
        "' data-map-preview-fallback='" +
        esc(mapThumbUrl) +
        "' alt='" +
        esc(formatMapName(selectedMap)) +
        "' loading='eager' decoding='async'>" +
        "<button type='button' class='sow-create__map-open' data-command='open_create_map' aria-haspopup='dialog' aria-label='" +
        esc(SOW_t("lobbies.select_map")) +
        "'></button>" +
        "<div class='sow-create__map-vignette' aria-hidden='true'></div>" +
        "<div class='sow-create__map-hud-top'>" +
        "<span class='sow-create__hud-chip sow-create__hud-chip--mode' data-mode-tone='" +
        esc(normalizeLobbyModeTone(currentMode)) +
        "'>" +
        activeModeMeta.icon +
        "<span>" +
        esc(activeModeMeta.label) +
        "</span></span>" +
        "<span class='sow-create__hud-chip sow-create__hud-chip--forces' data-create-total-forces>" +
        createTacticalIcon("players") +
        "<b>" +
        totalEntities +
        "</b></span>" +
        "</div>" +
        (catalog.length > 1
            ? "<button type='button' class='sow-create__map-nav sow-create__map-nav--prev' data-command='cycle_create_map' data-dir='-1' aria-label='Previous map'>" +
              createTacticalIcon("prev") +
              "</button>" +
              "<button type='button' class='sow-create__map-nav sow-create__map-nav--next' data-command='cycle_create_map' data-dir='1' aria-label='Next map'>" +
              createTacticalIcon("next") +
              "</button>"
            : "") +
        "<div class='sow-menu__map-preview-meta'>" +
        "<div class='sow-create__map-title-block'>" +
        "<strong data-create-map-title>" +
        esc(formatMapName(selectedMap)) +
        "</strong>" +
        (catalog.length > 1
            ? "<span class='sow-create__map-counter' data-create-map-counter>" + (mapIndex + 1) + " / " + catalog.length + "</span>"
            : "") +
        "</div>" +
        "<small data-create-map-dims>" +
        esc(SOW_t("lobbies.tiles", { width: selectedMap.width, height: selectedMap.height })) +
        "</small>" +
        "</div>" +
        "</div>" +
        rosterControl +
        "</section>" +
        "</div>" +
        "<div class='sow-create__column sow-create__column--controls'>" +
        "<section class='sow-menu__custom-card sow-create__rules-card'>" +
        "<div class='sow-menu__pill-group sow-create__mode-grid' role='group' aria-label='" +
        esc(SOW_t("lobbies.game_type")) +
        "'>" +
        modeOptionsHtml +
        "</div>" +
        "<div class='sow-menu__form-row sow-create__rules-row'>" +
        "<div class='sow-create__rule-block'>" +
        "<span class='sow-create__rule-label'>" +
        createTacticalIcon(currentDiff === "Vanilla" ? "vanilla" : "terminator") +
        "<span>" +
        esc(SOW_t("lobbies.bot_difficulty")) +
        "</span></span>" +
        diffDropdown +
        "</div>" +
        "<div class='sow-create__rule-block'>" +
        "<span class='sow-create__rule-label'>" +
        createTacticalIcon(currentSpawn ? "spawn_random" : "spawn_preset") +
        "<span>" +
        esc(SOW_t("lobbies.spawn_rules")) +
        "</span></span>" +
        "<div class='sow-menu__pill-group sow-create__segmented'>" +
        spawnOptionsHtml +
        "</div>" +
        "</div>" +
        "</div>" +
        spControls +
        speedControl +
        "</section>" +
        "<section class='sow-menu__custom-card sow-create__forces-card'>" +
        "<div class='sow-menu__slider-field sow-create__force-row sow-create__force-row--players'>" +
        "<div class='sow-menu__slider-label sow-create__force-header'>" +
        "<span class='sow-create__force-title'>" +
        "<i class='sow-create__force-badge sow-create__force-badge--players'>" +
        createTacticalIcon("players") +
        "</i>" +
        "<span>" +
        esc(SOW_t("lobbies.max_human_players")) +
        "</span></span>" +
        "<b class='sow-create__force-val' data-val-for='max_players'>" +
        maxPlayersVal +
        "</b></div>" +
        "<div class='sow-create__slider-control'>" +
        "<button type='button' class='sow-create__step-btn' data-command='step_create_slider' data-field='max_players' data-step='-1' aria-label='-'>" +
        createTacticalIcon("minus") +
        "</button>" +
        "<input class='sow-menu__range' name='max_players' type='range' min='2' max='" +
        CUSTOM_MAX_PLAYERS +
        "' step='1' value='" +
        maxPlayersVal +
        "' style='--sow-slider-fill:" +
        maxPlayersPct +
        "%'>" +
        "<button type='button' class='sow-create__step-btn' data-command='step_create_slider' data-field='max_players' data-step='1' aria-label='+'>" +
        createTacticalIcon("plus") +
        "</button>" +
        "</div>" +
        "</div>" +
        teamCountControl +
        "<div class='sow-menu__slider-field sow-create__force-row sow-create__force-row--tribes'>" +
        "<div class='sow-menu__slider-label sow-create__force-header'>" +
        "<span class='sow-create__force-title'>" +
        "<i class='sow-create__force-badge sow-create__force-badge--tribes'>" +
        createTacticalIcon("tribes") +
        "</i>" +
        "<span>" +
        esc(SOW_t("lobbies.neutral_bots")) +
        "</span></span>" +
        "<b class='sow-create__force-val' data-val-for='bot_count'>" +
        botCountVal +
        "</b></div>" +
        "<div class='sow-create__slider-control'>" +
        "<button type='button' class='sow-create__step-btn' data-command='step_create_slider' data-field='bot_count' data-step='-1' aria-label='-'>" +
        createTacticalIcon("minus") +
        "</button>" +
        "<input class='sow-menu__range' name='bot_count' type='range' min='0' max='" +
        maxTribesLimit +
        "' step='1' value='" +
        botCountVal +
        "' style='--sow-slider-fill:" +
        botCountPct +
        "%'>" +
        "<button type='button' class='sow-create__step-btn' data-command='step_create_slider' data-field='bot_count' data-step='1' aria-label='+'>" +
        createTacticalIcon("plus") +
        "</button>" +
        "</div>" +
        "</div>" +
        "<div class='sow-menu__slider-field sow-create__force-row sow-create__force-row--nations'>" +
        "<div class='sow-menu__slider-label sow-create__force-header'>" +
        "<span class='sow-create__force-title'>" +
        "<i class='sow-create__force-badge sow-create__force-badge--nations'>" +
        createTacticalIcon("nations") +
        "</i>" +
        "<span>" +
        esc(SOW_t("lobbies.complex_ai")) +
        "</span></span>" +
        "<b class='sow-create__force-val' data-val-for='nation_count'>" +
        nationCountVal +
        "</b></div>" +
        "<div class='sow-create__slider-control'>" +
        "<button type='button' class='sow-create__step-btn' data-command='step_create_slider' data-field='nation_count' data-step='-1' aria-label='-'>" +
        createTacticalIcon("minus") +
        "</button>" +
        "<input class='sow-menu__range' name='nation_count' type='range' min='0' max='" +
        maxNationsLimit +
        "' step='1' value='" +
        nationCountVal +
        "' style='--sow-slider-fill:" +
        nationCountPct +
        "%'>" +
        "<button type='button' class='sow-create__step-btn' data-command='step_create_slider' data-field='nation_count' data-step='1' aria-label='+'>" +
        createTacticalIcon("plus") +
        "</button>" +
        "</div>" +
        "</div>" +
        "</section>" +
        renderFeedback() +
        "</div>" +
        "</div>" +
        "</div>" +
        "<div class='sow-create__actions'>" +
        autoStartControl +
        "<button class='sow-menu__ghost-button sow-create__cancel-btn' type='button' data-command='close_overlay'>" +
        esc(SOW_t("lobbies.cancel")) +
        "</button>" +
        "<button class='sow-menu__primary sow-menu__custom-launch-btn' type='submit'>" +
        "<span>" +
        esc(SOW_t(isSp ? "lobbies.start_simulation" : "lobbies.create_lobby")) +
        "</span> <i>▶</i>" +
        "</button>" +
        "</div>" +
        "</form>" +
        "</section>" +
        "</main>"
    );
}

export function joinedLobby() {
    const id = menuUi.state!.joined_lobby_id || menuUi.state!.pending_lobby_id;
    return (
        (menuUi.state!.lobbies || []).find(function (lobby) {
            return lobby.id === id;
        }) || null
    );
}

let cachedTeamPalette: [number, number, number][] | null = null;

function hslToUnitRgb(hue: number, saturation: number, lightness: number): [number, number, number] {
    const chroma = (1 - Math.abs(2 * lightness - 1)) * saturation;
    const sector = hue / 60;
    const x = chroma * (1 - Math.abs((sector % 2) - 1));
    const s = Math.floor(sector);
    let r = 0;
    let g = 0;
    let b = 0;
    if (s === 0) {
        r = chroma;
        g = x;
    } else if (s === 1) {
        r = x;
        g = chroma;
    } else if (s === 2) {
        g = chroma;
        b = x;
    } else if (s === 3) {
        g = x;
        b = chroma;
    } else if (s === 4) {
        r = x;
        b = chroma;
    } else {
        r = chroma;
        b = x;
    }
    const m = lightness - chroma / 2;
    return [r + m, g + m, b + m];
}

function getTeamPalette(): [number, number, number][] {
    if (cachedTeamPalette) return cachedTeamPalette;
    const floatPalette: [number, number, number][] = [
        [1.0, 0.2, 0.2],
        [0.2, 0.5, 1.0],
    ];
    while (floatPalette.length < MAX_TEAMS) {
        let bestColor: [number, number, number] = [0.6, 0.65, 0.72];
        let bestSpacing = -Infinity;
        for (let hue = 0; hue < 360; hue++) {
            for (const lightness of [0.42, 0.62]) {
                const candidate = hslToUnitRgb(hue, 0.78, lightness);
                let minSpacing = Infinity;
                for (let j = 0; j < floatPalette.length; j++) {
                    const taken = floatPalette[j];
                    const dr = taken[0] - candidate[0];
                    const dg = taken[1] - candidate[1];
                    const db = taken[2] - candidate[2];
                    const distSq = dr * dr + dg * dg + db * db;
                    if (distSq < minSpacing) minSpacing = distSq;
                }
                if (minSpacing > bestSpacing) {
                    bestSpacing = minSpacing;
                    bestColor = candidate;
                }
            }
        }
        floatPalette.push(bestColor);
    }
    cachedTeamPalette = floatPalette.map(([r, g, b]) => [
        Math.round(r * 255),
        Math.round(g * 255),
        Math.round(b * 255),
    ]);
    return cachedTeamPalette;
}

function getTeamRgb(index: number): [number, number, number] {
    const palette = getTeamPalette();
    return palette[((index % palette.length) + palette.length) % palette.length];
}

function parseTeamIndex(team: string): number {
    if (team === "Red") return 0;
    if (team === "Blue") return 1;
    const match = /^Team (\d+)$/.exec(team);
    if (match) {
        const n = Number(match[1]);
        if (Number.isFinite(n) && n >= 1) return Math.max(0, Math.min(MAX_TEAMS - 1, n - 1));
    }
    return -1;
}

function teamNameFromIndex(index: number): string {
    if (index === 0) return "Red";
    if (index === 1) return "Blue";
    return "Team " + (index + 1);
}

function resolveLobbyTeams(lobby: MenuLobby | null, previewTeamCount = 0): string[] {
    const players = (lobby && lobby.players) || [];
    let maxSeen = -1;
    const extras: string[] = [];
    for (let i = 0; i < players.length; i++) {
        const t = players[i].team ?? "Blue";
        const idx = parseTeamIndex(t);
        if (idx >= 0) {
            if (idx > maxSeen) maxSeen = idx;
        } else if (!extras.includes(t)) {
            extras.push(t);
        }
    }
    const hostTeamCount =
        lobby && lobby.kind === "Custom" && menuUi.state?.is_lobby_host
            ? Math.max(2, Math.min(MAX_TEAMS, Number(menuUi.state.custom_game_config?.team_count) || 2))
            : 0;
    const total = Math.max(2, Math.min(MAX_TEAMS, Math.max(hostTeamCount, previewTeamCount, maxSeen + 1)));
    const teams: string[] = [];
    for (let i = 0; i < total; i++) {
        teams.push(teamNameFromIndex(i));
    }
    for (let i = 0; i < extras.length; i++) {
        if (!teams.includes(extras[i])) teams.push(extras[i]);
    }
    return teams;
}

export interface QueueCountdownState {
    text: string;
    urgent: boolean;
    counting: boolean;
    preparing: boolean;
    connecting: boolean;
}

export function formatQueueCountdown(lobby: MenuLobby | null): QueueCountdownState {
    if (!lobby) {
        if (menuUi.state?.ranked_ffa_search_active) {
            return {
                text: SOW_t("lobbies.ranked_ffa_searching", {
                    seconds: menuUi.state.ranked_search_remaining_secs || 0,
                }),
                urgent: false,
                counting: false,
                preparing: false,
                connecting: true,
            };
        }
        return {
            text: SOW_t("lobbies.connecting_server"),
            urgent: false,
            counting: false,
            preparing: false,
            connecting: true,
        };
    }
    if (menuUi.state?.match_preparing) {
        return {
            text: SOW_t("menu.loading"),
            urgent: false,
            counting: false,
            preparing: true,
            connecting: false,
        };
    }
    if (lobby.is_counting_down) {
        const secs = Math.ceil(lobby.timer_secs);
        return {
            text: SOW_t("lobbies.starting_in", { seconds: secs }),
            urgent: secs <= 5,
            counting: true,
            preparing: false,
            connecting: false,
        };
    }
    return {
        text: SOW_t("lobbies.waiting_for_players"),
        urgent: false,
        counting: false,
        preparing: false,
        connecting: false,
    };
}

function teamDotMarkup(player: MenuLobbyPlayer): string {
    const team = player.team;
    const teamIdx = team ? parseTeamIndex(team) : -1;
    if (!team || teamIdx < 0) return "";
    const rgb = getTeamRgb(teamIdx);
    return (
        "<span class='sow-menu__roster-team-dot' style='--sow-team-rgb:" +
        rgb[0] +
        ", " +
        rgb[1] +
        ", " +
        rgb[2] +
        "' title='" +
        esc(teamDisplayName(team)) +
        "' aria-hidden='true'></span>"
    );
}

function renderQueuePlayerRow(player: MenuLobbyPlayer, lobby: MenuLobby | null, staggerIdx?: number) {
    const avatarUrl = avatarImage(player.leader);
    const isMe = player.player_id === menuUi.state!.my_player_id;
    const isHost = lobby && lobby.host_name === player.name;
    const canModerate = lobby && lobby.kind === "Custom" && menuUi.state!.is_lobby_host && !isMe;

    const status = queuePlayerStatus(player);
    const statusBadge =
        "<span class='sow-menu__sync-badge " +
        status.className +
        "'>" +
        esc(status.label) +
        "</span>";

    const controls = canModerate
        ? "<div class='sow-menu__player-mod-actions'>" +
          (lobby.game_mode === "Teams"
              ? "<button type='button' class='sow-menu__ghost-mini' data-command='move_player_team' data-lobby-id='" +
                lobby.id +
                "' data-player-id='" +
                player.player_id +
                "'>" +
                esc(SOW_t("lobbies.move_team")) +
                "</button>"
              : "") +
          "<button type='button' class='sow-menu__ghost-mini' data-command='kick_player' data-lobby-id='" +
          lobby.id +
          "' data-player-id='" +
          player.player_id +
          "'>" +
          esc(SOW_t("lobbies.kick")) +
          "</button>" +
          "<button type='button' class='sow-menu__ghost-mini danger' data-command='ban_player' data-lobby-id='" +
          lobby.id +
          "' data-player-id='" +
          player.player_id +
          "'>" +
          esc(SOW_t("lobbies.ban")) +
          "</button>" +
          "</div>"
        : "";

    const staggerAttr =
        staggerIdx !== undefined ? " style='--sow-stagger-i:" + Math.min(staggerIdx, 6) + "'" : "";

    return (
        "" +
        "<div class='sow-menu__roster-row" +
        (isMe ? " is-me" : "") +
        "' data-player-id='" +
        player.player_id +
        "'" +
        staggerAttr +
        ">" +
        "<div class='sow-menu__roster-left'>" +
        "<div class='sow-menu__roster-avatar' style=\"" +
        avatarBackgroundCss(avatarUrl) +
        "\"></div>" +
        "<div class='sow-menu__roster-name-group'>" +
        teamDotMarkup(player) +
        "<strong>" +
        esc(player.name) +
        "</strong>" +
        (isMe ? "<small class='sow-menu__me-tag'>" + esc(SOW_t("lobbies.you")) + "</small>" : "") +
        (isHost ? "<small class='sow-menu__host-tag'>" + esc(SOW_t("lobbies.host")) + "</small>" : "") +
        "</div>" +
        "</div>" +
        "<div class='sow-menu__roster-right'>" +
        statusBadge +
        controls +
        "</div>" +
        "</div>"
    );
}

function queuePlayerStatus(player: MenuLobbyPlayer) {
    const ready = player.download_progress === 100 || player.is_ready;
    return {
        className: ready ? "ready" : "syncing",
        label: ready
            ? SOW_t("lobbies.ready")
            : SOW_t("lobbies.sync", { progress: player.download_progress || 0 }),
    };
}

function queueRosterKey(lobby: MenuLobby | null) {
    if (!lobby) return "";
    return JSON.stringify({
        id: lobby.id,
        mode: lobby.game_mode,
        kind: lobby.kind,
        host: lobby.host_name,
        owner: menuUi.state!.is_lobby_host,
        me: menuUi.state!.my_player_id,
        teamCount: lobby.game_mode === "Teams" ? resolveLobbyTeams(lobby).length : 0,
        players: (lobby.players || []).map(function (player) {
            return [player.player_id, player.name, player.leader, player.team];
        }),
    });
}

function gameSpeedLabel(multiplier: number | undefined): string {
    const speed = Number(multiplier);
    const preset = menuUi.state?.game_speed_presets?.find(
        (candidate) => Math.abs(Number(candidate.value) - speed) < 1e-9,
    );
    return SOW_t("lobbies.speed_" + (preset?.key || "normal"));
}

function renderQueueRoster(lobby: MenuLobby | null, previewTeamCount = 0) {
    const players = (lobby && lobby.players) || [];
    const isTeams = Boolean((lobby && lobby.game_mode === "Teams") || previewTeamCount > 0);
    if (!players.length && !isTeams) return "";

    if (isTeams) {
        const teamOf = function (player: MenuLobbyPlayer) {
            return player.team ?? "Blue";
        };
        const teams = resolveLobbyTeams(lobby, previewTeamCount);
        const denseClass =
            teams.length >= 7
                ? " sow-menu__teams-roster--multi sow-menu__teams-roster--dense"
                : teams.length >= 3
                  ? " sow-menu__teams-roster--multi"
                  : "";
        return (
            "<div class='sow-menu__teams-roster" +
            denseClass +
            "' data-team-count='" +
            teams.length +
            "'>" +
            teams
                .map(function (team, colIdx) {
                    const members = players.filter(function (player) {
                        return teamOf(player) === team;
                    });
                    const teamIdx = parseTeamIndex(team);
                    const colorIdx = teamIdx >= 0 ? teamIdx : colIdx;
                    const rgb = getTeamRgb(colorIdx);
                    const rgbCss = rgb[0] + ", " + rgb[1] + ", " + rgb[2];
                    const slug = team === "Red" ? "red" : team === "Blue" ? "blue" : "team";
                    const hasMe = members.some(function (player) {
                        return player.player_id === menuUi.state!.my_player_id;
                    });
                    const staggerIdx = Math.min(colIdx, 6);
                    const title = teamDisplayName(team);
                    return (
                        "<div class='sow-menu__team-col sow-menu__team-col--" +
                        slug +
                        (hasMe ? " is-my-team" : "") +
                        (members.length === 0 ? " is-team-empty" : "") +
                        "' data-team-id='" +
                        esc(team) +
                        "' data-team-index='" +
                        colorIdx +
                        "' style='--sow-team-rgb:" +
                        rgbCss +
                        ";--sow-stagger-i:" +
                        staggerIdx +
                        "'>" +
                        "<div class='sow-menu__team-header'>" +
                        "<span class='sow-menu__team-title-group'>" +
                        "<span class='sow-menu__team-dot sow-menu__team-dot--" +
                        slug +
                        "' aria-hidden='true'></span>" +
                        "<span class='sow-menu__team-name'>" +
                        esc(title) +
                        "</span></span>" +
                        "<span class='sow-menu__team-count' data-team-count>" +
                        members.length +
                        "</span>" +
                        "</div>" +
                        "<div class='sow-menu__team-list'>" +
                        (members.length
                            ? members
                                  .map(function (player) {
                                      return renderQueuePlayerRow(player, lobby);
                                  })
                                  .join("")
                            : "<div class='sow-menu__team-empty-slot' aria-hidden='true'>—</div>") +
                        "</div>" +
                        "</div>"
                    );
                })
                .join("") +
            "</div>"
        );
    }

    const rows = players
        .map(function (player, idx) {
            return renderQueuePlayerRow(player, lobby, idx);
        })
        .join("");
    return players.length < 2
        ? "<div class='sow-menu__ffa-roster'>" + rows + "</div>"
        : "<div class='sow-menu__ffa-roster sow-menu__ffa-roster--split'>" + rows + "</div>";
}

const queueRowLeaveTimers = new WeakMap<HTMLElement, number>();
const queueRowEnterTimers = new WeakMap<HTMLElement, number>();
const teamEnterTimers = new WeakMap<HTMLElement, number>();
const duelFoundTimers = new WeakMap<HTMLElement, number>();

function reconcileRosterContainer(
    container: HTMLElement,
    nextContainer: HTMLElement,
    reduced: boolean,
) {
    container.className = nextContainer.className;
    const existingRows = new Map<string, HTMLElement>();
    container
        .querySelectorAll<HTMLElement>(":scope > .sow-menu__roster-row[data-player-id]")
        .forEach((row) => {
            if (!row.classList.contains("is-row-leaving") && row.dataset.playerId) {
                existingRows.set(row.dataset.playerId, row);
            }
        });

    const nextRows = Array.from(
        nextContainer.querySelectorAll<HTMLElement>(":scope > .sow-menu__roster-row[data-player-id]"),
    );
    if (nextRows.length > 0) {
        container.querySelectorAll<HTMLElement>(":scope > .sow-menu__team-empty-slot").forEach((el) => {
            el.remove();
        });
    }
    const seenIds = new Set<string>();

    for (let i = 0; i < nextRows.length; i++) {
        const nextRow = nextRows[i];
        const pid = nextRow.dataset.playerId || "";
        seenIds.add(pid);
        const existing = existingRows.get(pid);
        const refNode = container.children[i] || null;
        if (existing) {
            if (existing.className !== nextRow.className) {
                const keepEnter = existing.classList.contains("is-row-entering");
                existing.className = nextRow.className + (keepEnter ? " is-row-entering" : "");
            }
            const nextAvatar = nextRow.querySelector<HTMLElement>(".sow-menu__roster-avatar");
            const curAvatar = existing.querySelector<HTMLElement>(".sow-menu__roster-avatar");
            if (curAvatar && nextAvatar && curAvatar.getAttribute("style") !== nextAvatar.getAttribute("style")) {
                curAvatar.setAttribute("style", nextAvatar.getAttribute("style") || "");
            }
            const nextLeft = nextRow.querySelector(".sow-menu__roster-name-group");
            const curLeft = existing.querySelector(".sow-menu__roster-name-group");
            if (curLeft && nextLeft && curLeft.innerHTML !== nextLeft.innerHTML) {
                curLeft.innerHTML = nextLeft.innerHTML;
            }
            const nextMods = nextRow.querySelector(".sow-menu__player-mod-actions");
            const curMods = existing.querySelector(".sow-menu__player-mod-actions");
            if (nextMods && curMods) {
                if (curMods.innerHTML !== nextMods.innerHTML) curMods.innerHTML = nextMods.innerHTML;
            } else if (nextMods && !curMods) {
                existing.querySelector(".sow-menu__roster-right")?.appendChild(nextMods.cloneNode(true));
            } else if (!nextMods && curMods) {
                curMods.remove();
            }
            if (refNode !== existing) container.insertBefore(existing, refNode);
        } else {
            const inserted = nextRow.cloneNode(true) as HTMLElement;
            if (!reduced) {
                inserted.classList.add("is-row-entering");
                const t = window.setTimeout(() => {
                    queueRowEnterTimers.delete(inserted);
                    inserted.classList.remove("is-row-entering");
                }, 260);
                queueRowEnterTimers.set(inserted, t);
            }
            container.insertBefore(inserted, refNode);
        }
    }

    existingRows.forEach((row, pid) => {
        if (seenIds.has(pid)) return;
        const prevLeave = queueRowLeaveTimers.get(row);
        if (prevLeave !== undefined) window.clearTimeout(prevLeave);
        const enterT = queueRowEnterTimers.get(row);
        if (enterT !== undefined) {
            window.clearTimeout(enterT);
            queueRowEnterTimers.delete(row);
        }
        if (reduced || !row.isConnected) {
            row.remove();
            return;
        }
        row.classList.remove("is-row-entering");
        row.classList.add("is-row-leaving");
        row.setAttribute("aria-hidden", "true");
        queueRowLeaveTimers.set(
            row,
            window.setTimeout(() => {
                queueRowLeaveTimers.delete(row);
                if (row.isConnected) row.remove();
            }, 170),
        );
    });

    if (nextRows.length === 0 && !container.querySelector(":scope > .sow-menu__team-empty-slot")) {
        const nextEmpty = nextContainer.querySelector(":scope > .sow-menu__team-empty-slot");
        if (nextEmpty) container.appendChild(nextEmpty.cloneNode(true));
    }
}

function tryReconcileQueueRoster(roster: HTMLElement, nextHtml: string, isTeams: boolean, reduced: boolean): boolean {
    const tpl = document.createElement("template");
    tpl.innerHTML = nextHtml.trim();
    const nextRoot = tpl.content.firstElementChild as HTMLElement | null;
    if (!nextRoot) return false;

    if (isTeams) {
        const curWrap = roster.querySelector<HTMLElement>(":scope > .sow-menu__teams-roster");
        if (!curWrap || !nextRoot.classList.contains("sow-menu__teams-roster")) return false;
        curWrap.className = nextRoot.className;
        if (nextRoot.dataset.teamCount) curWrap.dataset.teamCount = nextRoot.dataset.teamCount;

        const curColsById = new Map<string, HTMLElement>();
        curWrap
            .querySelectorAll<HTMLElement>(":scope > .sow-menu__team-col[data-team-id]")
            .forEach((col) => {
                if (col.dataset.teamId) curColsById.set(col.dataset.teamId, col);
            });
        const nextCols = Array.from(
            nextRoot.querySelectorAll<HTMLElement>(":scope > .sow-menu__team-col[data-team-id]"),
        );
        if (!nextCols.length) return false;
        const seenTeamIds = new Set<string>();

        for (let i = 0; i < nextCols.length; i++) {
            const nextCol = nextCols[i];
            const teamId = nextCol.dataset.teamId || "";
            seenTeamIds.add(teamId);
            const existing = curColsById.get(teamId);
            const refNode = curWrap.children[i] || null;
            if (existing) {
                const keepEnter = existing.classList.contains("is-team-entering");
                existing.className = nextCol.className + (keepEnter ? " is-team-entering" : "");
                if (nextCol.dataset.teamIndex !== undefined) {
                    existing.dataset.teamIndex = nextCol.dataset.teamIndex;
                }
                const nextStyle = nextCol.getAttribute("style") || "";
                if (existing.getAttribute("style") !== nextStyle) {
                    existing.setAttribute("style", nextStyle);
                }
                const curName = existing.querySelector<HTMLElement>(".sow-menu__team-name");
                const nextName = nextCol.querySelector<HTMLElement>(".sow-menu__team-name");
                if (curName && nextName && curName.textContent !== nextName.textContent) {
                    curName.textContent = nextName.textContent;
                }
                const curCount = existing.querySelector<HTMLElement>("[data-team-count]");
                const nextCount = nextCol.querySelector<HTMLElement>("[data-team-count]");
                if (curCount && nextCount) {
                    syncOdometerValue(curCount, nextCount.textContent || "0", { reduced });
                }
                const curList = existing.querySelector<HTMLElement>(".sow-menu__team-list");
                const nextList = nextCol.querySelector<HTMLElement>(".sow-menu__team-list");
                if (!curList || !nextList) return false;
                reconcileRosterContainer(curList, nextList, reduced);
                if (refNode !== existing) curWrap.insertBefore(existing, refNode);
            } else {
                const insertedCol = nextCol.cloneNode(true) as HTMLElement;
                if (!reduced) {
                    insertedCol.classList.add("is-team-entering");
                    const t = window.setTimeout(() => {
                        teamEnterTimers.delete(insertedCol);
                        insertedCol.classList.remove("is-team-entering");
                    }, 260);
                    teamEnterTimers.set(insertedCol, t);
                }
                curWrap.insertBefore(insertedCol, refNode);
            }
        }

        curColsById.forEach((col, teamId) => {
            if (seenTeamIds.has(teamId)) return;
            const t = teamEnterTimers.get(col);
            if (t !== undefined) {
                window.clearTimeout(t);
                teamEnterTimers.delete(col);
            }
            col.remove();
        });
        return true;
    }

    const curFfa = roster.querySelector<HTMLElement>(":scope > .sow-menu__ffa-roster");
    if (!curFfa || !nextRoot.classList.contains("sow-menu__ffa-roster")) return false;
    reconcileRosterContainer(curFfa, nextRoot, reduced);
    return true;
}

export function updateQueueRoster(panel: HTMLElement, lobby: MenuLobby | null) {
    if (!lobby && menuUi.pendingCreatePreview) return;

    const reduced = campaignMotionReduced();
    const roster = panel.querySelector<HTMLElement>("[data-queue-roster]");
    if (roster) {
        const key = queueRosterKey(lobby);
        if (roster.dataset.rosterKey !== key) {
            const scrollTop = roster.scrollTop;
            const nextHtml = renderQueueRoster(lobby);
            const isTeams = Boolean(lobby && lobby.game_mode === "Teams");
            if (!tryReconcileQueueRoster(roster, nextHtml, isTeams, reduced)) {
                roster.innerHTML = nextHtml;
            }
            roster.dataset.rosterKey = key;
            roster.scrollTop = scrollTop;
        }
        const playersById = new Map<number, MenuLobbyPlayer>(
            (lobby ? lobby.players : []).map(function (player): [number, MenuLobbyPlayer] {
                return [player.player_id, player];
            }),
        );
        roster
            .querySelectorAll<HTMLElement>(".sow-menu__roster-row[data-player-id]:not(.is-row-leaving)")
            .forEach(function (row) {
                const player = playersById.get(Number(row.dataset.playerId));
                const badge = row.querySelector<HTMLElement>(".sow-menu__sync-badge");
                if (!player || !badge) return;
                const prevReady = badge.classList.contains("ready");
                const status = queuePlayerStatus(player);
                const className = "sow-menu__sync-badge " + status.className;
                if (badge.className !== className) badge.className = className;
                if (badge.textContent !== status.label) badge.textContent = status.label;
                if (!prevReady && status.className === "ready") {
                    triggerChipFlipLock(badge, { reduced });
                }
            });
    }

    const teamCountBadge = panel.querySelector<HTMLElement>("[data-queue-team-count]");
    if (teamCountBadge && lobby && lobby.game_mode === "Teams") {
        const tCount = resolveLobbyTeams(lobby).length;
        syncOdometerValue(teamCountBadge, tCount + " " + SOW_t("lobbies.teams_red_blue"), {
            reduced,
        });
    }
    const infoTeamVal = panel.querySelector<HTMLElement>("[data-info='teams'] strong");
    if (infoTeamVal && lobby && lobby.game_mode === "Teams") {
        infoTeamVal.textContent = String(resolveLobbyTeams(lobby).length);
    }

    const count = panel.querySelector<HTMLElement>("[data-queue-player-count]");
    if (count) {
        const nextCount = lobby
            ? SOW_t("lobbies.players_capacity", {
                  players: lobby.num_players || 0,
                  max: lobby.max_players || 8,
              })
            : "—";
        syncOdometerValue(count, nextCount, { reduced });
    }
}

export function updateQueueDownloadProgress(panel: HTMLElement, lobby: MenuLobby | null) {
    const state = menuUi.state;
    if (!state) return;
    const wrap = panel.querySelector<HTMLElement>(".sow-menu__map-download-wrap");
    if (!wrap) return;
    const text = wrap.querySelector<HTMLElement>(".sow-menu__map-download-text");
    const fill = wrap.querySelector<HTMLElement>(".sow-menu__map-download-fill");
    if (!state.downloading_map) {
        wrap.classList.remove("is-active");
        wrap.setAttribute("aria-hidden", "true");
        return;
    }
    wrap.classList.add("is-active");
    wrap.setAttribute("aria-hidden", "false");

    const source = lobby || menuUi.pendingCreatePreview;
    const progress = Math.max(0, Math.min(100, Number(state.map_download_progress) || 0));
    const label = SOW_t("lobbies.downloading_map", {
        map: source ? formatMapName(source).toUpperCase() : SOW_t("lobbies.matchmaking"),
        progress,
    });
    if (text && text.textContent !== label) text.textContent = label;
    if (fill) {
        const scaleVal = "scaleX(" + (progress / 100).toFixed(4) + ")";
        if (fill.style.transform !== scaleVal) fill.style.transform = scaleVal;
    }
}

export function updateRankedQueue(panel: HTMLElement) {
    const state = menuUi.state;
    if (!state) return;
    const reduced = campaignMotionReduced();
    const timer = panel.querySelector<HTMLElement>("[data-ranked-elapsed]");
    if (timer) {
        syncOdometerValue(
            timer,
            SOW_t("lobbies.ranked_searching", {
                seconds: state.ranked_search_remaining_secs || 0,
            }),
            { dir: 1, reduced },
        );
    }
    const duel = panel.querySelector<HTMLElement>(".sow-ranked__duel");
    if (duel) {
        const matchKey = duel.dataset.rankedMatch || "search";
        const prevKey = duel.dataset.prevMatch || "";
        if (!prevKey) {
            duel.dataset.prevMatch = matchKey;
        } else if (prevKey !== matchKey) {
            duel.dataset.prevMatch = matchKey;
            if (prevKey === "search" && matchKey !== "search" && !reduced) {
                const prevTimer = duelFoundTimers.get(duel);
                if (prevTimer !== undefined) window.clearTimeout(prevTimer);
                duel.classList.add("is-match-just-found");
                duelFoundTimers.set(
                    duel,
                    window.setTimeout(() => {
                        duelFoundTimers.delete(duel);
                        duel.classList.remove("is-match-just-found");
                    }, 540),
                );
            }
        }
    }
    const status = panel.querySelector<HTMLElement>("[data-ranked-sync]");
    if (status)
        status.textContent = state.map_download_error
            ? SOW_t("lobbies.map_download_failed")
            : state.downloading_map
              ? SOW_t("lobbies.sync", { progress: state.map_download_progress || 0 })
              : SOW_t("menu.loading");
    const retry = panel.querySelector<HTMLButtonElement>("[data-command=retry_map_download]");
    if (retry) retry.hidden = !state.map_download_error;
    const progress = panel.querySelector<HTMLProgressElement>("[data-ranked-download]");
    if (progress) {
        progress.value = state.map_download_progress || 0;
        progress.hidden = !state.downloading_map;
    }
    const label = panel.querySelector<HTMLElement>(
        "[data-ranked-player-rank], .sow-ranked__player > span:last-child",
    );
    if (label) label.textContent = rankLabel(menuUi.rankedRating);
    const badge = panel.querySelector<HTMLElement>(".sow-ranked__player .sow-ranked__emblem");
    const rating = menuUi.rankedRating;
    const tier = rating?.tier || "Nomad";
    const division = rating?.division || null;
    const playerCard = panel.querySelector<HTMLElement>(
        ".sow-ranked__player:not(.sow-ranked__player--rival):not(.sow-ranked__player--empty)",
    );
    if (playerCard) playerCard.dataset.tier = rankTier(tier);
    if (
        badge &&
        (badge.dataset.tier !== rankTier(tier) ||
            (badge.querySelector("b")?.textContent || "") !== (division || ""))
    ) {
        const parent = badge.parentNode;
        const tpl = document.createElement("template");
        tpl.innerHTML = rankEmblem(tier, division);
        const nextBadge = tpl.content.firstElementChild as HTMLElement | null;
        if (parent && nextBadge) {
            badge.replaceWith(nextBadge);
            triggerChipFlipLock(nextBadge, { reduced });
        } else {
            badge.outerHTML = rankEmblem(tier, division);
        }
    }
}

export function renderQueue() {
    const lobby = joinedLobby();
    const rankedFfaSearch = !!menuUi.state!.ranked_ffa_search_active && !lobby;
    const rankedSearch = !!menuUi.state!.ranked_search_active && !rankedFfaSearch && !lobby;
    if (rankedSearch || lobby?.kind === "Ranked1v1") {
        return (
            "<main class='sow-menu__main sow-menu__main--ranked' data-screen-panel='queue'>" +
            renderRankedDuel(lobby) +
            "<footer class='sow-ranked__queue-footer'>" +
            "<div class='sow-ranked__console-status'>" +
            "<span class='sow-ranked__beacon" +
            (lobby ? " is-locked" : "") +
            "' aria-hidden='true'></span>" +
            (lobby
                ? "<span data-ranked-sync role='status'></span><progress data-ranked-download max='100' aria-label='" +
                  esc(SOW_t("menu.loading")) +
                  "'></progress><button type='button' class='sow-menu__secondary' data-command='retry_map_download' hidden>" +
                  esc(SOW_t("lobbies.map_download_retry")) +
                  "</button>"
                : "<span data-ranked-elapsed>" +
                  esc(
                      SOW_t("lobbies.ranked_searching", {
                          seconds: menuUi.state!.ranked_search_remaining_secs || 0,
                      }),
                  ) +
                  "</span>") +
            "</div>" +
            "<button type='button' class='sow-menu__secondary sow-ranked__cancel-btn' data-command='leave_lobby'>" +
            esc(SOW_t("lobbies.cancel")) +
            "</button></footer></main>"
        );
    }
    const preview =
        !lobby && !rankedSearch && !rankedFfaSearch ? menuUi.pendingCreatePreview : null;
    const source = lobby || preview;
    const isConnecting = !source && !rankedSearch && !rankedFfaSearch;
    const activeMode = source ? source.game_mode || "FFA" : "FFA";
    const sourceTitle = source && "title" in source ? source.title : null;
    const title = source
        ? String(sourceTitle || formatMapName(source)).toUpperCase()
        : rankedFfaSearch
          ? SOW_t("lobbies.ranked_ffa")
          : SOW_t("lobbies.matchmaking");
    const mapThumbUrl = lobbyThumb(source || { map_name: "world" });
    const isCustom = Boolean(lobby && lobby.kind === "Custom");
    const isHost = Boolean(menuUi.state && menuUi.state.is_lobby_host && isCustom);

    const modeClass = "sow-menu__mode-chip--" + activeMode.toLowerCase();
    const customSettings = isCustom || Boolean(preview);
    const modeLabel = lobby
        ? lobby.kind === "RankedFFA"
            ? SOW_t("lobbies.ranked_ffa")
            : activeMode === "Teams"
            ? SOW_t("lobbies.teams_red_blue")
            : gameModeLabel(activeMode)
        : preview
          ? activeMode === "Teams"
              ? SOW_t("lobbies.teams_red_blue")
              : gameModeLabel(activeMode)
          : rankedFfaSearch
            ? SOW_t("lobbies.ranked_ffa")
            : SOW_t("lobbies.matchmaking");

    const cd = formatQueueCountdown(lobby);
    const downloadingActive = Boolean(menuUi.state!.downloading_map);
    const pct = Math.max(0, Math.min(100, Number(menuUi.state!.map_download_progress) || 0));
    const downloadLabel = SOW_t("lobbies.downloading_map", {
        map: title,
        progress: pct,
    });
    const downloadScale = (pct / 100).toFixed(4);

    let feedback = "";
    if (menuUi.state!.map_download_error) {
        feedback =
            "<div class='sow-menu__queue-feedback sow-menu__queue-feedback--error'>" +
            esc(SOW_t("lobbies.map_download_failed")) +
            " " +
            "<button class='sow-menu__secondary' type='button' data-command='retry_map_download'>" +
            esc(SOW_t("lobbies.map_download_retry")) +
            "</button></div>";
    } else if (menuUi.state!.error) {
        feedback =
            "<div class='sow-menu__queue-feedback sow-menu__queue-feedback--error'>" +
            esc(localizedText(menuUi.state!.error)) +
            "</div>";
    }

    const previewTeamCount = preview && preview.game_mode === "Teams" ? preview.team_count : 0;
    const teamCount =
        activeMode === "Teams"
            ? resolveLobbyTeams(lobby, previewTeamCount).length
            : 0;
    const rosterKey = lobby
        ? queueRosterKey(lobby)
        : preview
          ? "__preview__:" + previewTeamCount
          : "__connecting__";
    const rosterHtml = renderQueueRoster(lobby, previewTeamCount);
    const skeletonHtml =
        "<div class='sow-menu__queue-skeleton' aria-hidden='true'>" +
        "<div class='sow-menu__queue-skeleton-card'></div>" +
        "<div class='sow-menu__queue-skeleton-card'></div>" +
        "<div class='sow-menu__queue-skeleton-card'></div>" +
        "</div>";
    const infoRows: string[] = [];
    if (lobby && lobby.host_name) {
        infoRows.push(
            "<div class='sow-menu__info-row' data-info='host'><span>" +
                esc(SOW_t("lobbies.host")) +
                "</span><strong>" +
                esc(lobby.host_name) +
                "</strong></div>",
        );
    }
    if (isCustom && lobby) {
        infoRows.push(
            "<div class='sow-menu__info-row' data-info='code'><span>" +
                esc(SOW_t("lobbies.room_code")) +
                "</span><div class='sow-menu__code-box'><strong>" +
                lobby.id +
                "</strong><button type='button' data-command='copy_lobby_code' data-lobby-id='" +
                lobby.id +
                "'>" +
                esc(SOW_t("lobbies.copy")) +
                "</button></div></div>",
        );
    }
    if (activeMode === "Teams" && teamCount > 0) {
        infoRows.push(
            "<div class='sow-menu__info-row' data-info='teams'><span>" +
                esc(SOW_t("lobbies.teams_red_blue")) +
                "</span><strong>" +
                teamCount +
                "</strong></div>",
        );
    }
    if (source && (customSettings || source.bot_count > 0)) {
        infoRows.push(
            "<div class='sow-menu__info-row' data-info='bots'><span>" +
                esc(SOW_t("lobbies.tribes")) +
                "</span><strong>" +
                source.bot_count +
                " (" +
                esc(source.bot_difficulty || SOW_t("lobbies.vanilla")) +
                ")</strong></div>",
        );
    }
    if (source && (customSettings || source.nation_count > 0)) {
        infoRows.push(
            "<div class='sow-menu__info-row' data-info='nations'><span>" +
                esc(SOW_t("lobbies.nations")) +
                "</span><strong>" +
                source.nation_count +
                "</strong></div>",
        );
    }
    if (source && customSettings) {
        infoRows.push(
            "<div class='sow-menu__info-row' data-info='game-speed'><span>" +
                esc(SOW_t("lobbies.game_speed")) +
                "</span><strong>" +
                esc(gameSpeedLabel(source.global_speed_multiplier)) +
                "</strong></div>",
        );
    }
    if (source && source.has_password) {
        infoRows.push(
            "<div class='sow-menu__info-row' data-info='access'><span>" +
                esc(SOW_t("lobbies.access")) +
                "</span><strong class='sow-menu__lock-tag'>" +
                menuIcon("lock") +
                " " +
                esc(SOW_t("lobbies.password")) +
                "</strong></div>",
        );
    }
    const infoTableHtml = infoRows.length
        ? "<div class='sow-menu__queue-info-table'>" + infoRows.join("") + "</div>"
        : "";
    const playerCapacity = lobby
        ? SOW_t("lobbies.players_capacity", {
              players: lobby.num_players || 0,
              max: lobby.max_players || 8,
          })
        : preview
          ? SOW_t("lobbies.players_capacity", {
                players: 1,
                max: preview.max_players || 8,
            })
          : "—";

    return (
        "<main class='sow-menu__main sow-menu__main--queue" +
        (isConnecting ? " is-queue-connecting" : "") +
        "' data-screen-panel='queue' data-queue-mode='" +
        esc(activeMode.toLowerCase()) +
        "'>" +
        "<section class='sow-menu__queue-summary-card'>" +
        "<div class='sow-menu__queue-map-hero'>" +
        "<img class='sow-menu__queue-map-art' src='" +
        esc(mapThumbUrl) +
        "' alt='' fetchpriority='high' decoding='async' draggable='false'>" +
        "<div class='sow-menu__queue-map-scrim' aria-hidden='true'></div>" +
        "<div class='sow-menu__queue-map-overlay'>" +
        "<span class='sow-menu__mode-chip " +
        modeClass +
        "'>" +
        esc(modeLabel) +
        "</span>" +
        "<h3>" +
        esc(title) +
        "</h3>" +
        "</div>" +
        "<div class='sow-menu__map-download-wrap" +
        (downloadingActive ? " is-active" : "") +
        "' aria-hidden='" +
        (downloadingActive ? "false" : "true") +
        "'>" +
        "<div class='sow-menu__map-download-text'>" +
        esc(downloadLabel) +
        "</div>" +
        "<div class='sow-menu__map-download-bar'><div class='sow-menu__map-download-fill' style='transform:scaleX(" +
        downloadScale +
        ")'></div></div>" +
        "</div>" +
        "</div>" +
        "<div class='sow-menu__queue-countdown" +
        (cd.urgent ? " is-urgent" : "") +
        (cd.counting ? " is-counting" : "") +
        (cd.preparing ? " is-preparing" : "") +
        (cd.connecting ? " is-connecting" : "") +
        "' data-live-countdown>" +
        "<span class='sow-menu__queue-beacon' aria-hidden='true'></span>" +
        "<span class='sow-menu__queue-countdown-text' data-live-countdown-text>" +
        esc(cd.text) +
        "</span>" +
        "</div>" +
        feedback +
        infoTableHtml +
        "<div class='sow-menu__queue-action-bar'>" +
        (isHost && lobby
            ? "<button class='sow-menu__primary sow-menu__queue-start-btn' type='button' data-command='start_private' data-lobby-id='" +
              lobby.id +
              "'>" +
              esc(SOW_t("lobbies.start_game")) +
              " <span>↗</span></button>"
            : "") +
        "<button class='sow-menu__danger sow-menu__queue-leave-btn' type='button' data-command='leave_lobby'>" +
        esc(SOW_t(rankedSearch || rankedFfaSearch ? "lobbies.cancel" : "lobbies.leave_lobby")) +
        " <span>×</span></button>" +
        "</div>" +
        "</section>" +
        "<section class='sow-menu__queue-players-card'>" +
        "<div class='sow-menu__queue-players-head'>" +
        "<p class='sow-menu__panel-label'>" +
        esc(SOW_t("lobbies.players")) +
        "</p>" +
        "<div class='sow-menu__queue-head-meta'>" +
        (activeMode === "Teams" && teamCount > 0
            ? "<span class='sow-menu__teams-count-pill' data-queue-team-count>" +
              esc(teamCount + " " + SOW_t("lobbies.teams_red_blue")) +
              "</span>"
            : "") +
        "<span class='sow-menu__player-count-badge' data-queue-player-count>" +
        esc(playerCapacity) +
        "</span>" +
        "</div>" +
        "</div>" +
        "<div class='sow-menu__queue-roster-wrap' data-queue-roster data-roster-key='" +
        esc(rosterKey) +
        "' data-patch-preserve='" +
        (rankedSearch || rankedFfaSearch ? "queue-roster-searching" : "queue-roster-active") +
        "'>" +
        (rankedSearch || rankedFfaSearch
            ? "<div class='sow-menu__queue-waiting-note'>" + esc(SOW_t("lobbies.waiting_for_players")) + "</div>"
            : isConnecting
              ? skeletonHtml
              : rosterHtml || skeletonHtml) +
        "</div>" +
        "</section>" +
        "</main>"
    );
}
