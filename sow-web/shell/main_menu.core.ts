import { rankEmblem, rankName, rankScoreLabel, rankScoreNumber } from "./main_menu.ranked.ts";
import { avatarImageAttribute } from "./avatar-presentation.ts";
import { setLeaderCatalogProvider, setMapInfoProvider } from "./sow-profile-helpers.ts";
import { zoomInputMode } from "./campaign/rules.ts";
import type {
    HeroBioEntry,
    LocalizedText,
    MenuLeader,
    MenuLobby,
    MenuMap,
    MenuState,
    RankedLadder,
} from "./main_menu.state.ts";
import type {
    ProfileCacheEntry,
    ProfileData,
    ProfileMatch,
    ProfileMatchDetail,
    ProfileRating,
} from "./main_menu.profile.ts";

export interface PurchaseIntent {
    type: "bundle" | "leader" | "skin" | "store_bundle";
    productId?: string;
    leaderId?: string;
    skinId?: string;
    offerId?: string;
    bundleOfferId?: string;
}

export interface PurchaseModal {
    type: "bundle" | "product" | "leader" | "skin" | "store_bundle";
    phase: "confirm" | "processing" | "spending" | "success";
    productId?: string;
    bundleId?: string;
    bundleOfferId?: string;
    gems?: number;
    leaderId?: string;
    skinId?: string;
    currency?: string;
    offerId?: string;
    submitted: boolean;
    timedOut?: boolean;
    gemBaseline?: number;
    gemPresented?: boolean;
    gemFlightStarted?: boolean;
}

export const root = document.getElementById("sow-menu") as HTMLElement;

interface LeaderSelection {
    account_id: string;
    selected_leader: string | null;
    prefer_random_leader: boolean;
}

export interface PendingCreatePreview {
    map_name: string;
    game_mode: string;
    max_players: number;
    bot_count: number;
    nation_count: number;
    team_count: number;
    bot_difficulty: string;
    global_speed_multiplier: number;
    has_password: boolean;
}

interface MenuUi {
    state: MenuState | null;
    lastRaw: string;
    lastRenderKey: string;
    previousScreen: string | null;
    lastMenuPhase: string | null;
    pendingExitScreenIntro: boolean;
    tempSelectedLeader: string | null;
    tempSelectedRandom: boolean;
    browserSearchQuery: string;
    heroesSearchQuery: string;
    heroesRegionFilter: string;
    heroesRarityFilter: string;
    heroesStatusFilter: string;
    heroesSort: string;
    dropdownOpenKey: string | null;
    authModalOpen: boolean;
    authEmail: string;
    authCode: string;
    authOtpSent: boolean;
    authBusy: boolean;
    authError: string;
    authNotice: string;
    settingsOpen: boolean;
    signOutConfirmOpen: boolean;
    profileOpen: boolean;
    profileAccountId: string | null;
    profileTab: string;
    profileAchievementFilter: string;
    profileAchievementSubcategory: string;
    profileAchievementStatus: string;
    profileAchievementTier: string;
    profileAchievementSort: string;
    profileAchievementPlayableOnly: boolean;
    profileAchievementViewMode: "chains" | "grid";
    profileAchievementSearch: string;
    profileAchievementSelectedTiers: Record<string, string>;
    profileData: ProfileData | null;
    rankedRating: ProfileRating | null;
    rankedFfaRating: ProfileRating | null;
    rankedLadder: RankedLadder | null;
    profileRankedQueue: "Ranked1v1" | "RankedFFA";
    profileOverviewQueue: "Ranked1v1" | "RankedFFA";
    selectedRankedQueue: "Ranked1v1" | "RankedFFA";
    rankedQueuePickerOpen: boolean;
    profileHistoryQueueFilter: string;
    profileHistory: ProfileMatch[];
    profileMatchDetail: ProfileMatchDetail | null;
    profileSnapshotLoading: boolean;
    profileHistoryLoading: boolean;
    profileDetailLoading: boolean;
    profileDetailError: string;
    profileDetailId: string | null;
    profileDetailRequestKey: string | null;
    profileOwnId: string | null;
    profileLastPhase: string | null;
    profileNavStack: { accountId: string; tab: string }[];
    storeOpen: boolean;
    storeTab: import("./main_menu.shop.ts").StoreTab;
    storeRarity: string;
    skinCollection: string;
    skinPickerOpen: boolean;
    /** The skin worn by the live territory of PREVIEW. */
    skinPreviewId: string | null;
    heroInfoOpen: boolean;
    heroInfoTab: "overview" | "biography" | "achievements";
    heroInfoLeaderId: string | null;
    heroInfoAchCategory: "all" | "recruit" | "mastery" | "victories";
    heroInfoAchStatus: "all" | "in_progress" | "unlocked" | "locked";
    heroInfoAchSort: "tier" | "closest" | "points";
    heroBioCache: Record<string, Record<string, HeroBioEntry>>;
    heroBioLocaleLoading: string | null;
    heroBioError: string | null;
    heroesOpen: boolean;
    campaignOpen: boolean;
    selectedCampaignEpisode: string | null;
    selectedCampaignSaga: string | null;
    createDraft: MenuState["custom_game_config"] | null;
    createOffline: boolean;
    createPrivate: boolean;
    createPassword: string;
    createMapPickerOpen: boolean;
    createMapSearchQuery: string;
    createMapRegionFilter: string;
    pendingCreatePreview: PendingCreatePreview | null;
    passwordLobbyId: number | null;
    passwordDraft: string;
    storeCheckoutRequestId: string | null;
    storeCheckoutBusy: boolean;
    /** `leaderId:currency` awaiting a second tap in portal hero unlocks. */
    portalUnlockConfirm: string | null;
    purchaseModal: PurchaseModal | null;
    purchaseIntent: PurchaseIntent | null;
    storeCatalogLoading: boolean;
    storeCatalogLoaded: boolean;
    storeCatalogRetryAt: number;
    reportOpen: boolean;
    reportTarget: string | null;
    reportSent: boolean;
    deleteArmed: boolean;
    missionsModalOpen: boolean;
    activeMissionsTab: "onboarding" | "daily" | "weekly";
    swapConfirmMissionId: string | null;
    swapConfirmAd: boolean;
}

function readStoredRankedQueue(): "Ranked1v1" | "RankedFFA" {
    try {
        if (typeof window !== "undefined" && window.localStorage) {
            return window.localStorage.getItem("sow_ranked_queue") === "Ranked1v1"
                ? "Ranked1v1"
                : "RankedFFA";
        }
    } catch {}
    return "RankedFFA";
}

