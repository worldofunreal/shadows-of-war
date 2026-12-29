import { patchElement } from "./dom-patch.ts";
import { closeLayer, openLayer } from "./layer-motion.ts";
import { skinIconAttributes, skinName, syncMenuSkinTheme } from "./main_menu.skins.ts";
import {
    AudioCue,
    audioEngine,
    consumeScreenSwitchSoundSuppression,
    installSurfaceHoverPressAudio,
    MenuSfx,
    playUiCue,
    syncAudioSettings,
} from "./audio/index.ts";
import { formatCompactNumber } from "./number-format.ts";
import {
    avatarBackgroundCss,
    avatarImageAttribute,
    fillAvatarMarkup,
    setAvatarBackground,
} from "./avatar-presentation.ts";
import { SOWTooltip } from "./sow-tooltip.ts";
import { syncWikiPhase } from "./sow-wiki-dialog.ts";
import { syncDropdownScope } from "./sow-dropdown.ts";
import {
    levelFromXp,
    xpForLevel,
} from "./sow-profile-helpers.ts";
export { xpForLevel, levelFromXp };
import {
    animateRankResult,
    rankEmblem,
    rankName,
    rankProgressMarkup,
    rankTier,
    renderRankedDuel,
} from "./main_menu.ranked.ts";
import menuFlowApi from "./main_menu.flow.ts";
import { createSaveProgress } from "./main_menu.save-progress.ts";
import {
    MAIN_NAV_ITEMS,
    asset,
    avatarImage,
    computeMainNavIndices,
    currencyAsset,
    currentLeaderSelection,
    currentScreen,
    esc,
    findLobby,
    selectedHeroBackdrop,
    leaderById,
    leaderArtSlug,
    leaderArtUrl,
    leaderDisplayName,
    lobbyThumb,
    menuIcon,
    menuUi,
    portalOffersStore,
    profileHeroImage,
    profileHeroPortraitImage,
    reconcileLeaderSelection,
    renderHeroBriefing,
    renderKey,
    root,
    selfCreds,
    send,
    stageLeaderSelection,
} from "./main_menu.core.ts";
import {
    ensureHeroBiosLoaded,
    refreshHeroesRoster,
    renderHeroInfoModal,
    renderHeroes,
    selectDropdown,
    settleHeroesFeaturedArt,
    setDropdownOpen,
    syncDropdowns,
    updateHeroesPreview,
} from "./main_menu.heroes.ts";
import {
    campaignEpisodeSagaId,
    campaignBackdropArt,
    captureHomeLobbyList,
    clearPreservedHomeLobbyList,
    cloneConfig,
    cycleCreateMap,
    formatQueueCountdown,
    joinedLobby,
    refreshCreateMapGrid,
    renderBrowser,
    renderCampaign,
    renderCreate,
    renderCreateMapPanel,
    renderHome,
    renderPasswordModal,
    renderQueue,
    restoreHomeLobbyList,
    selectCreateMap,
    stepCreateSlider,
    syncCreateDraft,
    syncCreateMapStage,
    updateCampaignSelection,
    updateLobbyViews,
    updateQueueDownloadProgress,
    updateQueueRoster,
    updateRankedQueue,
} from "./main_menu.lobbies.ts";
import {
    accelerateChoreographyPlan,
    applyGpuPerfTier,
    computeTabSlideDirection,
    flyArcPointsToKeyframes,
    isLowEndGpuTier,
    planRewardChoreography,
    predecodeImageUrl,
    sampleFlyArcPoints,
    sowScreenMotion,
    syncGpuPerfTierFromGraphicsQuality,
    syncOdometerValue,
    triggerChipFlipLock,
    triggerTabBodyTransition,
    type RewardChoreographyPlan,
    type RewardPlaybackMode,
} from "./main_menu.motion.ts";
import {
    enrichAchievement,
    getAchievementDefinition,
} from "./main_menu.achievements.ts";
import {
    animateCelebration,
    buildCelebrationCardMarkup,
    celebrationAchievementSpecs,
    giftCelebrationSpecs,
    isLeaguePromotion,
    type AchievementCelebrationSpec,
    type CelebrationSpec,
} from "./main_menu.celebration.ts";
import {
    hasCelebratedMatchGoals,
    hasHandledMatchGoalToast,
    hasViewedMatchGoals,
    latestMatchGoalSummary,
    markMatchGoalsCelebrated,
    markMatchGoalToastHandled,
    matchGoalChainMeta,
    selectMatchGoalHighlights,
    type MatchGoalAchievement,
    type MatchGoalHighlight,
    type MatchGoalSummary,
} from "./main_menu.match-goals.ts";
applyGpuPerfTier();
import {
    activeProfileEntry,
    bumpAchievementFlatLimit,
    destroyGameLeaderboard,
    invalidateProfileCache,
    loadMoreProfileHistory,
    loadProfile,
    loadRankedLeaderboard,
    loadVictoryLeaderboard,
    mountGameProfileInteractive,
    openProfile,
    popProfileNav,
    profileApi,
    profileDisplayLeaderId,
    refreshProfileAchievements,
    renderProfile,
    renderProfileDetail,
    resetAchievementFlatLimit,
    syncOwnProfilePreferredLeader,
    syncProfileDom,
    syncProfilePreload,
} from "./main_menu.profile.ts";
import {
    abandonExternalPurchaseAttempt,
    beginStorePurchase,
    beginStoreRestore,
    canDismissPurchaseModal,
    completeExternalPurchase,
    currentExternalPurchaseAttempt,
    dismissPurchaseModal,
    isAndroidTwa,
    loadStoreCatalog,
    openLeaderPurchase,
    openOfferPurchase,
    openSkinPurchase,
    renderAuthModal,
    renderCommunityLinks,
    renderMainNav,
    renderMenuAttribution,
    renderPurchaseModal,
    renderSettings,
    renderSkinPickerModal,
    renderSkinPreviewModal,
    renderStore,
    requestAuthOtp,
    resetAuthFlow,
    resolvePurchaseModal,
    resumeExternalPurchaseDelivery,
    STORE_TAB_ORDER,
    surfaceSettingsRenderKey,
    verifyAuthOtp,
} from "./main_menu.surfaces.ts";
import {
    cancelSwapMission,
    claimMission,
    confirmSwapMission,
    isRewardedAdAvailable,
    renderMissionsModal,
    reconcileMissionClaimResult,
    requestSwapMission,
    setMissionClaimHandler,
    missionIconSvg,
    videoPlayIconSvg,
} from "./main_menu.missions.ts";
import type { MenuMission, MenuRewardReceipt, MenuState, RankedResult } from "./main_menu.state.ts";

// Shared menu chrome, overlays, lifecycle, events, and state bridge.

// ── Conduct & privacy (Terms/Privacy enforcement in-client) ──
export const REPORT_REASONS = [
    ["cheating", "profile.cheating"],
    ["harassment", "profile.harassment"],
    ["hate_speech", "profile.hate_speech"],
    ["threats", "profile.threats"],
    ["spam", "profile.spam"],
    ["inappropriate_name", "profile.inappropriate_name"],
    ["exploiting", "profile.exploiting"],
    ["other", "profile.other_explain"],
];

export let reportBusy = false;
let latestLoaderCycleId = -1;
let completedLoaderCycleId = -1;

let deleteBusy = false;
let deleteError = "";
let activeMenuPointerId: number | null = null;
let isDraggingSettingsSlider = false;
let lastSettingsKey = "";
let menuViewPending = false;
let renderFlushTimer: number | null = null;
let disconnectNoticeTimer: number | null = null;
let disconnectNoticeDismissed = false;
let disconnectNoticeVisible = false;
let systemNoticeReturnFocus: HTMLElement | null = null;
const overlayReturnFocus = new WeakMap<HTMLElement, HTMLElement>();
let rewardAnimationTimer: number | null = null;
let rewardAckRetryTimer: number | null = null;
let rewardAnimationRunning = false;
let rewardAnimationAccount: string | null = null;
const rewardAnimationShown = new Set<string>();
let rewardAckTimes: Record<string, number> = Object.create(null);
export let rewardAnimationToken = 0;
let activeRewardStage: HTMLElement | null = null;
let activeRewardRunner: { cancel: () => void } | null = null;
const rewardClassTimers = new WeakMap<HTMLElement, Record<string, number>>();
const rewardClassSeq = new WeakMap<HTMLElement, Record<string, number>>();
let rankedResultDismissedKey: string | null = null;
let rankedStageKey: string | null = null;
let rankedStageCleanup: (() => void) | null = null;
let rewardPresentationReady = false;
let activeMatchGoalToast: HTMLElement | null = null;
let matchGoalToastTimer: number | null = null;
let matchGoalVisibilityHandler: (() => void) | null = null;
const noMatchGoalReceipts: MenuRewardReceipt[] = [];
let matchGoalSummaryCache: {
    accountId: string;
    receipts: MenuRewardReceipt[];
    summary: MatchGoalSummary | null;
} | null = null;
let pendingCreateMode: string | null = null;
const menuFlow = menuFlowApi.create();
window.SOW_menu_flow = menuFlow;
const saveProgress = createSaveProgress({
    canPresent: function () {
        return (
            menuFlow.canGuide() &&
            !root.hidden &&
            currentScreen() === "home" &&
            !rewardAnimationRunning &&
            !activeRewardStage &&
            !menuUi.profileOpen &&
            !menuUi.storeOpen &&
            !menuUi.heroesOpen &&
            !menuUi.campaignOpen &&
            !menuUi.settingsOpen &&
            !menuUi.authModalOpen &&
            !menuUi.missionsModalOpen &&
            !menuUi.purchaseModal
        );
    },
    openSignIn: function () {
        menuUi.settingsOpen = false;
        menuUi.signOutConfirmOpen = false;
        resetAuthFlow();
        menuUi.authModalOpen = true;
        syncOverlaysOnly();
    },
    sync: function () {
        syncOverlaysOnly();
    },
});
window.SOW_saveProgressMoment = saveProgress.note;
window.SOW_saveProgressHoldsGuides = saveProgress.holdsGuides;
interface ProgressionValues {
    xp: number;
    level: number;
    crowns: number;
    laurels: number;
    gems: number;
}

let displayedProgression: ProgressionValues | null = null;
let progressionAnimationFrame = 0;
let progressionAnimationTarget: ProgressionValues | null = null;

interface MenuMusicCrossfade {
    outgoing: number;
    incoming: number;
    progress: number;
    startedAt: number | null;
}

type MenuMusicTrack = "menu" | "gameplay";

interface MenuMusicState {
    track: MenuMusicTrack;
    decks: HTMLAudioElement[] | null;
    audioContext: AudioContext | null;
    spectrumSources: Array<MediaElementAudioSourceNode | null> | null;
    spectrumGains: Array<GainNode | null> | null;
    spectrumAnalyzers: Array<AnalyserNode | null> | null;
    spectrumData: Array<Uint8Array<ArrayBuffer> | null> | null;
    spectrumPending: boolean;
    spectrumUnavailable: boolean;
    spectrumFrame: number;
    active: number;
    state: MenuState | null;
    activated: boolean;
    completedCycleId: number;
    playBlocked: boolean;
    pageHidden: boolean;
    pausedByUser: boolean;
    pendingVolume: number | null;
    crossfade: MenuMusicCrossfade | null;
    mediaMetadataSet: boolean;
    fetchRequested: boolean;
    frame: number;
}

type RewardStage =
    | { kind: "leader"; amount: 0; slug: string; label: string; selector?: string }
    | { kind: "achievement"; amount: 0; label: string; selector: string }
    | { kind: "level"; amount: number; level: number; selector: string }
    | { kind: "xp" | "crowns" | "laurels" | "gems"; amount: number; selector: string };

interface RewardItem {
    stage: RewardStage;
    card: HTMLElement;
    amount: HTMLElement;
}

interface RewardFlyItem {
    stage: { selector: string };
    card: HTMLElement;
}

const menuMusic: MenuMusicState = {
    track: "menu",
    decks: null,
    audioContext: null,
    spectrumSources: null,
    spectrumGains: null,
    spectrumAnalyzers: null,
    spectrumData: null,
    spectrumPending: false,
    spectrumUnavailable: false,
    spectrumFrame: 0,
    active: 0,
    state: null,
    activated: false,
    completedCycleId: -1,
    playBlocked: false,
    pageHidden: false,
    pausedByUser: false,
    pendingVolume: null,
    crossfade: null,
    mediaMetadataSet: false,
    fetchRequested: false,
    frame: 0,
};

function menuMusicVolume() {
    const settings = menuMusic.state && menuMusic.state.settings;
    const raw =
        menuMusic.pendingVolume == null
            ? !settings || settings.music_volume == null
                ? 0.4
                : settings.music_volume
            : menuMusic.pendingVolume;
    const value = Number(raw);
    return Number.isFinite(value) ? Math.max(0, Math.min(1, value)) : 0.4;
}

function menuMusicMuted() {
    return Boolean(menuMusic.state && menuMusic.state.settings && menuMusic.state.settings.mute_all);
}

function menuMusicInForeground() {
    return !menuMusic.pageHidden && document.visibilityState === "visible";
}

function menuMusicCanPlay() {
    return (
        menuMusicInForeground() &&
        menuMusic.activated &&
        !menuMusic.pausedByUser &&
        !menuMusicLoaderActive(menuMusic.state) &&
        !menuMusicMuted() &&
        menuMusicVolume() > 0
    );
}

function menuMusicAssetUrl(track: MenuMusicTrack) {
    const base = String(window.SOW_ASSETS_URL || "").replace(/\/$/, "");
    if (!base) {
        console.error("[SOW MUSIC] SOW_ASSETS_URL is missing; theme cannot load.");
        return null;
    }
    const file = track === "gameplay" ? "circle-of-watchers.webm" : "shadows-of-war.webm";
    const url = base + "/gameplay/music/" + file;
    const versions = window.SOW_ASSET_TS || {};
    let version = String(versions["/assets/gameplay/music/" + file] || window.SOW_BUILD_TS || "");
    if (version === "__BUILD_TS__") version = "";
    return version ? url + "?v=" + encodeURIComponent(version) : url;
}

function menuMusicIsMobile(): boolean {
    const ua = navigator.userAgent || "";
    return (
        /Android|iPhone|iPad|iPod/i.test(ua) ||
        (/Macintosh/i.test(ua) && (navigator.maxTouchPoints ?? 0) > 1) ||
        Boolean(window.matchMedia?.("(hover: none) and (pointer: coarse)")?.matches)
    );
}

function menuMusicSetVolumes(mixes: number[], fade?: number) {
    if (!menuMusic.decks) return;
    const base = menuMusicMuted() ? 0 : menuMusicVolume();
    const factor = fade == null ? 1 : fade;
    menuMusic.decks.forEach(function (deck, index) {
        const volume = base * (mixes[index] || 0) * factor;
        const gain = menuMusic.spectrumGains && menuMusic.spectrumGains[index];
        if (gain && menuMusic.audioContext) {
            gain.gain.setTargetAtTime(volume, menuMusic.audioContext.currentTime, 0.015);
        } else if (gain) {
            gain.gain.value = volume;
        } else {
            deck.volume = volume;
        }
    });
}

function menuMusicSpectrumCanvas(): HTMLCanvasElement | null {
    return root.querySelector<HTMLCanvasElement>("[data-menu-music-spectrum]");
}

function menuMusicCancelSpectrumFrame() {
    if (menuMusic.spectrumFrame) window.cancelAnimationFrame(menuMusic.spectrumFrame);
    menuMusic.spectrumFrame = 0;
}

function menuMusicSpectrumIsActive(canvas: HTMLCanvasElement | null) {
    return (
        !!canvas &&
        menuUi.settingsOpen &&
        !root.hidden &&
        !!menuUi.state &&
        menuUi.state.phase === "MainMenu" &&
        !menuMusicLoaderActive(menuUi.state) &&
        menuMusicInForeground()
    );
}

function menuMusicSpectrumSameOrigin() {
    if (!menuMusic.decks || !window.location || !window.location.origin) return true;
    try {
        return menuMusic.decks.every(function (deck) {
            return (
                new window.URL(deck.currentSrc || deck.src, document.baseURI).origin ===
                window.location.origin
            );
        });
    } catch {
        return false;
    }
}

function menuMusicConnectSpectrum(context: AudioContext) {
    if (!menuMusic.decks || menuMusic.spectrumGains) return;
    const sources: Array<MediaElementAudioSourceNode | null> = [];
    const gains: Array<GainNode | null> = [];
    const analyzers: Array<AnalyserNode | null> = [];
    const data: Array<Uint8Array<ArrayBuffer> | null> = [];
    menuMusic.decks.forEach(function (deck) {
        let source: MediaElementAudioSourceNode | null = null;
        let gain: GainNode | null = null;
        let analyser: AnalyserNode | null = null;
        try {
            source = context.createMediaElementSource(deck);
            gain = context.createGain();
            gain.gain.value = deck.volume;
            try {
                analyser = context.createAnalyser();
                analyser.fftSize = 512;
                analyser.smoothingTimeConstant = 0.72;
                analyser.minDecibels = -84;
                analyser.maxDecibels = -24;
                source.connect(gain);
                gain.connect(analyser);
                analyser.connect(context.destination);
            } catch {
                try {
                    source.disconnect();
                    gain.disconnect();
                    if (analyser) analyser.disconnect();
                } catch {}
                analyser = null;
                source.connect(gain);
                gain.connect(context.destination);
            }
            deck.volume = 1;
        } catch (error) {
            if (source) {
                try {
                    if (gain) {
                        gain.gain.value = deck.volume;
                        source.disconnect();
                        gain.disconnect();
                        source.connect(gain);
                        gain.connect(context.destination);
                        deck.volume = 1;
                    } else source.connect(context.destination);
                } catch {}
            }
            console.warn("[SOW MUSIC] spectrum analysis unavailable for a music deck:", error);
            analyser = null;
        }
        sources.push(source);
        gains.push(gain);
        analyzers.push(analyser);
        data.push(analyser ? new Uint8Array(analyser.frequencyBinCount) : null);
    });
    menuMusic.spectrumSources = sources;
    menuMusic.spectrumGains = gains;
    menuMusic.spectrumAnalyzers = analyzers;
    menuMusic.spectrumData = data;
}

function menuMusicPrepareSpectrum() {
    if (!menuMusic.decks || menuMusic.spectrumPending || menuMusic.spectrumUnavailable) return;
    if (menuMusic.audioContext) {
        if (menuMusic.audioContext.state === "suspended") {
            menuMusic.spectrumPending = true;
            menuMusic.audioContext
                .resume()
                .then(function () {
                    menuMusic.spectrumPending = false;
                    menuMusicSyncSpectrum();
                })
                .catch(function () {
                    menuMusic.spectrumPending = false;
                });
        }
        return;
    }
    if (!menuMusicSpectrumSameOrigin()) {
        menuMusic.spectrumUnavailable = true;
        const canvas = menuMusicSpectrumCanvas();
        if (canvas) canvas.hidden = true;
        return;
    }
    if (menuMusicIsMobile()) {
        menuMusic.spectrumUnavailable = true;
        const canvas = menuMusicSpectrumCanvas();
        if (canvas) canvas.hidden = true;
        return;
    }
    const context = audioEngine.ensureContext();
    if (!context) {
        menuMusic.spectrumUnavailable = true;
        const canvas = menuMusicSpectrumCanvas();
        if (canvas) canvas.hidden = true;
        return;
    }
    menuMusic.audioContext = context;
    menuMusic.spectrumPending = true;
    context
        .resume()
        .then(function () {
            if (context.state !== "running") throw new Error("Web Audio context did not resume");
            menuMusicConnectSpectrum(context);
            menuMusic.spectrumPending = false;
            if (!menuMusic.spectrumAnalyzers?.some(Boolean)) {
                menuMusic.spectrumUnavailable = true;
                const canvas = menuMusicSpectrumCanvas();
                if (canvas) canvas.hidden = true;
                return;
            }
            menuMusicSyncSpectrum();
        })
        .catch(function () {
            menuMusic.spectrumPending = false;
            menuMusic.audioContext = null;
            menuMusic.spectrumUnavailable = true;
            // Shared AudioContext belongs to AudioEngine — never close it on spectrum failure.
            const canvas = menuMusicSpectrumCanvas();
            if (canvas) canvas.hidden = true;
        });
}

function menuMusicDrawSpectrum(canvas: HTMLCanvasElement) {
    const context = canvas.getContext("2d");
    if (!context) {
        canvas.hidden = true;
        return;
    }
    const width = Math.max(1, canvas.clientWidth || canvas.width || 240);
    const height = Math.max(1, canvas.clientHeight || canvas.height || 20);
    const pixelRatio = Math.max(1, window.devicePixelRatio || 1);
    const pixelWidth = Math.round(width * pixelRatio);
    const pixelHeight = Math.round(height * pixelRatio);
    if (canvas.width !== pixelWidth) canvas.width = pixelWidth;
    if (canvas.height !== pixelHeight) canvas.height = pixelHeight;
    context.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);
    context.clearRect(0, 0, width, height);
    canvas.hidden = false;

    const analyzers = menuMusic.spectrumAnalyzers || [];
    if (menuMusicMuted() || menuMusicVolume() <= 0) {
        context.fillStyle = "rgb(243 177 43 / 42%)";
        context.fillRect(0, height - 1, width, 1);
        return;
    }
    if (!analyzers.some(Boolean)) {
        canvas.hidden = true;
        return;
    }

    const barCount = 24;
    const levels = new Float32Array(barCount);
    analyzers.forEach(function (analyser, deckIndex) {
        const bins = menuMusic.spectrumData && menuMusic.spectrumData[deckIndex];
        if (!analyser || !bins) return;
        analyser.getByteFrequencyData(bins);
        for (let bar = 0; bar < barCount; bar += 1) {
            const start = Math.floor((bar / barCount) ** 2 * bins.length);
            const end = Math.max(start + 1, Math.floor(((bar + 1) / barCount) ** 2 * bins.length));
            let total = 0;
            for (let bin = start; bin < Math.min(end, bins.length); bin += 1) total += bins[bin];
            levels[bar] = Math.min(255, levels[bar] + total / Math.max(1, end - start));
        }
    });

    const gap = 2;
    const barWidth = Math.max(1, (width - gap * (barCount - 1)) / barCount);
    context.fillStyle = "#f3b12b";
    levels.forEach(function (level, bar) {
        const barHeight = (level / 255) * height;
        if (barHeight > 0.5)
            context.fillRect(bar * (barWidth + gap), height - barHeight, barWidth, barHeight);
    });
}

function menuMusicScheduleSpectrumFrame() {
    if (menuMusic.spectrumFrame) return;
    menuMusic.spectrumFrame = window.requestAnimationFrame(function () {
        menuMusic.spectrumFrame = 0;
        const canvas = menuMusicSpectrumCanvas();
        if (!menuMusicSpectrumIsActive(canvas)) {
            menuMusicCancelSpectrumFrame();
            return;
        }
        if (menuMusic.audioContext?.state !== "running") {
            menuMusicCancelSpectrumFrame();
            return;
        }
        if (reducedRewardMotion()) {
            menuMusicCancelSpectrumFrame();
            if (canvas) menuMusicDrawSpectrum(canvas);
            return;
        }
        if (canvas) menuMusicDrawSpectrum(canvas);
        menuMusicScheduleSpectrumFrame();
    });
}

function menuMusicSyncSpectrum() {
    if (!menuUi.settingsOpen) {
        menuMusicCancelSpectrumFrame();
        return;
    }
    const canvas = menuMusicSpectrumCanvas();
    if (!menuMusicSpectrumIsActive(canvas)) {
        menuMusicCancelSpectrumFrame();
        return;
    }
    if (menuMusicMuted() || menuMusicVolume() <= 0) {
        if (canvas) menuMusicDrawSpectrum(canvas);
        menuMusicCancelSpectrumFrame();
        return;
    }
    menuMusicPrepareSpectrum();
    if (menuMusic.spectrumUnavailable || !menuMusic.spectrumAnalyzers?.some(Boolean)) {
        if (!menuMusic.spectrumPending && canvas) canvas.hidden = true;
        menuMusicCancelSpectrumFrame();
        return;
    }
    if (canvas) menuMusicDrawSpectrum(canvas);
    if (reducedRewardMotion() || menuMusic.audioContext?.state !== "running") {
        menuMusicCancelSpectrumFrame();
        return;
    }
    menuMusicScheduleSpectrumFrame();
}

function menuMusicCancelFrame() {
    if (menuMusic.frame) window.cancelAnimationFrame(menuMusic.frame);
    menuMusic.frame = 0;
}

function menuMusicLoaderActive(state: MenuState | null): boolean {
    return (
        !!state &&
        (state.loader_job === "Boot" ||
            state.loader_job === "EnterGame" ||
            state.loader_job === "ExitGame") &&
        (!Number.isSafeInteger(state.loader_cycle_id) || state.loader_cycle_id > menuMusic.completedCycleId)
    );
}

function menuMusicPausePlayback() {
    menuMusicCancelFrame();
    menuMusic.crossfade = null;
    if (!menuMusic.decks) return;
    menuMusic.decks.forEach(function (deck) {
        deck.pause();
    });
    menuMusicSetVolumes(menuMusicMixes());
    menuMusicSyncMediaPlayback();
}

function menuMusicPauseForPage() {
    menuMusicCancelSpectrumFrame();
    menuMusicPausePlayback();
}

function menuMusicReset() {
    menuMusicPausePlayback();
    menuMusic.active = 0;
    if (menuMusic.decks) {
        menuMusic.decks.forEach(function (deck) {
            try {
                deck.currentTime = 0;
            } catch {}
        });
        menuMusicSetVolumes(menuMusicMixes());
    }
}

function menuMusicSetTrack(track: MenuMusicTrack) {
    if (menuMusic.track === track) return;
    const url = menuMusicAssetUrl(track);
    if (!url) return;
    menuMusic.track = track;
    menuMusicPausePlayback();
    menuMusic.active = 0;
    menuMusic.playBlocked = false;
    menuMusic.fetchRequested = false;
    if (!menuMusic.decks) return;
    const mobile = menuMusicIsMobile();
    menuMusic.decks.forEach(function (deck, index) {
        deck.loop = mobile && index === 0;
        try {
            deck.currentTime = 0;
        } catch {}
        deck.src = url;
    });
    menuMusicSetVolumes(menuMusicMixes());
}

function menuMusicFinishLoaderCycle(cycleId: number) {
    const currentState = menuMusic.state;
    if (
        !Number.isSafeInteger(cycleId) ||
        cycleId <= menuMusic.completedCycleId ||
        !currentState ||
        currentState.loader_cycle_id !== cycleId ||
        (currentState.loader_job !== "Boot" &&
            currentState.loader_job !== "EnterGame" &&
            currentState.loader_job !== "ExitGame")
    )
        return false;
    menuMusic.completedCycleId = cycleId;
    menuMusicReset();
    syncMenuMusic(currentState, false);
    return true;
}

function menuMusicResetOnMenuReturn(previousState: MenuState | null, nextState: MenuState) {
    if (!previousState || nextState.phase !== "MainMenu") return false;
    const returnedFromGame = previousState.phase !== "MainMenu";
    return (
        returnedFromGame &&
        nextState.loader_job !== "EnterGame" &&
        nextState.loader_job !== "ExitGame"
    );
}

function menuMusicMixes() {
    if (!menuMusic.crossfade) return menuMusic.active === 0 ? [1, 0] : [0, 1];
    const progress = menuMusic.crossfade.progress;
    const mixes = [0, 0];
    mixes[menuMusic.crossfade.outgoing] = 1 - progress;
    mixes[menuMusic.crossfade.incoming] = progress;
    return mixes;
}

function menuMusicFinishCrossfade() {
    if (!menuMusic.crossfade) return;
    menuMusicCancelFrame();
    const outgoing = menuMusic.crossfade.outgoing;
    menuMusic.active = menuMusic.crossfade.incoming;
    menuMusic.crossfade = null;
    menuMusic.decks![outgoing].pause();
    try {
        menuMusic.decks![outgoing].currentTime = 0;
    } catch {}
    menuMusicSetVolumes(menuMusicMixes());
}

function menuMusicScheduleCrossfade() {
    if (!menuMusic.crossfade || menuMusic.frame) return;
    menuMusic.frame = window.requestAnimationFrame(function (timestamp) {
        menuMusic.frame = 0;
        if (!menuMusic.crossfade) return;
        if (menuMusic.crossfade.startedAt == null) menuMusic.crossfade.startedAt = timestamp;
        menuMusic.crossfade.progress = Math.min(
            1,
            Math.max(0, (timestamp - menuMusic.crossfade.startedAt) / 3000),
        );
        menuMusicSetVolumes(menuMusicMixes());
        if (menuMusic.crossfade.progress >= 1) menuMusicFinishCrossfade();
        else menuMusicScheduleCrossfade();
    });
}

function menuMusicSyncMediaPlayback() {
    const session = window.navigator?.mediaSession;
    if (session) {
        session.playbackState = menuMusic.decks?.some((deck) => !deck.paused && !deck.ended)
            ? "playing"
            : "paused";
    }
}

function menuMusicInstallMediaControls() {
    const session = window.navigator?.mediaSession;
    if (!session?.setActionHandler) return;
    const actions: [MediaSessionAction, () => void][] = [
        ["play", () => {
            if (!menuMusicInForeground()) return;
            menuMusic.pausedByUser = false;
            syncMenuMusic(menuMusic.state, true);
        }],
        ["pause", () => {
            menuMusic.pausedByUser = true;
            menuMusicPausePlayback();
        }],
        ["stop", () => {
            menuMusic.pausedByUser = true;
            menuMusicReset();
        }],
    ];
    for (const [action, handler] of actions) {
        try {
            session.setActionHandler(action, handler);
        } catch {
            // Browsers can support Media Session without exposing every action.
        }
    }
}

function menuMusicSetMediaMetadata() {
    const mediaSession = window.navigator && window.navigator.mediaSession;
    if (menuMusic.mediaMetadataSet || !mediaSession || typeof window.MediaMetadata !== "function") return;
    const artworkMeta = document.querySelector<HTMLMetaElement>('meta[name="sow-media-artwork"]');
    if (!artworkMeta || !artworkMeta.content) return;
    try {
        const artworkSrc = new window.URL(artworkMeta.content, document.baseURI).href;
        const metadata: MediaMetadataInit = { title: "Shadows of War" };
        if (/^(?:https?|data|blob):/i.test(artworkSrc)) {
            metadata.artwork = [
                {
                    src: artworkSrc,
                    sizes: "192x192",
                    type: "image/png",
                },
            ];
        }
        mediaSession.metadata = new window.MediaMetadata(metadata);
        menuMusic.mediaMetadataSet = true;
    } catch (error) {
        console.warn("[SOW MUSIC] could not set player metadata:", error);
    }
}

function menuMusicPlayDeck(index: number, fallbackDeck?: number) {
    const deck = menuMusic.decks && menuMusic.decks[index];
    if (!deck || menuMusic.playBlocked || !menuMusicCanPlay()) return false;
    if (!menuMusic.fetchRequested) menuMusicBeginLoading();
    if (!deck.paused) return true;
    const context = menuMusic.audioContext;
    if (context && context.state !== "running") void context.resume().catch(() => {});
    const crossfade = menuMusic.crossfade;
    void deck.play().catch(function (error: unknown) {
        if (!deck.paused) return;
        const wasCrossfade = crossfade === menuMusic.crossfade && crossfade?.incoming === index;
        if (wasCrossfade) {
            menuMusicCancelFrame();
            menuMusic.crossfade = null;
            if (menuMusic.decks) {
                menuMusic.decks[menuMusic.active].loop = true;
            }
            menuMusicSetVolumes(menuMusicMixes());
            return;
        }
        const name = error && typeof error === "object" && "name" in error ? error.name : undefined;
        if (name === "AbortError" || !menuMusicCanPlay()) return;
        if (name === "NotAllowedError" && fallbackDeck != null && menuMusic.decks?.[fallbackDeck]) {
            menuMusic.active = fallbackDeck;
            const prev = menuMusic.decks[fallbackDeck];
            prev.loop = true;
            try {
                prev.currentTime = 0;
            } catch {}
            menuMusicSetVolumes(menuMusicMixes());
            void prev.play().catch(function () {
                menuMusic.playBlocked = true;
            });
            return;
        }
        if (name === "NotAllowedError") menuMusic.playBlocked = true;
        else console.error("[SOW MUSIC] Opus playback failed:", error);
    });
    return true;
}

function menuMusicBeginCrossfade() {
    if (!menuMusic.decks || menuMusic.crossfade || menuMusic.playBlocked || !menuMusicCanPlay()) return;
    if (menuMusicIsMobile() || menuMusic.decks[menuMusic.active].loop) return;
    const incoming = 1 - menuMusic.active;
    const incomingDeck = menuMusic.decks[incoming];
    if (incomingDeck.readyState < 2) {
        incomingDeck.preload = "auto";
        try {
            incomingDeck.load();
        } catch {}
        return;
    }
    try {
        incomingDeck.currentTime = 0;
    } catch {}
    menuMusic.crossfade = {
        outgoing: menuMusic.active,
        incoming: incoming,
        progress: 0,
        startedAt: null,
    };
    menuMusicSetVolumes(menuMusicMixes());
    if (!menuMusicPlayDeck(incoming)) menuMusic.crossfade = null;
}