export const menuUi: MenuUi = {
    state: null,
    lastRaw: "",
    lastRenderKey: "",
    previousScreen: null,
    lastMenuPhase: null,
    pendingExitScreenIntro: false,
    tempSelectedLeader: null,
    tempSelectedRandom: false,
    browserSearchQuery: "",
    heroesSearchQuery: "",
    heroesRegionFilter: "all",
    heroesRarityFilter: "all",
    heroesStatusFilter: "all",
    heroesSort: "alpha_asc",
    dropdownOpenKey: null,
    authModalOpen: false,
    authEmail: "",
    authCode: "",
    authOtpSent: false,
    authBusy: false,
    authError: "",
    authNotice: "",
    settingsOpen: false,
    signOutConfirmOpen: false,
    profileOpen: false,
    profileAccountId: null,
    profileTab: "overview",
    profileAchievementFilter: "summary",
    profileAchievementSubcategory: "all",
    profileAchievementStatus: "all",
    profileAchievementTier: "all",
    profileAchievementSort: "smart",
    profileAchievementPlayableOnly: false,
    profileAchievementViewMode: "chains",
    profileAchievementSearch: "",
    profileAchievementSelectedTiers: Object.create(null),
    profileData: null,
    rankedRating: null,
    rankedFfaRating: null,
    rankedLadder: null,
    profileRankedQueue: "RankedFFA",
    profileOverviewQueue: "RankedFFA",
    selectedRankedQueue: readStoredRankedQueue(),
    rankedQueuePickerOpen: false,
    profileHistoryQueueFilter: "all",
    profileHistory: [],
    profileMatchDetail: null,
    profileSnapshotLoading: false,
    profileHistoryLoading: false,
    profileDetailLoading: false,
    profileDetailError: "",
    profileDetailId: null,
    profileDetailRequestKey: null,
    profileOwnId: null,
    profileLastPhase: null,
    profileNavStack: [],
    storeOpen: false,
    storeTab: window.SOW_PORTAL === "jest" ? "gems" : "leaders",
    storeRarity: "all",
    skinCollection: "all",
    skinPickerOpen: false,
    skinPreviewId: null,
    heroInfoOpen: false,
    heroInfoTab: "overview",
    heroInfoLeaderId: null,
    heroInfoAchCategory: "all",
    heroInfoAchStatus: "all",
    heroInfoAchSort: "tier",
    heroBioCache: {},
    heroBioLocaleLoading: null,
    heroBioError: null,
    heroesOpen: false,
    campaignOpen: false,
    selectedCampaignEpisode: null,
    selectedCampaignSaga: "all",
    createDraft: null,
    createOffline: false,
    createPrivate: false,
    createPassword: "",
    createMapPickerOpen: false,
    createMapSearchQuery: "",
    createMapRegionFilter: "all",
    pendingCreatePreview: null,
    passwordLobbyId: null,
    passwordDraft: "",
    storeCheckoutRequestId: null,
    storeCheckoutBusy: false,
    portalUnlockConfirm: null,
    purchaseModal: null,
    purchaseIntent: null,
    storeCatalogLoading: false,
    storeCatalogLoaded: false,
    storeCatalogRetryAt: 0,
    reportOpen: false,
    reportTarget: null,
    reportSent: false,
    deleteArmed: false,
    missionsModalOpen: false,
    activeMissionsTab: "onboarding",
    swapConfirmMissionId: null,
    swapConfirmAd: false,
};

export const profileCache: Record<string, ProfileCacheEntry> = Object.create(null);

const pendingCommands: string[] = [];
let pendingLeaderSelection: LeaderSelection | null = null;

// Line icons live in main_menu.hud.ts (loaded after the menu, used at render time).
export function browserZoomInputMode(): ReturnType<typeof zoomInputMode> {
    const nav: Navigator & { userAgentData?: { mobile?: boolean; platform?: string } } =
        window.navigator;
    const data = nav.userAgentData;
    return zoomInputMode({
        androidTwa: window.SOW_isAndroidTwa?.(),
        mobile: Boolean(data?.mobile),
        userAgent: nav.userAgent,
        platform: data?.platform || nav.platform,
        maxTouchPoints: nav.maxTouchPoints,
    });
}

/** A team's display name from its server name: "Red", "Blue", or "Team 3" and up. */
export function teamDisplayName(team: string): string {
    if (team === "Red") return SOW_t("hud.filter_red_team") || "Red Team";
    if (team === "Blue") return SOW_t("hud.filter_blue_team") || "Blue Team";
    return (SOW_t("hud.filter_team") || "Team") + " " + team.replace("Team ", "");
}

export function menuIcon(name: string, cls?: string): string {
    return window.SOW_hudIcon ? window.SOW_hudIcon(name, cls) : "";
}