function menuMusicCreatePlayer() {
    try {
        const url = menuMusicAssetUrl(menuMusic.track);
        if (!url) return false;
        const mobile = menuMusicIsMobile();
        menuMusic.decks = [new window.Audio(), new window.Audio()];
        menuMusic.decks!.forEach(function (deck, index) {
            deck.preload = "none";
            deck.loop = mobile && index === 0;
            deck.volume = 0;
            deck.addEventListener("error", function () {
                console.error("[SOW MUSIC] Opus theme failed to load:", deck.error || "media error");
            });
            deck.addEventListener("play", function () {
                if (!menuMusicCanPlay()) deck.pause();
            });
            deck.addEventListener("playing", function () {
                if (!menuMusicCanPlay()) {
                    deck.pause();
                    return;
                }
                if (deck.paused) return;
                menuMusic.playBlocked = false;
                menuMusicSetMediaMetadata();
                menuMusicSyncMediaPlayback();
                if (!menuMusicIsMobile() && index === menuMusic.active) {
                    const standby = menuMusic.decks?.[1 - index];
                    if (standby && standby.readyState === 0) {
                        standby.preload = "auto";
                        try {
                            standby.load();
                        } catch {}
                    }
                }
                if (menuMusic.crossfade?.incoming === index) menuMusicScheduleCrossfade();
            });
            deck.addEventListener("pause", menuMusicSyncMediaPlayback);
            deck.addEventListener("timeupdate", function () {
                if (
                    index !== menuMusic.active ||
                    deck.paused ||
                    deck.ended ||
                    deck.loop ||
                    menuMusicIsMobile()
                )
                    return;
                if (
                    Number.isFinite(deck.duration) &&
                    deck.duration > 3.1 &&
                    deck.currentTime >= deck.duration - 3
                ) {
                    menuMusicBeginCrossfade();
                }
            });
            deck.addEventListener("ended", function () {
                menuMusicSyncMediaPlayback();
                if (index !== menuMusic.active || !deck.ended || !menuMusicCanPlay()) return;
                if (menuMusic.crossfade && menuMusic.crossfade.outgoing === index) {
                    const inc = menuMusic.decks?.[menuMusic.crossfade.incoming];
                    if (inc && !inc.paused && !inc.ended && inc.readyState >= 2) {
                        menuMusicFinishCrossfade();
                        return;
                    }
                    menuMusicCancelFrame();
                    menuMusic.crossfade = null;
                    menuMusic.active = index;
                    try {
                        deck.currentTime = 0;
                    } catch {}
                    menuMusicSetVolumes(menuMusicMixes());
                    menuMusicPlayDeck(index);
                    return;
                }
                console.warn("[SOW MUSIC] loop crossfade missed the track end; restarting at the opening.");
                const alt = 1 - index;
                const altDeck = menuMusic.decks?.[alt];
                if (altDeck && !menuMusicIsMobile() && altDeck.readyState >= 2) {
                    menuMusic.active = alt;
                    try {
                        altDeck.currentTime = 0;
                    } catch {}
                    menuMusicSetVolumes(menuMusicMixes());
                    menuMusicPlayDeck(alt, index);
                } else {
                    menuMusic.active = index;
                    try {
                        deck.currentTime = 0;
                    } catch {}
                    menuMusicSetVolumes(menuMusicMixes());
                    menuMusicPlayDeck(index);
                }
            });
            deck.src = url;
        });
        return true;
    } catch (error) {
        console.error("[SOW MUSIC] could not create the WebView audio player:", error);
        return false;
    }
}

function syncMenuMusic(nextState: MenuState | null, userGesture: boolean, volumeOverride?: number) {
    if (!nextState) return;
    const previousState = menuMusic.state;
    menuMusic.state = nextState;
    const reportedVolume = nextState.settings && Number(nextState.settings.music_volume);
    if (volumeOverride != null && Number.isFinite(Number(volumeOverride))) {
        menuMusic.pendingVolume = Math.max(0, Math.min(1, Number(volumeOverride)));
    } else if (
        menuMusic.pendingVolume != null &&
        Number.isFinite(reportedVolume) &&
        Math.abs(reportedVolume - menuMusic.pendingVolume) < 0.001
    ) {
        menuMusic.pendingVolume = null;
    }
    if (userGesture) {
        menuMusic.activated = true;
        menuMusic.playBlocked = false;
    }
    if (nextState.phase === "Playing" || nextState.loader_job === "EnterGame") {
        audioEngine.primeBattleAudio();
    }
    if (menuMusicLoaderActive(nextState)) {
        menuMusicPausePlayback();
        return;
    }
    if (menuMusicResetOnMenuReturn(previousState, nextState)) menuMusicReset();
    const introDraftActive = Boolean(
        document.getElementById("sow-story-root")?.classList.contains("has-hero-draft"),
    );
    menuMusicSetTrack(nextState.phase === "Playing" || introDraftActive ? "gameplay" : "menu");
    if (!menuMusicCanPlay()) {
        menuMusicPausePlayback();
        return;
    }
    if (!menuMusic.decks && !menuMusicCreatePlayer()) return;
    menuMusicSetVolumes(menuMusicMixes());
    const nextDeck = menuMusic.crossfade?.incoming ?? menuMusic.active;
    menuMusicPlayDeck(nextDeck);
}

// Music is optional during the initial loader; start its request when that
// loader closes so it cannot compete with the tutorial's map and scripts.
function menuMusicBeginLoading() {
    if (menuMusic.fetchRequested || !menuMusic.decks) return;
    if (menuMusicMuted() || menuMusicVolume() <= 0) return;
    menuMusic.fetchRequested = true;
    try {
        menuMusic.decks[menuMusic.active].load();
    } catch {}
}

function menuMusicStartAtLoaderEnd() {
    menuMusicBeginLoading();
    menuMusic.activated = true;
    if (menuMusic.state && Number.isSafeInteger(menuMusic.state.loader_cycle_id)) {
        menuMusic.completedCycleId = Math.max(menuMusic.completedCycleId, menuMusic.state.loader_cycle_id);
    }
    if (menuMusic.state) syncMenuMusic(menuMusic.state, false);
}

function menuMusicUnlockFromClick(event: MouseEvent) {
    if (
        !event ||
        !event.isTrusted ||
        !(event.target instanceof Node) ||
        typeof root.contains !== "function" ||
        root.contains(event.target) ||
        !menuMusic.state ||
        !menuMusicCanPlay()
    )
        return;
    const deckIndex = menuMusic.crossfade?.incoming ?? menuMusic.active;
    const deck = menuMusic.decks && menuMusic.decks[deckIndex];
    if (!menuMusic.playBlocked && (!deck || !deck.paused)) return;
    syncMenuMusic(menuMusic.state, true);
}

menuMusicCreatePlayer();
menuMusicInstallMediaControls();
window.addEventListener("sow:loader-ready", menuMusicStartAtLoaderEnd, { once: true });
document.addEventListener("click", menuMusicUnlockFromClick, true);

export function totalXpForLevel(level: number): number {
    let total = 0;
    for (let l = 1; l < level; l++) total += xpForLevel(l);
    return total;
}

// Rewards hold the displayed level until its own presentation finishes. Keep a full
// bar for that level instead of wrapping the new XP underneath the previous level.
function headerXp(xp: number, level: number) {
    const safeLevel = Math.max(1, level);
    const required = xpForLevel(safeLevel);
    const current = Math.min(required, Math.max(0, Math.floor(xp) - totalXpForLevel(safeLevel)));
    const pct = required > 0 ? Math.min(100, Math.max(0, (current / required) * 100)) : 0;
    return { current, required, pct };
}

// Nameplate (avatar, editable name, level and XP bar) on the start side; balances and settings on the end side.
function renderTopbar() {
    const name = menuUi.state!.player_name || SOW_t("menu.anonymous");
    const xp = Math.max(0, Number(menuUi.state!.xp) || 0);
    const level = Math.max(1, Number(menuUi.state!.level) || levelFromXp(xp));
    const levelXp = headerXp(xp, level);
    const shop = portalOffersStore();
    const balances = (["crowns", "gems"] as const)
        .map(function (kind) {
            const amount = Math.max(0, Math.round(Number(menuUi.state![kind]) || 0));
            const label = SOW_t(kind === "crowns" ? "store.crowns" : "store.gems") + ": " + amount;
            const tag = shop ? "button" : "span";
            return (
                "<" +
                tag +
                " class='sow-menu__currency sow-menu__" +
                kind +
                (shop ? " sow-control-crest' type='button' data-command='main_nav' data-nav-screen='store'" : "'") +
                (window.SOW_PORTAL === "jest" && kind === "gems" ? " data-store-tab='gems'" : "") +
                " data-sow-tooltip='" +
                esc(String(amount)) +
                "' data-sow-tooltip-title='" +
                esc(SOW_t(kind === "crowns" ? "store.crowns" : "store.gems")) +
                "' data-sow-tooltip-tone='" +
                (kind === "crowns" ? "gold" : "gem") +
                "' aria-label='" +
                esc(label) +
                "'><img class='sow-menu__currency-icon' src='" +
                esc(currencyAsset(kind === "crowns" ? "crown" : "gem")) +
                "' alt='' aria-hidden='true'><strong data-progression-" +
                kind +
                "-value>" +
                esc(formatCompactNumber(amount)) +
                "</strong></" +
                tag +
                ">"
            );
        })
        .join("");
    return (
        "<header class='sow-menu__topbar' data-progression>" +
        "<div class='sow-menu__nameplate'>" +
        "<span class='sow-menu__portrait'><button class='sow-menu__avatar sow-control-crest' type='button' data-command='open_leader_picker' aria-label='" +
        esc(SOW_t("menu.select_leader")) +
        "' style=\"" +
        avatarBackgroundCss(avatarImage()) +
        "\"></button>" +
        "<button class='sow-menu__level sow-control-crest' type='button' data-command='open_profile' aria-label='" +
        esc(SOW_t("profile.level", { level })) +
        "'><strong data-progression-level-value>" +
        esc(level) +
        "</strong></button></span>" +
        "<label class='sow-menu__name'><input data-role='display-name' name='display_name' enterkeyhint='done' value=\"" +
        esc(name) +
        "\" maxlength='16' aria-label='" +
        esc(SOW_t("menu.display_name")) +
        "'></label>" +
        "<button class='sow-menu__progress sow-control-crest' type='button' data-command='open_profile' aria-label='" +
        esc(SOW_t("menu.open_profile")) +
        "' aria-describedby='sow-menu-account-xp'><span class='sow-menu__xp-track' role='progressbar' aria-label='" +
        esc(SOW_t("menu.xp")) +
        "' aria-valuemin='0' aria-valuemax='" +
        levelXp.required +
        "' aria-valuenow='" +
        levelXp.current +
        "'><i data-progression-xp-fill style='--sow-xp-ratio:" +
        (levelXp.pct / 100).toFixed(4) +
        "' data-xp-empty='" +
        (levelXp.pct <= 0 ? "true" : "false") +
        "'></i></span><span class='sow-menu__xp-value' id='sow-menu-account-xp'><b data-progression-xp-value>" +
        esc(levelXp.current + "/" + levelXp.required) +
        "</b><small>" +
        esc(SOW_t("menu.xp")) +
        "</small></span></button></div>" +
        "<div class='sow-menu__top-actions'>" +
        "<div class='sow-menu__treasury'>" +
        balances +
        "</div>" +
        "<button class='sow-menu__topbar-settings sow-control-crest' type='button' data-command='toggle_settings' aria-label='" +
        esc(SOW_t("menu.settings")) +
        "'>" +
        menuIcon("options") +
        "</button></div></header>"
    );
}

function syncDisconnectNotice(nextState: MenuState) {
    if (nextState.connected) {
        if (disconnectNoticeTimer !== null) window.clearTimeout(disconnectNoticeTimer);
        disconnectNoticeTimer = null;
        disconnectNoticeDismissed = false;
        disconnectNoticeVisible = false;
        return;
    }
    if (nextState.phase !== "MainMenu") {
        if (disconnectNoticeTimer !== null) window.clearTimeout(disconnectNoticeTimer);
        disconnectNoticeTimer = null;
        disconnectNoticeVisible = false;
        return;
    }
    if (disconnectNoticeDismissed || disconnectNoticeVisible || disconnectNoticeTimer !== null) return;
    disconnectNoticeTimer = window.setTimeout(function () {
        disconnectNoticeTimer = null;
        if (
            !menuUi.state ||
            menuUi.state.phase !== "MainMenu" ||
            menuUi.state.connected ||
            disconnectNoticeDismissed
        )
            return;
        disconnectNoticeVisible = true;
        syncOverlaysOnly();
    }, 30_000);
}

function renderSystemNotice() {
    if (!menuUi.state || menuUi.state.phase !== "MainMenu") return "";
    if (!disconnectNoticeVisible || menuUi.state.connected) return "";
    const title = SOW_t("menu.connection_lost");
    const description = SOW_t("menu.connection_lost_body");
    const primaryLabel = SOW_t("menu.retry_connection");
    const offlineAction =
        "<button class='sow-menu__secondary sow-menu__system-secondary' type='button' data-command='system_notice_continue_offline'>" +
        esc(SOW_t("menu.continue_offline")) +
        "</button>";
    return (
        "<div class='sow-menu__overlay sow-menu__system-overlay' data-menu-overlay='system-notice'>" +
        "<section class='sow-menu__modal sow-menu__system-modal' role='alertdialog' aria-modal='true' aria-labelledby='sow-system-notice-title' aria-describedby='sow-system-notice-copy' tabindex='-1'>" +
        "<h2 id='sow-system-notice-title'>" +
        esc(title) +
        "</h2>" +
        "<p id='sow-system-notice-copy'>" +
        esc(description) +
        "</p>" +
        "<div class='sow-menu__system-actions'>" +
        "<button class='sow-menu__primary sow-menu__system-primary' type='button' data-command='system_notice_refresh'" +
        ">" +
        esc(primaryLabel) +
        "</button>" +
        offlineAction +
        "</div>" +
        "</section>" +
        "</div>"
    );
}

function dismissDisconnectNotice() {
    disconnectNoticeDismissed = true;
    disconnectNoticeVisible = false;
    syncOverlaysOnly();
}

function handleSystemNoticeCommand(command: string | undefined) {
    if (command === "system_notice_refresh") {
        window.location.reload();
        return true;
    }
    if (command === "system_notice_continue_offline") {
        dismissDisconnectNotice();
        return true;
    }
    return false;
}

export function renderSettingsPrivacySection(privacyLinkMarkup: string) {
    let deleteControl = "";
    if (selfCreds()) {
        deleteControl = deleteBusy
            ? "<p class='sow-menu__settings-delete-status' role='status'>" +
              esc(SOW_t("profile.deleting_account")) +
              "</p>"
            : menuUi.deleteArmed
              ? "<section class='sow-menu__settings-confirm' role='alertdialog' aria-label='" +
                esc(SOW_t("profile.delete_account")) +
                "'><p>" +
                esc(SOW_t("profile.permanent_delete")) +
                "</p><div class='sow-menu__settings-confirm-actions'><button class='sow-menu__secondary' type='button' data-command='cancel_delete'>" +
                esc(SOW_t("lobbies.cancel")) +
                "</button><button class='sow-menu__danger' type='button' data-command='confirm_delete'>" +
                esc(SOW_t("profile.delete_confirm")) +
                "</button></div></section>"
              : "<button class='sow-menu__danger sow-menu__settings-delete' type='button' data-command='request_delete'>" +
                esc(SOW_t("profile.delete_account")) +
                "</button>";
    }
    const error = deleteError
        ? "<p class='sow-menu__settings-delete-error' role='alert'>" + esc(deleteError) + "</p>"
        : "";
    const privacyLink = privacyLinkMarkup
        ? "<nav class='sow-menu__settings-links sow-menu__settings-privacy-links' aria-label='" +
          esc(SOW_t("menu.privacy")) +
          "'>" +
          privacyLinkMarkup +
          "</nav>"
        : "";
    if (!deleteControl && !error && !privacyLink) return "";
    return (
        "<div class='sow-menu__settings-privacy-row" +
        (menuUi.deleteArmed ? " is-armed" : "") +
        "'>" +
        privacyLink +
        deleteControl +
        error +
        "</div>"
    );
}

function renderScreenPanel(screen: string) {
    if (screen === "home") return renderHome();
    if (screen === "campaign") return renderCampaign();
    if (screen === "browser") return renderBrowser();
    if (screen === "create") return renderCreate();
    if (screen === "queue") return renderQueue();
    if (screen === "profile") return renderProfile();
    if (screen === "heroes") return renderHeroes();
    if (screen === "store") return renderStore();
    return "";
}

function screenNav(screen: string) {
    return screen === "store"
        ? "store"
        : screen === "heroes"
          ? "heroes"
          : screen === "profile"
            ? "profile"
            : "battle";
}

function screenBackdropClass(screen: string) {
    return (
        "sow-menu__backdrop" +
        (screen === "store" ? " sow-store__backdrop" : screen === "heroes" ? " sow-heroes__backdrop" : "")
    );
}

function renderFrame(screen: string) {
    return (
        "<div class='" +
        screenBackdropClass(screen) +
        "' data-menu-backdrop></div>" +
        "<div class='sow-menu__shell'>" +
        renderTopbar() +
        "<div class='sow-menu__screen-stage' data-screen-stage>" +
        renderScreenPanel(screen) +
        "</div>" +
        "<div class='sow-menu__nav-dock'>" +
        renderMainNav(screenNav(screen)) +
        renderMenuAttribution() +
        "</div>" +
        "</div>" +
        renderPasswordModal() +
        renderProfileDetail()
    );
}

function panelFromMarkup(markup: string): HTMLElement | null {
    const template = document.createElement("template");
    template.innerHTML = String(markup || "").trim();
    const panel = template.content.firstElementChild;
    return panel instanceof HTMLElement ? panel : null;
}

function settingsRenderKey(): string {
    return surfaceSettingsRenderKey(deleteBusy, deleteError);
}

function removeOverlay(current: HTMLElement, key: string) {
    current.remove();
    if (key === "settings") lastSettingsKey = "";
    if (key === "system-notice") {
        const restoreFocus = systemNoticeReturnFocus;
        systemNoticeReturnFocus = null;
        if (restoreFocus && restoreFocus.isConnected && !root.hidden) restoreFocus.focus({ preventScroll: true });
        return;
    }
    let restoreFocus = overlayReturnFocus.get(current);
    if (restoreFocus?.closest("[data-menu-overlay].is-closing")) restoreFocus = undefined;
    if (!restoreFocus?.isConnected && key === "purchase" && current.classList.contains("is-skin-purchase")) {
        const skinId = current.querySelector<HTMLElement>("[data-command='equip_skin']")?.dataset.skinId;
        if (skinId) {
            restoreFocus =
                Array.from(
                    root.querySelectorAll<HTMLElement>(
                        "[data-menu-overlay='skin-picker']:not(.is-closing) [data-command='equip_skin'], " +
                            "[data-screen-panel='store'] [data-command='equip_skin']",
                    ),
                ).find((button) => button.dataset.skinId === skinId) || undefined;
        }
    }
    overlayReturnFocus.delete(current);
    if (key === "save-progress" && (menuUi.settingsOpen || menuUi.authModalOpen)) return;
    if (restoreFocus && restoreFocus.isConnected && !root.hidden) restoreFocus.focus({ preventScroll: true });
}

const PANEL_RUNTIME_CLASSES = [
    "is-active",
    "is-in-catalog",
    "sow-screen-panel--entering",
    "sow-screen-panel--leaving",
] as const;
const OVERLAY_RUNTIME_CLASSES = [
    "is-equipping",
    "is-entering",
    "is-dropdown-open",
    "is-opening",
    "is-closing",
] as const;

let rankedPopoverCloseTimer: number | null = null;

function cancelRankedPopoverClose(popover: HTMLElement | null | undefined) {
    if (rankedPopoverCloseTimer !== null) {
        window.clearTimeout(rankedPopoverCloseTimer);
        rankedPopoverCloseTimer = null;
    }
    if (popover) popover.classList.remove("is-closing");
}

function closeRankedPopover(popover: HTMLElement | null | undefined) {
    if (!popover) return;
    cancelRankedPopoverClose(popover);
    if (reducedRewardMotion() || (typeof document !== "undefined" && document.hidden)) {
        popover.hidden = true;
        return;
    }
    popover.hidden = false;
    popover.classList.add("is-closing");
    const finish = () => {
        if (rankedPopoverCloseTimer !== null) {
            window.clearTimeout(rankedPopoverCloseTimer);
            rankedPopoverCloseTimer = null;
        }
        if (!popover.classList.contains("is-closing")) return;
        popover.classList.remove("is-closing");
        popover.hidden = true;
    };
    popover.addEventListener(
        "animationend",
        (ev) => {
            if (ev.target === popover && ev.animationName === "sow-ranked-popover-out") finish();
        },
        { once: true },
    );
    rankedPopoverCloseTimer = window.setTimeout(finish, 140);
}

function syncOverlay(key: string, markup: string) {
    const selector = "[data-menu-overlay='" + key + "']";
    const current = root.querySelector<HTMLElement>(selector);
    if (!markup) {
        if (current) {
            if (key === "system-notice") removeOverlay(current, key);
            else closeLayer(current, () => current.isConnected && removeOverlay(current, key));
        }
        return;
    }
    const next = panelFromMarkup(markup);
    if (!next) return;
    if (key !== "system-notice") next.classList.add("sow-layer");
    if (!current) {
        if (key === "settings") {
            lastSettingsKey = settingsRenderKey();
        }
        if (key === "system-notice") {
            systemNoticeReturnFocus =
                document.activeElement instanceof HTMLElement ? document.activeElement : null;
            root.appendChild(next);
            const primary = next.querySelector<HTMLButtonElement>("button");
            if (primary) primary.focus({ preventScroll: true });
        } else {
            if (
                document.activeElement instanceof HTMLElement &&
                !document.activeElement.closest("[data-menu-overlay].is-closing")
            ) {
                overlayReturnFocus.set(next, document.activeElement);
            }
            root.appendChild(next);
            openLayer(next);
        }
        return;
    }
    // Reopened on its way out: play the entrance again.
    if (current.classList.contains("is-closing")) openLayer(current);
    if (key === "settings") {
        const newKey = settingsRenderKey();
        if (newKey === lastSettingsKey) return;
        lastSettingsKey = newKey;
    }
    patchElement(current, next, {
        preserveRootClasses: OVERLAY_RUNTIME_CLASSES,
        preserveElementClasses: OVERLAY_RUNTIME_CLASSES,
    });
    if (key === "system-notice") {
        const primary = current.querySelector<HTMLButtonElement>("button");
        if (primary) primary.focus({ preventScroll: true });
    }
}

function syncAllOverlays() {
    syncOverlay("password", renderPasswordModal());
    syncOverlay("settings", menuUi.settingsOpen ? renderSettings() : "");
    syncOverlay("auth", menuUi.authModalOpen ? renderAuthModal() : "");
    syncOverlay("profile-detail", menuUi.profileOpen ? renderProfileDetail() : "");
    syncOverlay(
        "skin-picker",
        typeof renderSkinPickerModal === "function" ? renderSkinPickerModal() : "",
    );
    syncOverlay("skin-preview", renderSkinPreviewModal());
    if (menuUi.skinPreviewId) {
        // Buying swaps the prices for EQUIP, which can move the panel's window.
        if (skinPreviewDrawn) sendSkinPreview();
        syncBladeCanvasVisibility();
    }
    syncOverlay(
        "hero-info",
        typeof renderHeroInfoModal === "function" ? renderHeroInfoModal() : "",
    );
    syncOverlay(
        "purchase",
        typeof renderPurchaseModal === "function" ? renderPurchaseModal() : "",
    );
    syncOverlay("missions", menuUi.missionsModalOpen ? renderMissionsModal() : "");
    syncOverlay("create-map", menuUi.createMapPickerOpen ? renderCreateMapPanel() : "");
    syncOverlay("save-progress", saveProgress.render());
    syncOverlay("system-notice", renderSystemNotice());
}

function syncOverlaysOnly() {
    if (!menuUi.state) return;
    if (!root.querySelector("[data-screen-stage]")) {
        render();
        return;
    }
    syncAllOverlays();
    updateDynamic();
    syncDropdowns();
}

function updateTopbar(): void {
    const topbar = root.querySelector(".sow-menu__topbar");
    if (!topbar || !menuUi.state) return;
    const nameInput = topbar.querySelector<HTMLInputElement>("[data-role='display-name']");
    const name = menuUi.state.player_name || SOW_t("menu.anonymous");
    if (nameInput && document.activeElement !== nameInput) nameInput.value = name;
    const avatar = topbar.querySelector<HTMLElement>(".sow-menu__avatar");
    const avatarUrl = avatarImage();
    if (avatar && avatar.dataset.avatarUrl !== avatarUrl) {
        setAvatarBackground(avatar, avatarUrl);
        avatar.dataset.avatarUrl = avatarUrl;
    }
}

let pendingBackdrop: { desktop: string; mobile: string; url: string } | null = null;
let backdropCrossfadeTimer: number | null = null;
const transientClassHandles = new WeakMap<HTMLElement, { raf?: number; timer?: number }>();

function clearTransientClass(el: HTMLElement, className: string) {
    const prev = transientClassHandles.get(el);
    if (prev) {
        if (prev.raf !== undefined && typeof window.cancelAnimationFrame === "function") {
            window.cancelAnimationFrame(prev.raf);
        }
        if (prev.timer !== undefined) window.clearTimeout(prev.timer);
        transientClassHandles.delete(el);
    }
    el.classList.remove(className);
}

function restartTransientClass(el: HTMLElement, className: string, durationMs: number) {
    clearTransientClass(el, className);
    const handle: { raf?: number; timer?: number } = {};
    transientClassHandles.set(el, handle);
    const arm = () => {
        handle.raf = undefined;
        if (!el.isConnected) {
            transientClassHandles.delete(el);
            return;
        }
        el.classList.add(className);
        handle.timer = window.setTimeout(() => {
            transientClassHandles.delete(el);
            el.classList.remove(className);
        }, durationMs);
    };
    if (typeof window.requestAnimationFrame === "function") {
        handle.raf = window.requestAnimationFrame(arm);
    } else {
        arm();
    }
}

function applyBackdropVars(desktopVal: string, mobileVal: string) {
    if (root.style.getPropertyValue("--sow-hero-desktop") !== desktopVal) {
        root.style.setProperty("--sow-hero-desktop", desktopVal);
    }
    if (root.style.getPropertyValue("--sow-hero-mobile") !== mobileVal) {
        root.style.setProperty("--sow-hero-mobile", mobileVal);
    }
}

function updateHeroBackdrop(screen: string): void {
    if (menuUi.state?.loader_job === "EnterGame" || menuUi.state?.loader_job === "ExitGame") {
        pendingBackdrop = null;
        return;
    }
    let desktop: string;
    let mobile: string;
    if (screen === "profile") {
        const own = Boolean(menuUi.state && menuUi.state.account_id === menuUi.profileAccountId);
        const showcaseId = profileDisplayLeaderId(menuUi.profileData, own);
        if (showcaseId) {
            desktop = profileHeroImage(showcaseId);
            mobile = profileHeroPortraitImage(showcaseId);
        } else {
            ({ desktop, mobile } = selectedHeroBackdrop());
        }
    } else if (screen === "campaign") {
        const { band, column } = campaignBackdropArt();
        desktop = column;
        mobile = band;
    } else {
        ({ desktop, mobile } = selectedHeroBackdrop());
    }
    if (root.style.getPropertyValue("--sow-hero")) root.style.removeProperty("--sow-hero");
    const nextDesktopVal = 'url("' + desktop + '")';
    const nextMobileVal = 'url("' + mobile + '")';
    const prevDesktopVal = root.style.getPropertyValue("--sow-hero-desktop");
    const prevMobileVal = root.style.getPropertyValue("--sow-hero-mobile");
    if (prevDesktopVal === nextDesktopVal && prevMobileVal === nextMobileVal) {
        pendingBackdrop = null;
        return;
    }

    const backdrop = root.querySelector<HTMLElement>("[data-menu-backdrop]");
    const reducedMotion = reducedRewardMotion() || (typeof document !== "undefined" && document.hidden);
    if (!backdrop || (!prevDesktopVal && !prevMobileVal) || reducedMotion) {
        pendingBackdrop = null;
        applyBackdropVars(nextDesktopVal, nextMobileVal);
        return;
    }

    const useMobileArt =
        typeof window.matchMedia === "function" &&
        (window.matchMedia("(orientation: portrait)").matches ||
            (screen === "campaign" && window.matchMedia("(max-width: 900px)").matches));
    const activeUrl = useMobileArt ? mobile : desktop;
    if (pendingBackdrop?.desktop === desktop && pendingBackdrop.mobile === mobile && pendingBackdrop.url === activeUrl) return;
    const request = { desktop, mobile, url: activeUrl };
    pendingBackdrop = request;

    predecodeImageUrl(activeUrl, 90).then(function () {
        if (pendingBackdrop !== request) return;
        pendingBackdrop = null;
        if (!root.isConnected) return;
        const currentBackdrop = root.querySelector<HTMLElement>("[data-menu-backdrop]");
        if (!currentBackdrop) {
            applyBackdropVars(nextDesktopVal, nextMobileVal);
            return;
        }
        const canCrossfade = !isLowEndGpuTier() && !reducedRewardMotion() && !document.hidden;
        if (canCrossfade) {
            const computed = typeof window.getComputedStyle === "function" ? window.getComputedStyle(currentBackdrop) : null;
            if (computed && computed.backgroundImage && computed.backgroundImage !== "none") {
                const existingPrev = currentBackdrop.querySelector(".sow-menu__backdrop-prev");
                if (existingPrev) existingPrev.remove();
                if (backdropCrossfadeTimer !== null) window.clearTimeout(backdropCrossfadeTimer);
                const prevLayer = document.createElement("div");
                prevLayer.className = "sow-menu__backdrop-prev";
                prevLayer.setAttribute("aria-hidden", "true");
                prevLayer.style.backgroundImage = computed.backgroundImage;
                prevLayer.style.backgroundPosition = computed.backgroundPosition;
                prevLayer.style.backgroundSize = computed.backgroundSize;
                prevLayer.style.backgroundRepeat = computed.backgroundRepeat;
                currentBackdrop.appendChild(prevLayer);
                const cleanPrev = () => {
                    if (backdropCrossfadeTimer !== null) {
                        window.clearTimeout(backdropCrossfadeTimer);
                        backdropCrossfadeTimer = null;
                    }
                    if (prevLayer.isConnected) prevLayer.remove();
                };
                prevLayer.addEventListener("animationend", cleanPrev, { once: true });
                backdropCrossfadeTimer = window.setTimeout(cleanPrev, 360);
            }
        }
        applyBackdropVars(nextDesktopVal, nextMobileVal);
    });
}

window.matchMedia?.("(orientation: portrait)").addEventListener("change", () => {
    if (menuUi.state?.phase === "MainMenu") updateHeroBackdrop(currentScreen());
});

function updateFrameChrome(screen: string, animateBackdrop = false) {
    const backdrop = root.querySelector<HTMLElement>("[data-menu-backdrop]");
    const backdropClass = screenBackdropClass(screen);
    const reducedMotion = Boolean(menuUi.state && menuUi.state.settings && menuUi.state.settings.reduced_motion);
    if (backdrop) {
        if (backdrop.className !== backdropClass) backdrop.className = backdropClass;
        if (animateBackdrop && !reducedMotion && !isLowEndGpuTier()) {
            restartTransientClass(backdrop, "sow-backdrop--shifting", 440);
        } else if (reducedMotion) {
            backdrop.classList.remove("sow-backdrop--shifting");
        }
    }
    const activeNav = screenNav(screen);
    const navBar = root.querySelector<HTMLElement>(".sow-menu__main-nav");
    const navButtons = navBar?.querySelectorAll<HTMLElement>("[data-nav-screen]");
    if (navBar && navButtons?.length && navBar.dataset.activeNav !== activeNav) {
        const renderedItems = Array.from(navButtons, (btn) =>
            MAIN_NAV_ITEMS.find((item) => item[0] === btn.dataset.navScreen),
        ).filter((item): item is string[] => item !== undefined);
        const indices = computeMainNavIndices(activeNav, renderedItems.length ? renderedItems : MAIN_NAV_ITEMS);
        navBar.style.setProperty("--sow-nav-row-index", String(indices.rowIndex));
        navBar.style.setProperty("--sow-nav-col-index", String(indices.colIndex));
        navBar.dataset.activeNav = activeNav;
    }
    navButtons?.forEach(function (item) {
        const active = item.dataset.navScreen === activeNav;
        const navItem = MAIN_NAV_ITEMS.find((candidate) => candidate[0] === item.dataset.navScreen);
        if (navItem) {
            const label = SOW_t(navItem[2]);
            if (item.getAttribute("aria-label") !== label) {
                const labelNode = item.querySelector("small");
                if (labelNode) labelNode.textContent = label;
                item.setAttribute("aria-label", label);
            }
        }
        if (reducedMotion) clearTransientClass(item, "is-just-activated");
        if (active === item.classList.contains("is-active")) return;
        item.classList.toggle("is-active", active);
        if (active) {
            item.setAttribute("aria-current", "page");
            if (!reducedMotion) restartTransientClass(item, "is-just-activated", 380);
        } else {
            item.removeAttribute("aria-current");
            clearTransientClass(item, "is-just-activated");
        }
    });
    updateTopbar();
}

export function activeScreenPanel() {
    const stage = root.querySelector<HTMLElement>("[data-screen-stage]");
    const panel =
        stage &&
        (stage.querySelector<HTMLElement>("[data-screen-panel].is-active") || stage.lastElementChild);
    return panel instanceof HTMLElement ? panel : null;
}

export interface RenderOptions {
    precomputedKey?: string;
    forceReplace?: boolean;
}

// A trip to another tab should not lose the player's place in a long roster.
const storeScrollByTab = new Map<string, number>();

/** Scroll position where the store's tab bar meets the top and only the catalogue is left on screen. */
function storeCatalogTop(panel: HTMLElement) {
    const body = panel.querySelector<HTMLElement>("[data-store-tabpanel]");
    const bar = panel.querySelector<HTMLElement>(".sow-store__tabs");
    return body && bar ? Math.max(0, body.offsetTop - bar.offsetHeight) : 0;
}

/** The tab bar is pinned below the offers too, but a tab is only lit once its list is on screen. */
function syncStoreScroll(panel: HTMLElement | null) {
    if (panel?.dataset.screenPanel !== "store") return;
    panel.classList.toggle("is-in-catalog", panel.scrollTop >= storeCatalogTop(panel) - 4);
}

function scrollStoreTo(top: number, smooth: boolean) {
    const panel = activeScreenPanel();
    if (panel?.dataset.screenPanel !== "store") return;
    panel.scrollTo({ top, behavior: smooth && !reducedRewardMotion() ? "smooth" : "auto" });
    syncStoreScroll(panel);
}

root.addEventListener(
    "scroll",
    function (event) {
        if (event.target instanceof HTMLElement) syncStoreScroll(event.target);
    },
    { capture: true, passive: true },
);

// Keeps the time left on the offers honest, and drops the ones that ended.
window.setInterval(function () {
    if (root.hidden || document.hidden) return;
    resolvePurchaseModal();
    if (!menuUi.storeOpen) return;
    loadStoreCatalog();
    syncMenuStateView();
}, 60_000);

function syncScreenPanel(screen: string, screenChanged: boolean, forceReplace = false) {
    if (!menuUi.state) return;
    const stage = root.querySelector<HTMLElement>("[data-screen-stage]");
    if (!stage) return;
    if (forceReplace) clearPreservedHomeLobbyList();
    if (screenChanged) {
        storeScrollByTab.clear();
        const current = activeScreenPanel();
        if (current?.dataset.screenPanel === "home") captureHomeLobbyList(current);
        const next = panelFromMarkup(renderScreenPanel(screen));
        if (!next) return;
        if (screen === "home" && !forceReplace) restoreHomeLobbyList(next);
        const settings = menuUi.state.settings;
        const browser = screen === "browser" || current?.dataset.screenPanel === "browser";
        sowScreenMotion.show(stage, next, browser || !!settings.reduced_motion, function () {
            if (menuViewPending) syncMenuStateView();
        });
        syncStoreScroll(next);
        return;
    }
    const current = activeScreenPanel();
    if (!forceReplace && screen === "heroes" && current && current.dataset.screenPanel === "heroes") {
        updateHeroesPreview();
        return;
    }
    const next = panelFromMarkup(renderScreenPanel(screen));
    if (!next) return;
    if (current && !forceReplace && current.dataset.screenPanel === screen) {
        patchElement(current, next, {
            preserveRootClasses: PANEL_RUNTIME_CLASSES,
            preserveElementClasses: OVERLAY_RUNTIME_CLASSES,
        });
        current.classList.add("is-active");
        syncStoreScroll(current);
    } else {
        if (current) current.replaceWith(next);
        else stage.appendChild(next);
        next.classList.add("is-active");
    }
}

/** True once the canvas holds the previewed territory instead of an old frame. */
let skinPreviewDrawn = false;
let sentSkinStage = "";

function afterNextPaint(done: () => void) {
    window.requestAnimationFrame(() => window.requestAnimationFrame(done));
}

/** The panel's window in the menu, while the panel is up. */
function skinPreviewStage() {
    // The raised canvas would cover a notice.
    if (root.querySelector("[data-menu-overlay='system-notice']")) return null;
    return root.querySelector<HTMLElement>("[data-menu-overlay='skin-preview']:not(.is-closing) [data-skin-stage]");
}

/** The land's colour in PREVIEW, 0-1 per channel. A mixed colour computes to "color(srgb r g b)". */
function skinLandColor(stage: HTMLElement) {
    const color = getComputedStyle(stage).color;
    const scale = color.startsWith("rgb") ? 255 : 1;
    return (color.match(/[\d.]+/g) || []).slice(0, 3).map((channel) => Number(channel) / scale);
}

/** Tell the engine which skin to draw, in which colour, and which part of the canvas the panel shows. */
function sendSkinPreview() {
    const blade = document.getElementById("blade")?.getBoundingClientRect();
    const panel = skinPreviewStage();
    const stage = panel?.getBoundingClientRect();
    if (!blade?.width || !blade.height || !panel || !stage) return;
    const area = [
        (stage.left - blade.left) / blade.width,
        (stage.top - blade.top) / blade.height,
        stage.width / blade.width,
        stage.height / blade.height,
    ];
    const key = area.join();
    if (key === sentSkinStage) return;
    sentSkinStage = key;
    send("preview_skin", { skin_id: menuUi.skinPreviewId, stage: area, color: skinLandColor(panel) });
}

// Only a requested, confirmed selection counts. Loading a profile, opening a
// preview, switching accounts and removing a skin do not count as equips.
let pendingSkinEquip: { id: string; account: string | null } | null = null;

function requestSkinEquip(skinId: string) {
    const state = menuUi.state;
    pendingSkinEquip = state && skinId && state.selected_skin !== skinId
        ? { id: skinId, account: state.account_id }
        : null;
    send("equip_skin", { skin_id: skinId });
}

function reconcileSkinEquip(state: MenuState) {
    if (!pendingSkinEquip || state.store_busy) return;
    const requested = pendingSkinEquip;
    if (state.account_id !== requested.account || state.error || state.selected_skin === requested.id) {
        pendingSkinEquip = null;
    }
    if (state.account_id === requested.account && state.selected_skin === requested.id) {
        window.SOW_trackExperienceEvent?.({ name: "skin_equipped", props: { item_id: requested.id } });
    }
}

function openSkinPreview(skinId: string) {
    window.SOW_trackExperienceEvent?.({ name: "skin_preview", props: { item_id: skinId } });
    menuUi.skinPreviewId = skinId;
    sentSkinStage = "";
    syncMenuSkinTheme(menuUi.state);
    syncOverlaysOnly();
    // Building the territory holds the page for a moment: let the panel appear first.
    afterNextPaint(() => {
        if (menuUi.skinPreviewId !== skinId) return;
        sendSkinPreview();
        afterNextPaint(() => {
            if (menuUi.skinPreviewId !== skinId) return;
            skinPreviewDrawn = true;
            syncBladeCanvasVisibility();
        });
    });
}

/** Take off the previewed skin; the caller refreshes the overlays. */
function leaveSkinPreview() {
    if (!menuUi.skinPreviewId) return;
    menuUi.skinPreviewId = null;
    skinPreviewDrawn = false;
    send("preview_skin");
    syncMenuSkinTheme(menuUi.state);
    syncBladeCanvasVisibility();
}

window.addEventListener("resize", () => {
    if (!menuUi.skinPreviewId) return;
    afterNextPaint(() => {
        if (!menuUi.skinPreviewId) return;
        sendSkinPreview();
        syncBladeCanvasVisibility();
    });
});

// Dragging the territory gives the canvas the keyboard, so Escape is read before it.
document.addEventListener(
    "keydown",
    (event) => {
        if (event.key !== "Escape" || !menuUi.skinPreviewId || menuUi.purchaseModal) return;
        event.preventDefault();
        event.stopPropagation();
        MenuSfx.modalClose();
        leaveSkinPreview();
        syncOverlaysOnly();
    },
    true,
);

function syncBladeCanvasVisibility() {
    if (typeof document === "undefined") return;
    const blade = document.getElementById("blade");
    if (!blade) return;
    const menuCoversViewport = !root.hidden && Boolean(menuUi.state && menuUi.state.phase === "MainMenu");
    const stage = menuCoversViewport && skinPreviewDrawn ? skinPreviewStage() : null;
    // The canvas rises over the menu, cut to the panel's window.
    blade.classList.toggle("is-skin-preview", Boolean(stage));
    if (stage) {
        const canvas = blade.getBoundingClientRect();
        const hole = stage.getBoundingClientRect();
        blade.style.clipPath =
            `inset(${hole.top - canvas.top}px ${canvas.right - hole.right}px ` +
            `${canvas.bottom - hole.bottom}px ${hole.left - canvas.left}px round 7px)`;
    } else if (blade.style.clipPath) {
        blade.style.clipPath = "";
    }
    const desired = menuCoversViewport && !stage ? "hidden" : "";
    if (blade.style.visibility !== desired) {
        blade.style.visibility = desired;
    }
}

export function render(precomputedOrOptions?: string | RenderOptions) {
    if (!menuUi.state) return;
    const opts: RenderOptions =
        typeof precomputedOrOptions === "string"
            ? { precomputedKey: precomputedOrOptions }
            : precomputedOrOptions || {};
    menuViewPending = false;
    const forceReplace = Boolean(opts.forceReplace);
    const screen = currentScreen();
    if (screen !== "home") menuUi.rankedQueuePickerOpen = false;
    if (screen !== "heroes") menuUi.skinPickerOpen = false;
    if (screen !== "heroes" && screen !== "store") {
        menuUi.heroInfoOpen = false;
        menuUi.heroInfoLeaderId = null;
        leaveSkinPreview();
    }
    const prevScreen = menuUi.previousScreen;
    const screenChanged = prevScreen !== screen;
    const sameScreen = !screenChanged;
    if (screenChanged) {
        menuUi.dropdownOpenKey = null;
        if (prevScreen !== null && menuUi.state.phase === "MainMenu") {
            if (!consumeScreenSwitchSoundSuppression()) {
                const goingHome = screen === "home";
                playUiCue(AudioCue.UiTabSwitch, goingHome ? 2 : 1);
            }
        } else {
            consumeScreenSwitchSoundSuppression();
        }
    }
    if (screen === "create" && menuUi.previousScreen !== "create") {
        menuUi.createDraft = cloneConfig();
        if (pendingCreateMode) {
            menuUi.createDraft.game_mode = pendingCreateMode;
            pendingCreateMode = null;
        }
        if (menuUi.createDraft.game_mode === "Coop" && !menuUi.createDraft.nation_count) {
            menuUi.createDraft.nation_count = Math.min(Number(menuUi.state?.bot_limits?.nations) || 129, 8);
        }
        menuUi.createOffline = !!menuUi.state.custom_game_is_sp;
        menuUi.createPrivate = !!menuUi.state.custom_game_is_private;
        menuUi.createPassword = "";
    }
    if (screen !== "create") {
        menuUi.createDraft = null;
        menuUi.createOffline = false;
        menuUi.createPrivate = false;
        menuUi.createPassword = "";
        menuUi.createMapPickerOpen = false;
        menuUi.createMapSearchQuery = "";
    }
    if (screen !== "queue" || joinedLobby() !== null) {
        menuUi.pendingCreatePreview = null;
    }
    menuUi.previousScreen = screen;
    updateHeroBackdrop(screen);
    syncMenuSkinTheme(menuUi.state);
    syncGpuPerfTierFromGraphicsQuality(menuUi.state.settings?.graphics_quality);
    root.dataset.screen = screen;
    root.dataset.ready = typeof window.SOW_menu_command === "function" ? "true" : "false";
    root.hidden = menuUi.state.phase !== "MainMenu";

    const activeElement = document.activeElement;
    const activeControl =
        activeElement instanceof HTMLInputElement ||
        activeElement instanceof HTMLTextAreaElement ||
        activeElement instanceof HTMLSelectElement
            ? activeElement
            : null;
    const isTyping = activeControl !== null && root.contains(activeControl);
    const activeRole = isTyping ? activeControl.dataset.role : null;
    const activeName = isTyping ? activeControl.name : null;
    const activeVal = isTyping ? activeControl.value : null;
    const isTextControl =
        activeControl instanceof HTMLInputElement || activeControl instanceof HTMLTextAreaElement;
    const selStart = isTyping && isTextControl ? activeControl.selectionStart : null;
    const selEnd = isTyping && isTextControl ? activeControl.selectionEnd : null;
    const currentPanel = sameScreen && forceReplace ? activeScreenPanel() : null;
    const currentScrollOwner = screen === "create"
        ? currentPanel?.querySelector<HTMLElement>(".sow-create__scroll")
        : currentPanel;
    const scrollTop = currentScrollOwner ? currentScrollOwner.scrollTop : null;

    if (!root.querySelector("[data-screen-stage]")) {
        root.innerHTML = renderFrame(screen);
        const initialPanel = activeScreenPanel();
        if (initialPanel) initialPanel.classList.add("is-active");
    } else {
        const animateBackdrop = screenChanged && screen !== "browser" && prevScreen !== "browser";
        updateFrameChrome(screen, animateBackdrop);
        syncScreenPanel(screen, screenChanged, forceReplace);
    }
    if (screen === "heroes") settleHeroesFeaturedArt();
    if (screen === "profile") mountGameProfileInteractive(activeScreenPanel());
    else destroyGameLeaderboard();
    syncAllOverlays();

    if (sameScreen && isTyping && activeControl && !activeControl.isConnected) {
        let restored: HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement | null = null;
        if (activeRole) {
            restored = root.querySelector<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>(
                "[data-role='" + activeRole + "']",
            );
        } else if (activeName) {
            restored = root.querySelector<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>(
                "[name='" + activeName + "']",
            );
        }
        if (restored) {
            if (activeVal != null) restored.value = activeVal;
            try {
                restored.focus();
                if (
                    (restored instanceof HTMLInputElement || restored instanceof HTMLTextAreaElement) &&
                    selStart != null &&
                    selEnd != null
                ) {
                    restored.setSelectionRange(selStart, selEnd);
                }
            } catch {}
        }
    }
    updateLobbyViews();
    updateDynamic();
    if (screen === "store" && screenChanged) loadStoreCatalog();
    if (screen === "store" && screenChanged && typeof window.SOW_trackExperienceEvent === "function") {
        window.SOW_trackExperienceEvent({ name: "store_open" });
    }
    if (sameScreen && scrollTop !== null && (!currentScrollOwner || !currentScrollOwner.isConnected)) {
        const nextScrollOwner =
            screen === "create"
                ? activeScreenPanel()?.querySelector<HTMLElement>(".sow-create__scroll") || null
                : activeScreenPanel();
        if (nextScrollOwner) nextScrollOwner.scrollTop = scrollTop;
    }
    syncDropdowns();
    menuUi.lastRenderKey = opts.precomputedKey !== undefined ? opts.precomputedKey : renderKey();
    syncBladeCanvasVisibility();
    if (screen === "create") syncCreateMapStage();
}

export function progressionFromState(): ProgressionValues {
    const xp = Math.max(0, Number(menuUi.state && menuUi.state.xp) || 0);
    return {
        xp: xp,
        level: Math.max(1, Number(menuUi.state && menuUi.state.level) || levelFromXp(xp)),
        crowns: Math.max(0, Number(menuUi.state && menuUi.state.crowns) || 0),
        laurels: Math.max(0, Number(menuUi.state && menuUi.state.laurels) || 0),
        gems: Math.max(0, Number(menuUi.state && menuUi.state.gems) || 0),
    };
}

function pendingRewardReceipts(): MenuRewardReceipt[] {
    return ((menuUi.state && menuUi.state.reward_receipts) || []).filter(function (receipt) {
        const tutorialApplied =
            receipt &&
            receipt.id === "tutorial" &&
            receipt.match_id === "tutorial" &&
            receipt.status === "applied";
        const campaignApplied =
            receipt &&
            typeof receipt.id === "string" &&
            /^campaign:[a-z][a-z0-9_]{0,63}$/.test(receipt.id) &&
            receipt.match_id === receipt.id;
        // Store purchases record a presentation-only receipt for the
        // achievements they unlocked; balances were already applied.
        const purchaseApplied =
            receipt &&
            typeof receipt.id === "string" &&
            receipt.id.indexOf("purchase:") === 0 &&
            receipt.match_id === receipt.id;
        // Operator thank-you gifts are presentation-only too.
        const giftApplied =
            receipt &&
            typeof receipt.id === "string" &&
            receipt.id.indexOf("gift:") === 0 &&
            receipt.match_id === receipt.id;
        return (
            receipt &&
            receipt.id &&
            receipt.status === "applied" &&
            !receipt.presented_at &&
            (tutorialApplied ||
                campaignApplied ||
                purchaseApplied ||
                giftApplied ||
                receipt.verification_status === "verified" ||
                receipt.verification_status === "rejected")
        );
    });
}

export function reducedRewardMotion() {
    return (
        !!(menuUi.state && menuUi.state.settings && menuUi.state.settings.reduced_motion) ||
        !!(window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches)
    );
}

export function writeProgression(values: ProgressionValues) {
    if (!values) return;
    displayedProgression = {
        xp: Math.max(0, Number(values.xp) || 0),
        level: Math.max(1, Number(values.level) || levelFromXp(Number(values.xp) || 0)),
        crowns: Math.max(0, Number(values.crowns) || 0),
        laurels: Math.max(0, Number(values.laurels) || 0),
        gems: Math.max(0, Number(values.gems) || 0),
    };
    const progression = root.querySelector<HTMLElement>("[data-progression]");
    if (!progression) return;
    const levelValue = progression.querySelector<HTMLElement>("[data-progression-level-value]");
    const xpValue = progression.querySelector<HTMLElement>("[data-progression-xp-value]");
    const xpFill = progression.querySelector<HTMLElement>("[data-progression-xp-fill]");
    const crownsValue = progression.querySelector<HTMLElement>("[data-progression-crowns-value]");
    const gemsValue = progression.querySelector<HTMLElement>("[data-progression-gems-value]");
    if (levelValue) {
        levelValue.textContent = String(displayedProgression.level);
        levelValue.parentElement?.setAttribute(
            "aria-label",
            SOW_t("profile.level", { level: displayedProgression.level }),
        );
    }
    const levelXp = headerXp(displayedProgression.xp, displayedProgression.level);
    if (xpValue) xpValue.textContent = levelXp.current + "/" + levelXp.required;
    if (xpFill) {
        const ratio = Math.max(0, Math.min(1, levelXp.pct / 100));
        xpFill.style.setProperty("--sow-xp-ratio", ratio.toFixed(4));
        xpFill.dataset.xpEmpty = ratio <= 0.0001 ? "true" : "false";
        xpFill.parentElement?.setAttribute("aria-valuemax", String(levelXp.required));
        xpFill.parentElement?.setAttribute("aria-valuenow", String(levelXp.current));
    }
    for (const [kind, counter] of [
        ["crowns", crownsValue],
        ["gems", gemsValue],
    ] as const) {
        if (!counter) continue;
        const amount = Math.round(displayedProgression[kind]);
        counter.textContent = formatCompactNumber(amount);
        const cell = counter.parentElement;
        const label = SOW_t(kind === "crowns" ? "store.crowns" : "store.gems") + ": " + amount;
        if (cell) {
            SOWTooltip.set(cell, {
                title: SOW_t(kind === "crowns" ? "store.crowns" : "store.gems"),
                text: String(amount),
                tone: kind === "crowns" ? "gold" : "gem",
            });
            cell.setAttribute("aria-label", label);
        }
    }
}

function ensureProgressionDisplay() {
    if (displayedProgression) return;
    const canonical = progressionFromState();
    const pending = pendingRewardReceipts().filter(function (receipt) {
        return !rewardAnimationShown.has(receipt.id);
    });
    if (pending.length) {
        const totals = pending.reduce(
            function (sum, receipt) {
                sum.xp += Math.max(0, Number(receipt.xp) || 0);
                sum.crowns += Math.max(0, Number(receipt.crowns) || 0);
                sum.laurels += Math.max(0, Number(receipt.laurels) || 0);
                sum.gems += Math.max(0, Number(receipt.gems) || 0);
                return sum;
            },
            { xp: 0, crowns: 0, laurels: 0, gems: 0 },
        );
        canonical.xp = Math.max(0, canonical.xp - totals.xp);
        canonical.crowns = Math.max(0, canonical.crowns - totals.crowns);
        canonical.laurels = Math.max(0, canonical.laurels - totals.laurels);
        canonical.gems = Math.max(0, canonical.gems - totals.gems);
        canonical.level = levelFromXp(canonical.xp);
    }
    writeProgression(canonical);
}

export function animateProgressionTo(
    target: ProgressionValues,
    duration: number,
    token: number,
    levelOverride?: number | null,
): Promise<boolean> {
    const from = Object.assign({}, displayedProgression || progressionFromState());
    if (reducedRewardMotion() || duration <= 0) {
        writeProgression(target);
        if (token === rewardAnimationToken) progressionAnimationTarget = null;
        return Promise.resolve(true);
    }
    progressionAnimationTarget = Object.assign({}, target);
    const start = performance.now();
    let lastLevel = from.level;
    // A filling bar drops its width easing and shows a moving shine with a lit leading edge.
    const track = from.xp !== target.xp ? root.querySelector<HTMLElement>(".sow-menu__xp-track") : null;
    track?.classList.add("is-filling");
    return new Promise<boolean>(function (done) {
        function resolve(shown: boolean) {
            track?.classList.remove("is-filling");
            done(shown);
        }
        let frameId = 0;
        function frame(now: number) {
            if (token !== rewardAnimationToken) {
                if (progressionAnimationFrame === frameId) progressionAnimationFrame = 0;
                resolve(false);
                return;
            }
            if (root.hidden || document.visibilityState !== "visible") {
                progressionAnimationFrame = 0;
                progressionAnimationTarget = null;
                writeProgression(progressionFromState());
                resolve(false);
                return;
            }
            const t = Math.min(1, (now - start) / duration);
            const eased = 1 - Math.pow(1 - t, 3);
            const currentXp = from.xp + (target.xp - from.xp) * eased;
            const currentLevel = levelOverride == null ? levelFromXp(currentXp) : levelOverride;
            writeProgression({
                xp: currentXp,
                level: currentLevel,
                crowns: from.crowns + (target.crowns - from.crowns) * eased,
                laurels: from.laurels + (target.laurels - from.laurels) * eased,
                gems: from.gems + (target.gems - from.gems) * eased,
            });
            if (levelOverride == null && currentLevel > lastLevel) {
                lastLevel = currentLevel;
                pulseRewardCounter("[data-progression-level-value]", true);
                if (activeRewardStage) playRewardImpact("[data-progression-level-value]", "level", 1, currentLevel);
            }
            if (t < 1) {
                frameId = requestAnimationFrame(frame);
                progressionAnimationFrame = frameId;
            } else {
                if (progressionAnimationFrame === frameId) progressionAnimationFrame = 0;
                writeProgression(target);
                progressionAnimationTarget = null;
                if (!activeRewardStage && duration >= 900) {
                    if (from.xp !== target.xp) pulseRewardCounter("[data-progression-xp-value]", false);
                    if (from.crowns !== target.crowns)
                        pulseRewardCounter("[data-progression-crowns-value]", false);
                    if (from.laurels !== target.laurels)
                        pulseRewardCounter("[data-progression-laurels-value]", false);
                    if (from.gems !== target.gems) pulseRewardCounter("[data-progression-gems-value]", false);
                    if (target.level > from.level) pulseRewardCounter("[data-progression-level-value]", true);
                }
                resolve(true);
            }
        }
        frameId = requestAnimationFrame(frame);
        progressionAnimationFrame = frameId;
    });
}

function removeRewardStage() {
    rankedStageCleanup?.();
    rankedStageCleanup = null;
    rankedStageKey = null;
    const layer = activeRewardStage;
    activeRewardStage = null;
    if (!layer) return;
    if (typeof layer.getAnimations === "function")
        layer.getAnimations({ subtree: true }).forEach(function (motion) {
            motion.cancel();
        });
    layer.remove();
    if (layer._shell && "inert" in layer._shell) layer._shell.inert = Boolean(layer._shellWasInert);
    if (layer._restoreFocus && layer._restoreFocus.isConnected && !root.hidden)
        layer._restoreFocus.focus({ preventScroll: true });
}

function cancelRewardAnimation() {
    if (activeRewardRunner) {
        const runner = activeRewardRunner;
        activeRewardRunner = null;
        runner.cancel();
    }
    rewardAnimationToken += 1;
    rewardAnimationRunning = false;
    progressionAnimationTarget = null;
    removeRewardStage();
}

interface CreateRewardStageOptions {
    useWaapiReveal?: boolean;
    onClose?: () => void;
}

function createRewardStage(
    stages: RewardStage[],
    skip: () => void,
    options?: CreateRewardStageOptions,
): RewardItem[] {
    const useWaapiReveal = options?.useWaapiReveal === true && typeof HTMLElement !== "undefined";
    const layer = document.createElement("section");
    layer.className = "sow-menu__reward-stage";
    layer.setAttribute("role", "dialog");
    layer.setAttribute("aria-modal", "true");
    layer.setAttribute("aria-label", SOW_t("endgame.match_result"));
    const cards = document.createElement("div");
    cards.className = "sow-menu__reward-cards" + (stages.length >= 4 ? " is-dense" : "");
    cards.dataset.rewardCount = String(stages.length);
    const items = stages.map(function (stage: RewardStage, index: number): RewardItem {
        const card = document.createElement("div");
        card.className = "sow-menu__reward-card sow-menu__reward-card--" + stage.kind;
        if (useWaapiReveal) {
            card.dataset.waapiReveal = "true";
        } else {
            card.style.animationDelay = 40 + index * 48 + "ms";
        }
        card.setAttribute("role", "group");
        const levelLabel = stage.kind === "level" ? SOW_t("profile.level", { level: stage.level }) : null;
        card.setAttribute(
            "aria-label",
            stage.kind === "leader" || stage.kind === "achievement"
                ? stage.label
                : levelLabel ||
                      stage.amount +
                          " " +
                          SOW_t(
                              stage.kind === "xp"
                                  ? "menu.xp"
                                  : stage.kind === "crowns"
                                    ? "store.crowns"
                                    : stage.kind === "gems"
                                      ? "store.gems"
                                      : "store.laurels",
                          ),
        );
        if (stage.kind === "leader") {
            const leader = leaderById(stage.slug);
            const artSlug = leaderArtSlug(leader || stage.slug);
            const showcase = document.createElement("div");
            showcase.className = "sow-heroes__featured sow-menu__reward-leader-showcase";
            showcase.dataset.rarity = (leader && leader.rarity) || "common";
            showcase.style.setProperty(
                "--sow-hero-featured-placeholder",
                "url(" + JSON.stringify(avatarImage(stage.slug)) + ")",
            );
            showcase.innerHTML =
                "<picture>" +
                "<source media='(orientation: portrait)' width='1920' height='1080' srcset='" +
                esc(leaderArtUrl(artSlug, "desktop")) +
                "'>" +
                "<img src='" +
                esc(leaderArtUrl(artSlug, "mobile")) +
                "' alt='' width='1080' height='1920' decoding='async'>" +
                "</picture>" +
                "<div class='sow-heroes__featured-copy sow-menu__reward-leader-copy'>" +
                renderHeroBriefing(leader || stage.slug, "draft") +
                "</div>";
            const amount = document.createElement("strong");
            amount.className = "sow-menu__reward-amount sow-menu__sr-only-leader";
            amount.textContent = stage.label;
            card.append(showcase, amount);
        } else {
            const medallion = document.createElement("span");
            medallion.className = "sow-menu__reward-medallion";
            medallion.setAttribute("aria-hidden", "true");
            let emblem: HTMLElement;
            if (stage.kind === "xp" || stage.kind === "level") {
                const label = document.createElement("span");
                label.textContent = stage.kind === "xp" ? "XP" : "↑";
                emblem = label;
            } else {
                const image = document.createElement("img");
                image.src = currencyAsset(
                    stage.kind === "crowns" ? "crown" : stage.kind === "gems" ? "gem" : "laurel",
                );
                emblem = image;
            }
            emblem.className = "sow-menu__reward-emblem";
            medallion.appendChild(emblem);
            const amount = document.createElement("strong");
            amount.className = "sow-menu__reward-amount";
            amount.setAttribute("aria-hidden", "true");
            amount.textContent = levelLabel || (stage.kind === "achievement" ? stage.label : "+0");
            card.appendChild(medallion);
            card.appendChild(amount);
        }
        cards.appendChild(card);
        const amountEl = card.querySelector<HTMLElement>(".sow-menu__reward-amount")!;
        return { stage: stage, card: card, amount: amountEl };
    });
    const close = document.createElement("button");
    close.className = "sow-menu__reward-skip sow-menu__icon-button";
    close.type = "button";
    close.innerHTML =
        "<svg viewBox='0 0 24 24' width='18' height='18' fill='none' stroke='currentColor' stroke-width='2.4' stroke-linecap='round' aria-hidden='true'><line x1='18' y1='6' x2='6' y2='18'/><line x1='6' y1='6' x2='18' y2='18'/></svg>";
    close.setAttribute("aria-label", SOW_t("menu.close"));
    close.addEventListener("click", function (event) {
        event.preventDefault();
        event.stopPropagation();
        (options?.onClose || skip)();
    });
    layer.addEventListener("click", function (event) {
        event.preventDefault();
        event.stopPropagation();
        skip();
    });
    layer.addEventListener("keydown", function (event) {
        if (event.key === "Escape") {
            event.preventDefault();
            event.stopPropagation();
            (options?.onClose || skip)();
            return;
        }
        if ((event.key === " " || event.key === "Enter") && event.target !== close) {
            event.preventDefault();
            event.stopPropagation();
            skip();
        }
    });
    layer.appendChild(cards);
    fillAvatarMarkup(cards);
    layer.appendChild(close);
    layer._shell = root.querySelector<HTMLElement>(".sow-menu__shell");
    layer._shellWasInert = Boolean(layer._shell && layer._shell.inert);
    layer._restoreFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    root.appendChild(layer);
    activeRewardStage = layer;
    if (layer._shell && "inert" in layer._shell) layer._shell.inert = true;
    close.focus({ preventScroll: true });
    return items;
}

export interface FlyRewardCardOptions {
    duration?: number;
    playbackRate?: number;
    fromRect?: DOMRect | null;
    toRect?: DOMRect | null;
    onCreateAnimation?: (animation: Animation) => void;
}

export function flyRewardCard(
    item: RewardFlyItem,
    token: number,
    options?: FlyRewardCardOptions,
): Promise<boolean> {
    const opts = options || {};
    let targetRect: DOMRect | null = opts.toRect ?? null;
    if (targetRect === null && opts.toRect === undefined) {
        const target = root.querySelector<HTMLElement>(item.stage.selector);
        if (target) targetRect = target.getBoundingClientRect();
    }
    if (typeof item.card.animate !== "function") {
        item.card.style.visibility = "hidden";
        return Promise.resolve(token === rewardAnimationToken);
    }
    if (!targetRect) {
        if (opts.toRect === undefined) {
            item.card.style.visibility = "hidden";
            return Promise.resolve(token === rewardAnimationToken);
        }
        item.card.classList.add("is-animating");
        return new Promise<boolean>(function (resolve) {
            const motion = item.card.animate(
                [
                    { opacity: 1, transform: "translate3d(0,0,0) scale(1)" },
                    { opacity: 0, transform: "translate3d(0,-12px,0) scale(0.9)" },
                ],
                {
                    duration: Math.min(240, opts.duration ?? 220),
                    easing: "ease-in",
                    fill: "forwards",
                },
            );
            if (opts.playbackRate && opts.playbackRate !== 1) motion.playbackRate = opts.playbackRate;
            opts.onCreateAnimation?.(motion);
            motion.onfinish = function () {
                item.card.classList.remove("is-animating");
                item.card.style.visibility = "hidden";
                resolve(token === rewardAnimationToken);
            };
            motion.oncancel = function () {
                item.card.classList.remove("is-animating");
                resolve(false);
            };
        });
    }
    const from = opts.fromRect ?? item.card.getBoundingClientRect();
    const dx = targetRect.left + targetRect.width / 2 - from.left - from.width / 2;
    const dy = targetRect.top + targetRect.height / 2 - from.top - from.height / 2;
    const path = flyArcPointsToKeyframes(sampleFlyArcPoints(dx, dy));
    item.card.classList.add("is-animating");
    return new Promise<boolean>(function (resolve) {
        const motion = item.card.animate(path, {
            duration: opts.duration ?? 380,
            easing: "linear",
            fill: "forwards",
        });
        if (opts.playbackRate && opts.playbackRate !== 1) {
            motion.playbackRate = opts.playbackRate;
        }
        opts.onCreateAnimation?.(motion);
        motion.onfinish = function () {
            item.card.classList.remove("is-animating");
            item.card.style.visibility = "hidden";
            resolve(token === rewardAnimationToken);
        };
        motion.oncancel = function () {
            item.card.classList.remove("is-animating");
            resolve(false);
        };
    });
}

function restartRewardClass(element: HTMLElement, className: string, duration: number) {
    let timers = rewardClassTimers.get(element);
    if (!timers) {
        timers = Object.create(null) as Record<string, number>;
        rewardClassTimers.set(element, timers);
    }
    let seqMap = rewardClassSeq.get(element);
    if (!seqMap) {
        seqMap = Object.create(null) as Record<string, number>;
        rewardClassSeq.set(element, seqMap);
    }
    if (timers[className] != null) {
        window.clearTimeout(timers[className]);
        delete timers[className];
    }
    const nextSeq = (seqMap[className] || 0) + 1;
    seqMap[className] = nextSeq;
    const scheduleClear = function () {
        timers![className] = window.setTimeout(function () {
            if (seqMap![className] !== nextSeq) return;
            delete timers![className];
            element.classList.remove(className);
        }, duration);
    };
    if (!element.classList.contains(className)) {
        element.classList.add(className);
        scheduleClear();
        return;
    }
    element.classList.remove(className);
    if (typeof window.requestAnimationFrame === "function") {
        window.requestAnimationFrame(function () {
            if (seqMap![className] !== nextSeq || !element.isConnected) return;
            element.classList.add(className);
            scheduleClear();
        });
    } else {
        element.classList.add(className);
        scheduleClear();
    }
}

export function pulseRewardCounter(selector: string, levelUp: boolean) {
    if (reducedRewardMotion()) return;
    const counter = root.querySelector<HTMLElement>(selector);
    if (!counter) return;
    if (selector === ".sow-menu__portrait") {
        restartRewardClass(counter, "is-reward-hit", 600);
        return;
    }
    if (selector === "[data-nav-screen='heroes']") {
        restartRewardClass(counter, "is-reward-hit", 560);
        return;
    }
    restartRewardClass(counter, levelUp ? "is-reward-level-up" : "is-reward-value-hit", levelUp ? 780 : 540);
    // The plate around the counter answers too: its currency pill or XP track, or the whole nameplate on a level-up.
    const plate = counter.closest<HTMLElement>(
        levelUp ? ".sow-menu__nameplate" : ".sow-menu__currency, .sow-menu__xp-track",
    );
    if (plate) restartRewardClass(plate, levelUp ? "is-level-up" : "is-reward-hit", levelUp ? 780 : 540);
}

export interface PlayRewardImpactOptions {
    layerRect?: DOMRect | null;
    toRect?: DOMRect | null;
    playbackRate?: number;
    onMount?: (impactEl: HTMLElement, durationMs: number) => void;
}