export function esc(value: unknown): string {
    return String(value == null ? "" : value)
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;")
        .replace(/"/g, "&quot;")
        .replace(/'/g, "&#39;");
}

export function renderQuickMatchButton(): string {
    const queue = menuUi.selectedRankedQueue === "Ranked1v1" ? "Ranked1v1" : "RankedFFA";
    const r1v1 = menuUi.rankedRating;
    const rFfa = menuUi.rankedFfaRating;
    const activeRating = queue === "RankedFFA" ? rFfa : r1v1;
    const shortQueueTitle = (q: "Ranked1v1" | "RankedFFA") => (q === "RankedFFA" ? "FFA" : "1v1");
    const activeTitle = shortQueueTitle(queue);
    const activeScore = rankScoreNumber(activeRating);
    const activeLeague = rankName(activeRating?.tier || "Nomad", activeRating?.division || null);
    const pickerOpen = Boolean(menuUi.rankedQueuePickerOpen);
    const checkSvg =
        "<svg class='sow-menu__ranked-opt-check' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2.75' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><polyline points='20 6 9 17 4 12'/></svg>";
    const optionMarkup = (optQueue: "Ranked1v1" | "RankedFFA", rating: ProfileRating | null) => {
        const selected = queue === optQueue;
        const title = shortQueueTitle(optQueue);
        return (
            "<button type='button' role='menuitemradio' aria-checked='" +
            selected +
            "' class='sow-menu__ranked-option" +
            (selected ? " is-selected" : "") +
            "' data-command='select_ranked_queue' data-queue='" +
            optQueue +
            "'>" +
            "<span class='sow-menu__ranked-option-emblem' data-ranked-opt-emblem='" +
            optQueue +
            "'>" +
            rankEmblem(rating?.tier || "Nomad", rating?.division || null) +
            "</span>" +
            "<span class='sow-menu__ranked-option-copy'><strong>" +
            esc(title) +
            "</strong><small data-ranked-opt-current='" +
            optQueue +
            "'>" +
            esc(rankScoreLabel(rating)) +
            "</small></span>" +
            (selected ? checkSvg : "") +
            "</button>"
        );
    };
    return (
        "<div class='sow-menu__ranked-dock-shell" +
        (pickerOpen ? " is-picker-open" : "") +
        "'>" +
        "<div class='sow-menu__ranked-popover' role='menu' aria-label='" +
        esc(SOW_t("profile.ranked_modes")) +
        "'" +
        (pickerOpen ? "" : " hidden") +
        ">" +
        optionMarkup("RankedFFA", rFfa) +
        optionMarkup("Ranked1v1", r1v1) +
        "</div>" +
        "<div class='sow-menu__ranked-queue-pair'>" +
        "<button class='sow-menu__primary sow-menu__quick-match' type='button' data-command='quick_match' data-use-selected-queue='1'>" +
        "<span class='sow-menu__quick-match-sheen' aria-hidden='true'></span>" +
        "<span class='sow-menu__quick-match-copy'>" +
        "<span class='sow-menu__quick-match-mode' data-ranked-active-title>" +
        esc(activeTitle) +
        "</span>" +
        "<strong class='sow-menu__quick-match-score' data-ranked-active-current>" +
        esc(activeScore) +
        "</strong>" +
        "<span class='sow-menu__quick-match-league' data-ranked-active-league>" +
        esc(activeLeague) +
        "</span>" +
        "</span>" +
        "</button>" +
        "<button class='sow-menu__mode-selector' type='button' data-command='toggle_ranked_queue_picker' aria-haspopup='menu' aria-expanded='" +
        pickerOpen +
        "' aria-label='" +
        esc(activeTitle + " · " + rankScoreLabel(activeRating)) +
        "'>" +
        "<span class='sow-menu__quick-match-emblem' data-ranked-active-emblem>" +
        rankEmblem(activeRating?.tier || "Nomad", activeRating?.division || null) +
        "</span>" +
        "<svg class='sow-menu__mode-selector-chevron' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2.6' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><polyline points='18 15 12 9 6 15'/></svg>" +
        "</button>" +
        "</div>" +
        "</div>"
    );
}

export function openCustomRoomsCount(): number {
    const lobbies = (menuUi.state && menuUi.state.lobbies) || [];
    return lobbies.filter(function (lobby) {
        return lobby.kind === "Custom" && !lobby.is_private;
    }).length;
}

const CUSTOM_ROOMS_ICON_SVG =
    "<svg class='sow-home__mode-svg' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'>" +
    "<rect x='3' y='3' width='7' height='7' rx='1.5'/>" +
    "<rect x='14' y='3' width='7' height='7' rx='1.5'/>" +
    "<rect x='3' y='14' width='7' height='7' rx='1.5'/>" +
    "<path d='M17.5 14v7M14 17.5h7'/>" +
    "</svg>";

export function renderLobbyBrowserButton(): string {
    const openRooms = openCustomRoomsCount();
    const badge =
        openRooms > 0
            ? "<span class='sow-menu__rooms-badge' data-custom-rooms-badge title='" +
              esc(SOW_t("menu.open_rooms_count", { count: openRooms })) +
              "'>" +
              openRooms +
              "</span>"
            : "";
    return (
        "<button class='sow-menu__secondary sow-menu__browser-btn sow-home__mode-btn' type='button' data-command='open_browser'>" +
        "<span class='sow-home__mode-icon' aria-hidden='true'>" +
        CUSTOM_ROOMS_ICON_SVG +
        "</span>" +
        "<span class='sow-home__mode-label'>" +
        esc(SOW_t("lobbies.custom_game")) +
        "</span>" +
        badge +
        "</button>"
    );
}

export function localizedText(value: LocalizedText | null | undefined): string {
    if (value && typeof value === "object" && value.key) {
        return SOW_t(value.key, value.values || {});
    }
    return String(value == null ? "" : value);
}

export function selfCreds() {
    let id: string | null = null;
    let secret: string | null = null;
    try {
        id = window.localStorage.getItem("sow_account_id");
        secret = window.localStorage.getItem("sow_account_secret");
    } catch {}
    return id && secret ? { account_id: id, auth_secret: secret } : null;
}

function normalizeLeaderSelectionId(value: unknown): string {
    return String(value || "")
        .replace(/[^a-z0-9]/gi, "")
        .toLowerCase();
}

function leaderSelectionMatches(
    selection: Pick<LeaderSelection, "prefer_random_leader" | "selected_leader"> | null,
    preferRandom: boolean | undefined,
    leaderId: string | null | undefined,
): boolean {
    if (!selection || !!selection.prefer_random_leader !== !!preferRandom) return false;
    return (
        !!preferRandom ||
        normalizeLeaderSelectionId(selection.selected_leader) === normalizeLeaderSelectionId(leaderId)
    );
}

export function currentLeaderSelection(): LeaderSelection {
    const accountId = String((menuUi.state && menuUi.state.account_id) || "");
    if (pendingLeaderSelection && pendingLeaderSelection.account_id === accountId) {
        return pendingLeaderSelection;
    }
    const preferRandom = !!(menuUi.state && menuUi.state.prefer_random_leader);
    return {
        account_id: accountId,
        selected_leader: preferRandom ? null : (menuUi.state && menuUi.state.selected_leader) || "Caesar",
        prefer_random_leader: preferRandom,
    };
}

export function stageLeaderSelection(preferRandom: boolean, leaderId: string | null): void {
    const accountId = String((menuUi.state && menuUi.state.account_id) || "");
    if (pendingLeaderSelection && pendingLeaderSelection.account_id !== accountId) {
        pendingLeaderSelection = null;
    }
    if (leaderSelectionMatches(currentLeaderSelection(), preferRandom, leaderId)) return;
    pendingLeaderSelection = {
        account_id: accountId,
        selected_leader: preferRandom ? null : leaderId,
        prefer_random_leader: !!preferRandom,
    };
}

export function reconcileLeaderSelection(nextState: MenuState | null): void {
    if (!pendingLeaderSelection) return;
    const accountId = String((nextState && nextState.account_id) || "");
    if (
        pendingLeaderSelection.account_id !== accountId ||
        leaderSelectionMatches(
            nextState,
            pendingLeaderSelection.prefer_random_leader,
            pendingLeaderSelection.selected_leader,
        )
    ) {
        pendingLeaderSelection = null;
    }
}

export function asset(path: string): string {
    const base = String(window.SOW_ASSETS_URL || "/assets").replace(/\/$/, "");
    const url = base + "/" + path.split("/").map(encodeURIComponent).join("/");
    // One versioning owner: loader.js maps heavy art to content hashes and
    // stamps everything else with the build, exactly like ?v= on the HTML.
    return window.SOW_assetUrl ? window.SOW_assetUrl(url) : url;
}

export function renderShowcaseLoader(gradientId: string): string {
    return (
        "<div class='showcase-loader' aria-hidden='true'><svg class='showcase-loader-ring' viewBox='0 0 120 120' focusable='false'><defs><linearGradient id='" +
        esc(gradientId) +
        "' x1='0' y1='0' x2='1' y2='1'><stop offset='0' class='showcase-loader-head'></stop><stop offset='.45' class='showcase-loader-body'></stop><stop offset='1' class='showcase-loader-tail'></stop></linearGradient></defs><circle class='showcase-loader-orbit' cx='60' cy='60' r='58.5' pathLength='100'></circle><circle class='showcase-loader-track' cx='60' cy='60' r='54'></circle><circle class='showcase-loader-arc' cx='60' cy='60' r='54' pathLength='100' style='stroke:url(#" +
        esc(gradientId) +
        ")'></circle></svg></div>"
    );
}

export function abilityIconMarkup(
    artSlug: string,
    className: string,
    imageAttributes = "",
    trackHeroSelection = false,
): string {
    const slug = leaderArtSlug(artSlug);
    if (!/^[a-z0-9_]+$/.test(slug)) return "";
    return (
        "<img class='" +
        esc(className) +
        "' " +
        avatarImageAttribute(asset("gameplay/icons/abilities/" + slug + ".webp")) +
        " alt=''" +
        (trackHeroSelection
            ? " data-hero-skill-icon data-hero-skill-art-slug='" + esc(slug) + "' fetchpriority='high'"
            : "") +
        (imageAttributes ? " " + imageAttributes : "") +
        ">"
    );
}

export function leaderArtUrl(slug: string, variant?: string): string {
    return window.SOW_leaderArtUrl(slug, variant);
}

export function prepareLeaderArt(
    slugOrLeader: string | MenuLeader,
    fetchPriority?: string,
): Promise<boolean> {
    const leader = typeof slugOrLeader === "string" ? leaderById(slugOrLeader) : slugOrLeader;
    const slug =
        typeof slugOrLeader === "string" && slugOrLeader.toLowerCase() === "random"
            ? "random"
            : leaderArtSlug(leader);
    return slug ? window.SOW_prepareLeaderArt(slug, fetchPriority) : Promise.resolve(false);
}

export const MAIN_NAV_ITEMS = [
    ["store", "shell/mobile-nav/store.webp", "menu.shop"],
    ["heroes", "shell/mobile-nav/heroes.webp", "menu.heroes"],
    ["battle", "shell/mobile-nav/battle.webp", "menu.battle"],
    ["profile", "shell/mobile-nav/profile.webp", "menu.profile"],
];

const DESKTOP_NAV_ORDER: Record<string, number> = {
    battle: 1,
    heroes: 2,
    profile: 3,
    store: 4,
};

export function computeMainNavIndices(
    active: string | null | undefined,
    items: string[][],
): { count: number; rowIndex: number; colIndex: number } {
    const count = Math.max(1, items.length);
    const activeKey = active || "battle";
    const rowFound = items.findIndex(function (item) {
        return item[0] === activeKey;
    });
    const rowIndex = rowFound >= 0 ? rowFound : 0;
    const desktopSorted = items.slice().sort(function (a, b) {
        return (DESKTOP_NAV_ORDER[a[0]] || 99) - (DESKTOP_NAV_ORDER[b[0]] || 99);
    });
    const colFound = desktopSorted.findIndex(function (item) {
        return item[0] === activeKey;
    });
    const colIndex = colFound >= 0 ? colFound : 0;
    return { count: count, rowIndex: rowIndex, colIndex: colIndex };
}

export function renderMainNavMarkup(active: string | null | undefined, items: string[][]): string {
    const indices = computeMainNavIndices(active, items);
    return (
        "<nav class='sow-menu__main-nav' aria-label='" +
        esc(SOW_t("menu.main_menu_navigation")) +
        "' data-active-nav='" +
        esc(active || "") +
        "' style='--sow-nav-count:" +
        indices.count +
        ";--sow-nav-row-index:" +
        indices.rowIndex +
        ";--sow-nav-col-index:" +
        indices.colIndex +
        ";'>" +
        items
            .map(function (item) {
                const selected = active === item[0];
                const label = SOW_t(item[2]);
                return (
                    "<button type='button' class='sow-menu__main-nav-item" +
                    (selected ? " is-active" : "") +
                    "' data-command='main_nav' data-nav-screen='" +
                    item[0] +
                    "'" +
                    (selected ? " aria-current='page'" : "") +
                    " aria-label='" +
                    esc(label) +
                    "'><span aria-hidden='true'><img src='" +
                    esc(asset(item[1])) +
                    "' alt='' width='128' height='128' decoding='async' draggable='false'></span><small>" +
                    esc(label) +
                    "</small></button>"
                );
            })
            .join("") +
        "</nav>"
    );
}

export function currencyAsset(kind: string): string {
    return asset("gameplay/currency/" + kind + ".webp");
}

export function leaderById(id: unknown): MenuLeader {
    const leaders: MenuLeader[] =
        menuUi.state && Array.isArray(menuUi.state.leaders) ? menuUi.state.leaders : [];
    const normalize = function (value: unknown) {
        return String(value || "")
            .normalize("NFD")
            .replace(/[\u0300-\u036f]/g, "")
            .replace(/\u0142/gi, "l")
            .replace(/[^a-z0-9]/gi, "")
            .toLowerCase();
    };
    const wanted = normalize(id);
    const found = wanted
        ? leaders.find(function (leader) {
              return (
                  normalize(leader.id) === wanted ||
                  normalize(leader.slug) === wanted ||
                  normalize(leader.art_slug) === wanted ||
                  normalize(leader.name) === wanted
              );
          })
        : undefined;
    if (found) return found;
    return (
        leaders[0] || {
            id: "Caesar",
            name: "Caesar",
            civilization_key: "heroes.leader_caesar_civilization",
            perk_key: "site.leader_caesar_description",
            slug: "caesar",
            region: "europe",
        }
    );
}

export function leaderArtSlug(leader: MenuLeader | string | null | undefined): string {
    if (typeof leader === "string") {
        const normalize = function (value: unknown) {
            return String(value || "")
                .normalize("NFD")
                .replace(/[\u0300-\u036f]/g, "")
                .replace(/\u0142/gi, "l")
                .replace(/[^a-z0-9]/gi, "")
                .toLowerCase();
        };
        const wanted = normalize(leader);
        const leaders: MenuLeader[] =
            menuUi.state && Array.isArray(menuUi.state.leaders) ? menuUi.state.leaders : [];
        const found = wanted
            ? leaders.find(function (candidate) {
                  return [candidate.id, candidate.slug, candidate.art_slug, candidate.name].some(
                      (value) => normalize(value) === wanted,
                  );
              })
            : undefined;
        return String((found && (found.art_slug || found.slug)) || leader);
    }
    return String((leader && (leader.art_slug || leader.slug)) || "");
}


export function leaderCivilization(leader: MenuLeader | null | undefined): string {
    const key = leader && leader.civilization_key;
    if (key) {
        const value = SOW_t(key);
        if (value && value !== "[" + key + "]") return value;
    }
    return leader && leader.civilization ? leader.civilization : "";
}

function leaderTranslationSlug(leader: MenuLeader | null | undefined): string {
    return leader && leader.slug ? String(leader.slug) : "";
}

export function leaderDisplayName(leader: MenuLeader | null | undefined): string {
    const slug = leaderTranslationSlug(leader);
    if (slug === "random" || String((leader && leader.id) || "").toLowerCase() === "random") {
        const value = SOW_t("heroes.random_leader");
        return value && value !== "[heroes.random_leader]"
            ? value
            : (leader && leader.name) || "Random";
    }
    const key = slug ? "heroes.leader_" + slug + "_name" : "";
    if (key) {
        const value = SOW_t(key);
        if (value && value !== "[" + key + "]") return value;
    }
    return leader && leader.name ? leader.name : "";
}

export function leaderHistoricalName(leader: MenuLeader | null | undefined): string {
    const slug = leaderTranslationSlug(leader);
    if (slug === "random" || String((leader && leader.id) || "").toLowerCase() === "random") {
        return "";
    }
    const key = slug ? "heroes.leader_" + slug + "_historical" : "";
    if (key) {
        const value = SOW_t(key);
        if (value && value !== "[" + key + "]") {
            const displayName = leaderDisplayName(leader);
            return value === displayName ? "" : value;
        }
    }
    return "";
}

function heroBriefingLeader(leaderOrSlug: unknown): MenuLeader | null {
    if (leaderOrSlug && typeof leaderOrSlug === "object") return leaderOrSlug as MenuLeader;
    const slug = String(leaderOrSlug || "")
        .trim()
        .toLowerCase();
    if (slug === "random") return { id: "random", slug: "random" };
    if (!/^[a-z0-9_]+$/.test(slug)) return null;
    const leaders: MenuLeader[] =
        menuUi.state && Array.isArray(menuUi.state.leaders) ? menuUi.state.leaders : [];
    return (
        leaders.find(function (leader) {
            return leader && leader.slug === slug;
        }) || {
            id: slug,
            slug: slug,
            name: slug
                .split("_")
                .map(function (part) {
                    return part.charAt(0).toUpperCase() + part.slice(1);
                })
                .join(" "),
            civilization_key: "heroes.leader_" + slug + "_civilization",
            perk_key: "site.leader_" + slug + "_description",
        }
    );
}

function heroBriefingText(key: string | null | undefined): string {
    if (!key || typeof SOW_t !== "function") return "";
    const value = String(SOW_t(key) || "").trim();
    return value && value !== key && value !== "[" + key + "]" ? value : "";
}

export function renderHeroBriefing(
    leaderOrSlug: unknown,
    surface?: string,
    headingId?: string,
    tagsMarkup?: string,
): string {
    const leader = heroBriefingLeader(leaderOrSlug);
    if (!leader) return "";
    const slug = leader.slug || "";
    const random = slug === "random" || String(leader.id || "").toLowerCase() === "random";
    const name = random
        ? heroBriefingText("heroes.random_leader")
        : heroBriefingText("heroes.leader_" + slug + "_name") || leader.name || "";
    const civilization = random
        ? ""
        : heroBriefingText(leader.civilization_key || "heroes.leader_" + slug + "_civilization") ||
          leader.civilization ||
          "";
    const abilityName = random ? "" : heroBriefingText("site.leader_" + slug + "_ability");
    const description = random
        ? heroBriefingText("heroes.random_leader_description")
        : heroBriefingText(leader.perk_key || "site.leader_" + slug + "_description") ||
          heroBriefingText("site.leader_" + slug + "_description") ||
          heroBriefingText("heroes.enhanced_bonuses");
    const surfaceName =
        ["home", "selection", "modal", "draft"].indexOf(surface || "") !== -1 ? surface : "default";
    const id = /^[a-z][a-z0-9_-]*$/.test(String(headingId || "")) ? " id='" + headingId + "'" : "";
    const headerRow =
        civilization || tagsMarkup
            ? "<div class='sow-hero-briefing__identity-head'>" +
              (civilization
                  ? "<small class='sow-heroes__civilization sow-hero-briefing__civilization'>" +
                    esc(civilization) +
                    "</small>"
                  : "") +
              (tagsMarkup || "") +
              "</div>"
            : "";
    const identity =
        surfaceName === "selection" || surfaceName === "draft"
            ? (tagsMarkup || "") +
              (name ? "<h2" + id + " class='sow-hero-briefing__name'>" + esc(name) + "</h2>" : "") +
              (civilization
                  ? "<small class='sow-heroes__civilization sow-hero-briefing__civilization'>" +
                    esc(civilization) +
                    "</small>"
                  : "")
            : headerRow + (name ? "<h2" + id + " class='sow-hero-briefing__name'>" + esc(name) + "</h2>" : "");
    let ability = "";
    if (random) {
        if (description)
            ability =
                "<div class='sow-hero-briefing__random-copy'><p class='sow-hero-briefing__description'>" +
                esc(description) +
                "</p></div>";
    } else if (abilityName || description) {
        const artSlug = leaderArtSlug(leader) || slug;
        const trackHeroSelection = surfaceName === "selection";
        const icon =
            artSlug && /^[a-z0-9_]+$/.test(artSlug)
                ? "<span class='sow-hero-briefing__icon-slot'>" +
                  abilityIconMarkup(
                      artSlug,
                      "sow-heroes__ability-icon sow-hero-briefing__icon",
                      "decoding='async'",
                      trackHeroSelection,
                  ) +
                  (trackHeroSelection ? renderShowcaseLoader("showcase-loader-arc-skill") : "") +
                  "</span>"
                : "";
        ability =
            "<div class='sow-heroes__perk-row sow-hero-briefing__ability'>" +
            icon +
            "<div class='sow-hero-briefing__ability-copy'>" +
            (abilityName ? "<h3 class='sow-hero-briefing__ability-name'>" + esc(abilityName) + "</h3>" : "") +
            (description
                ? "<p class='sow-heroes__perk sow-hero-briefing__description'>" + esc(description) + "</p>"
                : "") +
            "</div></div>";
    }
    return (
        "<section class='sow-hero-briefing sow-hero-briefing--" +
        surfaceName +
        (random ? " sow-hero-briefing--random" : "") +
        "' data-hero-briefing-surface='" +
        surfaceName +
        "' aria-label='" +
        esc(name) +
        "'>" +
        (identity ? "<div class='sow-hero-briefing__identity'>" + identity + "</div>" : "") +
        ability +
        "</section>"
    );
}

function hideBrokenHeroBriefingIcon(event: Event): void {
    const image = event && (event.target as Element | null);
    const slot = image && (image.parentNode as Element | null);
    if (
        image &&
        image.hasAttribute &&
        image.hasAttribute("data-hero-skill-icon") &&
        image.closest &&
        image.closest(".sow-heroes__featured")
    )
        return;
    if (
        image &&
        image.classList &&
        image.classList.contains("sow-hero-briefing__icon") &&
        slot &&
        slot.classList &&
        slot.classList.contains("sow-hero-briefing__icon-slot")
    ) {
        slot.remove();
    }
}
document.addEventListener("error", hideBrokenHeroBriefingIcon, true);

export function mapInfo(key: string | null | undefined): MenuMap {
    const catalog: MenuMap[] =
        menuUi.state && Array.isArray(menuUi.state.map_catalog) ? menuUi.state.map_catalog : [];
    const found = catalog.find(function (m) {
        return m.key === key;
    });
    if (found) return found;
    return {
        key: key || "world",
        display_name: (key || "WORLD MAP").toUpperCase(),
        width: 2048,
        height: 1024,
    };
}

const MAP_DISPLAY_NAMES: Record<string, string> = {
    africa: "Africa",
    asia: "Asia",
    bajacalifornia: "Baja California",
    eastanglia: "East Anglia",
    eastasia: "East Asia",
    europe: "Europe",
    indiansubcontinent: "Indian Subcontinent",
    mena: "MENA",
    middleeast: "Middle East",
    northamerica: "North America",
    oceania: "Oceania",
    pangaea: "Pangaea",
    southamerica: "South America",
    southeastasia: "Southeast Asia",
    world: "World",
};

// Region of each map for the picker's region filter (same regions as the hero filter).
// Maps not listed here, such as world and pangaea, span several regions: they show under "All" only.
const MAP_REGION_BY_KEY: Record<string, string> = {
    africa: "africa",
    asia: "asia",
    baja: "americas",
    bajacalifornia: "americas",
    bital_pass: "americas",
    chapala: "americas",
    eastanglia: "europe",
    eastasia: "asia",
    europe: "europe",
    iberia: "europe",
    indiansubcontinent: "asia",
    maya: "americas",
    mena: "asia",
    middleeast: "asia",
    northamerica: "americas",
    oceania: "oceania",
    pacific_northwest: "americas",
    peten_bahlam_jol: "americas",
    peten_clearing: "americas",
    peten_dos_pilas: "americas",
    peten_komkom: "americas",
    peten_tikal: "americas",
    peten_ucanal: "americas",
    peten_yellow_rabbit: "americas",
    riviera_maya: "americas",
    se_asia: "asia",
    southamerica: "americas",
    southeastasia: "asia",
    yucatan_peninsula: "americas",
};

export function mapRegion(key: string | null | undefined): string {
    return MAP_REGION_BY_KEY[String(key || "").trim().toLowerCase()] || "";
}

export function filterIcon(shape: string): string {
    return (
        "<svg viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'>" +
        shape +
        "</svg>"
    );
}

/** Region filter shared by the hero roster and the create-game map picker. */
export function renderRegionFilterDropdown(config: {
    key: string;
    label: string;
    name: string;
    value: string;
}): string {
    const value = config.value || "all";
    return SOW_renderDropdown({
        key: config.key,
        label: config.label,
        name: config.name,
        icon: filterIcon("<circle cx='12' cy='12' r='9'/><ellipse cx='12' cy='12' rx='4' ry='9'/><path d='M3 12h18'/>"),
        value: value,
        className: "sow-filter-region" + (value !== "all" ? " is-filtered" : ""),
        options: [
            { value: "all", label: SOW_t("heroes.all_regions"), shortLabel: SOW_t("heroes.region_filter") },
            { value: "europe", label: SOW_t("heroes.europe") },
            { value: "africa", label: SOW_t("heroes.africa") },
            { value: "asia", label: SOW_t("heroes.asia") },
            { value: "americas", label: SOW_t("heroes.americas") },
            { value: "oceania", label: SOW_t("heroes.oceania") },
        ],
    });
}

export function formatMapName(
    value: string | { map_name?: string; key?: string; display_name?: string } | null | undefined,
): string {
    let key: string;
    let displayName = "";
    if (value && typeof value === "object") {
        key = value.map_name || value.key || "";
        displayName = value.display_name || "";
    } else {
        key = value || "";
    }
    key = String(key || "world")
        .trim()
        .toLowerCase();
    if (MAP_DISPLAY_NAMES[key]) return MAP_DISPLAY_NAMES[key];

    const info = mapInfo(key);
    const label = String(displayName || info.display_name || "").trim();
    if (label && label.toLowerCase() !== key) return label;
    return (
        key.replace(/[-_]+/g, " ").replace(/\b[a-z]/g, function (letter) {
            return letter.toUpperCase();
        }) || "World"
    );
}

export function findLobby(id: unknown): MenuLobby | null {
    const lobbies: MenuLobby[] = (menuUi.state && menuUi.state.lobbies) || [];
    return (
        lobbies.find(function (lobby) {
            return lobby.id === id;
        }) || null
    );
}

// Email and social login are offered only on the owned site and Android;
// Poki, Jest and CrazyGames supply their own account system.
export function portalOffersSignIn() {
    return ["poki", "jest", "crazygames"].indexOf(window.SOW_PORTAL) === -1;
}

export function portalOffersStore() {
    return window.SOW_PORTAL !== "poki";
}

export function currentScreen() {
    if (!menuUi.state) return "boot";
    if (menuUi.profileOpen) return "profile";
    if (menuUi.heroesOpen) return "heroes";
    if (menuUi.storeOpen) return "store";
    if (menuUi.campaignOpen) return "campaign";
    if (menuUi.state.waiting) return "queue";
    if (menuUi.state.show_create) return "create";
    if (menuUi.state.show_browser) return "browser";
    return "home";
}

// Commands that start or join a match. A portal may run its between-match
// between-match ad first; the command goes out when the ad ends.
const MATCH_ENTRY_COMMANDS = new Set([
    "quick_match",
    "quick_match_ffa",
    "join_matchmaking",
    "join_lobby",
    "join_with_password",
    "join_code",
    "create_game",
    "start_single_player",
    "start_campaign_episode",
]);

export function send(type: string, extra?: Record<string, unknown>): boolean {
    const command = Object.assign({ type: type }, extra || {});
    const serialized = JSON.stringify(command);
    if (MATCH_ENTRY_COMMANDS.has(type) && typeof window.SOW_portalBeforeMatch === "function") {
        window.SOW_portalBeforeMatch(function () {
            dispatchCommand(serialized);
        });
        return true;
    }
    dispatchCommand(serialized);
    return true;
}

function dispatchCommand(serialized: string) {
    if (typeof window.SOW_menu_command !== "function") {
        pendingCommands.push(serialized);
        return;
    }
    window.SOW_menu_command(serialized);
}

window.SOW_flush_menu_commands = function () {
    if (typeof window.SOW_menu_command !== "function") return;
    while (pendingCommands.length) window.SOW_menu_command(pendingCommands.shift()!);
};

export function selectedHeroBackdrop() {
    const selection = currentLeaderSelection();
    const leader = leaderById(selection && selection.selected_leader);
    const inMenu =
        menuUi.state?.phase === "MainMenu" &&
        menuUi.state.loader_job !== "EnterGame" &&
        menuUi.state.loader_job !== "ExitGame";
    const slug = inMenu && selection?.prefer_random_leader ? "random" : leaderArtSlug(leader);
    if (inMenu) {
        window.SOW_prepareLeaderArt(slug, menuUi.state?.loader_job === "Boot" ? "low" : "high", true);
    }
    return {
        desktop: leaderArtUrl(slug, "desktop"),
        mobile: leaderArtUrl(slug, "mobile"),
    };
}

// The profile identity banner uses landscape art on widescreen and portrait art on narrow vertical screens.
export function profileHeroImage(leaderId: unknown): string {
    return leaderArtUrl(leaderArtSlug(leaderById(leaderId || "Caesar")), "desktop");
}

export function profileHeroPortraitImage(leaderId: unknown): string {
    return leaderArtUrl(leaderArtSlug(leaderById(leaderId || "Caesar")), "mobile");
}

export function avatarImage(leaderId?: unknown): string {
    const selected = arguments.length === 0;
    const selection = selected ? currentLeaderSelection() : null;
    if (arguments.length && !leaderId) return asset("gameplay/avatars/random.webp");
    if (selection && selection.prefer_random_leader) return asset("gameplay/avatars/random.webp");
    if (arguments.length) {
        const explicitLeader = leaderById(leaderId);
        return asset("gameplay/avatars/" + leaderArtSlug(explicitLeader) + ".webp");
    }
    const leader = leaderById(selection && selection.selected_leader);
    return asset("gameplay/avatars/" + leaderArtSlug(leader) + ".webp");
}

export function lobbyThumb(
    lobby: Pick<MenuLobby, "map_name"> | null | undefined,
    image: "thumbnail.webp" | "custom-preview.webp" = "thumbnail.webp"
): string {
    const base = String(window.SOW_MAPS_URL || "/maps").replace(/\/$/, "");
    const bust = String(window.SOW_MAPS_CACHE_BUST || window.SOW_BUILD_TS || "");
    const mapKey = String((lobby && lobby.map_name) || "world")
        .trim()
        .toLowerCase();
    return (
        base +
        "/" +
        encodeURIComponent(mapKey) +
        "/" + image +
        (bust ? "?v=" + encodeURIComponent(bust) : "")
    );
}

export function screenRenderKey(screen: string): string {
    const state = menuUi.state;
    if (!state) return "";
    const locale =
        typeof window !== "undefined" && typeof window.SOW_getLocale === "function"
            ? window.SOW_getLocale()
            : "";
    const base: Record<string, unknown> = {
        phase: state.phase,
        screen,
        locale,
        waiting: state.waiting,
        browser: state.show_browser,
        create: state.show_create,
        account_id: state.account_id,
        connected: state.connected,
        menu_tips_disabled: Boolean(state.menu_tips_disabled),
        first_run_onboarding_enabled: state.first_run_onboarding_enabled !== false,
        menu_guides: state.menu_guides,
    };

    switch (screen) {
        case "home": {
            const homeSelection = currentLeaderSelection();
            base.leader = homeSelection.selected_leader;
            base.random_leader = homeSelection.prefer_random_leader;
            base.error = state.error;
            base.notice = state.notice;
            base.missions = state.missions;
            base.missions_progress = state.missions_progress;
            base.daily_swaps_used = state.daily_swaps_used;
            base.weekly_swaps_used = state.weekly_swaps_used;
            base.ranked_queue = menuUi.selectedRankedQueue;
            base.ranked_picker = menuUi.rankedQueuePickerOpen;
            base.ranked_rating = menuUi.rankedRating
                ? [
                      menuUi.rankedRating.tier,
                      menuUi.rankedRating.division,
                      menuUi.rankedRating.score,
                      menuUi.rankedRating.placements_complete,
                  ]
                : null;
            base.ranked_ffa_rating = menuUi.rankedFfaRating
                ? [
                      menuUi.rankedFfaRating.tier,
                      menuUi.rankedFfaRating.division,
                      menuUi.rankedFfaRating.score,
                      menuUi.rankedFfaRating.placements_complete,
                  ]
                : null;
            break;
        }

        case "browser":
            base.error = state.error;
            base.notice = state.notice;
            break;

        case "create":
            base.error = state.error;
            base.notice = state.notice;
            base.private_game = state.custom_game_is_private;
            base.single_player = state.custom_game_is_sp;
            base.maps = (state.map_catalog || []).map(function (map) {
                return [
                    map.key,
                    map.display_name,
                    map.width,
                    map.height,
                    map.default_roster,
                    (map.roster_presets || []).map(function (preset) {
                        return [preset.id, preset.name];
                    }),
                ];
            });
            base.create_draft = menuUi.createDraft;
            base.create_offline = menuUi.createOffline;
            base.create_private = menuUi.createPrivate;
            base.create_password = menuUi.createPassword;
            break;

        case "queue": {
            const targetId = state.joined_lobby_id || state.pending_lobby_id;
            const activeLobby =
                state.ranked_matchup ||
                (targetId != null
                    ? (state.lobbies || []).find(function (l) {
                          return l.id === targetId;
                      }) || null
                    : null);
            base.active_lobby = targetId;
            base.host = state.is_lobby_host;
            base.ranked_search_active = state.ranked_search_active;
            base.ranked_ffa_search_active = state.ranked_ffa_search_active;
            base.ranked_matchup_id = state.ranked_matchup?.id || null;
            base.ranked_matchup_players = (state.ranked_matchup?.players || []).map(function (player) {
                return [player.player_id, player.name, player.leader, player.is_ready];
            });
            base.lobby_meta = activeLobby
                ? [
                      activeLobby.id,
                      activeLobby.kind,
                      activeLobby.map_name,
                      activeLobby.game_mode,
                      activeLobby.host_name,
                      activeLobby.bot_count,
                      activeLobby.bot_difficulty,
                      activeLobby.nation_count,
                      activeLobby.global_speed_multiplier,
                      activeLobby.has_password,
                  ]
                : null;
            base.host_team_count =
                state.is_lobby_host &&
                activeLobby?.kind === "Custom" &&
                activeLobby.game_mode === "Teams"
                    ? Number(state.custom_game_config?.team_count) || 2
                    : null;
            base.has_preview = !activeLobby && Boolean(menuUi.pendingCreatePreview);
            base.download_error = state.map_download_error;
            base.match_preparing = state.match_preparing;
            base.error = state.error;
            base.notice = state.notice;
            break;
        }

        case "campaign":
            base.campaign = state.campaign;
            base.saga = menuUi.selectedCampaignSaga;
            base.episode = menuUi.selectedCampaignEpisode;
            break;

        case "heroes":
            base.leader = state.selected_leader;
            base.random_leader = state.prefer_random_leader;
            base.selected_skin = state.selected_skin;
            base.store_busy = state.store_busy;
            base.gems = state.gems;
            base.crowns = state.crowns;
            base.leaders_avail = (state.leaders || []).map(function (leader) {
                return [leader.id, leader.available, leader.owned, leader.free_rotation];
            });
            base.skins = ((state.store && state.store.skins) || []).map(function (skin) {
                return [skin.id, skin.owned, skin.cost_gems];
            });
            base.search = menuUi.heroesSearchQuery;
            base.region = menuUi.heroesRegionFilter;
            base.rarity = menuUi.heroesRarityFilter;
            base.status = menuUi.heroesStatusFilter;
            base.sort = menuUi.heroesSort;
            base.portal_unlock = menuUi.portalUnlockConfirm;
            break;

        case "profile":
            base.profile_account = menuUi.profileAccountId;
            base.profile_tab = menuUi.profileTab;
            base.profile_loading = menuUi.profileSnapshotLoading;
            base.profile_updated = menuUi.profileData?.display_name || "";
            base.matches_played = state.profile_stats?.matches_played;
            base.reward_receipts = (state.reward_receipts || []).map(function (receipt) {
                return [receipt.id, receipt.goal_advances, receipt.unlocked_achievements];
            });
            break;

        case "store":
            base.storeTab = menuUi.storeTab;
            base.storeRarity = menuUi.storeRarity;
            base.skinCollection = menuUi.skinCollection;
            // The time left on the offers changes every minute.
            base.storeMinute = Math.floor(Date.now() / 60_000);
            base.selected_skin = state.selected_skin;
            base.store_busy = state.store_busy;
            base.gems = state.gems;
            base.crowns = state.crowns;
            base.laurels = state.laurels;
            base.error = state.error;
            base.notice = state.notice;
            base.store = state.store && {
                gems: state.store.gems,
                crowns: state.store.crowns,
                leaders: (state.store.leaders || []).map(function (leader) {
                    return [
                        leader.id,
                        leader.owned,
                        leader.free_rotation,
                        leader.permanently_free,
                        leader.available,
                        leader.cost_crowns,
                        leader.cost_gems,
                    ];
                }),
                skins: (state.store.skins || []).map(function (skin) {
                    return [skin.id, skin.owned, skin.cost_gems];
                }),
                gem_bundles: (state.store.gem_bundles || []).map(function (bundle) {
                    return [bundle.id, bundle.product_id, bundle.gems, bundle.asset_path, bundle.bonus_percent];
                }),
                offers: (state.store.offers || []).map(function (offer) {
                    return [offer.id, offer.cost, offer.ends_at];
                }),
                bundles: (state.store.bundles || []).map(function (bundle) {
                    return [bundle.id, bundle.cost_crowns, bundle.cost_gems, bundle.ends_at];
                }),
            };
            break;

        default:
            break;
    }

    return JSON.stringify(base);
}

export function renderKey(): string {
    return screenRenderKey(currentScreen());
}

setLeaderCatalogProvider(function () {
    return menuUi.state && Array.isArray(menuUi.state.leaders) ? menuUi.state.leaders : [];
});
setMapInfoProvider(mapInfo);