// Arrival light is drawn on the reward layer, above its curtain, centered on the header destination.
export function playRewardImpact(
    selector: string,
    kind: RewardStage["kind"],
    power: number,
    level?: number,
    options?: PlayRewardImpactOptions,
) {
    const layer = activeRewardStage;
    if (!layer || reducedRewardMotion()) return;
    const opts = options || {};
    let to: DOMRect | null = opts.toRect ?? null;
    if (to === null && opts.toRect === undefined) {
        const target = root.querySelector<HTMLElement>(selector);
        if (target) to = target.getBoundingClientRect();
    }
    if (!to) return;
    const box = opts.layerRect ?? layer.getBoundingClientRect();
    const impact = document.createElement("span");
    impact.className = "sow-menu__reward-impact sow-menu__reward-impact--" + kind;
    impact.setAttribute("aria-hidden", "true");
    impact.style.left = to.left + to.width / 2 - box.left + "px";
    impact.style.top = to.top + to.height / 2 - box.top + "px";
    impact.style.setProperty("--fx-power", String(power));
    const levelUp = kind === "level";
    const parts = ["flash", "ring"].concat(levelUp ? ["ring", "rays"] : []);
    parts.forEach(function (part) {
        const layerPart = document.createElement("i");
        layerPart.className = "sow-menu__reward-impact-" + part;
        impact.appendChild(layerPart);
    });
    const sparks = levelUp ? 12 : 7;
    for (let i = 0; i < sparks; i++) {
        const spark = document.createElement("i");
        spark.className = "sow-menu__reward-impact-spark";
        spark.style.setProperty("--a", (360 / sparks) * i + Math.random() * 18 + "deg");
        spark.style.setProperty(
            "--d",
            String(Math.round((levelUp ? 34 : 20) + Math.random() * (levelUp ? 26 : 14))),
        );
        impact.appendChild(spark);
    }
    if (levelUp && level) {
        const label = document.createElement("b");
        label.className = "sow-menu__reward-impact-label";
        label.textContent = SOW_t("profile.level", { level });
        impact.appendChild(label);
    }
    layer.appendChild(impact);
    const lifetimeMs = levelUp ? 1300 : 800;
    if (opts.playbackRate && opts.playbackRate !== 1 && typeof impact.getAnimations === "function") {
        impact.getAnimations({ subtree: true }).forEach(function (anim) {
            try {
                anim.playbackRate = opts.playbackRate!;
            } catch {}
        });
    }
    if (opts.onMount) {
        opts.onMount(impact, lifetimeMs);
        return;
    }
    window.setTimeout(function () {
        impact.remove();
    }, lifetimeMs);
}

function acknowledgeShownReceipts(accountId: string | null) {
    if (!menuUi.state || !accountId || menuUi.state.account_id !== accountId) return;
    const now = Date.now();
    const ids = pendingRewardReceipts()
        .filter(function (receipt) {
            return rewardAnimationShown.has(receipt.id) && now - (rewardAckTimes[receipt.id] || 0) >= 30000;
        })
        .map(function (receipt) {
            return receipt.id;
        });
    if (ids.length) {
        ids.forEach(function (id) {
            rewardAckTimes[id] = now;
        });
        send("acknowledge_reward_receipts", { account_id: accountId, receipt_ids: ids });
        if (rewardAckRetryTimer === null) {
            rewardAckRetryTimer = window.setTimeout(function () {
                rewardAckRetryTimer = null;
                if (
                    document.visibilityState === "visible" &&
                    menuUi.state &&
                    menuUi.state.phase === "MainMenu"
                )
                    acknowledgeShownReceipts(accountId);
            }, 30000);
        }
    }
}

const REWARD_REVEAL_KEYFRAMES: Keyframe[] = [
    { offset: 0, opacity: 0, transform: "translate3d(0, 24px, 0) scale(0.86)" },
    { offset: 0.58, opacity: 1, transform: "translate3d(0, -4px, 0) scale(1.03)" },
    { offset: 1, opacity: 1, transform: "translate3d(0, 0, 0) scale(1)" },
];

interface NumericChannel {
    from: number;
    to: number;
    startMs: number;
    durMs: number;
    done: boolean;
}

interface ChoreographedStageOptions {
    token: number;
    stages: RewardStage[];
    startValues: ProgressionValues;
    targetValues: ProgressionValues;
    stageClassName?: string;
    closeImmediately?: boolean;
    impactPower?: number;
    hasBanner?: boolean;
    hasAudio?: boolean;
    beforeStart?: (stageEl: HTMLElement) => void;
    onComplete: (shown: boolean) => void;
}

function formatRewardCardText(stage: RewardStage, progress = 1): string {
    if (stage.kind === "level") return SOW_t("profile.level", { level: stage.level });
    if (stage.kind === "leader" || stage.kind === "achievement") return stage.label;
    const eased = progress >= 1 ? 1 : 1 - Math.pow(1 - Math.max(0, progress), 3);
    return "+" + Math.round(stage.amount * eased);
}

function runChoreographedStage(config: ChoreographedStageOptions) {
    const { token, stages, startValues, targetValues } = config;
    if (!stages.length) {
        config.onComplete(true);
        return;
    }

    const levelStages = stages.filter(function (s): s is Extract<RewardStage, { kind: "level" }> {
        return s.kind === "level";
    });
    const startReq = xpForLevel(startValues.level);
    const firstLevelCap = levelStages.length
        ? Math.min(targetValues.xp, totalXpForLevel(levelStages[0].level))
        : targetValues.xp;
    const xpFillPct =
        startReq > 0 ? Math.min(100, Math.max(0, ((firstLevelCap - startValues.xp) / startReq) * 100)) : 0;

    let plan: RewardChoreographyPlan = planRewardChoreography(
        stages.map(function (stage) {
            return { kind: stage.kind, amount: stage.amount };
        }),
        {
            xpFillPct,
            levelsGained: levelStages.length,
            hasBanner: Boolean(config.hasBanner),
        },
    );

    const trackedAnims = new Set<Animation>();
    const impactTimers = new Set<number>();
    const impactEls = new Set<HTMLElement>();
    const revealAnims: Array<Animation | null> = new Array(stages.length).fill(null);

    let mode: RewardPlaybackMode = "normal";
    let speed = 1;
    let exitSpeed = 1;
    let accelStartedRealMs = 0;
    let virtualTime = 0;
    let lastRealMs = performance.now();
    let frameId = 0;
    let stopped = false;
    let exiting = false;
    let exitElapsedMs = 0;
    let exitAnim: Animation | null = null;
    let geometryCaptured = false;
    let stageRect: DOMRect | null = null;
    let fromRects: Array<DOMRect | null> = [];
    const toRects = new Map<string, DOMRect | null>();

    const launched = new Array<boolean>(stages.length).fill(false);
    const landed = new Array<boolean>(stages.length).fill(false);
    const amountSettled = new Array<boolean>(stages.length).fill(false);

    const displayed: ProgressionValues = Object.assign({}, startValues);
    const xpTrack = root.querySelector<HTMLElement>(".sow-menu__xp-track");
    let crownsChan: NumericChannel | null = null;
    let gemsChan: NumericChannel | null = null;
    let xpChan: (NumericChannel & { targetLevel: number }) | null = null;

    function clearTrackedImpacts() {
        impactTimers.forEach(function (timerId) {
            window.clearTimeout(timerId);
        });
        impactTimers.clear();
        impactEls.forEach(function (el) {
            el.remove();
        });
        impactEls.clear();
    }

    function cancelTrackedAnims() {
        trackedAnims.forEach(function (anim) {
            try {
                anim.cancel();
            } catch {}
        });
        trackedAnims.clear();
        if (exitAnim) {
            try {
                exitAnim.cancel();
            } catch {}
            exitAnim = null;
        }
    }

    function registerStageCssAnims(rate: number) {
        if (activeRewardStage && typeof activeRewardStage.getAnimations === "function") {
            activeRewardStage.getAnimations({ subtree: true }).forEach(function (anim) {
                if (anim === exitAnim) return;
                trackedAnims.add(anim);
                if (rate !== 1 && anim.playState !== "finished" && anim.playState !== "idle") {
                    try {
                        anim.playbackRate = rate;
                    } catch {}
                }
            });
        }
        const progression = root.querySelector<HTMLElement>("[data-progression]");
        if (progression && typeof progression.getAnimations === "function") {
            progression.getAnimations({ subtree: true }).forEach(function (anim) {
                if (rate !== 1 && anim.playState !== "finished" && anim.playState !== "idle") {
                    try {
                        anim.playbackRate = rate;
                    } catch {}
                }
            });
        }
    }

    function syncPlaybackRates(rate: number) {
        trackedAnims.forEach(function (anim) {
            if (anim === exitAnim) return;
            if (anim.playState === "finished" || anim.playState === "idle") return;
            try {
                anim.playbackRate = rate;
            } catch {}
        });
        registerStageCssAnims(rate);
        if (exitAnim && exiting && exitAnim.playState !== "finished") {
            try {
                exitAnim.playbackRate = exitSpeed;
            } catch {}
        }
    }

    function finishRevealAnims() {
        revealAnims.forEach(function (anim, index) {
            if (anim) {
                trackedAnims.delete(anim);
                try {
                    anim.finish();
                    anim.cancel();
                } catch {}
                revealAnims[index] = null;
            }
            items[index]?.card.classList.remove("is-animating");
        });
    }

    function captureBatchGeometry() {
        if (geometryCaptured) return;
        geometryCaptured = true;
        finishRevealAnims();
        stageRect = activeRewardStage ? activeRewardStage.getBoundingClientRect() : null;
        fromRects = items.map(function (item) {
            return item.card.getBoundingClientRect();
        });
        const selectors = new Set<string>();
        stages.forEach(function (stage) {
            if (stage.selector) selectors.add(stage.selector);
        });
        selectors.forEach(function (selector) {
            const target = root.querySelector<HTMLElement>(selector);
            toRects.set(selector, target ? target.getBoundingClientRect() : null);
        });
    }

    function snapAllRevealTexts() {
        items.forEach(function (item, idx) {
            if (amountSettled[idx]) return;
            const text = formatRewardCardText(item.stage, 1);
            if (item.amount.textContent !== text) item.amount.textContent = text;
            amountSettled[idx] = true;
        });
    }

    function rebaseChannel(chan: NumericChannel | null, value: number, vNow: number, capMs: number) {
        if (!chan || chan.done) return;
        const remaining = Math.max(1, chan.startMs + chan.durMs - vNow);
        chan.from = value;
        chan.startMs = vNow;
        chan.durMs = Math.min(remaining, capMs);
    }

    function rebaseActiveChannels(vNow: number) {
        rebaseChannel(crownsChan, displayed.crowns, vNow, 180);
        rebaseChannel(gemsChan, displayed.gems, vNow, 180);
        const xpCap = levelStages.some(function (_s, idx) {
            const stageIdx = stages.indexOf(levelStages[idx]);
            return stageIdx >= 0 && landed[stageIdx];
        })
            ? 180
            : 280;
        rebaseChannel(xpChan, displayed.xp, vNow, xpCap);
    }

    function cleanupRunner() {
        stopped = true;
        if (frameId) {
            cancelAnimationFrame(frameId);
            frameId = 0;
        }
        xpTrack?.classList.remove("is-filling");
        clearTrackedImpacts();
        cancelTrackedAnims();
        if (activeRewardRunner === runnerHandle) activeRewardRunner = null;
    }

    function finishImmediate() {
        if (stopped) return;
        cleanupRunner();
        writeProgression(targetValues);
        config.onComplete(true);
    }

    function abort() {
        if (stopped) return;
        cleanupRunner();
        config.onComplete(false);
    }

    function onSkip() {
        if (stopped || token !== rewardAnimationToken) return;
        const nowReal = performance.now();
        if (mode === "normal") {
            mode = "accelerating";
            accelStartedRealMs = nowReal;
            activeRewardStage?.classList.add("is-accelerating");
            snapAllRevealTexts();
            if (!geometryCaptured) captureBatchGeometry();
            const accel = accelerateChoreographyPlan(plan, virtualTime);
            plan = accel.plan;
            speed = accel.speed;
            exitSpeed = accel.exitSpeed;
            rebaseActiveChannels(virtualTime);
            syncPlaybackRates(speed);
            return;
        }
        if (mode === "accelerating" && nowReal - accelStartedRealMs >= 60) {
            mode = "immediate";
            finishImmediate();
        }
    }

    const runnerHandle = {
        cancel: function () {
            if (stopped) return;
            cleanupRunner();
        },
    };
    activeRewardRunner = runnerHandle;

    const items = createRewardStage(stages, onSkip, {
        useWaapiReveal: typeof HTMLElement !== "undefined" && typeof HTMLElement.prototype.animate === "function",
        onClose: config.closeImmediately ? finishImmediate : undefined,
    });

    if (activeRewardStage && config.stageClassName) {
        activeRewardStage.classList.add(config.stageClassName);
    }
    if (activeRewardStage && config.beforeStart) {
        config.beforeStart(activeRewardStage);
    }
    if (config.hasAudio) {
        playCelebrationSound("fanfare");
    }

    items.forEach(function (item, idx) {
        const timing = plan.stages[idx];
        if (!timing) return;
        if (typeof item.card.animate !== "function") {
            item.card.style.animationDelay = timing.revealDelayMs + "ms";
            item.card.style.animationDuration = timing.revealDurationMs + "ms";
            return;
        }
        item.card.classList.add("is-animating");
        const anim = item.card.animate(REWARD_REVEAL_KEYFRAMES, {
            duration: timing.revealDurationMs,
            delay: timing.revealDelayMs,
            easing: "cubic-bezier(0.22, 1, 0.36, 1)",
            fill: "both",
        });
        trackedAnims.add(anim);
        revealAnims[idx] = anim;
    });
    registerStageCssAnims(1);

    function triggerArrival(index: number, stage: RewardStage, timing: (typeof plan.stages)[number], vNow: number) {
        if (config.hasAudio) playCelebrationSound("impact");
        const selector = stage.selector || "";
        const power =
            stage.kind === "level"
                ? 1 + 0.25 * Math.max(0, levelStages.indexOf(stage))
                : config.impactPower ?? 1;

        if (selector) {
            playRewardImpact(
                selector,
                stage.kind,
                power,
                stage.kind === "level" ? stage.level : undefined,
                {
                    layerRect: stageRect,
                    toRect: toRects.get(selector) ?? null,
                    playbackRate: mode === "accelerating" ? speed : 1,
                    onMount: function (impactEl, lifetimeMs) {
                        impactEls.add(impactEl);
                        const scaledMs =
                            mode === "accelerating"
                                ? Math.max(120, Math.round(lifetimeMs / Math.min(speed, 4)))
                                : lifetimeMs;
                        const timerId = window.setTimeout(function () {
                            impactTimers.delete(timerId);
                            impactEls.delete(impactEl);
                            impactEl.remove();
                        }, scaledMs);
                        impactTimers.add(timerId);
                    },
                },
            );
            pulseRewardCounter(selector, stage.kind === "level");
        }

        if (stage.kind === "laurels") {
            displayed.laurels = targetValues.laurels;
            return;
        }
        if (stage.kind === "leader") {
            return;
        }
        if (stage.kind === "crowns") {
            crownsChan = {
                from: displayed.crowns,
                to: targetValues.crowns,
                startMs: vNow,
                durMs: Math.max(1, timing.applyDurationMs),
                done: false,
            };
            return;
        }
        if (stage.kind === "gems") {
            gemsChan = {
                from: displayed.gems,
                to: targetValues.gems,
                startMs: vNow,
                durMs: Math.max(1, timing.applyDurationMs),
                done: false,
            };
            return;
        }
        if (stage.kind === "xp") {
            xpTrack?.classList.add("is-filling");
            xpChan = {
                from: displayed.xp,
                to: firstLevelCap,
                startMs: vNow,
                durMs: Math.max(1, timing.applyDurationMs),
                targetLevel: levelStages.length ? startValues.level : targetValues.level,
                done: false,
            };
            return;
        }
        if (stage.kind === "level") {
            const levelPos = levelStages.indexOf(stage);
            const isFinal = levelPos === levelStages.length - 1;
            const nextCap =
                isFinal || levelPos < 0
                    ? targetValues.xp
                    : Math.min(targetValues.xp, totalXpForLevel(levelStages[levelPos + 1].level));
            const fromXp = Math.max(displayed.xp, totalXpForLevel(stage.level));
            displayed.level = stage.level;
            displayed.xp = fromXp;
            xpTrack?.classList.add("is-filling");
            xpChan = {
                from: fromXp,
                to: nextCap,
                startMs: vNow,
                durMs: Math.max(1, timing.applyDurationMs),
                targetLevel: stage.level,
                done: false,
            };
        }
    }

    function stepFrame(now: number) {
        if (stopped) return;
        if (token !== rewardAnimationToken || root.hidden || document.visibilityState !== "visible") {
            abort();
            return;
        }

        const dt = Math.min(120, Math.max(0, now - lastRealMs));
        lastRealMs = now;

        if (!exiting) {
            virtualTime += dt * speed;
            const vNow = virtualTime;

            // 1. Reveal card amount roll-ups
            for (let i = 0; i < plan.stages.length; i++) {
                if (amountSettled[i]) continue;
                const s = plan.stages[i];
                const item = items[i];
                if (item.stage.kind === "level" || item.stage.kind === "leader") {
                    amountSettled[i] = true;
                    continue;
                }
                if (vNow >= s.countStartMs) {
                    const p = s.countDurationMs > 0 ? Math.min(1, (vNow - s.countStartMs) / s.countDurationMs) : 1;
                    const text = formatRewardCardText(item.stage, p);
                    if (item.amount.textContent !== text) item.amount.textContent = text;
                    if (p >= 1) amountSettled[i] = true;
                }
            }

            // 2. Capture all layout rects in one batch right as launch phase opens
            if (!geometryCaptured && vNow >= plan.launchPhaseStartMs) {
                captureBatchGeometry();
            }

            // 3. Launch cards at scheduled stagger timestamps
            for (let i = 0; i < plan.stages.length; i++) {
                if (launched[i]) continue;
                const s = plan.stages[i];
                if (vNow < s.launchAtMs) continue;
                launched[i] = true;
                if (!geometryCaptured) captureBatchGeometry();
                const item = items[i];
                if (!amountSettled[i]) {
                    const finalText = formatRewardCardText(item.stage, 1);
                    if (item.amount.textContent !== finalText) item.amount.textContent = finalText;
                    amountSettled[i] = true;
                }
                const rAnim = revealAnims[i];
                if (rAnim) {
                    trackedAnims.delete(rAnim);
                    try {
                        rAnim.finish();
                        rAnim.cancel();
                    } catch {}
                    revealAnims[i] = null;
                }
                if (config.hasAudio) playCelebrationSound("fly");
                const selector = item.stage.selector || "";
                void flyRewardCard(
                    { card: item.card, stage: { selector } },
                    token,
                    {
                        duration: s.flyDurationMs,
                        playbackRate: mode === "accelerating" ? speed : 1,
                        fromRect: fromRects[i] ?? null,
                        toRect: selector ? (toRects.get(selector) ?? null) : null,
                        onCreateAnimation: function (anim) {
                            trackedAnims.add(anim);
                        },
                    },
                );
            }

            // 4. Trigger impacts & start value interpolation channels upon card arrival
            let progressionDirty = false;
            for (let i = 0; i < plan.stages.length; i++) {
                if (!launched[i] || landed[i]) continue;
                const s = plan.stages[i];
                if (vNow < s.landAtMs) continue;
                landed[i] = true;
                items[i].card.style.visibility = "hidden";
                triggerArrival(i, items[i].stage, s, vNow);
                progressionDirty = true;
            }

            // 5. Advance active progression channels concurrently (merged cleanly into 1 DOM write)
            for (const [key, chan] of [
                ["crowns", crownsChan],
                ["gems", gemsChan],
            ] as const) {
                if (!chan || chan.done) continue;
                const p = Math.min(1, Math.max(0, (vNow - chan.startMs) / chan.durMs));
                const eased = 1 - Math.pow(1 - p, 3);
                displayed[key] = chan.from + (chan.to - chan.from) * eased;
                if (p >= 1) {
                    displayed[key] = chan.to;
                    chan.done = true;
                }
                progressionDirty = true;
            }
            if (xpChan && !xpChan.done) {
                const p = Math.min(1, Math.max(0, (vNow - xpChan.startMs) / xpChan.durMs));
                const eased = 1 - Math.pow(1 - p, 3);
                displayed.xp = xpChan.from + (xpChan.to - xpChan.from) * eased;
                displayed.level = xpChan.targetLevel;
                if (p >= 1) {
                    displayed.xp = xpChan.to;
                    displayed.level = xpChan.targetLevel;
                    xpChan.done = true;
                    const moreXpOrLevelPending = plan.stages.some(function (s, idx) {
                        return !landed[idx] && (s.kind === "xp" || s.kind === "level");
                    });
                    if (!moreXpOrLevelPending) {
                        xpTrack?.classList.remove("is-filling");
                    }
                }
                progressionDirty = true;
            }

            if (progressionDirty) {
                writeProgression(displayed);
            }

            // 6. Begin exit fade once every reward and level pulse has settled
            if (vNow >= plan.exitAtMs) {
                exiting = true;
                exitElapsedMs = 0;
                xpTrack?.classList.remove("is-filling");
                writeProgression(targetValues);
                if (activeRewardStage) {
                    if (typeof activeRewardStage.animate === "function") {
                        activeRewardStage.dataset.waapiExit = "true";
                        exitAnim = activeRewardStage.animate([{ opacity: 1 }, { opacity: 0 }], {
                            duration: plan.exitDurationMs,
                            easing: "ease-in",
                            fill: "forwards",
                        });
                        if (mode === "accelerating") {
                            try {
                                exitAnim.playbackRate = exitSpeed;
                            } catch {}
                        }
                    } else {
                        activeRewardStage.classList.add("is-exiting");
                    }
                }
            }
        } else {
            const currentExitRate = mode === "accelerating" ? exitSpeed : 1;
            exitElapsedMs += dt * currentExitRate;
            if (exitElapsedMs >= plan.exitDurationMs) {
                finishImmediate();
                return;
            }
        }

        frameId = requestAnimationFrame(stepFrame);
    }

    frameId = requestAnimationFrame(stepFrame);
}

function offerUnlockedSkin(receipts: MenuRewardReceipt[], done: () => void): boolean {
    const skin = menuUi.state?.store?.skins?.find((item) =>
        item.owned && receipts.some((receipt) => receipt.unlocked_skin === item.id),
    );
    if (!skin || !menuUi.state || menuUi.state.selected_skin === skin.id) return false;

    const layer = document.createElement("div");
    const skinId = skin.id;
    const label = skinName(skin);
    layer.dataset.skinReward = skinId;
    layer.className = "sow-menu__overlay is-entering sow-menu__skin-unlock";
    layer.innerHTML =
        "<section class='sow-menu__modal sow-skin-unlock-modal' role='dialog' aria-modal='true' aria-label='" +
        esc(label) +
        "'>" +
        "<div class='sow-menu__modal-head'>" +
        "<div><p class='sow-menu__panel-label'>" +
        esc(SOW_t("store.skins")) +
        "</p><h2>" +
        esc(label) +
        "</h2></div>" +
        "<button class='sow-menu__icon-button' type='button' data-skin-continue aria-label='" +
        esc(SOW_t("menu.close")) +
        "'><svg viewBox='0 0 24 24' width='18' height='18' fill='none' stroke='currentColor' stroke-width='2.4' stroke-linecap='round' aria-hidden='true'><line x1='18' y1='6' x2='6' y2='18'/><line x1='6' y1='6' x2='18' y2='18'/></svg></button>" +
        "</div>" +
        "<div class='sow-skin-unlock__showcase'>" +
        "<div class='sow-store__skin-art'><img " +
        skinIconAttributes(skin.id, asset(skin.asset_path)) +
        " alt='' width='128' height='128'></div>" +
        "</div>" +
        "<div class='sow-skin-unlock__actions'>" +
        "<button class='sow-menu__secondary' type='button' data-skin-continue>" +
        esc(SOW_t("endgame.reward_continue")) +
        "</button>" +
        "<button class='sow-menu__primary sow-skin-unlock__equip' type='button' data-skin-equip>" +
        "<span class='sow-menu__quick-match-sheen' aria-hidden='true'></span>" +
        "<span>" +
        esc(SOW_t("store.equip")) +
        "</span></button></div></section>";
    layer._shell = root.querySelector<HTMLElement>(".sow-menu__shell");
    layer._shellWasInert = Boolean(layer._shell?.inert);
    layer._restoreFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    if (layer._shell) layer._shell.inert = true;
    root.appendChild(layer);
    activeRewardStage = layer;

    function close(equip: boolean) {
        if (equip) requestSkinEquip(skinId);
        done();
    }
    layer.querySelectorAll("[data-skin-continue]").forEach((btn) =>
        btn.addEventListener("click", () => close(false)),
    );
    const equip = layer.querySelector<HTMLButtonElement>("[data-skin-equip]");
    equip?.addEventListener("click", () => close(true));
    layer.addEventListener("keydown", (event) => {
        if (event.key === "Escape") {
            event.stopPropagation();
            close(false);
        }
    });
    equip?.focus({ preventScroll: true });
    return true;
}

function runRewardPresentation(receipts: MenuRewardReceipt[]) {
    if (rewardAnimationRunning) return;
    rewardAnimationRunning = true;
    const token = ++rewardAnimationToken;
    const accountId = menuUi.state && menuUi.state.account_id;
    const ids = receipts.map(function (receipt) {
        return receipt.id;
    });
    const totals = receipts.reduce(
        function (sum, receipt) {
            sum.xp += Math.max(0, Number(receipt.xp) || 0);
            sum.crowns += Math.max(0, Number(receipt.crowns) || 0);
            sum.laurels += Math.max(0, Number(receipt.laurels) || 0);
            sum.gems += Math.max(0, Number(receipt.gems) || 0);
            return sum;
        },
        { xp: 0, crowns: 0, laurels: 0, gems: 0 },
    );
    const unlockedLeaderIds = Array.from(
        new Set(
            receipts.reduce<string[]>(function (acc, receipt) {
                return acc.concat(Array.isArray(receipt.unlocked_leaders) ? receipt.unlocked_leaders : []);
            }, []),
        ),
    ).filter(function (id: string) {
        return /^[a-z][a-z0-9_]{0,63}$/.test(id);
    });
    const leaderStages: RewardStage[] = unlockedLeaderIds.map(function (slug: string): RewardStage {
        const leader = leaderById(slug);
        const name = leader ? leaderDisplayName(leader) : slug.replace(/_/g, " ");
        return {
            kind: "leader",
            amount: 0,
            slug: slug,
            label: SOW_t("heroes.leader_unlocked", { name: name }),
            selector: "[data-nav-screen='heroes']",
        };
    });
    // Achievements no longer ride the currency cards: every unlock gets the
    // full-screen celebration after the reward choreography settles.
    const celebrationSpecs = [
        ...celebrationAchievementSpecs(receipts),
        ...giftCelebrationSpecs(receipts, renderCommunityLinks("sow-celebration__link")),
    ];
    const celebratedMatchIds = Array.from(
        new Set(
            receipts
                .filter(function (receipt) {
                    return (
                        Array.isArray(receipt.unlocked_achievements) &&
                        receipt.unlocked_achievements.length > 0 &&
                        (receipt.id === receipt.match_id ||
                            receipt.id === "verified_bonus:" + receipt.match_id)
                    );
                })
                .map(function (receipt) {
                    return receipt.match_id;
                }),
        ),
    );
    const canonical = progressionFromState();
    const startValues = Object.assign({}, displayedProgression || canonical);
    const gainedLevels = new Set<number>();
    receipts.forEach(function (receipt) {
        if (Number.isSafeInteger(receipt.level_before) && Number.isSafeInteger(receipt.level_after)) {
            for (let level = Number(receipt.level_before) + 1; level <= Number(receipt.level_after); level++)
                gainedLevels.add(level);
        }
    });
    if (
        !receipts.every(function (receipt) {
            return Number.isSafeInteger(receipt.level_before);
        })
    ) {
        for (let level = startValues.level + 1; level <= canonical.level; level++) gainedLevels.add(level);
    }
    const levelStages: RewardStage[] = Array.from(gainedLevels)
        .sort(function (a, b) {
            return a - b;
        })
        .map(function (level): RewardStage {
            return {
                kind: "level",
                amount: level,
                level: level,
                selector: "[data-progression-level-value]",
            };
        });
    const stages: RewardStage[] = [
        { kind: "xp" as const, amount: totals.xp, selector: "[data-progression-xp-value]" },
        { kind: "crowns" as const, amount: totals.crowns, selector: "[data-progression-crowns-value]" },
        { kind: "gems" as const, amount: totals.gems, selector: "[data-progression-gems-value]" },
        // Laurels live in the profile, so their card lands on the player's portrait.
        { kind: "laurels" as const, amount: totals.laurels, selector: ".sow-menu__portrait" },
        ...leaderStages,
        ...levelStages,
    ].filter(function (stage) {
        return stage.kind === "leader" || stage.amount > 0;
    });

    function finish(shown: boolean, skinPresented = false, celebrated = false) {
        if (token !== rewardAnimationToken || !menuUi.state || menuUi.state.account_id !== accountId) return;
        writeProgression(progressionFromState());
        if (shown && !skinPresented) {
            removeRewardStage();
            if (offerUnlockedSkin(receipts, () => finish(true, true))) return;
        }
        if (shown && !celebrated && celebrationSpecs.length) {
            removeRewardStage();
            runCelebrationQueue(celebrationSpecs, celebratedMatchIds, accountId, token, () =>
                finish(true, true, true),
            );
            return;
        }
        rewardAnimationToken += 1;
        rewardAnimationRunning = false;
        removeRewardStage();
        if (!shown) {
            if (document.visibilityState === "visible") maybePresentRewards();
            return;
        }
        ids.forEach(function (id) {
            rewardAnimationShown.add(id);
        });
        acknowledgeShownReceipts(accountId);
        if (!offerRewardDouble(receipts, accountId)) maybePresentRewards();
    }

    if (reducedRewardMotion()) {
        if (!leaderStages.length) {
            finish(true);
            return;
        }
        const staticItems = createRewardStage(
            stages,
            function () {
                finish(true);
            },
            { useWaapiReveal: false },
        );
        staticItems.forEach(function (item: RewardItem) {
            item.amount.textContent = formatRewardCardText(item.stage, 1);
        });
        return;
    }

    runChoreographedStage({
        token,
        stages,
        startValues,
        targetValues: canonical,
        onComplete: finish,
    });
}

interface CelebrationHandlers {
    onContinue: () => void;
    onAgain?: () => void;
}

/** Mounts one celebration poster on the shared reward-stage machinery (curtain, inert chrome, focus). */
function presentCelebration(spec: CelebrationSpec, handlers: CelebrationHandlers) {
    const layer = document.createElement("section");
    layer.className = "sow-menu__reward-stage sow-menu__celebration-stage";
    layer.dataset.celebration = spec.kind;
    layer.setAttribute("role", "dialog");
    layer.setAttribute("aria-modal", "true");
    layer.setAttribute(
        "aria-label",
        spec.kind === "league"
            ? SOW_t("ranked.league_up")
            : spec.kind === "gift"
              ? SOW_t("endgame.gift_title")
              : SOW_t("endgame.achievement_unlocked"),
    );
    layer.innerHTML = buildCelebrationCardMarkup(spec);
    const card = layer.querySelector<HTMLElement>(".sow-celebration__card")!;
    const continueBtn = card.querySelector<HTMLButtonElement>("[data-celebration-continue]")!;
    const againBtn = card.querySelector<HTMLButtonElement>("[data-celebration-again]");
    layer._shell = root.querySelector<HTMLElement>(".sow-menu__shell");
    layer._shellWasInert = Boolean(layer._shell && layer._shell.inert);
    layer._restoreFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    root.appendChild(layer);
    activeRewardStage = layer;
    if (layer._shell && "inert" in layer._shell) layer._shell.inert = true;
    const motion = animateCelebration(card, spec, {
        reduced: reducedRewardMotion(),
        onImpact: function () {
            playCelebrationSound("fanfare");
        },
        onReveal: function () {
            playCelebrationSound("impact");
        },
    });
    rankedStageCleanup = motion.cancel;
    let dismissed = false;
    const dismiss = function (event: Event, play = false) {
        event.preventDefault();
        event.stopPropagation();
        if (dismissed) return;
        dismissed = true;
        continueBtn.disabled = true;
        if (againBtn) againBtn.disabled = true;
        motion.finish();
        removeRewardStage();
        if (play) handlers.onAgain?.();
        else handlers.onContinue();
    };
    continueBtn.addEventListener("click", (event) => dismiss(event));
    againBtn?.addEventListener("click", (event) => dismiss(event, true));
    layer.addEventListener("click", (event) => {
        if (event.target instanceof Element && event.target.closest("button")) return;
        motion.finish();
    });
    layer.addEventListener("keydown", (event) => {
        if (event.key === "Escape") {
            dismiss(event);
            return;
        }
        if (event.key === "Tab" && againBtn) {
            event.preventDefault();
            (document.activeElement === againBtn ? continueBtn : againBtn).focus({ preventScroll: true });
            return;
        }
        if (
            (event.key === " " || event.key === "Enter") &&
            !(event.target instanceof HTMLAnchorElement) &&
            event.target !== continueBtn &&
            event.target !== againBtn
        ) {
            event.preventDefault();
            motion.finish();
        }
    });
    (againBtn || continueBtn).focus({ preventScroll: true });
}

/** Sequential unlock celebrations; the reward flow stays "running" until the queue settles. */
function runCelebrationQueue(
    specs: CelebrationSpec[],
    matchIds: string[],
    accountId: string | null,
    token: number,
    done: () => void,
) {
    let index = 0;
    const showNext = function () {
        if (token !== rewardAnimationToken) return;
        if (index >= specs.length) {
            if (accountId) {
                matchIds.forEach(function (matchId) {
                    markMatchGoalsCelebrated(accountId, matchId);
                });
            }
            done();
            return;
        }
        const spec = specs[index++];
        presentCelebration(spec, { onContinue: showNext });
    };
    showNext();
}

/** League promotion: the big celebration replaces the standard ranked card, same dismiss contract. */
function presentLeagueCelebration(result: RankedResult) {
    const dismissContract = function (play: boolean) {
        if (!menuUi.state) return;
        rankedResultDismissedKey = rankedResultKey(menuUi.state);
        send("dismiss_ranked_result");
        if (play) {
            menuUi.profileOpen = menuUi.storeOpen = menuUi.heroesOpen = menuUi.campaignOpen = false;
            send(result.queue === "RankedFFA" ? "quick_match_ffa" : "quick_match");
        }
    };
    presentCelebration(
        { kind: "league", result, ladder: result.ladder || menuUi.rankedLadder },
        {
            onContinue: () => dismissContract(false),
            onAgain: () => dismissContract(true),
        },
    );
    rankedStageKey = menuUi.state ? rankedResultKey(menuUi.state) : null;
}

function rankedResultKey(state: MenuState) {
    return [state.account_id || "", state.menu_return && state.menu_return.match_id].join(":");
}

function rankedResultKicker(result: RankedResult) {
    if (
        result.queue === "RankedFFA" &&
        Number(result.placement) > 0 &&
        Number(result.total_contenders) >= Number(result.placement)
    ) {
        return SOW_t("lobbies.ranked_ffa_result", {
            place: result.placement,
            total: result.total_contenders,
        });
    }
    if (result.tier_before !== result.tier_after) {
        return result.score_after > result.score_before
            ? SOW_t("lobbies.rank_promoted")
            : SOW_t("ranked.rank_changed");
    }
    return SOW_t(result.queue === "RankedFFA" ? "lobbies.ranked_ffa" : "lobbies.ranked_1v1");
}

function presentRankedResult(result: RankedResult) {
    if (isLeaguePromotion(result)) {
        presentLeagueCelebration(result);
        return;
    }
    const layer = document.createElement("section");
    layer.className = "sow-menu__reward-stage sow-menu__ranked-result-stage";
    layer.setAttribute("role", "dialog");
    layer.setAttribute("aria-modal", "true");
    layer.setAttribute("aria-labelledby", "sow-ranked-result-title");
    const card = document.createElement("div");
    const changed =
        result.tier_before !== result.tier_after || result.division_before !== result.division_after;
    const league = result.tier_before !== result.tier_after;
    const promoted = changed && result.score_after > result.score_before;
    const delta = result.score_after - result.score_before;
    const direction = delta > 0 ? "up" : delta < 0 ? "down" : "flat";
    const kicker = rankedResultKicker(result);
    card.className =
        "sow-menu__ranked-result-card" +
        (promoted && league ? " is-league-up" : "") +
        (changed && !promoted ? " is-rank-down" : "");
    card.dataset.tier = rankTier(result.tier_after || "Nomad");
    card.innerHTML =
        "<header class='sow-ranked__result-header'><span class='sow-ranked__eyebrow'>" +
        esc(kicker) +
        "</span></header><div class='sow-ranked__result-pedestal'><div class='sow-ranked__result-seal'>" +
        "<div class='sow-ranked__old-emblem'>" +
        rankEmblem(result.tier_before || "Nomad", result.division_before) +
        "</div><div data-rank-current-emblem>" +
        rankEmblem(result.tier_after || "Nomad", result.division_after) +
        "</div></div>" +
        "<div class='sow-ranked__rank-ribbon'><h2 id='sow-ranked-result-title' class='sow-menu__ranked-result-rank' data-rank-name>" +
        esc(rankName(result.tier_after || "Nomad", result.division_after)) +
        "</h2></div>" +
        "</div>" +
        "<div class='sow-ranked__score-vault'><div class='sow-ranked__score-main'><strong class='sow-ranked__points' data-rank-score>" +
        esc(SOW_t("lobbies.rank_score", { score: result.score_after })) +
        "</strong><span class='sow-menu__ranked-result-change' data-direction='" +
        direction +
        "'>" +
        esc((delta > 0 ? "+" : "") + delta) +
        "</span></div>" +
        "</div>" +
        rankProgressMarkup(result.score_after, result.ladder || menuUi.rankedLadder) +
        "<div class='sow-ranked__actions'><button type='button' class='sow-menu__primary' data-ranked-again>" +
        esc(SOW_t("ranked.play_again")) +
        "</button><button type='button' class='sow-menu__secondary' data-ranked-continue>" +
        esc(SOW_t("lobbies.rank_continue")) +
        "</button></div>";
    const again = card.querySelector<HTMLButtonElement>("[data-ranked-again]")!;
    const close = card.querySelector<HTMLButtonElement>("[data-ranked-continue]")!;
    let dismissed = false;
    let motion: ReturnType<typeof animateRankResult> | null = null;
    const dismiss = function (event: Event, play = false) {
        event.preventDefault();
        event.stopPropagation();
        if (dismissed || !menuUi.state) return;
        dismissed = true;
        again.disabled = close.disabled = true;
        motion?.finish();
        rankedResultDismissedKey = rankedResultKey(menuUi.state);
        send("dismiss_ranked_result");
        removeRewardStage();
        if (play) {
            menuUi.profileOpen = menuUi.storeOpen = menuUi.heroesOpen = menuUi.campaignOpen = false;
            send(result.queue === "RankedFFA" ? "quick_match_ffa" : "quick_match");
        }
    };
    again.addEventListener("click", (event) => dismiss(event, true));
    close.addEventListener("click", (event) => dismiss(event));
    layer.addEventListener("click", (event) => {
        if (event.target instanceof Element && event.target.closest("button")) return;
        motion?.accelerate();
    });
    layer.addEventListener("keydown", (event) => {
        if (event.key === "Escape") dismiss(event);
        if (event.key === "Tab") {
            event.preventDefault();
            (document.activeElement === again ? close : again).focus({ preventScroll: true });
        }
    });
    layer.appendChild(card);
    layer._shell = root.querySelector<HTMLElement>(".sow-menu__shell");
    layer._shellWasInert = Boolean(layer._shell && layer._shell.inert);
    layer._restoreFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    root.appendChild(layer);
    activeRewardStage = layer;
    rankedStageKey = menuUi.state ? rankedResultKey(menuUi.state) : null;
    if (layer._shell && "inert" in layer._shell) layer._shell.inert = true;
    motion = animateRankResult(card, result, reducedRewardMotion);
    rankedStageCleanup = motion.cancel;
    again.focus({ preventScroll: true });
}

const VERIFIED_BONUS_PREFIX = "verified_bonus:";
const rewardDoubleOffered = new Set<string>();

// One rewarded-video offer per verified public match: it pays the match's
// crowns and gems again. Continue and the video button share size and
// placement (Poki and CrazyGames rules); portals without rewarded video,
// such as Jest, report it unavailable and never show the offer.
function offerRewardDouble(receipts: MenuRewardReceipt[], accountId: string | null): boolean {
    if (!accountId || !isRewardedAdAvailable()) return false;
    const bonus = receipts
        .filter(function (receipt) {
            return typeof receipt.id === "string" && receipt.id.indexOf(VERIFIED_BONUS_PREFIX) === 0;
        })
        .pop();
    if (!bonus || rewardDoubleOffered.has(bonus.match_id)) return false;
    const all = (menuUi.state && menuUi.state.reward_receipts) || [];
    const already = all.some(function (receipt) {
        return receipt.id === "ad_double:" + bonus.match_id;
    });
    const participation = all.find(function (receipt) {
        return receipt.id === bonus.match_id;
    });
    const crowns = (Number(bonus.crowns) || 0) + (Number(participation && participation.crowns) || 0);
    const gems = (Number(bonus.gems) || 0) + (Number(participation && participation.gems) || 0);
    if (already || crowns + gems <= 0) return false;
    rewardDoubleOffered.add(bonus.match_id);
    const layer = document.createElement("div");
    layer.className = "sow-menu__overlay sow-menu__reward-double";
    const amounts =
        "<span class='sow-menu__reward-double-amounts'>" +
        (crowns > 0
            ? "<span><img src='" + esc(currencyAsset("crown")) + "' alt=''>+" + crowns + "</span>"
            : "") +
        (gems > 0 ? "<span><img src='" + esc(currencyAsset("gem")) + "' alt=''>+" + gems + "</span>" : "") +
        "</span>";
    layer.innerHTML =
        "<section class='sow-menu__modal' role='dialog' aria-modal='true' aria-label='" +
        esc(SOW_t("endgame.reward_double_title")) +
        "'><h2>" +
        esc(SOW_t("endgame.reward_double_title")) +
        "</h2><p>" +
        esc(SOW_t("endgame.reward_double_body")) +
        "</p>" +
        amounts +
        "<div class='sow-menu__reward-double-actions'>" +
        "<button class='sow-menu__secondary' type='button' data-reward-double='continue'>" +
        esc(SOW_t("endgame.reward_continue")) +
        "</button><button class='sow-menu__secondary' type='button' data-reward-double='watch'>" +
        "<svg class='sow-menu__reward-double-video' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linejoin='round' aria-hidden='true'><rect x='2' y='5' width='14' height='14' rx='2'/><path d='m16 10 6-4v12l-6-4z'/></svg>" +
        esc(SOW_t("endgame.reward_double_watch")) +
        "</button></div></section>";
    const close = function () {
        layer.remove();
        maybePresentRewards();
    };
    layer.addEventListener("click", function (event) {
        const choice =
            event.target instanceof Element
                ? event.target.closest<HTMLElement>("[data-reward-double]")
                : null;
        if (!choice) return;
        event.preventDefault();
        event.stopPropagation();
        if (choice.dataset.rewardDouble !== "watch") {
            close();
            return;
        }
        layer.querySelectorAll("button").forEach(function (button) {
            button.disabled = true;
        });
        window.SOW_portalRewardedBreak!().then(function (watched) {
            if (watched && menuUi.state && menuUi.state.account_id === accountId)
                send("double_match_reward", { account_id: accountId, match_id: bonus.match_id });
            close();
        });
    });
    root.appendChild(layer);
    layer.querySelector<HTMLElement>("[data-reward-double='continue']")?.focus({ preventScroll: true });
    return true;
}

function currentMatchGoalSummary(): MatchGoalSummary | null {
    const accountId = menuUi.state?.account_id || "";
    if (!accountId) return null;
    const receipts = menuUi.state?.reward_receipts || noMatchGoalReceipts;
    if (
        matchGoalSummaryCache &&
        matchGoalSummaryCache.accountId === accountId &&
        matchGoalSummaryCache.receipts === receipts
    )
        return matchGoalSummaryCache.summary;
    const summary = latestMatchGoalSummary(receipts);
    matchGoalSummaryCache = { accountId, receipts, summary };
    return summary;
}

function matchGoalAchievementCatalog(summary: MatchGoalSummary): Map<string, MatchGoalAchievement> {
    const ids = new Set(summary.unlockedIds);
    summary.advances.forEach((advance) => ids.add(advance.achievement_id));
    const catalog = new Map<string, MatchGoalAchievement>();
    for (const id of ids) {
        const definition = getAchievementDefinition(id);
        if (!definition) continue;
        const enriched = enrichAchievement(definition, { isOwnProfile: true });
        catalog.set(id, {
            id,
            title: enriched.localizedTitle,
            points: definition.points,
            target: definition.target,
            chainId: enriched.chainKey,
        });
    }
    return catalog;
}

function matchGoalChainLabel(chainId: string): string {
    const meta = matchGoalChainMeta(chainId);
    if (meta.heroSlug) {
        if (meta.heroSlug === "random") return SOW_t(meta.labelKey);
        const leader = leaderById(meta.heroSlug);
        const name = leader ? leaderDisplayName(leader) : meta.heroSlug.replace(/_/g, " ");
        return name + " · " + SOW_t(meta.labelKey);
    }
    return SOW_t(meta.labelKey);
}

function matchGoalIconMarkup(highlight: MatchGoalHighlight): string {
    const meta = matchGoalChainMeta(highlight.chainId);
    if (meta.heroSlug) {
        const hero = leaderById(meta.heroSlug);
        const heroArt =
            hero &&
            hero.id.replace(/[^a-z0-9]/gi, "").toLowerCase() ===
                meta.heroSlug.replace(/[^a-z0-9]/gi, "").toLowerCase()
                ? leaderArtSlug(hero)
                : "";
        if (/^[a-z0-9_]+$/.test(heroArt)) {
            return (
                "<span class='sow-match-goals-toast__icon sow-match-goals-toast__icon--hero'>" +
                "<img class='sow-match-goals-toast__avatar' " +
                avatarImageAttribute(asset("gameplay/avatars/" + heroArt + ".webp")) +
                " alt='' aria-hidden='true' decoding='async'>" +
                "</span>"
            );
        }
    }
    const glyphName = meta.iconKind === "hero" ? "solo" : meta.iconKind;
    const glyph = menuIcon(glyphName, "sow-match-goals-toast__svg") || menuIcon("cup", "sow-match-goals-toast__svg");
    return (
        "<span class='sow-match-goals-toast__icon sow-match-goals-toast__icon--glyph' aria-hidden='true'>" +
        glyph +
        "</span>"
    );
}

function dismissMatchGoalToast(): void {
    if (matchGoalToastTimer !== null) window.clearTimeout(matchGoalToastTimer);
    matchGoalToastTimer = null;
    if (matchGoalVisibilityHandler) {
        document.removeEventListener("visibilitychange", matchGoalVisibilityHandler);
        matchGoalVisibilityHandler = null;
    }
    if (activeMatchGoalToast) {
        activeMatchGoalToast.remove();
        activeMatchGoalToast = null;
    }
}

function goalToastRow(highlight: MatchGoalHighlight): string {
    const { advance, achievement } = highlight;
    const isUnlocked = highlight.kind === "unlock";
    const target = advance ? advance.target : highlight.target;
    const before = advance ? advance.before : highlight.progressBefore;
    const after = advance ? advance.after : highlight.progressAfter;
    const previous = advance ? advance.previous : highlight.previousTarget;
    const amount = Math.max(0, after - before);
    const span = Math.max(1, target - previous);
    const beforePct = isUnlocked ? 0 : Math.max(0, Math.min(100, ((before - previous) / span) * 100));
    const afterPct = isUnlocked ? 100 : Math.max(beforePct, Math.min(100, ((after - previous) / span) * 100));
    const deltaPct = isUnlocked ? 100 : Math.max(0, afterPct - beforePct);
    const status = isUnlocked
        ? "<span class='sow-match-goals-toast__unlocked'>" +
          esc(SOW_t("profile.match_goals_unlocked")) +
          "</span>"
        : "<b class='sow-match-goals-toast__count'>" +
          esc(formatCompactNumber(Math.min(after, target))) +
          "/" +
          esc(formatCompactNumber(target)) +
          " <i>+" +
          esc(formatCompactNumber(amount)) +
          "</i></b>";
    return (
        "<li class='sow-match-goals-toast__item" +
        (isUnlocked ? " is-unlocked" : "") +
        "'><div class='sow-match-goals-toast__row'>" +
        matchGoalIconMarkup(highlight) +
        "<div class='sow-match-goals-toast__body'>" +
        "<div class='sow-match-goals-toast__meta'><small>" +
        esc(matchGoalChainLabel(highlight.chainId)) +
        "</small>" +
        status +
        "</div><strong>" +
        esc(achievement.title) +
        "</strong></div>" +
        "</div><div class='sow-match-goals-toast__meter" +
        (isUnlocked ? " is-unlocked" : "") +
        "'><i style='width:" +
        beforePct.toFixed(2) +
        "%'></i><b style='inset-inline-start:" +
        beforePct.toFixed(2) +
        "%;width:" +
        deltaPct.toFixed(2) +
        "%'></b></div></li>"
    );
}

function toastOverlapsControl(toast: HTMLElement): boolean {
    const rect = toast.getBoundingClientRect();
    const controls = root.querySelectorAll<HTMLElement>(
        "button, a[href], input, select, textarea, [role='button']",
    );
    for (const control of controls) {
        if (toast.contains(control) || !control.getClientRects().length) continue;
        const style = window.getComputedStyle(control);
        if (style.visibility === "hidden" || style.display === "none") continue;
        const other = control.getBoundingClientRect();
        if (
            Math.min(rect.right, other.right) - Math.max(rect.left, other.left) > 8 &&
            Math.min(rect.bottom, other.bottom) - Math.max(rect.top, other.top) > 8
        )
            return true;
    }
    return false;
}

function placeMatchGoalToast(toast: HTMLElement, compactLandscape: boolean): boolean {
    const dock = root.querySelector<HTMLElement>(".sow-menu__nav-dock");
    const dockRect = dock?.getBoundingClientRect();
    const dockAbove = dockRect && dockRect.height > 0 && dockRect.width > window.innerWidth * 0.65;
    const bottom = dockAbove ? Math.max(12, window.innerHeight - dockRect.top + 10) : 18;
    const header = root.querySelector<HTMLElement>(".sow-menu__topbar");
    const top = (header?.getBoundingClientRect().bottom || 0) + 12;
    const placements = dockAbove
        ? [
              { left: 14, right: "auto", top: "auto", bottom },
              { left: "auto", right: 14, top: "auto", bottom },
          ]
        : [
              { left: 14, right: "auto", top: "auto", bottom },
              { left: "auto", right: 14, top: "auto", bottom },
              { left: 14, right: "auto", top, bottom: "auto" },
              { left: "auto", right: 14, top, bottom: "auto" },
          ];
    for (const placement of placements) {
        toast.style.left = typeof placement.left === "number" ? placement.left + "px" : placement.left;
        toast.style.right = typeof placement.right === "number" ? placement.right + "px" : placement.right;
        toast.style.top = typeof placement.top === "number" ? placement.top + "px" : placement.top;
        toast.style.bottom = typeof placement.bottom === "number" ? placement.bottom + "px" : placement.bottom;
        if (!toastOverlapsControl(toast)) return true;
    }
    return !compactLandscape && !toastOverlapsControl(toast);
}

function showMatchGoalToast(
    accountId: string,
    summary: MatchGoalSummary,
    highlights: MatchGoalHighlight[],
): void {
    dismissMatchGoalToast();
    const compactLandscape =
        window.matchMedia("(orientation: landscape) and (max-height: 680px)").matches;
    const toast = document.createElement("section");
    toast.className = "sow-match-goals-toast";
    toast.dataset.accountId = accountId;
    toast.dataset.matchId = summary.matchId;
    toast.dataset.compactLandscape = String(compactLandscape);
    toast.setAttribute("role", "status");
    toast.setAttribute("aria-live", "polite");
    toast.setAttribute("aria-atomic", "true");
    const headerIcon = menuIcon("cup", "sow-match-goals-toast__head-svg");
    const closeIcon =
        "<svg class='sow-match-goals-toast__close-svg' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2.4' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M18 6 6 18M6 6l12 12'/></svg>";
    const reviewArrow =
        "<svg class='sow-match-goals-toast__review-arrow' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2.4' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M5 12h14'/><path d='m13 6 6 6-6 6'/></svg>";
    toast.innerHTML =
        "<header class='sow-match-goals-toast__head'>" +
        "<div class='sow-match-goals-toast__title-group'>" +
        "<span class='sow-match-goals-toast__head-badge' aria-hidden='true'>" +
        headerIcon +
        "</span><strong>" +
        esc(SOW_t("profile.match_goals_toast_title")) +
        "</strong></div>" +
        "<button class='sow-match-goals-toast__close' type='button' data-match-goals-dismiss aria-label='" +
        esc(SOW_t("profile.match_goals_dismiss")) +
        "'>" +
        closeIcon +
        "</button></header><ul class='sow-match-goals-toast__list'>" +
        highlights.map(goalToastRow).join("") +
        "</ul><footer class='sow-match-goals-toast__foot'>" +
        "<button class='sow-match-goals-toast__review' type='button' data-match-goals-review><span>" +
        esc(
            SOW_t("profile.match_goals_view", {
                count: Math.max(summary.advances.length, summary.unlockedIds.length),
            }),
        ) +
        "</span>" +
        reviewArrow +
        "</button></footer><div class='sow-match-goals-toast__timer' aria-hidden='true'><i></i></div>";
    toast.classList.add("is-paused");
    root.appendChild(toast);
    if (!placeMatchGoalToast(toast, compactLandscape)) {
        toast.remove();
        return;
    }
    activeMatchGoalToast = toast;

    let remaining = 9_000;
    let startedAt = 0;
    let timer: number | null = null;
    const timerBar = toast.querySelector<HTMLElement>(".sow-match-goals-toast__timer i");
    if (timerBar) timerBar.style.animationDuration = remaining + "ms";
    const pause = function () {
        if (timer === null) return;
        window.clearTimeout(timer);
        timer = null;
        matchGoalToastTimer = null;
        remaining = Math.max(0, remaining - (performance.now() - startedAt));
        toast.classList.add("is-paused");
    };
    const resume = function () {
        if (
            timer !== null ||
            toast.matches(":hover") ||
            toast.contains(document.activeElement) ||
            document.visibilityState !== "visible"
        )
            return;
        toast.classList.remove("is-paused");
        startedAt = performance.now();
        timer = window.setTimeout(() => dismissMatchGoalToast(), remaining);
        matchGoalToastTimer = timer;
    };
    matchGoalVisibilityHandler = function () {
        if (document.visibilityState === "visible") resume();
        else pause();
    };
    toast.addEventListener("pointerenter", pause);
    toast.addEventListener("pointerleave", resume);
    toast.addEventListener("focusin", pause);
    toast.addEventListener("focusout", function (event) {
        if (!(event.relatedTarget instanceof Node) || !toast.contains(event.relatedTarget)) resume();
    });
    toast.addEventListener("keydown", function (event) {
        if (event.key === "Escape") {
            event.preventDefault();
            dismissMatchGoalToast();
        }
    });
    document.addEventListener("visibilitychange", matchGoalVisibilityHandler);
    toast.querySelector<HTMLButtonElement>("[data-match-goals-dismiss]")?.addEventListener("click", () => {
        dismissMatchGoalToast();
    });
    toast.querySelector<HTMLButtonElement>("[data-match-goals-review]")?.addEventListener("click", () => {
        dismissMatchGoalToast();
        openProfile(null);
        menuUi.profileTab = "achievements";
        render();
        focusFirstClaimableAchievement();
    });
    resume();
}

/** Guidance: focus the first claimable achievement card when the codex opens.
 * The codex may load asynchronously, so retry briefly before falling back to
 * the match-goals anchor. */
function focusFirstClaimableAchievement(attempt = 0): void {
    const claim = root.querySelector<HTMLElement>("[data-command='claim_achievement']");
    if (claim) {
        claim.focus({ preventScroll: true });
        return;
    }
    if (attempt === 0) {
        root.querySelector<HTMLElement>("#sow-profile-last-match-goals")?.focus({ preventScroll: true });
    }
    if (attempt < 3 && menuUi.profileTab === "achievements" && menuUi.profileOpen) {
        window.setTimeout(() => focusFirstClaimableAchievement(attempt + 1), 300);
    }
}

function maybePresentMatchGoalToast(): void {
    const accountId = menuUi.state?.account_id;
    const summary = currentMatchGoalSummary();
    if (!accountId || !summary || hasHandledMatchGoalToast(accountId, summary.matchId)) return;
    if (hasViewedMatchGoals(accountId, summary.matchId)) {
        markMatchGoalToastHandled(accountId, summary.matchId);
        return;
    }
    if (!menuFlow.canGuide() || saveProgress.holdsGuides() || menuUi.settingsOpen) return;

    markMatchGoalToastHandled(accountId, summary.matchId);
    const guideVisible = Boolean(window.SOW_menu_guide?.active);
    const directDestination = Boolean(
        menuUi.state?.menu_return?.requested_screen &&
            menuUi.state.menu_return.requested_screen !== "home",
    );
    if (
        root.hidden ||
        document.visibilityState !== "visible" ||
        currentScreen() !== "home" ||
        guideVisible ||
        directDestination ||
        activeRewardStage ||
        rewardAnimationRunning ||
        menuUi.profileOpen ||
        menuUi.storeOpen ||
        menuUi.heroesOpen ||
        menuUi.campaignOpen ||
        menuUi.authModalOpen ||
        menuUi.missionsModalOpen ||
        menuUi.purchaseModal
    )
        return;
    const highlights = selectMatchGoalHighlights(summary, matchGoalAchievementCatalog(summary));
    // Unlocks already honored by the celebration screen; the toast keeps progress-only highlights.
    const visibleHighlights = hasCelebratedMatchGoals(accountId, summary.matchId)
        ? highlights.filter((highlight) => highlight.kind !== "unlock")
        : highlights;
    if (visibleHighlights.length) showMatchGoalToast(accountId, summary, visibleHighlights);
}

function syncMatchGoalProfileBadge(): void {
    const accountId = menuUi.state?.account_id;
    const summary = currentMatchGoalSummary();
    const unseen = Boolean(
        accountId &&
            summary &&
            (summary.advances.length || summary.unlockedIds.length) &&
            !hasViewedMatchGoals(accountId, summary.matchId),
    );
    const claimable = menuUi.state?.claimable_achievements;
    const rewardsReady = Boolean(accountId && Array.isArray(claimable) && claimable.length);
    const button = root.querySelector<HTMLElement>(
        ".sow-menu__main-nav-item[data-nav-screen='profile']",
    );
    if (!button) return;
    button.classList.toggle("has-unseen-match-goals", unseen);
    button.classList.toggle("has-claimable-rewards", rewardsReady);
    let marker = button.querySelector<HTMLElement>(".sow-menu__nav-marker");
    if (!marker) {
        marker = document.createElement("span");
        marker.className = "sow-menu__nav-marker";
        marker.setAttribute("aria-hidden", "true");
        button.appendChild(marker);
    }
    marker.hidden = !(unseen || rewardsReady);
    const label = SOW_t("menu.profile");
    const suffix = rewardsReady
        ? SOW_t("missions.directive_ready") || "Reward Ready!"
        : unseen
          ? SOW_t("profile.match_goals_new")
          : "";
    button.setAttribute("aria-label", suffix ? label + ", " + suffix : label);
}

function maybePresentRewards() {
    if (!menuUi.state) return;
    if (
        rankedStageKey &&
        (menuUi.state.phase !== "MainMenu" || rankedStageKey !== rankedResultKey(menuUi.state))
    )
        removeRewardStage();
    const pending = pendingRewardReceipts().filter(function (receipt) {
        return !rewardAnimationShown.has(receipt.id);
    });
    menuFlow.update(menuUi.state, {
        visible: !root.hidden && document.visibilityState === "visible",
        ready: rewardPresentationReady,
        running: rewardAnimationRunning,
        receipts: pending,
        screen: currentScreen(),
    });
    saveProgress.update();
    const guide = window.SOW_menu_guide;
    if (guide) guide.update(menuUi.state, menuGuideFacts());
    syncMatchGoalProfileBadge();
    if (
        activeMatchGoalToast &&
        (activeMatchGoalToast.dataset.accountId !== menuUi.state.account_id ||
            saveProgress.holdsGuides() ||
            root.hidden ||
            currentScreen() !== "home" ||
            menuUi.profileOpen ||
            menuUi.storeOpen ||
            menuUi.settingsOpen ||
            menuUi.authModalOpen ||
            menuUi.missionsModalOpen ||
            Boolean(window.SOW_menu_guide?.active))
    )
        dismissMatchGoalToast();
    if (menuFlow.canPresent() && !rewardAnimationRunning && pending.length) {
        ensureProgressionDisplay();
        runRewardPresentation(menuFlow.presentable(pending));
        return;
    }
    const rankedResult = menuUi.state.menu_return && menuUi.state.menu_return.ranked_result;
    const rankedKey = rankedResultKey(menuUi.state);
    if (
        menuFlow.canPresentRanked() &&
        rankedResult &&
        !activeRewardStage &&
        rankedResultDismissedKey !== rankedKey
    ) {
        presentRankedResult(rankedResult);
        return;
    }
    if (menuUi.state.phase === "MainMenu") acknowledgeShownReceipts(menuUi.state.account_id);
    const destination = menuFlow.takeDestination();
    if (destination === "store" && portalOffersStore()) {
        menuUi.storeOpen = true;
        render();
        return;
    }
    maybePresentMatchGoalToast();
}

function menuGuideFacts() {
    const profileStats = menuUi.state?.profile_stats;
    return {
        screen: currentScreen(),
        missionsOpen: Boolean(menuUi.missionsModalOpen),
        settingsOpen: Boolean(menuUi.settingsOpen),
        heroInfoOpen: Boolean(menuUi.heroInfoOpen),
        authModalOpen: Boolean(menuUi.authModalOpen),
        skinPickerOpen: Boolean(menuUi.skinPickerOpen),
        skinPreviewOpen: Boolean(menuUi.skinPreviewId),
        missionsTab: menuUi.activeMissionsTab || "onboarding",
        mapPickerOpen: menuUi.createMapPickerOpen,
        passwordOpen: menuUi.passwordLobbyId != null,
        profileOpen: Boolean(menuUi.profileOpen),
        storeOpen: Boolean(menuUi.storeOpen),
        purchaseModalOpen: Boolean(menuUi.purchaseModal),
        level: Number(menuUi.state?.level || 1),
        matchesPlayed: Number(profileStats?.matches_played || 0),
        rankedMatches: Number(profileStats?.ranked_matches || 0),
    };
}

function updateDynamic() {
    if (!menuUi.state) return;
    const reduced = reducedRewardMotion();
    if (root.dataset.reducedMotion !== String(reduced)) root.dataset.reducedMotion = String(reduced);
    menuMusicSyncSpectrum();
    if (root.hidden) return;
    ensureProgressionDisplay();
    if (
        reduced &&
        (progressionAnimationTarget ||
            (rewardAnimationRunning &&
                !activeRewardStage?.dataset.skinReward &&
                !activeRewardStage?.dataset.celebration))
    ) {
        cancelRewardAnimation();
        writeProgression(progressionFromState());
    }
    const pendingRewards = pendingRewardReceipts().filter(function (receipt) {
        return !rewardAnimationShown.has(receipt.id);
    });
    const holdBundleGems =
        menuUi.purchaseModal && menuUi.purchaseModal.type === "bundle" && !menuUi.purchaseModal.gemPresented;
    if (!rewardAnimationRunning && !pendingRewards.length) {
        const canonical = progressionFromState();
        const currentProgression = displayedProgression || progressionFromState();
        const changed =
            canonical.xp !== currentProgression.xp ||
            canonical.level !== currentProgression.level ||
            canonical.crowns !== currentProgression.crowns ||
            canonical.laurels !== currentProgression.laurels ||
            canonical.gems !== currentProgression.gems;
        const sameTarget =
            progressionAnimationTarget &&
            canonical.xp === progressionAnimationTarget.xp &&
            canonical.level === progressionAnimationTarget.level &&
            canonical.crowns === progressionAnimationTarget.crowns &&
            canonical.laurels === progressionAnimationTarget.laurels &&
            canonical.gems === progressionAnimationTarget.gems;
        if (changed && !sameTarget && !holdBundleGems) {
            if (reduced || document.visibilityState !== "visible")
                writeProgression(canonical);
            else animateProgressionTo(canonical, 900, ++rewardAnimationToken);
        }
    }
    if (menuUi.settingsOpen) {
        const overlay = root.querySelector<HTMLElement>("[data-menu-overlay='settings']");
        if (overlay) updateSettingsControls(overlay, menuUi.state);
    }
    const panel = activeScreenPanel();
    if (panel?.dataset.screenPanel === "queue") updateQueueView(panel, reduced);
    maybePresentRewards();
}

function updateSettingsControls(overlay: HTMLElement, state: MenuState) {
    const settings = state.settings;
    const musicInput = overlay.querySelector<HTMLInputElement>("[data-setting='music_volume']");
    const sfxInput = overlay.querySelector<HTMLInputElement>("[data-setting='sfx_volume']");
    const freeZoomInput = overlay.querySelector<HTMLInputElement>("[data-setting='free_zoom_out']");
    const fpsPingInput = overlay.querySelector<HTMLInputElement>("[data-setting='show_fps_ping']");
    const devToolsInput = overlay.querySelector<HTMLInputElement>("[data-setting='show_dev_tools']");
    const menuTipsInput = overlay.querySelector<HTMLInputElement>("[data-setting='menu_tips']");
    for (const [sliderInput, rawVal, badgeKey] of [
        [musicInput, settings.music_volume, "music_vol"],
        [sfxInput, settings.sfx_volume, "sfx_vol"],
    ] as const) {
        const interacting =
            isDraggingSettingsSlider ||
            (sliderInput &&
                (document.activeElement === sliderInput ||
                    sliderInput.matches(":active") ||
                    activeMenuPointerId !== null));
        if (sliderInput && !interacting) {
            sliderInput.value = String(rawVal == null ? 0.8 : rawVal);
        }
        const badge = overlay.querySelector<HTMLElement>("[data-val-for='" + badgeKey + "']");
        if (badge && sliderInput) {
            const pct = Math.round(Number(sliderInput.value) * 100);
            if (badge.textContent !== pct + "%") badge.textContent = pct + "%";
            sliderInput.style.setProperty("--sow-slider-fill", pct + "%");
            sliderInput.style.setProperty("--sow-music-fill", pct + "%");
        }
    }
    const graphicsQuality = overlay.querySelector<HTMLInputElement>("[data-setting='graphics_quality']");
    const resolvedQuality =
        settings.graphics_quality === "low" || settings.graphics_quality === "medium" || settings.graphics_quality === "high"
            ? settings.graphics_quality
            : settings.terrain_relief === false
              ? "low"
              : "medium";
    // The dropdown's hidden input holds the value; syncDropdownScope redraws its label.
    // Skip while the user works inside that dropdown.
    if (
        graphicsQuality &&
        graphicsQuality.value !== resolvedQuality &&
        !graphicsQuality.closest("[data-control-dropdown]")?.contains(document.activeElement)
    ) {
        graphicsQuality.value = resolvedQuality;
        syncDropdownScope(overlay, menuUi.dropdownOpenKey);
    }
    const graphicsHint = overlay.querySelector<HTMLElement>("[data-setting-hint='graphics_quality']");
    if (graphicsHint) graphicsHint.hidden = !settings.graphics_textures_pending;
    if (fpsPingInput && document.activeElement !== fpsPingInput)
        fpsPingInput.checked = settings.show_fps_ping === true;
    if (devToolsInput && document.activeElement !== devToolsInput)
        devToolsInput.checked = Boolean(settings.show_dev_tools);
    if (freeZoomInput && document.activeElement !== freeZoomInput)
        freeZoomInput.checked = Boolean(settings.free_zoom_out);
    if (menuTipsInput && document.activeElement !== menuTipsInput)
        menuTipsInput.checked = !state.menu_tips_disabled;
}

function updateQueueView(panel: HTMLElement, reduced: boolean) {
    const timer = panel.querySelector<HTMLElement>("[data-live-countdown]");
    const lobby = joinedLobby();
    if (timer) {
        const cd = formatQueueCountdown(lobby);
        timer.classList.toggle("is-urgent", cd.urgent);
        timer.classList.toggle("is-counting", cd.counting);
        timer.classList.toggle("is-preparing", cd.preparing);
        timer.classList.toggle("is-connecting", cd.connecting);
        const timerText = timer.querySelector<HTMLElement>("[data-live-countdown-text]") || timer;
        syncOdometerValue(timerText, cd.text, {
            dir: -1,
            reduced,
        });
    }
    updateQueueRoster(panel, lobby);
    updateQueueDownloadProgress(panel, lobby);
    updateRankedQueue(panel);
}

document.addEventListener(
    "error",
    (event) => {
        const image = event.target;
        if (!(image instanceof HTMLImageElement)) return;
        const emblem = image.closest(".sow-ranked__emblem");
        if (!emblem) return;
        const failedSrc = image.getAttribute("src");
        if (failedSrc) image.dataset.patchFailedSrc = failedSrc;
        image.hidden = true;
        emblem.classList.add("is-missing");
    },
    true,
);

let leaderDebounceTimer: ReturnType<typeof setTimeout> | null = null;
let pendingDebouncedSelection: { preferRandom: boolean; leaderId: string | null } | null = null;

export function flushLeaderPersist() {
    if (leaderDebounceTimer) {
        clearTimeout(leaderDebounceTimer);
        leaderDebounceTimer = null;
    }
    if (pendingDebouncedSelection) {
        const selection = pendingDebouncedSelection;
        pendingDebouncedSelection = null;
        if (selection.preferRandom) {
            send("set_random_leader");
        } else if (selection.leaderId) {
            send("set_leader", { leader_id: selection.leaderId });
        }
    }
}

export function scheduleLeaderPersist(preferRandom: boolean, leaderId: string | null) {
    if (leaderDebounceTimer) {
        clearTimeout(leaderDebounceTimer);
        leaderDebounceTimer = null;
    }
    pendingDebouncedSelection = { preferRandom, leaderId };
    leaderDebounceTimer = setTimeout(function () {
        flushLeaderPersist();
    }, 1000);
}

window.addEventListener("pagehide", function () {
    menuMusic.pageHidden = true;
    menuMusicPauseForPage();
    flushLeaderPersist();
});

// Portal exit flow (Jest lifecycle.onExitRequested): persist pending picks
// without pausing anything, since the player may still cancel the exit.
window.addEventListener("sow:portal-exit-requested", flushLeaderPersist);

window.addEventListener("pageshow", function () {
    if (!menuMusic.pageHidden) return;
    menuMusic.pageHidden = false;
    syncMenuMusic(menuMusic.state, false);
    menuMusicSyncSpectrum();
});

root.addEventListener("error", function (event) {
    const image = event.target;
    if (!(image instanceof HTMLImageElement)) return;
    const fallback = image.dataset.mapPreviewFallback;
    if (!fallback) return;
    const failedSrc = image.getAttribute("src");
    if (failedSrc) image.dataset.patchFailedSrc = failedSrc;
    delete image.dataset.mapPreviewFallback;
    image.src = fallback;
}, true);

const PROFILE_TAB_ORDER = ["overview", "leaders", "history", "achievements", "victories"] as const;
const HERO_INFO_TAB_ORDER = ["overview", "biography", "achievements"] as const;
const MISSIONS_TAB_ORDER = ["onboarding", "daily", "weekly"] as const;

function isRtlDoc(): boolean {
    return typeof document !== "undefined" && document.documentElement?.dir === "rtl";
}

installSurfaceHoverPressAudio(root);

root.addEventListener("click", function (event) {
    if (menuUi.state && menuUi.state.phase === "MainMenu") syncMenuMusic(menuUi.state, true);
    const clickedElement = event.target instanceof Element ? event.target : null;
    if (!clickedElement) return;
    const purchaseOverlay = clickedElement.closest("[data-menu-overlay='purchase']");
    if (purchaseOverlay && clickedElement === purchaseOverlay) {
        if (typeof canDismissPurchaseModal === "function" && !canDismissPurchaseModal()) return;
        playUiCue(AudioCue.UiModalClose);
        if (typeof dismissPurchaseModal === "function") dismissPurchaseModal();
        else {
            menuUi.purchaseModal = null;
            menuUi.purchaseIntent = null;
        }
        syncOverlaysOnly();
        return;
    }
    const skinPickerOverlay = clickedElement.closest("[data-menu-overlay='skin-picker']");
    if (skinPickerOverlay && clickedElement === skinPickerOverlay) {
        playUiCue(AudioCue.UiModalClose);
        menuUi.skinPickerOpen = false;
        syncOverlaysOnly();
        return;
    }
    const skinPreviewOverlay = clickedElement.closest("[data-menu-overlay='skin-preview']");
    if (skinPreviewOverlay && clickedElement === skinPreviewOverlay) {
        playUiCue(AudioCue.UiModalClose);
        leaveSkinPreview();
        syncOverlaysOnly();
        return;
    }
    const heroInfoOverlay = clickedElement.closest("[data-menu-overlay='hero-info']");
    if (heroInfoOverlay && clickedElement === heroInfoOverlay) {
        playUiCue(AudioCue.UiModalClose);
        menuUi.heroInfoOpen = false;
        menuUi.heroInfoLeaderId = null;
        syncOverlaysOnly();
        return;
    }
    const settingsOverlay = clickedElement.closest("[data-menu-overlay='settings']");
    if (settingsOverlay && clickedElement === settingsOverlay) {
        playUiCue(AudioCue.UiModalClose);
        menuUi.settingsOpen = false;
        menuUi.signOutConfirmOpen = false;
        menuUi.dropdownOpenKey = null;
        syncOverlaysOnly();
        return;
    }
    const missionsOverlay = clickedElement.closest("[data-menu-overlay='missions']");
    if (missionsOverlay && clickedElement === missionsOverlay) {
        playUiCue(AudioCue.UiModalClose);
        menuUi.missionsModalOpen = false;
        syncOverlaysOnly();
        return;
    }
    const createMapOverlay = clickedElement.closest("[data-menu-overlay='create-map']");
    if (createMapOverlay && clickedElement === createMapOverlay) {
        playUiCue(AudioCue.UiModalClose);
        menuUi.createMapPickerOpen = false;
        syncOverlaysOnly();
        return;
    }
    const profileDetailOverlay = clickedElement.closest("[data-menu-overlay='profile-detail']");
    if (profileDetailOverlay && clickedElement === profileDetailOverlay) {
        MenuSfx.modalClose();
        menuUi.profileMatchDetail = null;
        menuUi.profileDetailError = "";
        menuUi.profileDetailId = null;
        menuUi.profileDetailLoading = false;
        menuUi.profileDetailRequestKey = null;
        syncOverlaysOnly();
        return;
    }
    const targetElement = clickedElement.closest("[data-command]");
    if (menuUi.rankedQueuePickerOpen && !clickedElement.closest(".sow-home__ranked-dock")) {
        menuUi.rankedQueuePickerOpen = false;
        const dockShell = root.querySelector<HTMLElement>(".sow-menu__ranked-dock-shell");
        if (dockShell) {
            dockShell.classList.remove("is-picker-open");
            dockShell
                .querySelector<HTMLElement>("[data-command='toggle_ranked_queue_picker']")
                ?.setAttribute("aria-expanded", "false");
            const popover = dockShell.querySelector<HTMLElement>(".sow-menu__ranked-popover");
            closeRankedPopover(popover);
            menuUi.lastRenderKey = renderKey();
        } else {
            render();
        }
        if (!(targetElement instanceof HTMLElement)) {
            return;
        }
    }
    if (!(targetElement instanceof HTMLElement) || !root.contains(targetElement)) return;
    const target = targetElement;
    const command = target.dataset.command;
    if (!command) return;
    if (handleSystemNoticeCommand(command)) {
        MenuSfx.modalClose();
        return;
    }
    // Buying and equipping keep the preview; any other way out of its panel leaves it.
    if (
        target.closest("[data-menu-overlay='skin-preview']") &&
        !["open_skin_purchase", "equip_skin", "unequip_skin"].includes(command)
    ) {
        leaveSkinPreview();
        syncOverlaysOnly();
        if (command === "close_skin_preview") {
            MenuSfx.modalClose();
            return;
        }
    }
    if (command === "preview_skin") {
        if (target.dataset.skinId) {
            MenuSfx.modalOpen();
            openSkinPreview(target.dataset.skinId);
        }
        return;
    }
    const experienceEvent = (
        {
            open_campaign: "menu_campaign_open",
            open_browser: "menu_lobby_browser_open",
            open_create: "menu_custom_create_open",
            confirm_leader: "menu_leader_confirm",
        } as Record<string, string>
    )[command];
    if (experienceEvent && typeof window.SOW_trackExperienceEvent === "function") {
        window.SOW_trackExperienceEvent({ name: experienceEvent });
    }
    if (command === "open_campaign") {
        MenuSfx.battleSubmenu();
        menuUi.profileOpen = false;
        menuUi.profileAccountId = null;
        menuUi.profileMatchDetail = null;
        menuUi.heroesOpen = false;
        menuUi.storeOpen = false;
        menuUi.campaignOpen = false;
        send("start_campaign_episode", { episode_id: "deploy_ffa" });
        return;
    }
    if (command === "close_campaign") {
        MenuSfx.back();
        menuUi.campaignOpen = false;
        render();
        return;
    }
    if (command === "select_campaign_episode") {
        const episodeId = target.dataset.episodeId;
        if (episodeId) {
            MenuSfx.heroBrowse("available", target);
            menuUi.selectedCampaignEpisode = episodeId;
            if (!updateCampaignSelection(episodeId)) render();
            updateHeroBackdrop("campaign");
        }
        return;
    }
    if (command === "select_campaign_saga") {
        const sagaId = target.dataset.sagaId || "all";
        if (menuUi.selectedCampaignSaga !== sagaId) {
            const prevSaga = menuUi.selectedCampaignSaga || "all";
            const sagaOrder = Array.from(
                (activeScreenPanel() || root).querySelectorAll<HTMLElement>(
                    ".sow-campaign__saga-tab[data-saga-id]",
                ),
            )
                .map((el) => el.dataset.sagaId || "")
                .filter(Boolean);
            MenuSfx.infoTab(target);
            menuUi.selectedCampaignSaga = sagaId;
            const campaign = menuUi.state && menuUi.state.campaign;
            const episodes = campaign && Array.isArray(campaign.episodes) ? campaign.episodes : [];
            if (sagaId !== "all") {
                const sagaEpisodes = episodes.filter((ep) => campaignEpisodeSagaId(ep.id) === sagaId);
                if (
                    sagaEpisodes.length &&
                    !sagaEpisodes.some((ep) => ep.id === menuUi.selectedCampaignEpisode)
                ) {
                    const firstAvailable = sagaEpisodes.find((ep) => ep.unlocked && !ep.completed);
                    menuUi.selectedCampaignEpisode = firstAvailable ? firstAvailable.id : sagaEpisodes[0].id;
                }
            }
            render();
            updateHeroBackdrop("campaign");
            const dir = computeTabSlideDirection(sagaOrder, prevSaga, sagaId, isRtlDoc());
            const list = activeScreenPanel()?.querySelector<HTMLElement>(".sow-campaign__episodes");
            triggerTabBodyTransition(list, dir, {
                durationMs: 260,
                reducedMotion: Boolean(menuUi.state?.settings?.reduced_motion),
            });
        }
        return;
    }
    if (command === "start_campaign_episode") {
        const episodeId = target.dataset.episodeId;
        if (!episodeId) return;
        MenuSfx.battleLaunch();
        menuUi.campaignOpen = false;
        if (typeof window.SOW_startCampaignEpisode === "function") {
            window.SOW_startCampaignEpisode(episodeId);
        }
        render();
        return;
    }
    /* POKI_SHARED_STORE_ACTIONS_BEGIN */
    if (command === "buy_product") {
        beginStorePurchase(target.dataset.productId);
        return;
    }
    if (command === "restore_purchases") {
        beginStoreRestore();
        return;
    }
    /* POKI_SHARED_STORE_ACTIONS_END */
    if (command === "main_nav") {
        const navScreen = target.dataset.navScreen || "battle";
        menuUi.storeCheckoutRequestId = null;
        menuUi.storeCheckoutBusy = false;
        menuUi.purchaseModal = null;
        menuUi.purchaseIntent = null;
        menuUi.settingsOpen = false;
        menuUi.signOutConfirmOpen = false;
        menuUi.campaignOpen = false;
        menuUi.passwordLobbyId = null;
        menuUi.passwordDraft = "";
        if (navScreen !== "heroes") {
            flushLeaderPersist();
        }
        menuUi.tempSelectedLeader = null;
        menuUi.tempSelectedRandom = false;
        if (navScreen === "heroes") {
            menuUi.profileOpen = false;
            menuUi.profileAccountId = null;
            menuUi.profileMatchDetail = null;
            menuUi.profileDetailLoading = false;
            menuUi.profileDetailRequestKey = null;
            menuUi.storeOpen = false;
            menuUi.heroesOpen = true;
            menuUi.heroesSearchQuery = "";
            menuUi.heroesRegionFilter = "all";
            menuUi.heroesRarityFilter = "all";
            if (menuUi.heroesStatusFilter === "playable") menuUi.heroesStatusFilter = "all";
            menuUi.dropdownOpenKey = null;
            const navLeaderSelection = currentLeaderSelection();
            menuUi.tempSelectedLeader = navLeaderSelection.selected_leader;
            menuUi.tempSelectedRandom = navLeaderSelection.prefer_random_leader;
            render();
            return;
        }
        if (navScreen === "profile") {
            menuUi.storeOpen = false;
            if (
                !menuUi.profileOpen ||
                menuUi.profileAccountId !== (menuUi.state && menuUi.state.account_id)
            ) {
                openProfile(null);
            } else {
                render();
            }
            return;
        }
        if (navScreen === "store") {
            // Opens on the offers. Only a button that asks for gems goes straight to them.
            const toGems = window.SOW_PORTAL === "jest" && target.dataset.storeTab === "gems";
            const wasOpen = currentScreen() === "store";
            if (toGems) menuUi.storeTab = "gems";
            menuUi.heroInfoOpen = false;
            menuUi.heroInfoLeaderId = null;
            leaveSkinPreview();
            menuUi.profileOpen = false;
            menuUi.heroesOpen = false;
            menuUi.storeOpen = true;
            render();
            const storePanel = activeScreenPanel();
            if (storePanel) scrollStoreTo(toGems ? storeCatalogTop(storePanel) : 0, wasOpen);
            return;
        }
        menuUi.profileOpen = false;
        menuUi.profileAccountId = null;
        menuUi.profileMatchDetail = null;
        menuUi.profileDetailLoading = false;
        menuUi.profileDetailRequestKey = null;
        menuUi.heroesOpen = false;
        menuUi.storeOpen = false;
        if (menuUi.state!.show_browser || menuUi.state!.show_create) {
            if (menuUi.state!.phase === "MainMenu" && !menuUi.state!.waiting) {
                menuUi.state!.show_browser = false;
                menuUi.state!.show_create = false;
                render();
            }
            send("close_overlay");
        } else {
            render();
        }
        return;
    }
    if (command === "ranked_overview_mode") {
        const queue = target.dataset.rankedOverviewMode;
        if (queue === "Ranked1v1" || queue === "RankedFFA") {
            const prevQueue = menuUi.profileOverviewQueue || "RankedFFA";
            MenuSfx.filterChip(target);
            menuUi.profileOverviewQueue = queue;
            if (target.dataset.jumpOverview === "1" && menuUi.profileTab !== "overview") {
                menuUi.profileTab = "overview";
                render();
            } else {
                syncProfileDom();
                if (prevQueue !== queue) {
                    const dir = computeTabSlideDirection(["Ranked1v1", "RankedFFA"], prevQueue, queue, isRtlDoc());
                    triggerTabBodyTransition(
                        activeScreenPanel()?.querySelector<HTMLElement>("[data-ranked-overview]"),
                        dir,
                        { durationMs: 240, reducedMotion: reducedRewardMotion() },
                    );
                }
            }
        }
        return;
    }
    if (command === "profile_history_queue") {
        const prevHistoryQueue = menuUi.profileHistoryQueueFilter || "all";
        const queue = target.dataset.historyQueue || "all";
        MenuSfx.filterChip(target);
        menuUi.profileHistoryQueueFilter = queue;
        syncProfileDom();
        if (prevHistoryQueue !== queue) {
            triggerTabBodyTransition(
                activeScreenPanel()?.querySelector<HTMLElement>(".sow-profile__history-list"),
                0,
                { className: "is-ach-refreshing", durationMs: 250, reducedMotion: reducedRewardMotion() },
            );
        }
        return;
    }
    if (command === "ranked_board_queue") {
        const queue = target.dataset.rankedQueue;
        if (queue === "Ranked1v1" || queue === "RankedFFA") {
            menuUi.profileRankedQueue = queue;
            loadRankedLeaderboard(false, queue);
            render();
        }
        return;
    }
    if (command === "retry_ranked_board") {
        MenuSfx.click();
        loadRankedLeaderboard(true);
        return;
    }
    if (command === "toggle_ranked_queue_picker") {
        MenuSfx.tactileStep();
        const wasOpen = Boolean(menuUi.rankedQueuePickerOpen);
        menuUi.rankedQueuePickerOpen = !wasOpen;
        render();
        const popover = root.querySelector<HTMLElement>(".sow-menu__ranked-popover");
        if (wasOpen && !menuUi.rankedQueuePickerOpen) {
            closeRankedPopover(popover);
        } else if (menuUi.rankedQueuePickerOpen) {
            cancelRankedPopoverClose(popover);
        }
        return;
    }
    if (command === "select_ranked_queue") {
        const nextQueue = target.dataset.queue === "Ranked1v1" ? "Ranked1v1" : "RankedFFA";
        const wasOpen = Boolean(menuUi.rankedQueuePickerOpen);
        MenuSfx.filterChip(target);
        menuUi.selectedRankedQueue = nextQueue;
        menuUi.rankedQueuePickerOpen = false;
        try {
            window.localStorage?.setItem("sow_ranked_queue", nextQueue);
        } catch {}
        render();
        if (wasOpen) {
            closeRankedPopover(root.querySelector<HTMLElement>(".sow-menu__ranked-popover"));
        }
        return;
    }
    if (command === "quick_match" || command === "quick_match_ffa") {
        MenuSfx.battleLaunch();
        flushLeaderPersist();
        menuUi.rankedQueuePickerOpen = false;
        target.setAttribute("disabled", "");
        menuUi.profileOpen = menuUi.storeOpen = menuUi.heroesOpen = menuUi.campaignOpen = false;
        const outgoing =
            target.dataset.useSelectedQueue === "1"
                ? menuUi.selectedRankedQueue === "Ranked1v1"
                    ? "quick_match"
                    : "quick_match_ffa"
                : command;
        send(outgoing);
        return;
    }
    if (command === "open_profile") {
        if (menuUi.profileOpen) MenuSfx.click();
        menuUi.storeOpen = false;
        menuUi.heroesOpen = false;
        menuUi.campaignOpen = false;
        openProfile(target.dataset.accountId || null);
        if (target.dataset.profileTab === "achievements") {
            menuUi.profileTab = "achievements";
            render();
        }
        return;
    }
    if (command === "close_profile") {
        MenuSfx.back();
        if (popProfileNav()) return;
        menuUi.profileOpen = false;
        menuUi.storeOpen = false;
        menuUi.heroesOpen = false;
        menuUi.profileAccountId = null;
        menuUi.profileData = null;
        menuUi.profileMatchDetail = null;
        menuUi.profileDetailLoading = false;
        menuUi.profileDetailRequestKey = null;
        menuUi.profileNavStack = [];
        render();
        return;
    }
    if (command === "back_to_my_profile") {
        MenuSfx.back();
        menuUi.profileNavStack = [];
        openProfile(menuUi.profileOwnId || (menuUi.state && menuUi.state.account_id) || null);
        return;
    }
    if (command === "profile_tab") {
        const prevTab = menuUi.profileTab;
        const nextTab = target.dataset.profileTab || "overview";
        if (prevTab !== nextTab) MenuSfx.infoTab(target);
        menuUi.profileTab = nextTab;
        render();
        if (prevTab !== nextTab) {
            const dir = computeTabSlideDirection(PROFILE_TAB_ORDER, prevTab, nextTab, isRtlDoc());
            const panelBody = activeScreenPanel()?.querySelector<HTMLElement>("#sow-profile-panel-active");
            triggerTabBodyTransition(panelBody, dir, {
                durationMs: 280,
                reducedMotion: Boolean(menuUi.state?.settings?.reduced_motion),
            });
        }
        if (menuUi.profileTab === "history") {
            const historyEntry = activeProfileEntry();
            if (
                historyEntry &&
                (historyEntry.historyHasMore ||
                    historyEntry.historyError ||
                    !historyEntry.historyLoaded ||
                    historyEntry.stale)
            )
                loadMoreProfileHistory();
        }
        return;
    }
    if (command === "profile_achievement_filter") {
        MenuSfx.filterChip(target);
        const nextCat = target.dataset.achievementFilter || "summary";
        menuUi.profileAchievementFilter = nextCat;
        menuUi.profileAchievementSubcategory = "all";
        resetAchievementFlatLimit();
        const catInput = root.querySelector<HTMLInputElement>(
            "[data-control-dropdown][data-dropdown-key='ach-category'] [data-dropdown-input]",
        );
        if (catInput) {
            catInput.value = nextCat;
            syncDropdowns();
        }
        refreshProfileAchievements();
        return;
    }
    if (command === "profile_achievement_subcategory") {
        MenuSfx.filterChip(target);
        menuUi.profileAchievementSubcategory = target.dataset.achievementSubcategory || "all";
        resetAchievementFlatLimit();
        refreshProfileAchievements();
        return;
    }
    if (command === "profile_achievement_toggle_playable") {
        menuUi.profileAchievementPlayableOnly = !menuUi.profileAchievementPlayableOnly;
        MenuSfx.toggleSwitch(menuUi.profileAchievementPlayableOnly);
        resetAchievementFlatLimit();
        refreshProfileAchievements();
        return;
    }
    if (command === "profile_achievement_view_mode") {
        MenuSfx.filterChip(target);
        menuUi.profileAchievementViewMode = target.dataset.viewMode === "grid" ? "grid" : "chains";
        resetAchievementFlatLimit();
        refreshProfileAchievements();
        return;
    }
    if (command === "profile_achievement_show_more") {
        MenuSfx.click();
        bumpAchievementFlatLimit();
        refreshProfileAchievements(false);
        return;
    }
    if (command === "profile_achievement_clear") {
        MenuSfx.back();
        menuUi.profileAchievementSearch = "";
        menuUi.profileAchievementStatus = "all";
        menuUi.profileAchievementTier = "all";
        menuUi.profileAchievementPlayableOnly = false;
        resetAchievementFlatLimit();
        render();
        return;
    }
    if (command === "select_chain_tier") {
        const chainKey = target.dataset.chainKey;
        const tierId = target.dataset.tierId;
        if (!chainKey || !tierId) return;
        MenuSfx.filterChip(target);
        menuUi.profileAchievementSelectedTiers[chainKey] = tierId;
        refreshProfileAchievements(false);
        return;
    }
    if (command === "open_play_games") {
        if (typeof window.SOW_openAndroidPlayGames === "function") {
            window.SOW_openAndroidPlayGames(target.dataset.playGamesSection || "");
        }
        return;
    }
    if (command === "open_android_oss_licenses") {
        event.preventDefault();
        if (typeof window.SOW_openAndroidOssLicenses === "function") {
            window.SOW_openAndroidOssLicenses();
        }
        return;
    }
    if (command === "open_android_external_link") {
        event.preventDefault();
        const url = target.dataset.url || "";
        const opened =
            typeof window.SOW_openAndroidExternalLink === "function" &&
            window.SOW_openAndroidExternalLink(url);
        if (!opened && url) window.open(url, "_blank", "noopener,noreferrer");
        return;
    }
    if (command === "load_profile_more") {
        MenuSfx.click();
        loadMoreProfileHistory();
        return;
    }
    if (command === "load_victory_more") {
        MenuSfx.click();
        loadVictoryLeaderboard(true);
        return;
    }
    if (command === "retry_profile") {
        MenuSfx.click();
        invalidateProfileCache(menuUi.profileAccountId);
        menuUi.profileSnapshotLoading = false;
        menuUi.profileHistoryLoading = false;
        loadProfile(menuUi.profileAccountId);
        syncProfileDom();
        return;
    }
    if (command === "open_match") {
        const matchId = target.dataset.matchId;
        const detailEntry = activeProfileEntry();
        if (!matchId || !detailEntry || menuUi.profileDetailLoading) return;
        MenuSfx.modalOpen();
        if (detailEntry.details[matchId]) {
            menuUi.profileDetailId = matchId;
            menuUi.profileDetailError = "";
            menuUi.profileDetailRequestKey = null;
            menuUi.profileMatchDetail = detailEntry.details[matchId];
            syncOverlaysOnly();
            return;
        }
        const detailProfileId = menuUi.profileAccountId;
        const detailRequestKey = detailProfileId + ":" + matchId;
        if (detailEntry.detailRequests[matchId]) {
            menuUi.profileDetailId = matchId;
            menuUi.profileDetailError = "";
            menuUi.profileDetailLoading = true;
            menuUi.profileDetailRequestKey = detailRequestKey;
            syncOverlaysOnly();
            return;
        }
        menuUi.profileDetailId = matchId;
        menuUi.profileDetailError = "";
        menuUi.profileMatchDetail = null;
        menuUi.profileDetailLoading = true;
        menuUi.profileDetailRequestKey = detailRequestKey;
        syncOverlaysOnly();
        detailEntry.detailRequests[matchId] = fetch(profileApi("/matches/" + encodeURIComponent(matchId)), {
            headers: { Accept: "application/json" },
        })
            .then(function (response) {
                if (!response.ok) throw new Error("match detail failed");
                return response.json();
            })
            .then(function (detail) {
                detailEntry.details[matchId] = detail;
                if (menuUi.profileOpen && menuUi.profileAccountId === detailProfileId) {
                    menuUi.profileDetailError = "";
                    menuUi.profileMatchDetail = detail;
                }
            })
            .catch(function () {
                if (menuUi.profileOpen && menuUi.profileAccountId === detailProfileId)
                    menuUi.profileDetailError = SOW_t("profile.match_details_unavailable");
            })
            .finally(function () {
                delete detailEntry.detailRequests[matchId];
                if (menuUi.profileDetailRequestKey === detailRequestKey) {
                    menuUi.profileDetailLoading = false;
                    menuUi.profileDetailRequestKey = null;
                }
                if (
                    menuUi.profileOpen &&
                    menuUi.profileAccountId === detailProfileId &&
                    menuUi.profileDetailId === matchId
                )
                    syncOverlaysOnly();
            });
        return;
    }
    if (command === "close_match") {
        MenuSfx.modalClose();
        menuUi.profileMatchDetail = null;
        menuUi.profileDetailError = "";
        menuUi.profileDetailId = null;
        menuUi.profileDetailLoading = false;
        menuUi.profileDetailRequestKey = null;
        syncOverlaysOnly();
        return;
    }
    if (command === "open_report") {
        MenuSfx.modalOpen();
        menuUi.reportOpen = true;
        menuUi.reportTarget = target.dataset.accountId || menuUi.profileAccountId;
        menuUi.reportSent = false;
        syncOverlaysOnly();
        return;
    }
    if (command === "cancel_report") {
        MenuSfx.modalClose();
        menuUi.reportOpen = false;
        menuUi.reportTarget = null;
        syncOverlaysOnly();
        return;
    }
    if (command === "request_delete") {
        if (!menuUi.settingsOpen || !selfCreds() || deleteBusy) return;
        MenuSfx.modalOpen();
        menuUi.deleteArmed = true;
        deleteError = "";
        syncOverlaysOnly();
        return;
    }
    if (command === "cancel_delete") {
        MenuSfx.modalClose();
        menuUi.deleteArmed = false;
        deleteError = "";
        syncOverlaysOnly();
        return;
    }
    if (command === "confirm_delete") {
        const delCreds = selfCreds();
        if (!menuUi.settingsOpen || !menuUi.deleteArmed || !delCreds || deleteBusy) {
            menuUi.deleteArmed = false;
            syncOverlaysOnly();
            return;
        }
        deleteBusy = true;
        deleteError = "";
        syncOverlaysOnly();
        fetch(profileApi("/profile/anonymous/delete"), {
            method: "POST",
            headers: { "Content-Type": "application/json", Accept: "application/json" },
            body: JSON.stringify({ account_id: delCreds.account_id, auth_secret: delCreds.auth_secret }),
        })
            .then(function (response) {
                return response
                    .json()
                    .catch(function () {
                        return {};
                    })
                    .then(function (data) {
                        if (!response.ok || data.deleted !== true) throw new Error("delete failed");
                    });
            })
            .then(function () {
                try {
                    [
                        "sow_account_id",
                        "sow_account_secret",
                        "sow_player_progress",
                        "poki_ignore_sow_pending_display_name",
                    ].forEach(function (k) {
                        window.localStorage.removeItem(k);
                    });
                } catch {}
                void Promise.resolve(window.SOW_portalForgetProgress?.())
                    .catch(function () {})
                    .then(function () {
                        window.location.reload();
                    });
            })
            .catch(function () {
                deleteBusy = false;
                menuUi.deleteArmed = false;
                deleteError = SOW_t("menu.account_deletion_unavailable");
                syncOverlaysOnly();
            });
        return;
    }
    if (command === "open_leader_picker") {
        menuUi.profileOpen = false;
        menuUi.profileAccountId = null;
        menuUi.profileMatchDetail = null;
        menuUi.storeOpen = false;
        menuUi.campaignOpen = false;
        menuUi.heroesOpen = true;
        menuUi.heroesSearchQuery = "";
        menuUi.heroesRegionFilter = "all";
        menuUi.dropdownOpenKey = null;
        const pickerLeaderSelection = currentLeaderSelection();
        menuUi.tempSelectedLeader = pickerLeaderSelection.selected_leader;
        menuUi.tempSelectedRandom = pickerLeaderSelection.prefer_random_leader;
        menuUi.settingsOpen = false;
        menuUi.signOutConfirmOpen = false;
        render();
        return;
    }
    if (command === "toggle_dropdown") {
        const dropdownKey = target.dataset.dropdownKey;
        if (!dropdownKey) return;
        const opening = menuUi.dropdownOpenKey !== dropdownKey;
        MenuSfx.filterChip(target);
        setDropdownOpen(dropdownKey, opening, target);
        return;
    }
    if (command === "select_dropdown") {
        const dropdownKey = target.dataset.dropdownKey;
        const optionValue = target.dataset.dropdownOptionValue;
        if (!dropdownKey || optionValue == null) return;
        MenuSfx.filterChip(target);
        selectDropdown(dropdownKey, optionValue);
        return;
    }
    if (command === "open_hero_info") {
        MenuSfx.modalOpen();
        const requestedId = target.dataset.leaderId || null;
        const rawTab = target.dataset.heroInfoTab;
        const requestedTab =
            rawTab === "biography" || rawTab === "achievements" || rawTab === "overview"
                ? rawTab
                : "overview";
        const prevLeaderId = menuUi.heroInfoLeaderId;
        if (requestedId) {
            menuUi.heroInfoLeaderId = requestedId;
        } else {
            const sel = currentLeaderSelection();
            menuUi.heroInfoLeaderId = menuUi.tempSelectedLeader || (sel && sel.selected_leader) || null;
        }
        if (menuUi.heroInfoLeaderId !== prevLeaderId) {
            menuUi.heroInfoAchCategory = "all";
            menuUi.heroInfoAchStatus = "all";
        }
        menuUi.heroInfoTab = requestedTab;
        menuUi.heroInfoOpen = true;
        if (menuUi.heroInfoLeaderId !== "random") void ensureHeroBiosLoaded();
        syncOverlaysOnly();
        return;
    }
    if (command === "switch_hero_info_tab") {
        const prevTab = menuUi.heroInfoTab;
        const rawTab = target.dataset.heroInfoTab;
        const tab =
            rawTab === "biography" || rawTab === "achievements" || rawTab === "overview"
                ? rawTab
                : "overview";
        if (prevTab !== tab) {
            const tabRatio = tab === "overview" ? 0 : tab === "biography" ? 0.5 : 1;
            MenuSfx.infoTab(tabRatio);
        }
        menuUi.heroInfoTab = tab;
        if (tab === "biography") void ensureHeroBiosLoaded();
        syncOverlaysOnly();
        if (prevTab !== tab) {
            const dir = computeTabSlideDirection(HERO_INFO_TAB_ORDER, prevTab, tab, isRtlDoc());
            const body = root.querySelector<HTMLElement>("[data-menu-overlay='hero-info'] .sow-hero-info__body");
            triggerTabBodyTransition(body, dir, {
                durationMs: 260,
                reducedMotion: Boolean(menuUi.state?.settings?.reduced_motion),
            });
        }
        return;
    }
    if (command === "hero_info_ach_category") {
        MenuSfx.filterChip(target);
        const cat = target.dataset.heroAchCategory;
        menuUi.heroInfoAchCategory =
            cat === "recruit" || cat === "mastery" || cat === "victories" ? cat : "all";
        syncOverlaysOnly();
        return;
    }
    if (command === "hero_info_ach_status") {
        MenuSfx.filterChip(target);
        const status = target.dataset.heroAchStatus;
        menuUi.heroInfoAchStatus =
            status === "in_progress" || status === "unlocked" || status === "locked" ? status : "all";
        syncOverlaysOnly();
        return;
    }
    if (command === "hero_info_ach_sort") {
        MenuSfx.filterChip(target);
        const sort = target.dataset.heroAchSort;
        menuUi.heroInfoAchSort =
            sort === "closest" || sort === "points" ? sort : "tier";
        syncOverlaysOnly();
        return;
    }
    if (command === "close_hero_info") {
        MenuSfx.modalClose();
        menuUi.heroInfoOpen = false;
        menuUi.heroInfoLeaderId = null;
        syncOverlaysOnly();
        return;
    }
    if (command === "preview_leader") {
        const leaderId = target.dataset.leaderId || null;
        const leader = leaderById(leaderId);
        const alreadyActive = !menuUi.tempSelectedRandom && menuUi.tempSelectedLeader === leaderId;
        if (alreadyActive) {
            MenuSfx.filterChip(target);
        } else {
            MenuSfx.heroBrowse(leader && leader.available === false ? "locked" : "available", target);
        }
        const persistSelection = !!leaderId && leader.available !== false;
        if (persistSelection) {
            stageLeaderSelection(false, leaderId);
            syncOwnProfilePreferredLeader(leaderId);
        }
        menuUi.tempSelectedLeader = leaderId;
        menuUi.tempSelectedRandom = false;
        if (!updateHeroesPreview()) render();
        updateTopbar();
        updateHeroBackdrop(currentScreen());
        if (persistSelection) scheduleLeaderPersist(false, leaderId);
        maybePresentRewards();
        return;
    }
    if (command === "preview_random_leader") {
        MenuSfx.heroBrowse("random", target);
        stageLeaderSelection(true, null);
        menuUi.tempSelectedLeader = null;
        menuUi.tempSelectedRandom = true;
        if (!updateHeroesPreview()) render();
        updateTopbar();
        updateHeroBackdrop(currentScreen());
        scheduleLeaderPersist(true, null);
        return;
    }
    if (command === "confirm_random_leader") {
        MenuSfx.heroEquip();
        flushLeaderPersist();
        menuUi.heroesOpen = false;
        menuUi.heroesSearchQuery = "";
        menuUi.heroesRegionFilter = "all";
        menuUi.tempSelectedLeader = null;
        menuUi.tempSelectedRandom = false;
        render();
        return;
    }
    if (command === "confirm_leader") {
        MenuSfx.heroEquip();
        flushLeaderPersist();
        menuUi.heroesOpen = false;
        menuUi.heroesSearchQuery = "";
        menuUi.heroesRegionFilter = "all";
        menuUi.tempSelectedLeader = null;
        menuUi.tempSelectedRandom = false;
        render();
        return;
    }
    // Poki uses the lightweight two-tap unlock instead of the shop modal.
    if (command === "portal_unlock_leader") {
        const leaderId = target.dataset.leaderId;
        const currency = target.dataset.currency === "gems" ? "gems" : "crowns";
        if (!leaderId || (menuUi.state && menuUi.state.store_busy)) return;
        const key = leaderId + ":" + currency;
        if (menuUi.portalUnlockConfirm !== key) {
            MenuSfx.purchaseOpen();
            menuUi.portalUnlockConfirm = key;
        } else {
            MenuSfx.purchaseConfirm();
            menuUi.portalUnlockConfirm = null;
            menuUi.tempSelectedLeader = leaderId;
            menuUi.tempSelectedRandom = false;
            send("unlock_leader", { leader_id: leaderId, currency: currency });
        }
        render();
        return;
    }
    /* POKI_SHARED_STORE_UNLOCK_BEGIN */
    if (command === "switch_store_tab") {
        const panel = activeScreenPanel();
        const tab = STORE_TAB_ORDER.find((id) => id === target.dataset.storeTab);
        if (!tab || !panel) return;
        MenuSfx.infoTab(target);
        // The lit tab, not the stored one: a player who owns every hero starts on another tab.
        const shownTab = panel.querySelector<HTMLElement>("[data-store-tabpanel]")?.dataset.storeTabpanel;
        const prevTab = STORE_TAB_ORDER.find((id) => id === shownTab) || menuUi.storeTab;
        const inCatalog = panel.classList.contains("is-in-catalog");
        if (inCatalog) storeScrollByTab.set(prevTab, panel.scrollTop - storeCatalogTop(panel));
        if (tab === prevTab) {
            scrollStoreTo(storeCatalogTop(panel), true);
            return;
        }
        menuUi.storeTab = tab;
        render();
        // From the offers the page travels down to the list; between lists each one keeps its place.
        scrollStoreTo(storeCatalogTop(panel) + (inCatalog ? (storeScrollByTab.get(tab) ?? 0) : 0), !inCatalog);
        triggerTabBodyTransition(
            activeScreenPanel()?.querySelector<HTMLElement>("[data-store-tabpanel]") ?? null,
            computeTabSlideDirection(STORE_TAB_ORDER, prevTab, tab, isRtlDoc()),
            { durationMs: 260, reducedMotion: Boolean(menuUi.state?.settings?.reduced_motion) },
        );
        return;
    }
    if (command === "filter_skin_collection") {
        MenuSfx.filterChip(target);
        const chips = target.closest(".sow-store__chips");
        const offset = chips?.scrollLeft || 0;
        menuUi.skinCollection = target.dataset.collection || "all";
        render();
        const strip = root.querySelector("[data-screen-panel='store'] .sow-store__chips");
        if (strip) strip.scrollLeft = offset;
        return;
    }
    if (command === "filter_store_rarity") {
        MenuSfx.filterChip(target);
        menuUi.storeRarity = target.dataset.rarity || "all";
        render();
        return;
    }
    if (command === "unlock_leader") {
        const unlockLeaderId = target.dataset.leaderId;
        const unlockCurrency = target.dataset.currency || "crowns";
        if (unlockLeaderId) openLeaderPurchase(unlockLeaderId, unlockCurrency);
        return;
    }
    if (command === "open_skin_purchase") {
        const purchaseSkinId = target.dataset.skinId;
        if (purchaseSkinId) openSkinPurchase(purchaseSkinId, target.dataset.currency || "gems");
        return;
    }
    if (command === "open_offer_purchase") {
        const purchaseOfferId = target.dataset.offerId;
        if (purchaseOfferId) openOfferPurchase(purchaseOfferId, target.dataset.currency);
        return;
    }
    if (command === "confirm_purchase") {
        if (!menuUi.purchaseModal || menuUi.purchaseModal.submitted || menuUi.state?.store_busy) return;
        if (menuUi.state) menuUi.state.error = null;
        MenuSfx.purchaseConfirm();
        menuUi.purchaseModal.submitted = true;
        if (menuUi.purchaseModal.type === "leader") {
            if (!(menuUi.state && menuUi.state.store_busy)) {
                if (menuUi.purchaseModal.leaderId) {
                    menuUi.tempSelectedLeader = menuUi.purchaseModal.leaderId;
                    menuUi.tempSelectedRandom = false;
                }
                send("unlock_leader", {
                    leader_id: menuUi.purchaseModal.leaderId,
                    currency: menuUi.purchaseModal.currency,
                    offer_id: menuUi.purchaseModal.offerId || null,
                });
            }
        } else if (menuUi.purchaseModal.type === "skin") {
            if (!(menuUi.state && menuUi.state.store_busy))
                send("unlock_skin", {
                    skin_id: menuUi.purchaseModal.skinId,
                    currency: menuUi.purchaseModal.currency || "gems",
                    offer_id: menuUi.purchaseModal.offerId || null,
                });
        } else if (menuUi.purchaseModal.type === "store_bundle") {
            if (!(menuUi.state && menuUi.state.store_busy))
                send("unlock_bundle", {
                    bundle_id: menuUi.purchaseModal.bundleOfferId,
                    currency: menuUi.purchaseModal.currency || "crowns",
                });
        }
        syncOverlaysOnly();
        return;
    }
    if (command === "cancel_purchase") {
        if (typeof canDismissPurchaseModal === "function" && !canDismissPurchaseModal()) return;
        if (menuUi.purchaseModal && menuUi.purchaseModal.phase === "success") MenuSfx.confirm();
        else MenuSfx.modalClose();
        if (typeof dismissPurchaseModal === "function") dismissPurchaseModal();
        else {
            menuUi.purchaseModal = null;
            menuUi.purchaseIntent = null;
        }
        syncOverlaysOnly();
        return;
    }
    if (command === "unlock_skin") {
        const skinId = target.dataset.skinId;
        if (skinId && !menuUi.state?.store_busy) {
            MenuSfx.purchaseConfirm();
            send("unlock_skin", { skin_id: skinId });
        }
        return;
    }
    /* POKI_SHARED_STORE_UNLOCK_END */
    if (command === "open_skin_picker") {
        MenuSfx.modalOpen();
        menuUi.skinPickerOpen = true;
        loadStoreCatalog();
        syncOverlaysOnly();
        return;
    }
    if (command === "close_skin_picker") {
        MenuSfx.modalClose();
        menuUi.skinPickerOpen = false;
        syncOverlaysOnly();
        return;
    }
    if (command === "equip_skin" || command === "unequip_skin") {
        const skinId = command === "unequip_skin" ? "" : target.dataset.skinId;
        if (skinId !== undefined && !menuUi.state?.store_busy) {
            if (command === "unequip_skin") playUiCue(AudioCue.UiClick, 2);
            else {
                playUiCue(AudioCue.UiHeroEquip);
                target.closest<HTMLElement>("[data-skin-card]")?.classList.add("is-equipping");
                target.closest<HTMLElement>(".sow-purchase-modal")?.classList.add("is-equipping");
            }
            requestSkinEquip(skinId);
            if (command === "equip_skin") {
                const closePicker = menuUi.skinPickerOpen;
                const closePurchasePrompt =
                    menuUi.purchaseModal?.phase === "success" && menuUi.purchaseModal.skinId === skinId;
                if (closePicker) menuUi.skinPickerOpen = false;
                if (closePurchasePrompt) dismissPurchaseModal();
                if (closePicker || closePurchasePrompt) syncOverlaysOnly();
            }
        }
        return;
    }
    if (command === "set_session_mode") {
        MenuSfx.infoTab(target);
        const prevOffline = Boolean(menuUi.createOffline);
        menuUi.createOffline = target.dataset.mode === "offline";
        render();
        if (prevOffline !== menuUi.createOffline) {
            triggerTabBodyTransition(
                activeScreenPanel()?.querySelector<HTMLElement>(".sow-create__session-bar"),
                menuUi.createOffline ? -1 : 1,
                { durationMs: 240 },
            );
        }
        return;
    }
    if (command === "set_create_mode") {
        const mode = target.dataset.mode;
        if (!mode) return;
        MenuSfx.filterChip(target);
        const prevMode = menuUi.createDraft?.game_mode || "FFA";
        if (!menuUi.createDraft) menuUi.createDraft = cloneConfig();
        menuUi.createDraft.game_mode = mode;
        if (mode === "Coop" && prevMode !== "Coop" && !menuUi.createDraft.nation_count) {
            menuUi.createDraft.nation_count = Math.min(Number(menuUi.state?.bot_limits?.nations) || 129, 8);
        }
        render();
        if (prevMode !== mode) {
            triggerChipFlipLock(
                activeScreenPanel()?.querySelector<HTMLElement>(".sow-create__mode-card.active"),
                { reduced: reducedRewardMotion() },
            );
        }
        return;
    }
    if (command === "set_create_spawn") {
        MenuSfx.filterChip(target);
        if (!menuUi.createDraft) menuUi.createDraft = cloneConfig();
        menuUi.createDraft.random_spawn = target.dataset.spawn === "true";
        render();
        return;
    }
    if (command === "set_create_private") {
        MenuSfx.filterChip(target);
        menuUi.createPrivate = target.dataset.private === "true";
        render();
        return;
    }
    if (command === "randomize_seed") {
        MenuSfx.tactileStep();
        if (!menuUi.createDraft) menuUi.createDraft = cloneConfig();
        menuUi.createDraft.seed = Math.floor(Math.random() * 9999) + 1;
        render();
        return;
    }
    if (command === "cycle_create_map") {
        MenuSfx.tactileStep();
        cycleCreateMap(Number(target.dataset.dir) || 1);
        render();
        return;
    }
    if (command === "select_create_map") {
        const mapKey = target.dataset.mapKey;
        if (mapKey) {
            MenuSfx.tactileStep();
            selectCreateMap(mapKey);
            render();
        }
        return;
    }
    if (command === "open_create_map") {
        playUiCue(AudioCue.UiModalOpen);
        menuUi.createMapPickerOpen = true;
        syncOverlaysOnly();
        return;
    }
    if (command === "close_create_map") {
        playUiCue(AudioCue.UiModalClose);
        menuUi.createMapPickerOpen = false;
        syncOverlaysOnly();
        return;
    }
    if (command === "step_create_slider") {
        const field = target.dataset.field;
        const step = Number(target.dataset.step) || 0;
        if (field && step) {
            playUiCue(AudioCue.UiSliderTick, 0, step > 0 ? 0.68 : 0.34);
            stepCreateSlider(field, step);
            render();
        }
        return;
    }
    if (command === "open_missions") {
        playUiCue(AudioCue.UiModalOpen);
        menuUi.missionsModalOpen = true;
        syncOverlaysOnly();
        return;
    }
    if (command === "close_missions") {
        playUiCue(AudioCue.UiModalClose);
        menuUi.missionsModalOpen = false;
        syncOverlaysOnly();
        return;
    }
    if (command === "switch_missions_tab") {
        const prevTab = menuUi.activeMissionsTab || "onboarding";
        const tab = target.dataset.missionsTab;
        if (tab === "onboarding" || tab === "daily" || tab === "weekly") {
            if (prevTab !== tab) MenuSfx.infoTab(target);
            menuUi.activeMissionsTab = tab;
            syncOverlaysOnly();
            if (prevTab !== tab) {
                const dir = computeTabSlideDirection(MISSIONS_TAB_ORDER, prevTab, tab, isRtlDoc());
                const body = root.querySelector<HTMLElement>("[data-menu-overlay='missions'] .sow-missions__body");
                triggerTabBodyTransition(body, dir, {
                    durationMs: 260,
                    reducedMotion: Boolean(menuUi.state?.settings?.reduced_motion),
                });
            }
        }
        return;
    }
    if (command === "claim_mission") {
        const missionId = target.dataset.missionId;
        if (missionId) {
            MenuSfx.purchaseConfirm();
            claimMission(missionId, false);
        }
        return;
    }
    if (command === "claim_mission_double") {
        const missionId = target.dataset.missionId;
        if (missionId) {
            MenuSfx.purchaseConfirm();
            claimMission(missionId, true);
        }
        return;
    }
    if (command === "claim_achievement") {
        const achievementId = target.dataset.achievementId;
        if (achievementId) {
            MenuSfx.purchaseConfirm();
            claimAchievementReward(achievementId);
        }
        return;
    }
    if (command === "request_swap_mission") {
        const missionId = target.dataset.missionId;
        if (missionId) {
            MenuSfx.filterChip(target);
            requestSwapMission(missionId, target.dataset.ad === "true");
        }
        return;
    }
    if (command === "confirm_swap_mission") {
        const missionId = target.dataset.missionId;
        if (missionId) {
            MenuSfx.tactileStep();
            confirmSwapMission(missionId, target.dataset.ad === "true");
        }
        return;
    }
    if (command === "cancel_swap_mission") {
        MenuSfx.back();
        cancelSwapMission();
        return;
    }
    if (command === "mission_action") {
        MenuSfx.battleSubmenu();
        const missionId = target.dataset.missionId || "";
        const actionTarget = target.dataset.actionTarget || "battle";
        const HERO_REGION_TARGETS: Record<string, string> = {
            heroes_oceania: "oceania",
            heroes_europe: "europe",
            heroes_asia: "asia",
            heroes_americas: "americas",
            heroes_africa: "africa",
        };
        const HERO_RARITY_TARGETS: Record<string, string> = {
            heroes_common: "common",
            heroes_rare: "rare",
            heroes_epic: "epic",
            heroes_legendary: "legendary",
        };
        const CREATE_MODE_TARGETS: Record<string, string> = {
            teams: "Teams",
            coop: "Coop",
            pve: "Coop",
            hvn: "Coop",
            hnv: "Coop",
            ffa: "FFA",
        };
        const closeMissionPanels = function () {
            menuUi.missionsModalOpen = false;
            menuUi.profileOpen = false;
            menuUi.storeOpen = false;
            menuUi.heroesOpen = false;
            menuUi.campaignOpen = false;
            menuUi.settingsOpen = false;
        };
        SOWTooltip.hide(true);

        if (
            missionId === "onboarding_1_tutorial" ||
            actionTarget === "campaign_tactics"
        ) {
            closeMissionPanels();
            menuUi.profileAccountId = null;
            menuUi.profileMatchDetail = null;
            menuUi.selectedCampaignSaga = "deployment_practice";
            menuUi.selectedCampaignEpisode = "";
            menuUi.campaignOpen = true;
            render();
            updateHeroBackdrop("campaign");
            return;
        }
        if (actionTarget === "ranked") {
            closeMissionPanels();
            flushLeaderPersist();
            send("quick_match");
            render();
            return;
        }
        if (actionTarget in CREATE_MODE_TARGETS) {
            const createMode = CREATE_MODE_TARGETS[actionTarget];
            const openModeLobby = (menuUi.state?.lobbies || []).find(function (lobby) {
                return (
                    lobby.game_mode === createMode &&
                    !lobby.is_private &&
                    !lobby.has_password &&
                    lobby.kind === "Matchmaking" &&
                    (Number(lobby.num_players) || 0) < (Number(lobby.max_players) || 0)
                );
            }) || (menuUi.state?.lobbies || []).find(function (lobby) {
                return (
                    lobby.game_mode === createMode &&
                    lobby.kind === "Custom" &&
                    !lobby.is_private &&
                    !lobby.has_password &&
                    (Number(lobby.num_players) || 0) < (Number(lobby.max_players) || 0)
                );
            });
            closeMissionPanels();
            flushLeaderPersist();
            if (openModeLobby) {
                send("join_lobby", { lobby_id: openModeLobby.id });
                render();
            } else if (currentScreen() === "create") {
                const prevMode = menuUi.createDraft?.game_mode || "FFA";
                menuUi.createDraft = menuUi.createDraft || cloneConfig();
                menuUi.createDraft.game_mode = createMode;
                if (createMode === "Coop" && prevMode !== "Coop" && !menuUi.createDraft.nation_count) {
                    menuUi.createDraft.nation_count = Math.min(Number(menuUi.state?.bot_limits?.nations) || 129, 8);
                }
                render();
            } else {
                pendingCreateMode = createMode;
                if (menuUi.state && menuUi.state.phase === "MainMenu" && !menuUi.state.waiting) {
                    menuUi.state.show_browser = false;
                    menuUi.state.show_create = true;
                }
                render();
                send("open_create", {});
            }
            return;
        }
        if (
            actionTarget in HERO_REGION_TARGETS ||
            actionTarget in HERO_RARITY_TARGETS ||
            actionTarget === "heroes_free_rotation" ||
            actionTarget === "heroes_all"
        ) {
            closeMissionPanels();
            menuUi.profileAccountId = null;
            menuUi.profileMatchDetail = null;
            menuUi.heroesOpen = true;
            menuUi.heroesSearchQuery = "";
            menuUi.heroesRegionFilter = HERO_REGION_TARGETS[actionTarget] || "all";
            menuUi.heroesRarityFilter = HERO_RARITY_TARGETS[actionTarget] || "all";
            if (actionTarget === "heroes_free_rotation") {
                menuUi.heroesStatusFilter = "playable";
            } else if (menuUi.heroesStatusFilter === "playable") {
                menuUi.heroesStatusFilter = "all";
            }
            menuUi.dropdownOpenKey = null;
            refreshHeroesRoster(true);
            render();
            updateHeroBackdrop("heroes");
            return;
        }
        closeMissionPanels();
        const scr = currentScreen();
        if (scr === "browser" || scr === "create") {
            if (menuUi.state && menuUi.state.phase === "MainMenu" && !menuUi.state.waiting) {
                menuUi.state.show_browser = false;
                menuUi.state.show_create = false;
            }
            send("close_overlay", {});
        }
        flushLeaderPersist();
        send("join_matchmaking", {});
        render();
        return;
    }
    if (command === "toggle_settings") {
        menuUi.settingsOpen = !menuUi.settingsOpen;
        if (menuUi.settingsOpen) MenuSfx.modalOpen();
        else MenuSfx.modalClose();
        if (!menuUi.settingsOpen) {
            menuUi.signOutConfirmOpen = false;
            menuUi.deleteArmed = false;
            deleteError = "";
        }
        menuUi.authModalOpen = false;
        syncOverlaysOnly();
        return;
    }
    /* POKI_SHARED_AUTH_ACTIONS_BEGIN */
    if (command === "close_auth") {
        MenuSfx.modalClose();
        menuUi.authModalOpen = false;
        syncOverlaysOnly();
        return;
    }
    if (command === "auth_change_email") {
        MenuSfx.back();
        menuUi.authOtpSent = false;
        menuUi.authCode = "";
        menuUi.authError = "";
        menuUi.authNotice = "";
        syncOverlaysOnly();
        return;
    }
    if (command === "auth_resend") {
        MenuSfx.click();
        requestAuthOtp();
        return;
    }
    if (command === "identity_provider") {
        MenuSfx.confirm();
        if (typeof window.SOW_startIdentityOAuth === "function") window.SOW_startIdentityOAuth(target.dataset.provider);
        return;
    }
    if (command === "sign_in") {
        MenuSfx.modalOpen();
        if (isAndroidTwa()) {
            send(command);
        } else {
            menuUi.settingsOpen = false;
            menuUi.signOutConfirmOpen = false;
            resetAuthFlow();
            menuUi.authModalOpen = true;
            syncOverlaysOnly();
        }
        return;
    }
    if (command === "sign_out") {
        MenuSfx.modalOpen();
        menuUi.signOutConfirmOpen = true;
        syncOverlaysOnly();
        return;
    }
    if (command === "cancel_sign_out") {
        MenuSfx.modalClose();
        menuUi.signOutConfirmOpen = false;
        syncOverlaysOnly();
        return;
    }
    if (command === "confirm_sign_out") {
        MenuSfx.back();
        menuUi.signOutConfirmOpen = false;
        if (isAndroidTwa()) send("sign_out");
        else if (typeof window.SOW_signOutIdentity === "function") window.SOW_signOutIdentity();
        return;
    }
    /* POKI_SHARED_AUTH_ACTIONS_END */
    if (command === "close_password") {
        MenuSfx.modalClose();
        menuUi.passwordLobbyId = null;
        menuUi.passwordDraft = "";
        syncOverlaysOnly();
        return;
    }
    if (command === "copy_lobby_code") {
        MenuSfx.tactileStep();
        const lobbyCode = String(target.dataset.lobbyId || "");
        if (navigator.clipboard && lobbyCode) {
            navigator.clipboard
                .writeText(lobbyCode)
                .then(function () {
                    target.textContent = SOW_t("menu.copied");
                })
                .catch(function () {
                    target.textContent = SOW_t("menu.copy_failed");
                });
        } else if (lobbyCode) {
            target.textContent = SOW_t("menu.copy_unavailable");
        }
        return;
    }
    if (command === "ban_player" && !window.confirm(SOW_t("auth.ban_player_confirm"))) {
        return;
    }
    if (command === "join_lobby") {
        const selectedLobby = findLobby(Number(target.dataset.lobbyId));
        if (selectedLobby) predecodeImageUrl(lobbyThumb(selectedLobby), 140);
        if (selectedLobby && selectedLobby.has_password) {
            MenuSfx.modalOpen();
            menuUi.passwordLobbyId = selectedLobby.id;
            menuUi.passwordDraft = "";
            syncOverlaysOnly();
        } else {
            MenuSfx.battleLaunch();
            send("join_lobby", { lobby_id: Number(target.dataset.lobbyId) });
        }
        return;
    }
    if (command === "set_leader") {
        if (send("set_leader", { leader_id: target.dataset.leaderId })) {
            MenuSfx.heroEquip();
            syncOwnProfilePreferredLeader(target.dataset.leaderId || null);
            menuUi.heroesOpen = false;
        }
        return;
    }
    const payload: { lobby_id?: number; target_player_id?: number } = {};
    if (target.dataset.lobbyId) payload.lobby_id = Number(target.dataset.lobbyId);
    if (target.dataset.playerId) payload.target_player_id = Number(target.dataset.playerId);
    if (command === "open_browser" || command === "open_create") {
        MenuSfx.battleSubmenu();
    } else if (command === "close_overlay") {
        MenuSfx.back();
    } else if (
      command === "quick_match" ||
      command === "quick_match_ffa" ||
        command === "join_matchmaking" ||
        command === "start_private" ||
        command === "create_game"
    ) {
        MenuSfx.battleLaunch();
    } else if (
        command.startsWith("close_") ||
        command === "leave_lobby" ||
        command === "cancel_sign_out"
    ) {
        MenuSfx.back();
    } else {
        MenuSfx.click();
    }
    send(command, payload);
});

function playCelebrationSound(kind: "fanfare" | "fly" | "impact") {
    if (kind === "fanfare") {
        playUiCue(AudioCue.UiCelebrationFanfare);
    } else if (kind === "fly") {
        playUiCue(AudioCue.UiCelebrationFly);
    } else if (kind === "impact") {
        playUiCue(AudioCue.UiCelebrationImpact);
    }
}

export interface MissionCelebrationOptions {
    missionId: string;
    title: string;
    description?: string;
    category: string;
    icon: string;
    crowns: number;
    gems: number;
    rewardSkinId?: string | null;
    doubledWithAd: boolean;
    /** Optional kicker override (e.g. the achievements codex label). */
    kickerLabel?: string;
    /** Optional completed-label override (defaults to missions.mission_completed). */
    completedLabel?: string;
}

function attachMissionBanner(stageEl: HTMLElement, options: MissionCelebrationOptions) {
    const cards = stageEl.querySelector(".sow-menu__reward-cards");
    const banner = document.createElement("div");
    banner.className = "sow-menu__mission-banner";
    const rewardSkin = options.rewardSkinId
        ? menuUi.state?.store?.skins?.find((skin) => skin.id === options.rewardSkinId)
        : null;
    const rewardSkinMarkup = rewardSkin
        ? "<div class='sow-menu__mission-reward-skin'><img " +
          skinIconAttributes(rewardSkin.id, asset(rewardSkin.asset_path)) +
          " alt='' width='28' height='28'>" +
          esc(skinName(rewardSkin)) +
          "</div>"
        : "";
    const categoryLabel =
        options.kickerLabel ||
        (options.category === "onboarding"
            ? SOW_t("missions.tab_onboarding")
            : options.category === "weekly"
              ? SOW_t("missions.tab_weekly")
              : SOW_t("missions.tab_daily"));
    banner.innerHTML =
        "<div class='sow-menu__mission-banner-aura' aria-hidden='true'></div>" +
        "<div class='sow-menu__mission-shockwave' aria-hidden='true'></div>" +
        "<div class='sow-menu__mission-badge'>" +
        "<div class='sow-menu__mission-badge-rays' aria-hidden='true'></div>" +
        "<span class='sow-menu__mission-icon' aria-hidden='true'>" +
        missionIconSvg(options.icon) +
        "</span>" +
        "</div>" +
        "<div class='sow-menu__mission-kicker-wrap'>" +
        "<span class='sow-menu__mission-kicker-wing' aria-hidden='true'></span>" +
        "<div class='sow-menu__mission-kicker'>" +
        esc(categoryLabel) +
        " · " +
        esc(options.completedLabel || SOW_t("missions.mission_completed") || "Misión Cumplida") +
        "</div>" +
        "<span class='sow-menu__mission-kicker-wing' aria-hidden='true'></span>" +
        "</div>" +
        "<div class='sow-menu__mission-title-box'>" +
        "<h2 class='sow-menu__mission-title'>" +
        esc(options.title) +
        "</h2>" +
        "<div class='sow-menu__mission-title-sheen' aria-hidden='true'></div>" +
        "</div>" +
        (options.description
            ? "<p class='sow-menu__mission-desc'>" + esc(options.description) + "</p>"
            : "") +
        rewardSkinMarkup +
        (options.doubledWithAd
            ? "<div class='sow-menu__mission-doubled-badge'>" +
              videoPlayIconSvg() +
              " <span>" +
              esc(SOW_t("missions.claim_doubled")) +
              "</span></div>"
            : "");
    if (cards) {
        stageEl.insertBefore(banner, cards);
    } else {
        stageEl.appendChild(banner);
    }
}

export function runMissionRewardCelebration(options: MissionCelebrationOptions) {
    if (rewardAnimationRunning) return;
    rewardAnimationRunning = true;
    const token = ++rewardAnimationToken;

    if (menuUi.state) {
        menuUi.state.crowns = (menuUi.state.crowns || 0) + options.crowns;
        menuUi.state.gems = (menuUi.state.gems || 0) + options.gems;
    }
    render();

    const stages: RewardStage[] = [];
    if (options.crowns > 0) {
        stages.push({
            kind: "crowns",
            amount: options.crowns,
            selector: "[data-progression-crowns-value]",
        });
    }
    if (options.gems > 0) {
        stages.push({
            kind: "gems",
            amount: options.gems,
            selector: "[data-progression-gems-value]",
        });
    }

    const canonical = progressionFromState();
    const baseline = Object.assign({}, canonical, {
        crowns: Math.max(0, canonical.crowns - options.crowns),
        gems: Math.max(0, canonical.gems - options.gems),
    });
    const startingProg = displayedProgression || baseline;
    writeProgression(startingProg);

    function finish(_shown: boolean) {
        if (token !== rewardAnimationToken) return;
        rewardAnimationToken += 1;
        rewardAnimationRunning = false;
        removeRewardStage();
        writeProgression(progressionFromState());
        render();
    }

    if (!stages.length && options.rewardSkinId) {
        createRewardStage([], function () {
            finish(true);
        });
        if (activeRewardStage) {
            activeRewardStage.classList.add("sow-menu__reward-stage--mission");
            attachMissionBanner(activeRewardStage, options);
        }
        playCelebrationSound("fanfare");
        return;
    }

    if (reducedRewardMotion()) {
        if (!stages.length) {
            finish(true);
            return;
        }
        const items = createRewardStage(
            stages,
            function () {
                finish(true);
            },
            { useWaapiReveal: false },
        );
        if (activeRewardStage) {
            activeRewardStage.classList.add("sow-menu__reward-stage--mission");
            attachMissionBanner(activeRewardStage, options);
        }
        playCelebrationSound("fanfare");
        items.forEach(function (item) {
            item.amount.textContent = formatRewardCardText(item.stage, 1);
        });
        return;
    }

    runChoreographedStage({
        token,
        stages,
        startValues: startingProg,
        targetValues: canonical,
        stageClassName: "sow-menu__reward-stage--mission",
        closeImmediately: true,
        impactPower: 1.2,
        hasBanner: true,
        hasAudio: true,
        beforeStart: function (stageEl) {
            attachMissionBanner(stageEl, options);
        },
        onComplete: finish,
    });
}

setMissionClaimHandler(function (mission: MenuMission, doubled: boolean) {
    const multiplier = doubled ? 2 : 1;
    runMissionRewardCelebration({
        missionId: mission.id,
        title: SOW_t(mission.title_key),
        description: SOW_t(mission.description_key),
        category: mission.category,
        icon: mission.icon,
        crowns: mission.crowns_reward * multiplier,
        gems: mission.gems_reward * multiplier,
        rewardSkinId: mission.reward_skin_id,
        doubledWithAd: doubled,
    });
});

/** Manual claim of an achievement's extra reward (gems/crowns/hero/skin).
 * Mirrors claimMission: optimistic claimed mark + celebration, then the
 * server's authoritative profile confirms the balance. Laurels are automatic
 * and never claimed here. Only reachable from the own-profile codex. */
function claimAchievementReward(achievementId: string): void {
    const state = menuUi.state;
    if (!state || !achievementId) return;
    if (
        Array.isArray(state.claimed_achievements) &&
        state.claimed_achievements.includes(achievementId)
    ) {
        return;
    }
    const data = menuUi.profileData;
    const srv =
        data && Array.isArray(data.achievements)
            ? data.achievements.find((a) => a && a.id === achievementId)
            : null;
    const gems = Number(srv?.reward_gems) || 0;
    const crowns = Number(srv?.reward_crowns) || 0;
    if (gems <= 0 && crowns <= 0 && !srv?.reward_hero && !srv?.reward_skin) return;

    if (!Array.isArray(state.claimed_achievements)) state.claimed_achievements = [];
    if (!state.claimed_achievements.includes(achievementId)) {
        state.claimed_achievements.push(achievementId);
    }
    if (Array.isArray(state.claimable_achievements)) {
        state.claimable_achievements = state.claimable_achievements.filter(
            (id) => id !== achievementId,
        );
    }
    if (srv) {
        srv.claimed = true;
        srv.claimable = false;
    }
    refreshProfileAchievements(false);
    send("claim_achievement_reward", { achievement_id: achievementId });

    const definition = getAchievementDefinition(achievementId) || srv;
    const title = definition
        ? enrichAchievement(definition, { isOwnProfile: true }).localizedTitle
        : achievementId;
    runMissionRewardCelebration({
        missionId: achievementId,
        title,
        category: "achievement",
        icon: "crown",
        crowns,
        gems,
        doubledWithAd: false,
        kickerLabel: SOW_t("profile.achievements") || "Achievements",
        completedLabel: SOW_t("profile.achievement_completed") || "Completed",
    });
}

document.addEventListener("pointerdown", function (event) {
    const target = event.target instanceof Element ? event.target : null;
    if (
        target instanceof HTMLInputElement &&
        target.type === "range" &&
        (target.dataset.setting === "music_volume" || target.dataset.setting === "sfx_volume")
    ) {
        isDraggingSettingsSlider = true;
    }
    const interactive =
        target?.closest("[data-command], button, input, textarea, a, [role='button']") || null;
    if (interactive && root.contains(interactive)) activeMenuPointerId = event.pointerId;
    const dropdownElement = target && target.closest("[data-control-dropdown]");
    const dropdown = dropdownElement instanceof HTMLElement ? dropdownElement : null;
    if (menuUi.dropdownOpenKey && (!dropdown || dropdown.dataset.dropdownKey !== menuUi.dropdownOpenKey)) {
        setDropdownOpen(menuUi.dropdownOpenKey, false);
    }
});

function finishMenuPointer(event: PointerEvent) {
    if (activeMenuPointerId !== event.pointerId || renderFlushTimer !== null) return;
    isDraggingSettingsSlider = false;
    renderFlushTimer = setTimeout(function () {
        renderFlushTimer = null;
        activeMenuPointerId = null;
        if (menuViewPending) syncMenuStateView();
    }, 0);
}

document.addEventListener("pointerup", function (event) {
    isDraggingSettingsSlider = false;
    finishMenuPointer(event);
});
document.addEventListener("pointercancel", function (event) {
    isDraggingSettingsSlider = false;
    finishMenuPointer(event);
});

/* POKI_SHARED_AUTH_EVENTS_BEGIN */
window.addEventListener("identity:auth-state-change", function () {
    if (!menuUi.state || root.hidden) return;
    const auth = typeof window.SOW_getAuthState === "function" ? window.SOW_getAuthState() || {} : {};
    const reauthenticationRequired = window.SOW_IDENTITY_SESSION_STATUS === "reauthentication_required";
    if (auth.linked && !reauthenticationRequired && menuUi.authModalOpen) {
        menuUi.authModalOpen = false;
        resetAuthFlow();
    }
    if (!root.querySelector("[data-screen-stage]")) {
        render();
        return;
    }
    updateTopbar();
    updateFrameChrome(currentScreen());
    updateDynamic();
    if (menuUi.settingsOpen) syncOverlay("settings", renderSettings());
    if (menuUi.authModalOpen) syncOverlay("auth", renderAuthModal());
    syncProfileDom();
});

window.addEventListener("identity:auth-error", function (event) {
    menuUi.authBusy = false;
    menuUi.authModalOpen = true;
    const detail = event.detail as { message?: unknown } | null;
    menuUi.authError =
        detail && typeof detail.message === "string" ? detail.message : SOW_t("auth.sign_in_unavailable");
    render();
});
/* POKI_SHARED_AUTH_EVENTS_END */

/* POKI_SHARED_STORE_EVENTS_BEGIN */
window.addEventListener("sow:android-purchase-bridge-ready", function () {
    if (menuUi.state && !root.hidden) render();
});

window.addEventListener("sow:android-purchase-result", function (event) {
    const result = event.detail as { request_id?: string; status?: string; product_id?: string };
    if (
        result.request_id &&
        menuUi.storeCheckoutRequestId &&
        result.request_id !== menuUi.storeCheckoutRequestId
    )
        return;
    menuUi.storeCheckoutBusy = false;
    if (!menuUi.state) return;
    menuUi.storeCheckoutRequestId = null;
    if (result.status === "success") {
        menuUi.state.error = null;
        const attempt =
            typeof currentExternalPurchaseAttempt === "function" ? currentExternalPurchaseAttempt() : null;
        if (attempt && (!result.product_id || attempt.product_id === result.product_id)) {
            completeExternalPurchase(attempt.product_id);
        } else {
            menuUi.purchaseIntent = null;
            send("refresh_profile");
        }
    } else if (result.status === "restored") {
        menuUi.purchaseIntent = null;
        send("refresh_profile");
    } else if (result.status === "cancelled") {
        if (typeof abandonExternalPurchaseAttempt === "function")
            abandonExternalPurchaseAttempt(result.product_id);
        if (typeof dismissPurchaseModal === "function") dismissPurchaseModal();
        else {
            menuUi.purchaseModal = null;
            menuUi.purchaseIntent = null;
        }
        menuUi.state.error = SOW_t("menu.purchase_cancelled");
    } else {
        if (typeof abandonExternalPurchaseAttempt === "function")
            abandonExternalPurchaseAttempt(result.product_id);
        if (typeof dismissPurchaseModal === "function") dismissPurchaseModal();
        else {
            menuUi.purchaseModal = null;
            menuUi.purchaseIntent = null;
        }
        menuUi.state.error = SOW_t("menu.purchase_failed");
    }
    render();
});
/* POKI_SHARED_STORE_EVENTS_END */

root.addEventListener("keydown", function (event) {
    const keyboardTarget = event.target instanceof Element ? event.target : null;
    if (!keyboardTarget) return;
    // Enter in the map search must not submit the create form (that would start a match).
    if (event.key === "Enter" && keyboardTarget.matches("[data-role='create-map-search']")) {
        event.preventDefault();
        return;
    }
    const profileTabElement = keyboardTarget.closest(
        "[role='tab'][data-command='profile_tab'], [role='tab'][data-command='switch_store_tab']",
    );
    const profileTab = profileTabElement instanceof HTMLElement ? profileTabElement : null;
    if (profileTab && ["ArrowLeft", "ArrowRight", "Home", "End"].indexOf(event.key) >= 0) {
        const profileTabs = Array.from(
            root.querySelectorAll<HTMLElement>(
                "[role='tab'][data-command='" + profileTab.dataset.command + "']",
            ),
        );
        const profileTabIndex = profileTabs.indexOf(profileTab);
        const tabStep = isRtlDoc() ? -1 : 1;
        if (profileTabs.length && profileTabIndex >= 0) {
            const nextProfileTabIndex =
                event.key === "Home"
                    ? 0
                    : event.key === "End"
                      ? profileTabs.length - 1
                      : (profileTabIndex + (event.key === "ArrowRight" ? tabStep : -tabStep) + profileTabs.length) %
                        profileTabs.length;
            event.preventDefault();
            profileTabs[nextProfileTabIndex].click();
            const selectedProfileTab = root.querySelector<HTMLElement>(
                "[role='tab'][aria-selected='true'][data-command='" + profileTab.dataset.command + "']",
            );
            if (selectedProfileTab) selectedProfileTab.focus();
            return;
        }
    }
    const dropdownTriggerElement = keyboardTarget.closest("[data-role='dropdown-trigger']");
    const dropdownTrigger = dropdownTriggerElement instanceof HTMLElement ? dropdownTriggerElement : null;
    const dropdownOptionElement = keyboardTarget.closest(
        "[data-role='dropdown-option'], [data-command='select_dropdown']",
    );
    const dropdownOption = dropdownOptionElement instanceof HTMLElement ? dropdownOptionElement : null;
    if (dropdownTrigger) {
        if (
            event.key === "ArrowDown" ||
            event.key === "ArrowUp" ||
            event.key === "Enter" ||
            event.key === " "
        ) {
            event.preventDefault();
            const triggerKey = dropdownTrigger.dataset.dropdownKey;
            if (!triggerKey) return;
            setDropdownOpen(triggerKey, true);
            const triggerOptions = dropdownTrigger.parentElement!.querySelectorAll<HTMLElement>(
                "[data-command='select_dropdown']",
            );
            if (triggerOptions.length)
                triggerOptions[event.key === "ArrowUp" ? triggerOptions.length - 1 : 0].focus();
            return;
        }
    }
    if (dropdownOption) {
        const dropdown = dropdownOption.closest("[data-control-dropdown]");
        const options = dropdown
            ? Array.from(dropdown.querySelectorAll<HTMLElement>("[data-command='select_dropdown']"))
            : [];
        const optionIndex = options.indexOf(dropdownOption);
        let nextIndex = optionIndex;
        if (event.key === "ArrowDown") nextIndex = Math.min(options.length - 1, optionIndex + 1);
        if (event.key === "ArrowUp") nextIndex = Math.max(0, optionIndex - 1);
        if (event.key === "Home") nextIndex = 0;
        if (event.key === "End") nextIndex = options.length - 1;
        if (nextIndex !== optionIndex) {
            event.preventDefault();
            options[nextIndex].focus();
            return;
        }
        if (event.key === "Enter" || event.key === " ") {
            event.preventDefault();
            dropdownOption.click();
            return;
        }
    }
    const rankedSelectorElement = keyboardTarget.closest("[data-command='toggle_ranked_queue_picker']");
    const rankedSelector = rankedSelectorElement instanceof HTMLElement ? rankedSelectorElement : null;
    if (rankedSelector && menuUi.rankedQueuePickerOpen && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
        event.preventDefault();
        const rankedOptions = Array.from(
            root.querySelectorAll<HTMLElement>(".sow-menu__ranked-popover [data-command='select_ranked_queue']"),
        );
        if (rankedOptions.length) {
            rankedOptions[event.key === "ArrowUp" ? rankedOptions.length - 1 : 0].focus();
        }
        return;
    }
    const rankedOptionElement = keyboardTarget.closest(".sow-menu__ranked-popover [data-command='select_ranked_queue']");
    const rankedOption = rankedOptionElement instanceof HTMLElement ? rankedOptionElement : null;
    if (rankedOption && ["ArrowDown", "ArrowUp", "Home", "End"].indexOf(event.key) >= 0) {
        const rankedOptions = Array.from(
            root.querySelectorAll<HTMLElement>(".sow-menu__ranked-popover [data-command='select_ranked_queue']"),
        );
        const currentIdx = rankedOptions.indexOf(rankedOption);
        if (rankedOptions.length && currentIdx >= 0) {
            let nextIdx = currentIdx;
            if (event.key === "ArrowDown") nextIdx = (currentIdx + 1) % rankedOptions.length;
            else if (event.key === "ArrowUp") nextIdx = (currentIdx - 1 + rankedOptions.length) % rankedOptions.length;
            else if (event.key === "Home") nextIdx = 0;
            else if (event.key === "End") nextIdx = rankedOptions.length - 1;
            event.preventDefault();
            rankedOptions[nextIdx].focus();
            return;
        }
    }
    if (event.key === "Escape" && menuUi.rankedQueuePickerOpen) {
        event.preventDefault();
        MenuSfx.tactileStep();
        menuUi.rankedQueuePickerOpen = false;
        render();
        root.querySelector<HTMLElement>(".sow-menu__mode-selector")?.focus();
        return;
    }
    if (event.key === "Escape" && menuUi.dropdownOpenKey) {
        event.preventDefault();
        const openKey = menuUi.dropdownOpenKey;
        setDropdownOpen(
            openKey,
            false,
            root.querySelector<HTMLElement>(
                "[data-control-dropdown][data-dropdown-key='" + openKey + "'] [data-role='dropdown-trigger']",
            ),
        );
        return;
    }
    if (event.key === "Escape" && menuUi.missionsModalOpen) {
        event.preventDefault();
        MenuSfx.modalClose();
        menuUi.missionsModalOpen = false;
        syncOverlaysOnly();
        return;
    }
    if (event.key === "Escape" && menuUi.createMapPickerOpen) {
        event.preventDefault();
        MenuSfx.modalClose();
        menuUi.createMapPickerOpen = false;
        syncOverlaysOnly();
        return;
    }
    if (event.key === "Escape" && menuUi.settingsOpen) {
        event.preventDefault();
        MenuSfx.modalClose();
        if (menuUi.signOutConfirmOpen) {
            menuUi.signOutConfirmOpen = false;
            syncOverlaysOnly();
            return;
        }
        menuUi.settingsOpen = false;
        menuUi.signOutConfirmOpen = false;
        menuUi.deleteArmed = false;
        deleteError = "";
        menuUi.dropdownOpenKey = null;
        syncOverlaysOnly();
        return;
    }
    if (event.key === "Escape" && menuUi.purchaseModal) {
        event.preventDefault();
        if (typeof canDismissPurchaseModal === "function" && !canDismissPurchaseModal()) return;
        MenuSfx.modalClose();
        if (typeof dismissPurchaseModal === "function") dismissPurchaseModal();
        else {
            menuUi.purchaseModal = null;
            menuUi.purchaseIntent = null;
        }
        syncOverlaysOnly();
        return;
    }
    if (event.key === "Escape" && (menuUi.skinPickerOpen || menuUi.heroInfoOpen)) {
        event.preventDefault();
        MenuSfx.modalClose();
        menuUi.skinPickerOpen = false;
        menuUi.heroInfoOpen = false;
        menuUi.heroInfoLeaderId = null;
        syncOverlaysOnly();
        return;
    }
    if (event.key === "Escape" && (menuUi.profileMatchDetail || menuUi.profileDetailError || menuUi.profileDetailLoading)) {
        MenuSfx.modalClose();
        menuUi.profileMatchDetail = null;
        menuUi.profileDetailError = "";
        menuUi.profileDetailId = null;
        menuUi.profileDetailLoading = false;
        menuUi.profileDetailRequestKey = null;
        syncOverlaysOnly();
        return;
    }
    if (event.key === "Enter") {
        const input = event.target;
        if (input instanceof HTMLInputElement && input.dataset.role === "display-name") {
            event.preventDefault();
            input.blur();
            return;
        }
    }
    if (event.key !== "Enter" && event.key !== " ") return;
    const targetElement = keyboardTarget.closest("[data-command='join_lobby']");
    if (!(targetElement instanceof HTMLElement) || !root.contains(targetElement)) return;
    event.preventDefault();
    targetElement.click();
});

root.addEventListener("submit", function (event) {
    const form = event.target as HTMLFormElement;
    /* POKI_SHARED_AUTH_SUBMIT_BEGIN */
    if (form.dataset.authForm === "request") {
        event.preventDefault();
        requestAuthOtp();
        return;
    }
    if (form.dataset.authForm === "verify") {
        event.preventDefault();
        verifyAuthOtp();
        return;
    }
    /* POKI_SHARED_AUTH_SUBMIT_END */
    if (form.dataset.form === "report") {
        event.preventDefault();
        if (reportBusy) return;
        const repCreds = selfCreds();
        const reasonField = form.elements.namedItem("reason") as
            RadioNodeList | HTMLInputElement | HTMLSelectElement | null;
        const detailsField = form.elements.namedItem("details") as
            HTMLInputElement | HTMLTextAreaElement | null;
        const reason = reasonField ? reasonField.value : "";
        const details = detailsField ? detailsField.value.trim() : "";
        const reportedAccountId = menuUi.reportTarget;
        if (!repCreds || !reportedAccountId) {
            menuUi.reportOpen = false;
            render();
            return;
        }
        if (reason === "other" && !details) {
            render();
            return;
        }
        reportBusy = true;
        render();
        fetch(profileApi("/profile/anonymous/report"), {
            method: "POST",
            headers: { "Content-Type": "application/json", Accept: "application/json" },
            body: JSON.stringify({
                account_id: repCreds.account_id,
                auth_secret: repCreds.auth_secret,
                reported_account_id: reportedAccountId,
                reason: reason,
                details: details || null,
            }),
        })
            .then(function (response) {
                if (!response.ok) throw new Error("report failed");
                return response.json();
            })
            .then(function () {
                menuUi.reportSent = true;
                menuUi.reportOpen = false;
                try {
                    const list = window.SOW_BLOCKED_IDS || [];
                    if (reportedAccountId && list.indexOf(reportedAccountId) === -1)
                        list.push(reportedAccountId);
                    window.SOW_BLOCKED_IDS = list;
                } catch {}
            })
            .catch(function () {})
            .finally(function () {
                reportBusy = false;
                render();
            });
        return;
    }
    if (form.dataset.form === "join") {
        event.preventDefault();
        MenuSfx.battleLaunch();
        const code = (form.elements.namedItem("code") as HTMLInputElement).value.trim();
        send("join_code", { code: code });
    }
    if (form.dataset.form === "password") {
        event.preventDefault();
        menuUi.passwordDraft = (form.elements.namedItem("password") as HTMLInputElement).value;
        if (menuUi.passwordLobbyId != null && menuUi.passwordDraft) {
            const targetLobby = findLobby(menuUi.passwordLobbyId);
            if (targetLobby) predecodeImageUrl(lobbyThumb(targetLobby), 140);
            MenuSfx.battleLaunch();
            send("join_with_password", { lobby_id: menuUi.passwordLobbyId, password: menuUi.passwordDraft });
        }
    }
    if (form.dataset.form === "create") {
        event.preventDefault();
        MenuSfx.battleLaunch();
        syncCreateDraft(form);
        const config = menuUi.createDraft || cloneConfig();
        if (menuUi.createOffline) {
            menuUi.pendingCreatePreview = null;
            send("start_single_player", { config: config });
        } else {
            menuUi.pendingCreatePreview = {
                map_name: String(config.map_name || "world"),
                game_mode: String(config.game_mode || "FFA"),
                max_players: Number(config.max_players) || 8,
                bot_count: Number(config.bot_count) || 0,
                nation_count: Number(config.nation_count) || 0,
                team_count: Number(config.team_count) || 2,
                bot_difficulty: String(config.bot_difficulty || "Vanilla"),
                global_speed_multiplier:
                    Number(config.global_speed_multiplier) ||
                    Number(menuUi.state?.game_speed_presets?.find((preset) => preset.key === "normal")?.value),
                has_password: Boolean(menuUi.createPassword),
            };
            predecodeImageUrl(lobbyThumb({ map_name: menuUi.pendingCreatePreview.map_name }), 140);
            send("create_game", {
                config: config,
                is_private: menuUi.createPrivate,
                password: menuUi.createPassword || null,
                auto_start_when_full: config.auto_start_when_full !== false,
            });
        }
    }
});

root.addEventListener("input", function (event) {
    const input = event.target;
    if (
        !(input instanceof HTMLInputElement) &&
        !(input instanceof HTMLTextAreaElement) &&
        !(input instanceof HTMLSelectElement)
    )
        return;
    if (input.dataset.authField === "email") menuUi.authEmail = input.value;
    if (input.dataset.authField === "code") menuUi.authCode = input.value.replace(/\D/g, "").slice(0, 6);
    if (input.dataset.role === "browser-search") {
        menuUi.browserSearchQuery = input.value;
        const publicPanel = root.querySelector(".sow-menu__public");
        if (publicPanel) {
            updateLobbyViews();
        }
    }
    if (input.dataset.role === "create-map-search") {
        menuUi.createMapSearchQuery = input.value;
        refreshCreateMapGrid();
        return;
    }
    if (input.dataset.role === "heroes-search") {
        menuUi.heroesSearchQuery = input.value;
        refreshHeroesRoster(true);
    }
    if (input.dataset.role === "achievements-search") {
        menuUi.profileAchievementSearch = input.value;
        resetAchievementFlatLimit();
        refreshProfileAchievements(false);
    }
    const createForm = input.closest("form[data-form='create']");
    if (createForm instanceof HTMLFormElement) {
        syncCreateDraft(createForm);
        const valBadge = createForm.querySelector<HTMLElement>("[data-val-for='" + input.name + "']");
        if (valBadge) valBadge.textContent = input.value;
        if (input instanceof HTMLInputElement && input.type === "range") {
            const min = Number(input.min) || 0;
            const max = Number(input.max) || 100;
            const cur = Number(input.value) || 0;
            const pct =
                max > min ? Math.max(0, Math.min(100, Math.round(((cur - min) / (max - min)) * 100))) : 0;
            input.style.setProperty("--sow-slider-fill", pct + "%");
            const bucket = Math.round(pct / 5);
            if (input.dataset.lastTickBucket !== String(bucket)) {
                input.dataset.lastTickBucket = String(bucket);
                playUiCue(AudioCue.UiSliderTick, 0, pct / 100);
            }
        }
        if (menuUi.createDraft) {
            const totalBadge = createForm.querySelector<HTMLElement>("[data-create-total-forces] b");
            if (totalBadge) {
                const mp = Number(menuUi.createDraft.max_players) || 8;
                const bc = menuUi.createDraft.bot_count != null ? Number(menuUi.createDraft.bot_count) : 128;
                const nc =
                    menuUi.createDraft.nation_count != null
                        ? Number(menuUi.createDraft.nation_count)
                        : 0;
                totalBadge.textContent = String(mp + bc + nc);
            }
        }
    }
    if (input.dataset.setting === "music_volume" || input.dataset.setting === "sfx_volume") {
        const setting = input.dataset.setting;
        const val = Number(input.value);
        const pct = Math.round(val * 100);
        input.style.setProperty("--sow-slider-fill", pct + "%");
        input.style.setProperty("--sow-music-fill", pct + "%");
        const valBadge = root.querySelector<HTMLElement>(
            "[data-val-for='" + (setting === "sfx_volume" ? "sfx_vol" : "music_vol") + "']",
        );
        if (valBadge) valBadge.textContent = pct + "%";
        if (menuUi.state) {
            if (!menuUi.state.settings) menuUi.state.settings = {} as any;
            menuUi.state.settings[setting] = val;
        }
        if (setting === "music_volume") {
            syncAudioSettings({ music_volume: val });
            if (menuUi.state && menuUi.state.phase === "MainMenu") syncMenuMusic(menuUi.state, true, val);
            menuMusicSyncSpectrum();
        } else if (setting === "sfx_volume") {
            syncAudioSettings({ sfx_volume: val });
            const bucket = Math.round(pct / 5);
            if (input.dataset.lastTickBucket !== String(bucket)) {
                input.dataset.lastTickBucket = String(bucket);
                playUiCue(AudioCue.UiSliderTick, 0, val);
            }
        }
    }
    if (input.name === "password" && input.closest("form[data-form='password']")) {
        menuUi.passwordDraft = input.value;
    }
});

root.addEventListener("change", function (event) {
    const input = event.target;
    if (!(input instanceof HTMLInputElement) && !(input instanceof HTMLSelectElement)) return;
    if (input.dataset.role === "create-map-search") return;
    if (input.dataset.role === "display-name") {
        const name = input.value.trim();
        if (name && name !== menuUi.state!.player_name) send("save_display_name", { name: name });
        return;
    }
    if (
        input.name === "ach_category" ||
        input.name === "ach_status" ||
        input.name === "ach_tier" ||
        input.name === "ach_sort"
    ) {
        resetAchievementFlatLimit();
        refreshProfileAchievements();
        return;
    }
    if (input.name === "map_region" && input.closest("[data-menu-overlay='create-map']")) {
        menuUi.createMapRegionFilter = input.value || "all";
        refreshCreateMapGrid();
        return;
    }
    const createForm = input.closest("form[data-form='create']");
    if (createForm instanceof HTMLFormElement) {
        syncCreateDraft(createForm);
        render();
        return;
    }
    if (input.dataset.setting === "locale") {
        if (typeof window.SOW_setLocale === "function") window.SOW_setLocale(input.value);
        return;
    }
    if (!input.dataset.setting) return;
    if (input.dataset.setting === "graphics_quality") {
        syncGpuPerfTierFromGraphicsQuality(input.value);
        send("set_graphics_quality", { value: input.value });
        return;
    }
    if (input.dataset.setting === "skin") {
        if (!menuUi.state?.store_busy) requestSkinEquip(input.value);
        return;
    }
    if (input.dataset.setting === "music_volume" || input.dataset.setting === "sfx_volume") {
        const setting = input.dataset.setting;
        isDraggingSettingsSlider = false;
        const val = Number(input.value);
        if (menuUi.state) {
            if (!menuUi.state.settings) menuUi.state.settings = {} as any;
            menuUi.state.settings[setting] = val;
        }
        send(setting === "sfx_volume" ? "set_sfx_volume" : "set_music_volume", { value: val });
    }
    if (input instanceof HTMLInputElement && input.type === "checkbox" && input.dataset.setting) {
        MenuSfx.toggleSwitch(input.checked);
    }
    if (input instanceof HTMLInputElement && input.dataset.setting === "free_zoom_out")
        send("set_free_zoom_out", { value: input.checked });
    if (input instanceof HTMLInputElement && input.dataset.setting === "haptics") {
        syncAudioSettings({ haptics: input.checked });
        send("set_haptics", { value: input.checked });
    }
    if (input instanceof HTMLInputElement && input.dataset.setting === "show_match_clock")
        send("set_show_match_clock", { value: input.checked });
    if (input instanceof HTMLInputElement && input.dataset.setting === "auto_place_districts")
        send("set_auto_place_districts", { value: input.checked });
    if (input instanceof HTMLInputElement && input.dataset.setting === "show_fps_ping")
        send("set_show_fps_ping", { value: input.checked });
    if (input instanceof HTMLInputElement && input.dataset.setting === "show_dev_tools")
        send("set_show_dev_tools", { value: input.checked });
    if (input instanceof HTMLInputElement && input.dataset.setting === "menu_tips") {
        const disabled = !input.checked;
        if (menuUi.state) menuUi.state.menu_tips_disabled = disabled;
        send("save_menu_guide_progress", {
            guide_id: "settings",
            completed_steps: [],
            current_step: null,
            status: "active",
            menu_tips_disabled: disabled,
        });
        if (!disabled && window.SOW_menu_guide && menuUi.state) {
            window.SOW_menu_guide.update(menuUi.state, menuGuideFacts());
        }
    }
});

function normalizeCompletedExitState(nextState: MenuState): MenuState {
    if (
        nextState.phase === "MainMenu" &&
        nextState.loader_job === "ExitGame" &&
        Number.isSafeInteger(nextState.loader_cycle_id) &&
        nextState.loader_cycle_id <= completedLoaderCycleId
    ) {
        return Object.assign({}, nextState, { loader_job: "Boot", loader_leader: null });
    }
    return nextState;
}

function syncWebLoaderForState(nextState: MenuState) {
    if (typeof window.SOW_syncWebLoader === "function")
        window.SOW_syncWebLoader(
            nextState.loader_job === "EnterGame" && nextState.ranked_matchup
                ? Object.assign({}, nextState, {
                      ranked_matchup_html: renderRankedDuel(nextState.ranked_matchup, true),
                  })
                : nextState,
        );
}

function scheduleRewardPresentation(delay: number) {
    if (
        !menuUi.state ||
        menuUi.state.phase !== "MainMenu" ||
        menuUi.pendingExitScreenIntro ||
        rewardPresentationReady ||
        rewardAnimationTimer !== null
    )
        return;
    rewardAnimationTimer = window.setTimeout(function () {
        rewardAnimationTimer = null;
        if (!menuUi.state || menuUi.state.phase !== "MainMenu") return;
        rewardPresentationReady = true;
        maybePresentRewards();
    }, delay);
}

window.addEventListener("sow:loader-cycle-ready", function (event) {
    const detail = event && (event.detail as { cycle_id?: number } | null);
    const cycleId = detail && detail.cycle_id;
    if (
        typeof cycleId !== "number" ||
        !Number.isSafeInteger(cycleId) ||
        cycleId < latestLoaderCycleId ||
        cycleId < completedLoaderCycleId
    )
        return;
    completedLoaderCycleId = cycleId;
    menuMusicFinishLoaderCycle(cycleId);
    if (
        !menuUi.state ||
        menuUi.state.phase !== "MainMenu" ||
        menuUi.state.loader_job !== "ExitGame" ||
        menuUi.state.loader_cycle_id !== cycleId
    )
        return;

    const replayExitIntro = menuUi.pendingExitScreenIntro;
    menuUi.state = normalizeCompletedExitState(menuUi.state);
    reconcileLeaderSelection(menuUi.state);
    syncMenuMusic(menuUi.state, false);
    if (replayExitIntro) {
        menuUi.pendingExitScreenIntro = false;
        menuUi.previousScreen = null;
    }
    render();
    if (replayExitIntro) scheduleRewardPresentation(250);
});

document.addEventListener("visibilitychange", function () {
    if (document.visibilityState !== "visible") {
        menuMusicPauseForPage();
        flushLeaderPersist();
        if (window.SOW_menu_guide) window.SOW_menu_guide.pause();
        if (menuUi.state && (rewardAnimationRunning || progressionAnimationTarget)) {
            cancelRewardAnimation();
            writeProgression(progressionFromState());
            const unpresentedReceipt = pendingRewardReceipts().some(function (receipt) {
                return !rewardAnimationShown.has(receipt.id);
            });
            if (unpresentedReceipt) displayedProgression = null;
        }
        return;
    }
    syncMenuMusic(menuMusic.state, false);
    if (!menuUi.state || menuUi.state.phase !== "MainMenu") return;
    menuMusicSyncSpectrum();
    if (typeof resumeExternalPurchaseDelivery === "function") resumeExternalPurchaseDelivery(true);
    if (!rewardPresentationReady) scheduleRewardPresentation(0);
    else maybePresentRewards();
});

export function syncMenuStateView() {
    const state = menuUi.state;
    if (!state) return;
    syncWikiPhase(state.phase);
    if (state.phase !== "MainMenu") leaveSkinPreview();
    if (state.phase === "Playing") {
        clearPreservedHomeLobbyList();
        menuViewPending = false;
        if (!root.hidden) {
            root.hidden = true;
            menuUi.lastRenderKey = "";
            syncBladeCanvasVisibility();
            menuMusicSyncSpectrum();
        }
        return;
    }

    const screen = currentScreen();
    if (state.phase === "MainMenu" && !root.hidden && (
        activeMenuPointerId !== null ||
        (screen === menuUi.previousScreen && screen !== "queue" &&
            sowScreenMotion.isActive(root.querySelector<HTMLElement>("[data-screen-stage]")))
    )) {
        // Collapse background DOM work while the tap or transition is in progress.
        menuViewPending = true;
        return;
    }
    menuViewPending = false;
    const key = renderKey();
    if (key !== menuUi.lastRenderKey) {
        render({ precomputedKey: key });
        return;
    }

    syncMenuSkinTheme(state);
    root.hidden = state.phase !== "MainMenu";
    syncBladeCanvasVisibility();
    updateTopbar();
    if (
        menuUi.settingsOpen ||
        menuUi.missionsModalOpen ||
        menuUi.createMapPickerOpen ||
        menuUi.authModalOpen ||
        menuUi.purchaseModal ||
        menuUi.skinPickerOpen ||
        menuUi.skinPreviewId ||
        menuUi.heroInfoOpen ||
        menuUi.profileMatchDetail ||
        menuUi.passwordLobbyId != null ||
        disconnectNoticeVisible
    ) {
        syncAllOverlays();
        syncDropdowns();
    }
    updateLobbyViews();
    updateDynamic();
}

function handleMenuStateUpdate(raw: string, parsed: MenuState) {
    if (typeof raw !== "string" || raw === menuUi.lastRaw) return;
    if (!Number.isSafeInteger(parsed.loader_cycle_id) || parsed.loader_cycle_id < latestLoaderCycleId) {
        return;
    }
    const hadRankedMatchup = Boolean(menuUi.state?.ranked_matchup);
    menuUi.lastRaw = raw;
    menuUi.state = parsed;
    reconcileSkinEquip(parsed);
    reconcileMissionClaimResult(menuUi.state);
    if (menuUi.state?.settings) {
        syncAudioSettings(menuUi.state.settings);
    }
    if (!hadRankedMatchup && menuUi.state?.ranked_matchup) {
        playUiCue(AudioCue.UiMatchFound);
    }
    latestLoaderCycleId = menuUi.state!.loader_cycle_id;
    menuUi.state = normalizeCompletedExitState(menuUi.state);
    reconcileLeaderSelection(menuUi.state);
    syncDisconnectNotice(menuUi.state);
    syncMenuMusic(menuUi.state, false);
    const accountId = menuUi.state!.account_id || "";
    if (rewardAnimationAccount !== accountId) {
        rewardAnimationAccount = accountId;
        rewardAnimationShown.clear();
        rewardAckTimes = Object.create(null);
        if (rewardAckRetryTimer !== null) window.clearTimeout(rewardAckRetryTimer);
        rewardAckRetryTimer = null;
        displayedProgression = null;
        rewardPresentationReady = false;
        cancelRewardAnimation();
        if (rewardAnimationTimer !== null) window.clearTimeout(rewardAnimationTimer);
        rewardAnimationTimer = null;
    }
    if (typeof resumeExternalPurchaseDelivery === "function") resumeExternalPurchaseDelivery(false);
    if (typeof resolvePurchaseModal === "function") resolvePurchaseModal();
    const returnedFromGame =
        menuUi.lastMenuPhase !== null &&
        menuUi.lastMenuPhase !== "MainMenu" &&
        menuUi.state!.phase === "MainMenu" &&
        menuUi.state!.loader_job === "ExitGame";
    menuUi.lastMenuPhase = menuUi.state!.phase;
    if (menuUi.state!.phase !== "MainMenu") {
        rewardPresentationReady = false;
        if (rewardAnimationRunning) {
            cancelRewardAnimation();
            writeProgression(progressionFromState());
        }
        if (rewardAnimationTimer !== null) window.clearTimeout(rewardAnimationTimer);
        rewardAnimationTimer = null;
        maybePresentRewards();
    }
    if (returnedFromGame) {
        menuUi.profileOpen = false;
        menuUi.heroesOpen = false;
        menuUi.campaignOpen = false;
        menuUi.storeOpen = false;
        menuUi.pendingExitScreenIntro = true;
    }
    if (typeof window.SOW_tutorial_menu_state_update === "function") {
        window.SOW_tutorial_menu_state_update(menuUi.state);
    }
    syncProfilePreload(menuUi.state!);
    if (menuUi.state!.phase === "MainMenu" && (menuUi.state!.profile_ready || menuUi.storeOpen)) loadStoreCatalog();
    if (menuUi.state!.waiting && menuUi.passwordLobbyId != null) {
        menuUi.passwordLobbyId = null;
        menuUi.passwordDraft = "";
    }
    syncMenuStateView();
    syncWebLoaderForState(menuUi.state);
    if (menuUi.state!.phase === "MainMenu") scheduleRewardPresentation(250);
}

window.addEventListener("sow:locale-change", function () {
    if (menuUi.state && !root.hidden) render({ forceReplace: true });
});

window.SOW_menu_state_update = handleMenuStateUpdate;
root.hidden = true;
