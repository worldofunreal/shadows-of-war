import { buildingLine, buildingPageText, eraName } from "./building-lines.ts";
import { closeLayer, layerOpen, openLayer } from "./layer-motion.ts";
import {
  profilerActive,
  recordHudCounts,
  recordJsMetric,
} from "./sow-profiler.ts";
import {
  BUILDING_GLYPHS,
  HUD_ICONS,
  renderHudIcon,
  renderStatusIcon,
  renderUnitIcon,
} from "./sow-icons.ts";
import {
  formatCompactHudMetric,
  formatCompactNumber as formatEndgameCompact,
} from "./number-format.ts";
import {
  AudioCue,
  BuildingModeSubtype,
  installSurfaceHoverPressAudio,
  MenuSfx,
  playUiCue,
  hapticsSupported,
  syncAudioSettings,
} from "./audio/index.ts";
import {
  type AvatarExpression,
  avatarAssetUrl,
  avatarPortraitPath,
  clearAvatarPortrait,
  loadAvatarImage,
  setAvatarImage,
  setAvatarPortrait,
} from "./avatar-presentation.ts";
import {
  abilityIconMarkup,
  browserZoomInputMode,
  esc,
  leaderArtUrl,
  teamDisplayName,
} from "./main_menu.core.ts";
import { computeEndgameStatRollups } from "./main_menu.motion.ts";
import {
  renderAutoPlaceDistrictsSettingRow,
  renderGraphicsQualitySettingRow,
  renderLocaleSettingRow,
  renderWikiSettingRow,
  resolveGraphicsQuality,
} from "./main_menu.settings.ts";
import { syncGpuPerfTierFromGraphicsQuality } from "./main_menu.motion.ts";
import {
  createRequestToastDeckState,
  dismissAllRequestToasts,
  dismissFrontRequestToast,
  dismissRequestToastByKey,
  isValidInboxRequest,
  readRequestCountdown,
  reconcileRequestToastDeck,
  requestKey,
  resetRequestToastDeck,
  resolveRequestToastMaxVisible,
  syncRequestCountdowns,
  type RequestCountdownRecord,
  type RequestToastDeckState,
  type RequestToastEntry,
} from "./request-toast-deck.ts";
import { syncDropdownScope } from "./sow-dropdown.ts";
import { SOWTooltip } from "./sow-tooltip.ts";
import { wikiTooltipActions } from "./sow-wiki-dialog.ts";
import {
  resolveBuildingHudHotkey,
  sortCityDistrictsForDisplay,
  visibleNuclearIndices,
} from "./hud-hotkeys.ts";
import {
  resolveTransferHotkey,
  resolveTransferMaxTarget,
} from "./transfer-hotkeys.ts";
import { resolveFfaExitView } from "./ffa-exit-view.ts";
import { applyEraScene, createEraView, ERA_IDS } from "./main_menu.era.ts";
import type {
  HudAvatarIdentity,
  HudAvatarTransition,
  HudBuildingChip,
  HudBuildingLodKey,
  HudBuildingPlacement,
  HudBuildingCelebrationItem,
  HudBuildingProduction,
  HudCombatOperation,
  HudDevTools,
  HudInboxRequest,
  HudLeaderboard,
  HudLeaderboardPlayer,
  HudLeaderboardTeam,
  HudMapFeedback,
  HudMapMenu,
  HudMapMenuBuilding,
  HudMapMenuItem,
  HudNotification,
  HudStateEnvelope,
  HudDevParameter,
  MenuHudPayload,
  MenuLeader,
  MenuSettings,
} from "./main_menu.state.ts";

type HudPanel =
  | "leaderboard"
  | "inbox"
  | "settings"
  | "building"
  | "fleet"
  | null;
const DEFAULT_ATTACK_RATIO = 0.25;
type HudCommandValue =
  | string
  | number
  | boolean
  | null
  | number[]
  | string[]
  | Record<string, unknown>;
type HudCommandPayload = Record<string, HudCommandValue>;
type HudScreenSize = { width: number; height: number };
type HudEndgameStats = NonNullable<MenuHudPayload["player_endgame_stats"]>;
type MatchAnalyticsSnapshot = {
  tick: number;
  time_seconds: number;
  troops: number;
  gold: number;
  territory_tiles: number;
  territory_percent: number;
  troops_per_second: number;
  gold_per_second: number;
  era_points: number;
  era_cards_mask: number;
  council_economy: string | null;
  council_attack: string | null;
};
type MatchAnalyticsPlayer = {
  player_id: number;
  name: string;
  player_type: string;
  leader: string;
  team: string | null;
  era_choices: { tick: number; era: string; card: string }[];
  council_modes: {
    tick: number;
    economy: string;
    attack: string;
    gold_interval_seconds: number;
  }[];
  snapshots: MatchAnalyticsSnapshot[];
};
type MatchAnalyticsCombat = {
  time_seconds: number;
  attacker_id: number;
  defender_id: number;
  attack_multiplier: number;
  defense_multiplier: number;
  average_troops_committed: number;
  attacker_troops_lost: number;
  defender_troops_lost: number;
  tiles_captured: number;
};
type MatchAnalyticsPayload = {
  schema_version: number;
  match_id: string;
  sample_interval_seconds: number;
  duration_seconds: number;
  game_speed_multiplier: number;
  players: MatchAnalyticsPlayer[];
  combat: MatchAnalyticsCombat[];
  combat_rows_truncated: boolean;
};
type HudEndgameRefs = Record<
  "kills" | "assists" | "maxTerritory" | "goldReceived" | "troopsReceived",
  HTMLElement | null
>;
type HudNotificationAvatar = {
  wrapper: HTMLElement;
  image: HTMLImageElement;
  emblem: HTMLElement;
};
type HudNotificationCard = {
  card: HTMLElement;
  seal: HTMLElement;
  avatars: HudNotificationAvatar[];
  locate: HTMLButtonElement;
  copy: HTMLElement;
  renderKey: string;
};
type ActiveHudNotification = {
  entry: HudNotification | HudMapFeedback;
  priority: number;
  group: string;
  sumValues: boolean;
  expiresAt: number;
  createdAt: number;
  totals: Record<string, number> | null;
};
type ActiveMapFeedback = {
  entry: HudMapFeedback;
  priority: number;
  expiresAt: number;
};
type NotificationRenderItem = {
  entry: HudNotification | HudMapFeedback;
  priority: number;
};
type PlayerIdentityParts = {
  element: HTMLElement;
  portrait: HTMLImageElement;
  emblem: HTMLElement;
  copy: HTMLElement;
  name: HTMLElement;
};
// What the requester asks for, then what a trade gives back.
type InboxAmount = "gold" | "troops" | "pay_gold" | "pay_troops";
type InboxRequestParts = PlayerIdentityParts & {
  type: HTMLElement;
  timer: HTMLElement;
  progressFill: HTMLElement;
  resources: HTMLElement;
  amounts: Record<InboxAmount, { element: HTMLElement; value: HTMLElement }>;
  swap: HTMLElement;
  accept: HTMLButtonElement;
  reject: HTMLButtonElement;
  requestKey: string;
  patchedSignature: string;
  lastTimerSeconds: number;
  lastTimerUrgent: boolean | null;
  countdownAnchorKey: string;
  countdownAnimAlt: boolean;
};
type RequestToastCardParts = InboxRequestParts & {
  stackIndex: number;
};
type LeaderboardSortMode =
  | "rank"
  | "troops"
  | "gold"
  | "troop_rate"
  | "gold_rate"
  | "kills"
  | "alpha";
type LeaderboardRow = {
  card: HTMLElement;
  rank: HTMLElement;
  avatarWrap: HTMLElement;
  avatarImg: HTMLImageElement;
  avatarBadge: HTMLElement;
  name: HTMLElement;
  botBadge?: HTMLElement;
  duelistBadge?: HTMLElement;
  territory: HTMLElement;
  troops: HTMLElement;
  gpsBtn: HTMLButtonElement;
  transferBtn: HTMLButtonElement;
  key: string;
};
type LeaderboardTeamRow = {
  card: HTMLElement;
  rank: HTMLElement;
  name: HTMLElement;
  territory: HTMLElement;
  key: string;
};
type CombatOperationRow = {
  element: HTMLElement;
  portrait: HTMLImageElement;
  emblem: HTMLElement;
  glyph: HTMLElement;
  name: HTMLElement;
  details: HTMLElement;
  detailsLabel: HTMLElement;
  detailsSeparator: HTMLElement;
  detailsEta: HTMLElement;
  troops: HTMLElement;
  actions: HTMLElement;
  focusButton: HTMLButtonElement | null;
  counterButton: HTMLButtonElement | null;
  actionKey: string;
  presentationKey: number;
};
type RingEmote = NonNullable<Window["SOW_EMOTE_CATALOG"]>["emotes"][number];
type RingActionSlot = {
  type: "action";
  item: HudMapMenuItem;
  presentation:
    | { state: string; key: string; icon: string; disabled: boolean }
    | null
    | undefined;
};
type HudActionReasonItem = Partial<HudMapMenuItem>;
type RingSlot =
  | RingActionSlot
  | { type: "group"; group: "build" | "emote" }
  | { type: "emote"; definition: RingEmote };
type RingPress = { id: number | null; fromOpen: boolean };
type RingHold = { index: number; started: number };
type CompleteHudDevTools = HudDevTools & {
  schema: NonNullable<HudDevTools["schema"]>;
  groups: NonNullable<HudDevTools["groups"]>;
};
type HudRingState = Partial<
  Pick<
    MenuHudPayload,
    | "emote_cooldown_seconds"
    | "emote_locked"
    | "player_leader"
    | "gold"
  >
> & {
  map_menu?: HudMapMenu | null;
};
type HudRefs = {
  fps: HTMLElement;
  ping: HTMLElement;
  diagnostics: HTMLElement;
  matchStatus: HTMLElement;
  nameplate: HTMLElement;
  mobileHoverName: HTMLElement;
  mobileHoverEra: HTMLElement;
  mobileHoverMetrics: HTMLElement;
  plateAvatar: HTMLImageElement;
  plateName: HTMLElement;
  plateFill: HTMLElement;
  plateTroops: HTMLElement;
  plateGold: HTMLElement;
  plateGoldWrap: HTMLElement;
  plateGoldRate: HTMLElement;
  plateTroopRate: HTMLElement;
  inboxCount: HTMLElement;
  hoverCard: HTMLElement;
  hoverAvatar: HTMLImageElement;
  hoverEmblem: HTMLElement;
  hoverName: HTMLElement;
  hoverBadges: HTMLElement;
  hoverEra: HTMLElement;
  hoverPct: HTMLElement;
  hoverTroops: HTMLElement;
  hoverTroopRate: HTMLElement;
  hoverGold: HTMLElement;
  hoverGoldRate: HTMLElement;
  hoverKillsWrap: HTMLElement;
  hoverKills: HTMLElement;
  hoverBlds: HTMLElement;
  hoverBuildingPreview: HTMLElement;
  leftRail: HTMLElement;
  slider: HTMLInputElement;
  armyAllocation: HTMLElement;
  armyRatio: HTMLElement;
  rightRail: HTMLElement;
  devSidebar: HTMLElement;
  devBtn: HTMLElement;
  settings: HTMLElement;
  deployBtn: HTMLElement;
  deployTimer: HTMLElement;
  deployFill: HTMLElement;
  deployStatus: HTMLElement;
  deployLocate: HTMLElement;
  buildingsStrip: HTMLElement;
  worldCelebrationsOverlay: HTMLElement;
  buildingButtons: HTMLButtonElement[];
  panelButtons: HTMLButtonElement[];
  leaderboard: HTMLElement;
  rows: HTMLElement;
  lbSearch: HTMLInputElement;
  lbEmpty: HTMLElement;
  lbToolbar: HTMLElement;
  lbTeamWrap: HTMLElement;
  inbox: HTMLElement;
  inboxRows: HTMLElement;
  inboxFilters: HTMLElement;
  inboxFilterButtons: HTMLButtonElement[];
  inboxBulk: HTMLElement;
  inboxAcceptAll: HTMLButtonElement;
  inboxRejectAll: HTMLButtonElement;
  inboxClose: HTMLElement;
  inboxButton: HTMLElement;
  inboxTotal: HTMLElement;
  inboxEmpty: HTMLElement;
  inboxRequests: Record<string, InboxRequestParts>;
  inboxRequestKeys: string[];
  inboxRenderKey: string;
  requestToasts: HTMLDivElement;
  requestToastStack: HTMLDivElement;
  requestToastMore: HTMLButtonElement;
  requestToastCards: RequestToastCardParts[];
  transfer: HTMLElement;
  transferTitle: HTMLElement;
  transferTarget: HTMLElement;
  transferClose: HTMLElement;
  transferReturnFocus: HTMLElement | null;
  transferGold: HTMLInputElement;
  transferTroops: HTMLInputElement;
  transferHint: HTMLElement;
  transferSend: HTMLButtonElement;
  transferRequest: HTMLButtonElement;
  transferTrade: HTMLButtonElement;
  transferDirTroops: HTMLButtonElement;
  transferDirGold: HTMLButtonElement;
  transferStockTroops: HTMLElement;
  transferStockMaxTroops: HTMLElement;
  transferStockGold: HTMLElement;
  transferIdentity: PlayerIdentityParts;
  betrayal: HTMLElement;
  betrayalTitle: HTMLElement;
  betrayalCopy: HTMLElement;
  betrayalTarget: HTMLElement;
  betrayalCancel: HTMLElement;
  betrayalConfirmLabel: HTMLElement;
  betrayalReturnFocus: HTMLElement | null;
  betrayalIdentity: PlayerIdentityParts;
  surrender: HTMLElement;
  surrenderCard: HTMLElement;
  surrenderTitle: HTMLElement;
  surrenderPlaceWrap: HTMLElement;
  surrenderPlaceLabel: HTMLElement;
  surrenderPlace: HTMLElement;
  surrenderNote: HTMLElement;
  surrenderStats: HTMLElement;
  surrenderStatValues: HudEndgameRefs;
  surrenderPortrait: HTMLImageElement;
  surrenderCancel: HTMLElement;
  surrenderActionLabel: HTMLElement;
  endgame: HTMLElement;
  endgameCard: HTMLElement;
  endgameBanner: HTMLElement;
  endgamePortrait: HTMLImageElement;
  endgameStatValues: HudEndgameRefs;
  endgameObserve: HTMLButtonElement;
  mapMenu: HTMLElement;
  placementOverlay: HTMLElement;
  placementPanel: HTMLElement;
  placementArrows: Record<"up" | "right" | "down" | "left", HTMLButtonElement>;
  operations: HTMLElement;
  operationRows: HTMLElement;
  combatOperationRows: Record<string, CombatOperationRow>;
  combatOperationsOrderKey: string;
  notifications: HTMLDivElement;
  topbar: HTMLElement;
  dock: HTMLElement;
  dockStack: HTMLElement;
  mapFeedback: HTMLDivElement;
};

function requiredHudElement(id: string): HTMLElement {
  const element = document.getElementById(id);
  if (!(element instanceof HTMLElement))
    throw new Error("Missing HUD element: " + id);
  return element;
}

function requiredHudInput(id: string): HTMLInputElement {
  const element = requiredHudElement(id);
  if (!(element instanceof HTMLInputElement))
    throw new Error("HUD element is not an input: " + id);
  return element;
}

function requiredHudImage(id: string): HTMLImageElement {
  const element = requiredHudElement(id);
  if (!(element instanceof HTMLImageElement))
    throw new Error("HUD element is not an image: " + id);
  return element;
}

function requiredHudButton(id: string): HTMLButtonElement {
  const element = requiredHudElement(id);
  if (!(element instanceof HTMLButtonElement))
    throw new Error("HUD element is not a button: " + id);
  return element;
}

function requiredHudButtonQuery(
  root: ParentNode,
  selector: string,
): HTMLButtonElement {
  const element = root.querySelector(selector);
  if (!(element instanceof HTMLButtonElement))
    throw new Error("Missing HUD button: " + selector);
  return element;
}

function requiredHudQuery(root: ParentNode, selector: string): HTMLElement {
  const element = root.querySelector(selector);
  if (!(element instanceof HTMLElement))
    throw new Error("Missing HUD element: " + selector);
  return element;
}

(function () {
  "use strict";

  // ─────────────────────────────────────────────────────────
  // HUD CONTROLLER (DOM Overlay for In-Game RTS Matches)
  // ─────────────────────────────────────────────────────────
  const hudRoot = document.getElementById("sow-hud");
  let hudDevLayer = document.getElementById("sow-hud-dev-layer");
  let hudState: HudStateEnvelope | null = null;
  let activeHudAudioSlider: HTMLInputElement | null = null;
  let activeHudAudioSliderPointerId: number | null = null;
  let lastHudRaw = "";
  let matchAnalyticsMatchId: string | null = null;
  let matchAnalyticsData: MatchAnalyticsPayload | null = null;
  let hudScreenSize: HudScreenSize | null = null;
  let activeHudPanel: HudPanel = null;
  let requestDecisionInboxOpened = false;
  let allianceOfferToastPinned = false;
  let allianceOfferOverlayCleared = false;
  let betrayalOpen = false;
  let emoteTextKey = "";
  let emoteTextTarget: Window["SOW_menu_command"] | null = null;
  let heroEmoteTextsKey = "";
  let heroEmoteTextsCache: Record<
    string,
    Record<string, [string, string, string]>
  > = {};
  let localEmoteCooldownUntil = 0;
  let localEmoteSendsInCycle = 0;
  let localEmoteLocked = false;
  const LOCAL_EMOTE_CYCLE_SIZE = 6;
  let hudSafeArea = [0, 0, 0, 0];
  let surrenderModalOpen = false;
  let eraView: ReturnType<typeof createEraView> | null = null;
  let wasSurrenderModalOpen = false;
  let lastSurrenderExitPlace = 0;
  let lastSurrenderExitTotal = 0;
  let surrenderShiftTimer = 0;
  let wasEndgameOpen = false;
  let leaveTimer = 0;
  let mapMenuCloseTimer = 0;
  let mapMenuAnimTimer = 0;
  let lastBuildingCardSession = "";
  let lastRadialView: "" | "root" | "build" | "emote" = "";
  let devSidebarOpen = false;
  let devToolsSchemaKey = "";
  let devTab = "";
  let devControlIndex: Record<string, HTMLElement> = Object.create(null);
  let devStepTimer = 0;
  let devResetTimer = 0;
  let hudDropdownOpenKey: string | null = null;

  let hudInitialized = false;
  let hudRefs: ReturnType<typeof createHudRefs> | null = null;
  let leaderboardRows: Record<string, LeaderboardRow> = Object.create(null);
  let leaderboardTeamRows: Record<string, LeaderboardTeamRow> =
    Object.create(null);
  let leaderboardBoard: HudLeaderboard | null = null;
  /** The window of rankings last asked of the engine. */
  let leaderboardFirst = 0;
  let leaderboardCount = 30;
  let leaderboardFrame = 0;
  let leaderboardPanelOpen = false;
  let leaderboardOpenedAtMs = 0;
  let leaderboardSyncRetryAtMs = 0;
  // When we may ask each target again: the same ~10s the server enforces per pair.
  const TRANSFER_REQUEST_COOLDOWN_MS = 10_000;
  const transferRequestReadyAt: Record<number, number> = Object.create(null);
  const transferFollowsMax: Record<"troops" | "gold", boolean> = {
    troops: false,
    gold: false,
  };
  let leaderboardFilterQuery = "";
  let leaderboardTeamFilter: string = "all";
  let leaderboardTypeFilter: "all" | "humans" | "bots" = "all";
  let leaderboardSortMode: LeaderboardSortMode = "rank";
  let leaderboardIs1v1 = false;
  let pendingCounterAttacks: Record<string, number> = Object.create(null);
  let lastLeaderboardTeams: HudLeaderboardTeam[] = [];
  let notificationCursor = 0;
  let notificationTimer: number | null = null;
  let bellRingTimer: number | null = null;
  let lastInboxCount = -1;
  let lastAllianceInboxCount = -1;
  let inboxDataVersion = 0;
  let pendingFreshInbox = false;
  let requestToastStateVersion = 0;
  let requestToastRenderKey = "";
  let lastRequestToastsVisible: boolean | null = null;
  let lastRequestToastsStackCount = -1;
  let cachedIntegerLocale = "";
  let cachedIntegerFormatter: Intl.NumberFormat | null = null;
  let visibilityListenerBound = false;
  const requestCountdowns = new Map<string, RequestCountdownRecord>();
  const requestToastDeck: RequestToastDeckState = createRequestToastDeckState();
  type RequestToastExitMode = "accept" | "dismiss" | "expire";
  const pendingToastExitModes = new Map<string, RequestToastExitMode>();
  const leavingToastCards = new Map<
    string,
    { element: HTMLElement; timer: number | null }
  >();
  let requestToastExpiryTimer: number | null = null;
  let requestCountdownTimer: number | null = null;
  type InboxCategoryFilter = "all" | "alliance" | "aid";
  let inboxFilter: InboxCategoryFilter = "all";
  let latestInboxRequests: HudInboxRequest[] = [];
  let activeNotifications: ActiveHudNotification[] = [];
  let notificationCards: HudNotificationCard[] = [];
  const notificationCardsByKey = new Map<string, HudNotificationCard>();
  const notificationEnterAnimations = new WeakMap<
    HTMLElement,
    {
      frame: number | null;
      timer: number | null;
      listener: EventListener | null;
    }
  >();
  const leavingNotificationCards = new Map<
    string,
    { parts: HudNotificationCard; timer: number | null }
  >();
  let compactNotificationPending = false;
  let notificationLayoutFrame = 0;
  let notificationResizeObserver: ResizeObserver | null = null;
  let notificationMutationObserver: MutationObserver | null = null;
  let notificationLayoutStarted = false;
  let notificationLayoutStory: HTMLElement | null = null;
  let notificationLayoutObjective: HTMLElement | null = null;
  let notificationLayoutNameplate: HTMLElement | null = null;
  let notificationLayoutNotifications: HTMLElement | null = null;
  let notificationLayoutState = "";
  let mapFeedbackCursor = 0;
  let mapFeedbackTimer: number | null = null;
  let activeMapFeedback: ActiveMapFeedback | null = null;
  let mapFeedbackCard: HudNotificationCard | null = null;
  const avatarIdentityKeys = new WeakMap<HTMLImageElement, string>();
  const MAP_FEEDBACK_DURATION_MS = 2000;
  const MAP_FEEDBACK_FADE_OUT_MS = 180;
  let mapMenuView: "root" | "build" | "emote" = "root";
  const ring = {
    session: "",
    hot: -1,
    slots: [] as RingSlot[],
    radial: null as HTMLElement | null,
    readout: null as HTMLElement | null,
    readoutTitle: null as HTMLElement | null,
    readoutDetail: null as HTMLElement | null,
    targetSummary: null as HTMLElement | null,
    hub: null as HTMLElement | null,
    portrait: null as HTMLImageElement | null,
    emblem: null as HTMLElement | null,
    buttons: [] as HTMLButtonElement[],
    sectors: [] as HTMLElement[],
    badges: [] as Array<HTMLElement | null>,
    etas: [] as Array<HTMLElement | null>,
    radialRect: null as {
      left: number;
      top: number;
      width: number;
      height: number;
    } | null,
    geometryAnimatedUntil: 0,
    positionKey: "",
    positionMetricsDirty: true,
    positionHalf: 0,
    readoutSpace: 0,
    positionX: null as number | null,
    positionY: null as number | null,
    positionViewportWidth: -1,
    positionViewportHeight: -1,
    press: null as RingPress | null,
    hold: null as RingHold | null,
    holdConfirmed: false,
    pointerDown: false,
    pointerId: null as number | null,
    pointerFrame: 0,
    pendingPointerMove: null as {
      menu: HTMLElement;
      x: number;
      y: number;
      pointerType: string;
    } | null,
  };
  const allocationHoverNone = window.matchMedia
    ? window.matchMedia("(hover: none)")
    : null;
  let lastAllocationKey = "";
  const EMPTY_CAMPAIGN_UNLOCKS: {
    buildings: Record<string, number>;
    actions: string[];
  } = {
    buildings: {},
    actions: [],
  };
  const DEFAULT_HUD_SETTINGS: MenuSettings = {
    mute_all: false,
    music_volume: 0.4,
    sfx_volume: 0.6,
    reduced_motion: false,
    free_zoom_out: false,
    graphics_quality: "medium",
    graphics_textures_pending: false,
    terrain_relief: true,
    auto_place_districts: true,
    show_fps_ping: false,
    show_match_clock: false,
    haptics: true,
    show_dev_tools: false,
    show_dev_tools_available: false,
  };

  function send(type: string, extra?: HudCommandPayload): boolean {
    if (typeof window.SOW_menu_command !== "function") return false;
    const command = Object.assign({ type: type }, extra || {});
    window.SOW_menu_command(JSON.stringify(command));
    return true;
  }

  function updateHudSafeArea() {
    if (!hudRoot || typeof window.getComputedStyle !== "function") return;
    const probe = document.createElement("span");
    probe.style.cssText =
      "position:absolute;visibility:hidden;pointer-events:none;padding:env(safe-area-inset-top,0px) env(safe-area-inset-right,0px) env(safe-area-inset-bottom,0px) env(safe-area-inset-left,0px)";
    hudRoot.appendChild(probe);
    const style = window.getComputedStyle(probe);
    hudSafeArea = [
      style.paddingTop,
      style.paddingRight,
      style.paddingBottom,
      style.paddingLeft,
    ].map(function (value) {
      return Math.max(0, parseFloat(value) || 0);
    });
    probe.remove();
    syncEmoteTexts(hudState && hudState.hud);
  }

  function syncEmoteTexts(hud: MenuHudPayload | null | undefined) {
    const catalog = window.SOW_EMOTE_CATALOG;
    if (!hud || !catalog || catalog.emotes.length !== 4) return;
    const locale = String(window.SOW_LOCALE || "en");
    const texts = catalog.emotes.map(function (definition) {
      return SOW_t(definition.bubble_key);
    });
    // The catalog never changes, so the localized hero lines depend only on these two.
    const nextHeroEmoteTextsKey = locale;
    if (nextHeroEmoteTextsKey !== heroEmoteTextsKey) {
      const localized: Record<
        string,
        Record<string, [string, string, string]>
      > = {};
      const voices = catalog.hero_voices;
      const customIds = new Set(catalog.hero_custom_ids);
      Object.keys(voices).forEach(function (heroId) {
        const voice = voices[heroId];
        if (
          !/^(strategic|diplomatic|resolute|reflective)$/.test(voice)
        )
          return;
        const kinds: Record<string, [string, string, string]> = {};
        ["greet", "help", "threat", "celebrate", "annoyed"].forEach(
          function (kind) {
            const custom = customIds.has(heroId);
            const variants = SOW_t(
              "hero_emotes." + (custom ? heroId : voice) + "_" + kind,
            )
              .split("\n")
              .slice(0, 3);
            while (variants.length < 3) variants.push("");
            kinds[kind] = [variants[0], variants[1], variants[2]];
          },
        );
        localized[heroId] = kinds;
      });
      heroEmoteTextsCache = localized;
      heroEmoteTextsKey = nextHeroEmoteTextsKey;
    }
    const key =
      locale +
      ":" +
      JSON.stringify(texts) +
      ":" +
      heroEmoteTextsKey +
      ":" +
      hudSafeArea.join(",");
    if (key === emoteTextKey && emoteTextTarget === window.SOW_menu_command)
      return;
    if (
      send("set_emote_texts", {
        texts: texts,
        hero_texts: heroEmoteTextsCache,
        safe_area: hudSafeArea,
      })
    ) {
      emoteTextKey = key;
      emoteTextTarget = window.SOW_menu_command;
    }
  }

  function setHudPanel(panel: HudPanel) {
    const previous = activeHudPanel;
    const next = previous === panel ? null : panel;
    if (next !== null && eraView) {
      eraView.closePanels();
    }
    // Leaving the building sheet tells Rust to drop the map context menu; the
    // payload stays the source of truth for the card itself. Fleet keeps its
    // selection when another sheet takes over (no command on leave).
    if (previous === "building" && next !== "building") {
      send("close_map_context_menu");
    }
    if (next !== "settings" && hudDropdownOpenKey) {
      hudDropdownOpenKey = null;
      if (hudRefs && hudRoot) syncDropdownScope(hudRoot, null);
    }
    if (previous === "leaderboard" && next !== previous)
      send("toggle_leaderboard", { open: false });
    if (previous === "inbox" && next !== previous)
      send("toggle_inbox", { open: false });
    if (previous !== next) {
      playUiCue(next ? AudioCue.UiModalOpen : AudioCue.UiModalClose);
    }
    activeHudPanel = next;
    if (next && devSidebarOpen) {
      devSidebarOpen = false;
      send("toggle_dev_sidebar");
    }
    if (next === "leaderboard") {
      leaderboardOpenedAtMs = Date.now();
      leaderboardSyncRetryAtMs = 0;
      resetLeaderboardView();
      send("toggle_leaderboard", { open: true });
    }
    if (next === "inbox") send("toggle_inbox", { open: true });
  }

  function setHudDropdownOpen(
    key: string | null,
    focusTarget?: HTMLElement | null,
  ) {
    hudDropdownOpenKey = key;
    if (hudRoot) syncDropdownScope(hudRoot, key);
    if (focusTarget) focusTarget.focus({ preventScroll: true });
  }

  function selectHudDropdownOption(key: string, value: string) {
    if (!hudRoot) return;
    const dropdowns = hudRoot.querySelectorAll<HTMLElement>(
      "[data-control-dropdown]",
    );
    let dropdown: HTMLElement | null = null;
    for (let i = 0; i < dropdowns.length; i++) {
      if (dropdowns[i].dataset.dropdownKey === key) {
        dropdown = dropdowns[i];
        break;
      }
    }
    if (!dropdown) return;
    const input = dropdown.querySelector<HTMLInputElement>(
      "[data-dropdown-input]",
    );
    if (!input) return;
    input.value = value;
    const trigger = dropdown.querySelector<HTMLElement>(
      "[data-role='dropdown-trigger']",
    );
    setHudDropdownOpen(null, trigger);
    input.dispatchEvent(new Event("change", { bubbles: true }));
  }

  function handleHudDropdownKeydown(event: KeyboardEvent): boolean {
    const target = event.target;
    if (
      !(target instanceof HTMLElement) ||
      !hudRoot ||
      !hudRoot.contains(target)
    )
      return false;
    const trigger = target.closest<HTMLButtonElement>(
      "[data-role='dropdown-trigger']",
    );
    const option = target.closest<HTMLButtonElement>(
      "[data-command='select_dropdown']",
    );
    if (trigger) {
      if (["ArrowDown", "ArrowUp", "Enter", " "].indexOf(event.key) < 0)
        return false;
      const key = trigger.dataset.dropdownKey;
      if (!key) return false;
      event.preventDefault();
      setHudDropdownOpen(key);
      const dropdown = trigger.closest<HTMLElement>("[data-control-dropdown]");
      const options = dropdown
        ? Array.from(
            dropdown.querySelectorAll<HTMLButtonElement>(
              "[data-command='select_dropdown']",
            ),
          )
        : [];
      const selected = options.find(
        (entry) => entry.getAttribute("aria-selected") === "true",
      );
      const next =
        event.key === "ArrowUp"
          ? options[options.length - 1]
          : selected || options[0];
      if (next) next.focus({ preventScroll: true });
      return true;
    }
    if (option) {
      const dropdown = option.closest<HTMLElement>("[data-control-dropdown]");
      const options = dropdown
        ? Array.from(
            dropdown.querySelectorAll<HTMLButtonElement>(
              "[data-command='select_dropdown']",
            ),
          )
        : [];
      const index = options.indexOf(option);
      if (event.key === "Escape") {
        event.preventDefault();
        const trigger = dropdown?.querySelector<HTMLElement>(
          "[data-role='dropdown-trigger']",
        );
        setHudDropdownOpen(null, trigger);
        return true;
      }
      if (event.key === "Tab") {
        setHudDropdownOpen(null);
        return false;
      }
      let nextIndex = index;
      if (event.key === "ArrowDown")
        nextIndex = Math.min(options.length - 1, index + 1);
      else if (event.key === "ArrowUp") nextIndex = Math.max(0, index - 1);
      else if (event.key === "Home") nextIndex = 0;
      else if (event.key === "End") nextIndex = options.length - 1;
      if (nextIndex !== index) {
        event.preventDefault();
        options[nextIndex]?.focus({ preventScroll: true });
        return true;
      }
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        option.click();
        return true;
      }
    } else if (event.key === "Escape" && hudDropdownOpenKey) {
      event.preventDefault();
      const trigger = hudRoot.querySelector<HTMLElement>(
        "[data-control-dropdown][data-dropdown-key='" +
          hudDropdownOpenKey +
          "'] [data-role='dropdown-trigger']",
      );
      setHudDropdownOpen(null, trigger);
      return true;
    }
    return false;
  }

  function asset(path: string): string {
    const base = String(window.SOW_ASSETS_URL || "/assets").replace(/\/$/, "");
    const url = base + "/" + path.split("/").map(encodeURIComponent).join("/");
    return window.SOW_assetUrl ? window.SOW_assetUrl(url) : url;
  }

  function currencyAsset(kind: string): string {
    return asset("gameplay/currency/" + kind + ".webp");
  }

  function transferPresetButtons(resource: string): string {
    return (
      '<div class="sow-hud__transfer-presets">' +
      ["25", "50", "max"]
        .map(function (percent) {
          return (
            '<button class="sow-hud__transfer-preset" type="button" data-command="set_transfer_amount" data-resource="' +
            resource +
            '" data-percent="' +
            percent +
            '">' +
            (percent === "max" ? SOW_t("hud.max") : percent + "%") +
            "</button>"
          );
        })
        .join("") +
      "</div>"
    );
  }

  // Flips a row between Give and Ask; the CTA follows the rows.
  function transferDirButton(resource: string): string {
    return (
      '<button class="sow-hud__transfer-dir" id="sow-hud-transfer-dir-' +
      resource +
      '" type="button" data-command="flip_transfer_row" data-resource="' +
      resource +
      '"></button>'
    );
  }

  type TransferSide = "send" | "request";
  type TransferKind = TransferSide | "trade";
  type TransferResource = "troops" | "gold";
  type TransferOffer = NonNullable<MenuHudPayload["transfer"]>;

  function wholeAmount(value: number): number {
    return Number.isFinite(value) ? Math.max(0, Math.floor(value)) : 0;
  }

  // Rows the player flipped away from the panel's side; a fresh panel flips none.
  const transferFlips: Record<string, boolean> = Object.create(null);

  // A row gives on Send and asks on Request, unless the player flipped it.
  function transferRowSide(
    resource: TransferResource,
    offer: TransferOffer,
    own: MenuHudPayload,
  ): TransferSide {
    const side = transferSide(offer, own);
    if (!transferFlips[resource]) return side;
    return side === "send" ? "request" : "send";
  }

  // The one CTA the rows add up to: all Give is Send, all Ask is Request, a mix is a trade.
  function transferKind(
    offer: TransferOffer,
    own: MenuHudPayload,
  ): TransferKind {
    const troops = transferRowSide("troops", offer, own);
    return troops === transferRowSide("gold", offer, own) ? troops : "trade";
  }

  // The side the panel acts on: the radial's pick, else the stronger army leads.
  function transferSide(
    offer: TransferOffer,
    own: MenuHudPayload,
  ): TransferSide {
    if (offer.mode) return offer.mode;
    return Number(own.troops) >= Number(offer.target_troops)
      ? "send"
      : "request";
  }

  // The server's caps for one side: the payer keeps one troop, and a receiver takes only its room.
  function transferCaps(
    side: TransferSide,
    offer: TransferOffer,
    own: MenuHudPayload,
  ) {
    const send = side === "send";
    const room = send
      ? Number(offer.target_max_troops) - Number(offer.target_troops)
      : Number(own.max_troops) - Number(own.troops);
    return {
      troops: wholeAmount(
        Math.min(Number(send ? own.troops : offer.target_troops) - 1, room),
      ),
      gold: wholeAmount(Number(send ? own.gold : offer.target_gold)),
    };
  }

  // A preset is a share of the stock on the side being sized, never more than that side can move.
  function transferPresetAmount(
    resource: "troops" | "gold",
    percent: string,
    offer: TransferOffer,
    own: MenuHudPayload,
  ): number {
    const side = transferRowSide(resource, offer, own);
    const cap = transferCaps(side, offer, own)[resource];
    if (percent === "max") return cap;
    const stock =
      side === "send"
        ? { troops: own.troops, gold: own.gold }
        : { troops: offer.target_troops, gold: offer.target_gold };
    return Math.min(
      cap,
      wholeAmount((Number(stock[resource]) * Number(percent)) / 100),
    );
  }

  // Keep a max-sized ASK attached to the newest simulation snapshot. If the player
  // chooses a smaller amount, preserve it unless the live cap drops below that value.
  function syncTransferAmountLimits(
    offer: TransferOffer,
    own: MenuHudPayload,
  ): void {
    if (!hudRefs) return;
    (["troops", "gold"] as const).forEach(function (resource) {
      const input =
        resource === "troops" ? hudRefs!.transferTroops : hudRefs!.transferGold;
      const side = transferRowSide(resource, offer, own);
      const cap = transferCaps(side, offer, own)[resource];
      input.max = String(cap);
      const current = Number(input.value);
      if (side === "request" && transferFollowsMax[resource]) {
        input.value = String(cap);
      } else if (Number.isFinite(current) && wholeAmount(current) > cap) {
        input.value = String(cap);
      }
    });
  }

  // Why a CTA cannot act right now, or null when it is live. A trade needs both of its sides.
  function transferBlockReason(
    kind: TransferKind,
    offer: TransferOffer,
    own: MenuHudPayload,
  ): string | null {
    // A gift names its ally; the all-allies panel only asks or trades.
    if (kind === "send" && offer.all_allies)
      return SOW_t("hud.transfer_all_allies_send");
    const waitMs =
      kind !== "send"
        ? (transferRequestReadyAt[offer.target_id] || 0) - Date.now()
        : 0;
    if (waitMs > 0) return SOW_t("hud.transfer_request_cooldown");
    for (const side of kind === "trade"
      ? (["send", "request"] as const)
      : [kind]) {
      const caps = transferCaps(side, offer, own);
      const stuck = (["troops", "gold"] as const).every(function (resource) {
        return (
          (kind === "trade" &&
            transferRowSide(resource, offer, own) !== side) ||
          caps[resource] === 0
        );
      });
      if (
        !offer.target_alive ||
        offer.can_move_resources === false ||
        stuck
      )
        return SOW_t(
          side === "send"
            ? "hud.transfer_blocked_send"
            : "hud.transfer_blocked_request",
        );
    }
    return null;
  }

  function hudIcon(name: string, cls?: string): string {
    return renderHudIcon(name, cls, asset);
  }

  /** The `[i]` in a card or sheet header. */
  function wikiInfoButton(target: string): string {
    return (
      '<button type="button" class="sow-hud__sheet-btn sow-wiki-info" data-wiki="' +
      escapeHudText(target) +
      '" aria-label="' + escapeHudText(SOW_t("wiki.label")) + '">' +
      hudIcon("info", "sow-hud__close-icon") +
      "</button>"
    );
  }

  // The menu shares the same line icons (lock, dice, settings...).
  window.SOW_hudIcon = function (name: string, cls = "sow-menu__inline-icon") {
    return hudIcon(name, cls);
  };

  function statusIcon(kind: string, cls?: string): string {
    return renderStatusIcon(kind, cls, asset);
  }

  function territoryHudIcon(className = "sow-hud__inline-icon"): string {
    return (
      '<svg class="' +
      className +
      '" viewBox="0 0 24 24" fill="none" aria-hidden="true">' +
      '<polygon points="12,2 17,5 17,10.5 12,13.5 7,10.5 7,5" fill="#34d399" fill-opacity="0.28" stroke="#34d399" stroke-width="1.6"/>' +
      '<polygon points="7,10.5 12,13.5 12,19 7,22 2,19 2,13.5" fill="#fbbf24" fill-opacity="0.22" stroke="#fbbf24" stroke-width="1.6"/>' +
      '<polygon points="17,10.5 22,13.5 22,19 17,22 12,19 12,13.5" fill="#34d399" fill-opacity="0.28" stroke="#34d399" stroke-width="1.6"/>' +
      "</svg>"
    );
  }

  function endgameStatsMarkup(prefix: string): string {
    let html =
      '<div class="sow-hud__endgame-stats" id="sow-hud-' + prefix + '-stats">';
    html +=
      '      <div class="sow-hud__endgame-stat" role="group" aria-label="' +
      esc(SOW_t("endgame.stat_kills")) +
      '" data-sow-tooltip="' +
      esc(SOW_t("endgame.stat_kills")) +
      '" data-sow-tooltip-tone="gold"><span class="sow-hud__endgame-stat-icon" aria-hidden="true">' +
      statusIcon("death", "sow-hud__inline-icon") +
      '</span><b id="sow-hud-' +
      prefix +
      '-kills">0</b></div>';
    html +=
      '      <div class="sow-hud__endgame-stat" role="group" aria-label="' +
      esc(SOW_t("endgame.stat_assists")) +
      '" data-sow-tooltip="' +
      esc(SOW_t("endgame.stat_assists")) +
      '" data-sow-tooltip-tone="gold"><span class="sow-hud__endgame-stat-icon" aria-hidden="true">' +
      hudIcon("ring_alliance", "sow-hud__inline-icon") +
      '</span><b id="sow-hud-' +
      prefix +
      '-assists">0</b></div>';
    html +=
      '      <div class="sow-hud__endgame-stat" role="group" aria-label="' +
      esc(SOW_t("endgame.stat_max_territory")) +
      '" data-sow-tooltip="' +
      esc(SOW_t("endgame.stat_max_territory")) +
      '" data-sow-tooltip-tone="gold"><span class="sow-hud__endgame-stat-icon" aria-hidden="true">' +
      '<svg class="sow-hud__inline-icon" viewBox="0 0 24 24" fill="none" aria-hidden="true">' +
      '<polygon points="12,2 17,5 17,10.5 12,13.5 7,10.5 7,5" fill="#34d399" fill-opacity="0.28" stroke="#34d399" stroke-width="1.6"/>' +
      '<polygon points="7,10.5 12,13.5 12,19 7,22 2,19 2,13.5" fill="#fbbf24" fill-opacity="0.22" stroke="#fbbf24" stroke-width="1.6"/>' +
      '<polygon points="17,10.5 22,13.5 22,19 17,22 12,19 12,13.5" fill="#34d399" fill-opacity="0.28" stroke="#34d399" stroke-width="1.6"/>' +
      '</svg>' +
      '</span><b id="sow-hud-' +
      prefix +
      '-max-territory">0</b></div>';
    html +=
      '      <div class="sow-hud__endgame-stat" role="group" aria-label="' +
      esc(SOW_t("endgame.stat_gold_received")) +
      '" data-sow-tooltip="' +
      esc(SOW_t("endgame.stat_gold_received")) +
      '" data-sow-tooltip-tone="gold"><span class="sow-hud__endgame-stat-icon" aria-hidden="true">' +
      hudIcon("gold", "sow-hud__inline-icon") +
      '</span><b id="sow-hud-' +
      prefix +
      '-gold-received">0</b></div>';
    html +=
      '      <div class="sow-hud__endgame-stat" role="group" aria-label="' +
      esc(SOW_t("endgame.stat_troops_received")) +
      '" data-sow-tooltip="' +
      esc(SOW_t("endgame.stat_troops_received")) +
      '" data-sow-tooltip-tone="gold"><span class="sow-hud__endgame-stat-icon" aria-hidden="true">' +
      hudIcon("ring_attack", "sow-hud__inline-icon") +
      '</span><b id="sow-hud-' +
      prefix +
      '-troops-received">0</b></div>';
    html += "    </div>";
    return html;
  }

  function endgameStatRefs(prefix: string): HudEndgameRefs {
    return {
      kills: document.getElementById("sow-hud-" + prefix + "-kills"),
      assists: document.getElementById("sow-hud-" + prefix + "-assists"),
      maxTerritory: document.getElementById(
        "sow-hud-" + prefix + "-max-territory",
      ),
      goldReceived: document.getElementById(
        "sow-hud-" + prefix + "-gold-received",
      ),
      troopsReceived: document.getElementById(
        "sow-hud-" + prefix + "-troops-received",
      ),
    };
  }

  let endgameRollupActive = false;
  let endgameRollupCancel: (() => void) | null = null;

  function renderEndgameStats(
    refs: HudEndgameRefs,
    stats: HudEndgameStats | null | undefined,
  ): void {
    stats = stats || {};
    if (refs.kills) refs.kills.textContent = formatEndgameCompact(stats.kills);
    if (refs.assists)
      refs.assists.textContent = formatEndgameCompact(stats.assists);
    if (refs.maxTerritory)
      refs.maxTerritory.textContent = formatEndgameCompact(stats.max_territory);
    if (refs.goldReceived)
      refs.goldReceived.textContent = formatEndgameCompact(stats.gold_received);
    if (refs.troopsReceived)
      refs.troopsReceived.textContent = formatEndgameCompact(
        stats.troops_received,
      );
  }

  function analyticsNumber(value: number): string {
    return Number.isFinite(value)
      ? new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 }).format(value)
      : "0";
  }

  function analyticsKeyLabel(value: string): string {
    return value
      .replace(/_/g, " ")
      .replace(/\b\w/g, (letter) => letter.toUpperCase());
  }

  function analyticsTime(seconds: number): string {
    const safeSeconds = Math.max(0, Math.floor(seconds));
    return (
      Math.floor(safeSeconds / 60) +
      ":" +
      String(safeSeconds % 60).padStart(2, "0")
    );
  }

  function renderMatchAnalytics(data: MatchAnalyticsPayload): void {
    const content = document.getElementById("sow-hud-match-analytics-content");
    if (!content) return;
    const playerNames = new Map(
      data.players.map((player) => [player.player_id, player.name]),
    );
    const playerRows = data.players
      .map((player) => {
        const latest = player.snapshots[player.snapshots.length - 1];
        const choices = player.era_choices
          .map(
            (choice) =>
              analyticsKeyLabel(choice.era) + ": " + analyticsKeyLabel(choice.card),
          )
          .join(" · ");
        const council = player.council_modes[player.council_modes.length - 1];
        return (
          "<tr><th scope=\"row\">" +
          esc(player.name) +
          '<small class="sow-hud__analytics-subline">' +
          esc(analyticsKeyLabel(player.leader)) +
          "</small></th><td>" +
          (latest ? analyticsNumber(latest.troops) : "-") +
          (latest
            ? '<small class="sow-hud__analytics-subline">+' +
              analyticsNumber(latest.troops_per_second) +
              "/s</small>"
            : "") +
          "</td><td>" +
          (latest ? analyticsNumber(latest.gold) : "-") +
          (latest
            ? '<small class="sow-hud__analytics-subline">+' +
              analyticsNumber(latest.gold_per_second) +
              "/s</small>"
            : "") +
          "</td><td>" +
          (latest ? analyticsNumber(latest.territory_percent) + "%" : "-") +
          "</td><td>" +
          esc(choices || "-") +
          '</td><td class="sow-hud__analytics-council">' +
          esc(council ? council.economy + " / " + council.attack : "-") +
          "</td></tr>"
        );
      })
      .join("");
    const combatRows = data.combat
      .slice(-100)
      .map((sample) => {
        const attacker = playerNames.get(sample.attacker_id) || String(sample.attacker_id);
        const defender = playerNames.get(sample.defender_id) || String(sample.defender_id);
        return (
          "<tr><td>" +
          analyticsTime(sample.time_seconds) +
          "</td><th scope=\"row\">" +
          esc(attacker + " → " + defender) +
          "</th><td>×" +
          analyticsNumber(sample.attack_multiplier) +
          "</td><td>×" +
          analyticsNumber(sample.defense_multiplier) +
          "</td><td>" +
          analyticsNumber(sample.tiles_captured) +
          "</td><td>" +
          analyticsNumber(sample.attacker_troops_lost + sample.defender_troops_lost) +
          "</td></tr>"
        );
      })
      .join("");
    const moreCombat = data.combat.length > 100
      ? '<p class="sow-hud__analytics-note">' +
        esc(
          SOW_t("endgame.analytics_more", {
            shown: 100,
            total: data.combat.length,
          }),
        ) +
        "</p>"
      : "";
    const combatTruncated = data.combat_rows_truncated
      ? '<p class="sow-hud__analytics-note">' +
        esc(SOW_t("endgame.analytics_combat_truncated")) +
        "</p>"
      : "";
    content.innerHTML =
      '<div class="sow-hud__analytics-section"><h3>' +
      esc(SOW_t("endgame.analytics_players")) +
      '</h3><div class="sow-hud__analytics-table-wrap"><table><thead><tr><th>' +
      esc(SOW_t("lobbies.players")) +
      "</th><th>" +
      esc(SOW_t("hud.troops")) +
      "</th><th>" +
      esc(SOW_t("hud.gold")) +
      "</th><th>" +
      esc(SOW_t("hud.territory")) +
      "</th><th>" +
      esc(SOW_t("endgame.analytics_era_cards")) +
      "</th><th>" +
      esc(SOW_t("endgame.analytics_council")) +
      "</th></tr></thead><tbody>" +
      playerRows +
      '</tbody></table></div></div><div class="sow-hud__analytics-section"><h3>' +
      esc(SOW_t("endgame.analytics_combat")) +
      '</h3><div class="sow-hud__analytics-table-wrap"><table><thead><tr><th>' +
      esc(SOW_t("endgame.analytics_time")) +
      "</th><th>" +
      esc(SOW_t("lobbies.players")) +
      "</th><th>" +
      esc(SOW_t("hud.attack")) +
      "</th><th>" +
      esc(SOW_t("endgame.analytics_defense")) +
      "</th><th>" +
      esc(SOW_t("endgame.analytics_tiles_captured")) +
      "</th><th>" +
      esc(SOW_t("endgame.analytics_troops_lost")) +
      "</th></tr></thead><tbody>" +
      combatRows +
      "</tbody></table></div>" +
      moreCombat +
      combatTruncated +
      "</div>";
  }

  function downloadMatchAnalytics(format: "json" | "csv"): void {
    const data = matchAnalyticsData;
    if (!data) return;
    let contents: string;
    let mime: string;
    if (format === "json") {
      contents = JSON.stringify(data, null, 2);
      mime = "application/json;charset=utf-8";
    } else {
      const columns = [
        "record_type", "match_id", "schema_version", "duration_seconds",
        "sample_interval_seconds", "game_speed_multiplier", "combat_rows_truncated",
        "player_id", "player_name", "player_type", "leader", "team", "tick",
        "time_seconds", "troops", "gold", "territory_tiles", "territory_percent",
        "troops_per_second", "gold_per_second", "era_points", "era_cards_mask",
        "council_economy", "council_attack", "gold_interval_seconds", "era", "card",
        "attacker_id", "attacker_name", "defender_id", "defender_name",
        "attack_multiplier", "defense_multiplier", "average_troops_committed",
        "attacker_troops_lost", "defender_troops_lost", "tiles_captured",
      ] as const;
      type Column = (typeof columns)[number];
      const csv = (value: unknown) => {
        let field = String(value ?? "");
        if (typeof value === "string" && /^[\s]*[=+\-@]/.test(field))
          field = "'" + field;
        return '"' + field.replace(/"/g, '""') + '"';
      };
      const rows = [columns.map(csv).join(",")];
      const appendRow = (
        recordType: string,
        values: Partial<Record<Column, unknown>>,
      ) => {
        rows.push(
          columns
            .map((column) => csv(column === "record_type" ? recordType : values[column]))
            .join(","),
        );
      };
      appendRow("match", {
        match_id: data.match_id,
        schema_version: data.schema_version,
        duration_seconds: data.duration_seconds,
        sample_interval_seconds: data.sample_interval_seconds,
        game_speed_multiplier: data.game_speed_multiplier,
        combat_rows_truncated: data.combat_rows_truncated,
      });
      const playerNames = new Map(
        data.players.map((player) => [player.player_id, player.name]),
      );
      for (const player of data.players) {
        appendRow("player", {
          match_id: data.match_id,
          player_id: player.player_id,
          player_name: player.name,
          player_type: player.player_type,
          leader: player.leader,
          team: player.team,
        });
        for (const choice of player.era_choices) {
          appendRow("era_choice", {
            match_id: data.match_id,
            player_id: player.player_id,
            player_name: player.name,
            player_type: player.player_type,
            leader: player.leader,
            team: player.team,
            tick: choice.tick,
            era: choice.era,
            card: choice.card,
          });
        }
        for (const mode of player.council_modes) {
          appendRow("council_mode", {
            match_id: data.match_id,
            player_id: player.player_id,
            player_name: player.name,
            player_type: player.player_type,
            leader: player.leader,
            team: player.team,
            tick: mode.tick,
            council_economy: mode.economy,
            council_attack: mode.attack,
            gold_interval_seconds: mode.gold_interval_seconds,
          });
        }
        for (const sample of player.snapshots) {
          appendRow("player_snapshot", {
            match_id: data.match_id,
            player_id: player.player_id,
            player_name: player.name,
            player_type: player.player_type,
            leader: player.leader,
            team: player.team,
            tick: sample.tick,
            time_seconds: sample.time_seconds,
            troops: sample.troops,
            gold: sample.gold,
            territory_tiles: sample.territory_tiles,
            territory_percent: sample.territory_percent,
            troops_per_second: sample.troops_per_second,
            gold_per_second: sample.gold_per_second,
            era_points: sample.era_points,
            era_cards_mask: sample.era_cards_mask,
            council_economy: sample.council_economy,
            council_attack: sample.council_attack,
          });
        }
      }
      for (const sample of data.combat) {
        appendRow("combat", {
          match_id: data.match_id,
          time_seconds: sample.time_seconds,
          attacker_id: sample.attacker_id,
          attacker_name: playerNames.get(sample.attacker_id),
          defender_id: sample.defender_id,
          defender_name: playerNames.get(sample.defender_id),
          attack_multiplier: sample.attack_multiplier,
          defense_multiplier: sample.defense_multiplier,
          average_troops_committed: sample.average_troops_committed,
          attacker_troops_lost: sample.attacker_troops_lost,
          defender_troops_lost: sample.defender_troops_lost,
          tiles_captured: sample.tiles_captured,
        });
      }
      contents = rows.join("\r\n");
      mime = "text/csv;charset=utf-8";
    }
    const url = URL.createObjectURL(new Blob([contents], { type: mime }));
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = "shadows-of-war-match-" + data.match_id + "." + format;
    anchor.click();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  function hideMatchAnalytics(): void {
    matchAnalyticsData = null;
    const button = document.getElementById(
      "sow-hud-match-analytics-toggle",
    ) as HTMLButtonElement | null;
    const panel = document.getElementById("sow-hud-match-analytics-panel");
    if (button) button.hidden = true;
    if (panel) panel.hidden = true;
    button?.setAttribute("aria-expanded", "false");
    panel
      ?.closest(".sow-hud__endgame-card")
      ?.classList.remove("has-match-analytics");
  }

  function showMatchAnalyticsFromHud(hud: MenuHudPayload): void {
    const matchId = String(hud.match_id || "local");
    if (matchAnalyticsMatchId !== matchId) {
      matchAnalyticsMatchId = matchId;
      hideMatchAnalytics();
    }
    const data = hud.match_analytics as MatchAnalyticsPayload | null | undefined;
    if (
      !data ||
      data.match_id !== matchId ||
      data.schema_version !== 1 ||
      !Array.isArray(data.players) ||
      !Array.isArray(data.combat) ||
      matchAnalyticsData
    ) {
      return;
    }
    matchAnalyticsData = data;
    renderMatchAnalytics(data);
    const button = document.getElementById(
      "sow-hud-match-analytics-toggle",
    ) as HTMLButtonElement | null;
    if (button) {
      button.hidden = false;
      button.disabled = false;
      button.textContent = SOW_t("endgame.match_analytics");
      button.setAttribute("aria-expanded", "false");
    }
  }

  function startEndgameStatRollup(
    refs: HudEndgameRefs,
    stats: HudEndgameStats | null | undefined,
  ): void {
    endgameRollupCancel?.();
    const safeStats = stats || {};
    const targets = [
      Number(safeStats.kills) || 0,
      Number(safeStats.assists) || 0,
      Number(safeStats.max_territory) || 0,
      Number(safeStats.gold_received) || 0,
      Number(safeStats.troops_received) || 0,
    ];
    if (typeof window.requestAnimationFrame !== "function" || targets.every((v) => v <= 0)) {
      renderEndgameStats(refs, safeStats);
      return;
    }
    // Same beat as the .sow-hud__endgame-stat cascade.
    const baseDelayMs = 820;
    const staggerMs = 60;
    const durationMs = 560;
    const totalMs = baseDelayMs + (targets.length - 1) * staggerMs + durationMs;
    const started = performance.now();
    let frameId = 0;
    let stopped = false;
    endgameRollupActive = true;

    const writeValues = function (vals: number[]) {
      if (refs.kills) refs.kills.textContent = formatEndgameCompact(vals[0]);
      if (refs.assists) refs.assists.textContent = formatEndgameCompact(vals[1]);
      if (refs.maxTerritory) refs.maxTerritory.textContent = formatEndgameCompact(vals[2]);
      if (refs.goldReceived) refs.goldReceived.textContent = formatEndgameCompact(vals[3]);
      if (refs.troopsReceived) refs.troopsReceived.textContent = formatEndgameCompact(vals[4]);
    };

    const stop = function (commitFinal: boolean) {
      if (stopped) return;
      stopped = true;
      endgameRollupActive = false;
      if (frameId) cancelAnimationFrame(frameId);
      if (commitFinal) renderEndgameStats(refs, safeStats);
      if (endgameRollupCancel === cancelFn) endgameRollupCancel = null;
    };
    const cancelFn = function () {
      stop(false);
    };
    endgameRollupCancel = cancelFn;

    const frame = function (now: number) {
      if (stopped) return;
      const elapsed = now - started;
      if (elapsed >= totalMs) {
        stop(true);
        return;
      }
      writeValues(computeEndgameStatRollups(elapsed, targets, baseDelayMs, staggerMs, durationMs));
      frameId = requestAnimationFrame(frame);
    };
    writeValues([0, 0, 0, 0, 0]);
    frameId = requestAnimationFrame(frame);
  }

  function activateDeferredBuildingAtlases() {
    if (!hudRoot) return;
    hudRoot
      .querySelectorAll<HTMLElement>("[data-sow-building-atlas]")
      .forEach((icon) => {
        const atlas = icon.dataset.sowBuildingAtlas;
        if (!atlas) return;
        icon.style.backgroundImage = 'url("' + atlas + '")';
        icon.removeAttribute("data-sow-building-atlas");
      });
  }

  function buildingTierTitle(kind: string, level: number): string {
    const tier = buildingLine(kind, window.SOW_LOCALE || "en")[Math.max(1, level) - 1];
    const translationKind = kind.toLowerCase() === "militarycamp"
      ? "military_camp"
      : kind.toLowerCase() === "tradingpost"
        ? "trading_post"
        : kind.toLowerCase();
    return tier ? tier.name : SOW_t("hud.map_action_" + translationKind);
  }

  function buildingIcon(kind: string, level?: number, cls?: string): string {
    const name = String(kind || "");
    const art = window.SOW_BUILDING_ART;
    const normalized = name.toLowerCase();
    const canonical =
      normalized === "sam"
        ? "SAM"
        : normalized === "missilesilo"
          ? "MissileSilo"
          : normalized === "militarycamp"
            ? "MilitaryCamp"
            : normalized === "tradingpost"
              ? "TradingPost"
              : normalized === "farm"
                ? art && art.sprites && art.sprites["Farm"]
                  ? "Farm"
                  : "TradingPost"
          : name.charAt(0).toUpperCase() + name.slice(1).toLowerCase();
    const atlas = art && art.sprites && art.sprites[canonical];
    const sprite =
      atlas &&
      (atlas[String(Number(level) || 1)] ??
        atlas[String(Object.keys(atlas).length)]);
    // Cities are packed larger than other buildings, so each sprite carries its own size.
    const cell = (sprite && sprite.width) || art.cell_size;
    if (sprite && cell > 0 && art.atlas_width > cell && art.atlas_height > cell) {
      const backgroundWidth = ((art.atlas_width * 100) / cell).toFixed(4);
      const backgroundHeight = ((art.atlas_height * 100) / cell).toFixed(4);
      const positionX = ((sprite.x * 100) / (art.atlas_width - cell)).toFixed(4);
      const positionY = ((sprite.y * 100) / (art.atlas_height - cell)).toFixed(4);
      const atlasUrl = escapeHudText(asset(art.atlas));
      const ready = window.SOW_INITIAL_LOADER_READY === true;
      const style =
        (ready ? "background-image:url(&quot;" + atlasUrl + "&quot;);" : "") +
        "background-size:" +
        backgroundWidth +
        "% " +
        backgroundHeight +
        "%;" +
        "background-position:" +
        positionX +
        "% " +
        positionY +
        "%;";
      return (
        '<span class="' +
        (cls || "sow-hud__building-icon") +
        ' is-pixel-art"' +
        (ready ? "" : ' data-sow-building-atlas="' + atlasUrl + '"') +
        ' style="' +
        style +
        '" aria-hidden="true"></span>'
      );
    }
    const glyph = BUILDING_GLYPHS[name.toLowerCase()];
    return glyph ? hudIcon(glyph, cls || "sow-hud__building-icon") : "";
  }

  // Ships and nukes use the same pixel-art path as buildings, at the same size.
  function unitIcon(name: string, cls?: string): string {
    return renderUnitIcon(name, cls, asset);
  }

  function structureOrUnitIcon(
    kind: string,
    level?: number,
    cls?: string,
  ): string {
    if (kind === "Warship") return unitIcon("warship", cls);
    if (kind === "Nuke") return unitIcon("atom-bomb", cls);
    if (kind === "AntiNuke") return unitIcon("sam-missile", cls);
    return buildingIcon(kind, level, cls);
  }

  // Gold price row under the art. Unpriced tiles keep the empty row so every tile lines up.
  function tileCost(priced: boolean): string {
    return (
      '<span class="sow-hud__tile-cost">' +
      (priced ? hudIcon("gold", "sow-hud__tile-cost-icon") + "<b></b>" : "") +
      "</span>"
    );
  }


  function setTileCost(tile: HTMLElement, cost: number): void {
    const label = tile.querySelector(".sow-hud__tile-cost b");
    const text = cost > 0 ? formatHudMetric(cost) : "";
    if (label && label.textContent !== text) label.textContent = text;
  }

  function dockHotkey(hotkey: string | number): string {
    return '<kbd class="sow-hud__dock-hotkey" aria-hidden="true">' + hotkey + "</kbd>";
  }

  function leaderById(id: string | null | undefined): MenuLeader {
    const leaders =
      hudState && Array.isArray(hudState.leaders) ? hudState.leaders : [];
    const normalize = function (value: unknown) {
      return String(value || "")
        .replace(/[^a-z0-9]/gi, "")
        .toLowerCase();
    };
    const wanted = normalize(id);
    const found = leaders.find(function (leader) {
      return (
        normalize(leader.id) === wanted ||
        normalize(leader.slug) === wanted ||
        normalize(leader.art_slug) === wanted
      );
    });
    if (found) return found;
    if (id) {
      return {
        id: id,
        name: String(id),
        slug: String(id)
          .replace(/([a-z])([A-Z])/g, "$1_$2")
          .replace(/\s+/g, "_")
          .toLowerCase(),
      };
    }
    return leaders[0] || { id: "Caesar", name: "Caesar", slug: "caesar" };
  }

  function formatNameplateTroops(
    value: number | string | null | undefined,
  ): string {
    let count = Number(value);
    if (!Number.isFinite(count)) return "0";
    const rounded = Math.round(count);
    if (Math.abs(count - rounded) < 1e-3) count = rounded;
    count = Math.max(0, count);
    if (count >= 10000000)
      return (Math.floor(count / 100000) / 10).toFixed(1) + "M";
    if (count >= 1000000)
      return (Math.floor(count / 10000) / 100).toFixed(2) + "M";
    if (count >= 100000) return Math.floor(count / 1000) + "K";
    if (count >= 10000) return (Math.floor(count / 100) / 10).toFixed(1) + "K";
    if (count >= 1000) return (Math.floor(count / 10) / 100).toFixed(2) + "K";
    return String(Math.round(count));
  }

  function formatHudMetric(value: number | string | null | undefined): string {
    return formatCompactHudMetric(value);
  }

  // Rates sit in narrow nameplate cells: one decimal only below 10, whole numbers
  // up to 1000, then the compact K/M suffixes.
  function formatHudRate(value: number | string | null | undefined): string {
    const amount = Number(value) || 0;
    const shown = Math.abs(amount) >= 10 && Math.abs(amount) < 1000 ? Math.round(amount) : amount;
    return (shown > 0 ? "+" : "") + formatHudMetric(shown) + "/s";
  }

  function notificationAnchor(
    storyRoot: HTMLElement | null,
    objective: HTMLElement | null,
    nameplate: HTMLElement | null,
    gap: number,
  ):
    | {
        source: "objective" | "nameplate";
        left: number;
        right: number;
        top: number;
      }
    | { source: "safe"; left: null; right: null; top: null } {
    if (storyRoot && !storyRoot.hidden && objective && !objective.hidden) {
      const objectiveRect = objective.getBoundingClientRect();
      if (objectiveRect.width > 0 && objectiveRect.height > 0) {
        return {
          source: "objective",
          left: objectiveRect.left,
          right: objectiveRect.right,
          top: objectiveRect.bottom + gap,
        };
      }
    }
    if (nameplate && !nameplate.hidden) {
      const rect = nameplate.getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0) {
        return {
          source: "nameplate",
          left: rect.left,
          right: rect.right,
          top: rect.bottom + gap,
        };
      }
    }
    return { source: "safe", left: null, right: null, top: null };
  }

  function scheduleNotificationPlacement() {
    if (!hudRefs || !hudRefs.notifications) return;
    if (!window.requestAnimationFrame) {
      syncNotificationPlacement();
      return;
    }
    if (notificationLayoutFrame) return;
    notificationLayoutFrame = window.requestAnimationFrame(function () {
      notificationLayoutFrame = 0;
      syncNotificationPlacement();
    });
  }

  function observeNotificationAnchors() {
    const story = document.getElementById("sow-story");
    const objective =
      story && story.querySelector<HTMLElement>(".sow-story__objective");
    const nameplate = hudRefs && hudRefs.nameplate;
    if (
      story === notificationLayoutStory &&
      objective === notificationLayoutObjective &&
      nameplate === notificationLayoutNameplate
    )
      return;
    if (
      objective !== notificationLayoutObjective &&
      notificationResizeObserver
    ) {
      if (notificationLayoutObjective)
        notificationResizeObserver.unobserve(notificationLayoutObjective);
      if (objective) notificationResizeObserver.observe(objective);
    }
    if (
      nameplate !== notificationLayoutNameplate &&
      notificationResizeObserver
    ) {
      if (notificationLayoutNameplate)
        notificationResizeObserver.unobserve(notificationLayoutNameplate);
      if (nameplate) notificationResizeObserver.observe(nameplate);
    }
    notificationLayoutStory = story;
    notificationLayoutObjective = objective;
    notificationLayoutNameplate = nameplate;
    if (notificationMutationObserver) {
      // MutationObserver disconnects all targets; rebind the current anchors together.
      notificationMutationObserver.disconnect();
      if (nameplate)
        notificationMutationObserver.observe(nameplate, {
          attributes: true,
          attributeFilter: ["hidden"],
        });
      if (story)
        notificationMutationObserver.observe(story, {
          childList: true,
          attributes: true,
          attributeFilter: ["hidden"],
        });
      if (objective) {
        notificationMutationObserver.observe(
          objective,
          notificationResizeObserver
            ? { attributes: true, attributeFilter: ["hidden"] }
            : {
                attributes: true,
                attributeFilter: ["hidden"],
                childList: true,
                subtree: true,
                characterData: true,
              },
        );
      }
    }
  }

  function observeNotificationLayout() {
    if (!hudRefs || !hudRefs.nameplate || !hudRefs.notifications) return;
    if (notificationLayoutNotifications !== hudRefs.notifications) {
      notificationLayoutNotifications = hudRefs.notifications;
      notificationLayoutState = "";
    }
    if (
      !notificationResizeObserver &&
      typeof window.ResizeObserver === "function"
    ) {
      notificationResizeObserver = new window.ResizeObserver(function () {
        syncCompactHudBounds();
        syncNotificationPlacement();
      });
    }
    if (
      !notificationMutationObserver &&
      typeof window.MutationObserver === "function"
    ) {
      notificationMutationObserver = new window.MutationObserver(function () {
        observeNotificationAnchors();
        syncCompactHudDensity();
        scheduleNotificationPlacement();
      });
    }
    [
      hudRefs.topbar,
      hudRefs.nameplate,
      hudRefs.dock,
      hudRefs.dockStack,
    ].forEach(function (element) {
      if (element && notificationResizeObserver)
        notificationResizeObserver.observe(element);
    });
    observeNotificationAnchors();
    syncCompactHudBounds();
    if (!notificationLayoutStarted) {
      notificationLayoutStarted = true;
      const onViewportChange = function () {
        const hudScreen = measureHudScreen();
        syncCompactHudBounds(hudScreen);
        if (hudState && hudState.phase === "Playing" && hudState.hud) {
          const mapMenu = hudState.hud.map_menu;
          if (mapMenu && mapMenu.open && mapMenu.view === "building_details")
            renderMapMenu(mapMenu);
          if (
            renderPlacementPanel(hudState.hud.building_placement) &&
            typeof window.SOW_tutorial_mover_update === "function"
          ) {
            window.SOW_tutorial_mover_update();
          }
        }
        renderNotifications([], false, hudScreen);
        if (
          hudRefs &&
          (hudRefs.requestToastCards.length > 0 ||
            requestToastDeck.entries.length > 0)
        ) {
          renderRequestToasts(
            latestInboxRequests,
            activeHudPanel === "inbox",
            hudScreen,
          );
        }
        scheduleNotificationPlacement();
      };
      window.addEventListener("resize", onViewportChange, { passive: true });
      window.addEventListener(
        "orientationchange",
        function () {
          onViewportChange();
          if (window.requestAnimationFrame) {
            window.requestAnimationFrame(function () {
              onViewportChange();
            });
          }
        },
        { passive: true },
      );
      if (window.visualViewport) {
        window.visualViewport.addEventListener("resize", onViewportChange, {
          passive: true,
        });
        window.visualViewport.addEventListener("scroll", onViewportChange, {
          passive: true,
        });
      }
      document.addEventListener(
        "focusout",
        function () {
          if (window.requestAnimationFrame)
            window.requestAnimationFrame(function () {
              syncCompactHudBounds();
            });
          else syncCompactHudBounds();
        },
        { passive: true },
      );
      window.addEventListener(
        "sow:locale-change",
        scheduleNotificationPlacement,
      );
    }
    scheduleNotificationPlacement();
  }

  function syncNotificationPlacement() {
    if (!hudRefs || !hudRefs.notifications) return;
    const notifications = hudRefs.notifications;
    const story = document.getElementById("sow-story");
    const objective =
      story && story.querySelector<HTMLElement>(".sow-story__objective");
    const anchor = notificationAnchor(story, objective, hudRefs.nameplate, 12);
    const portrait = isPortraitViewport();
    const plateRect =
      portrait && hudRefs.nameplate && !hudRefs.nameplate.hidden
        ? hudRefs.nameplate.getBoundingClientRect()
        : null;
    let portraitWidth: number | null = null;
    let portraitVisualWidth: number | null = null;
    if (portrait) {
      const computedScale = window.getComputedStyle
        ? parseFloat(window.getComputedStyle(notifications).scale || "1")
        : 1;
      const notifScale =
        Number.isFinite(computedScale) && computedScale > 0 ? computedScale : 1;
      const plateW =
        plateRect && plateRect.width > 0 ? Math.floor(plateRect.width / notifScale) : 224;
      const maxAvailW = Math.floor(
        Math.max(120, (window.innerWidth - 16) / notifScale),
      );
      portraitWidth = Math.min(Math.max(plateW, 312), maxAvailW);
      portraitVisualWidth = Math.round(portraitWidth * notifScale);
    }
    let inlineStart = null;
    if (anchor.source !== "safe") {
      const direction = window.getComputedStyle
        ? window.getComputedStyle(hudRoot!).direction
        : document.documentElement.dir;
      inlineStart =
        direction === "rtl" ? window.innerWidth - anchor.right : anchor.left;
      const fallbackWidth = Math.min(
        window.innerWidth <= 720 ? 300 : 360,
        Math.max(0, window.innerWidth - 32),
      );
      const notificationWidth =
        portrait && portraitVisualWidth != null
          ? portraitVisualWidth
          : notifications.offsetWidth || fallbackWidth;
      inlineStart = Math.max(
        8,
        Math.min(inlineStart, window.innerWidth - notificationWidth - 8),
      );
    }
    const topValue =
      anchor.source === "safe" ? null : Math.round(Math.max(0, anchor.top));
    const inlineStartValue =
      inlineStart == null ? null : Math.round(inlineStart);
    const state = [
      anchor.source,
      topValue,
      inlineStartValue,
      portraitWidth,
    ].join(":");
    if (state === notificationLayoutState) return;
    notificationLayoutState = state;
    if (topValue == null)
      notifications.style.removeProperty("--sow-hud-notifications-top");
    else
      notifications.style.setProperty(
        "--sow-hud-notifications-top",
        topValue + "px",
      );
    if (inlineStartValue == null)
      notifications.style.removeProperty(
        "--sow-hud-notifications-inline-start",
      );
    else
      notifications.style.setProperty(
        "--sow-hud-notifications-inline-start",
        inlineStartValue + "px",
      );
    if (portraitWidth == null)
      notifications.style.removeProperty("--sow-hud-notifications-portrait-width");
    else
      notifications.style.setProperty(
        "--sow-hud-notifications-portrait-width",
        portraitWidth + "px",
      );
    notifications.classList.toggle("is-positioned", inlineStartValue != null);
    const hasVisibleNotification =
      notificationCards.some(function (parts) {
        return parts && parts.card && !parts.card.hidden;
      }) || leavingNotificationCards.size > 0;
    if (
      hasVisibleNotification &&
      !hudRoot!.classList.contains("is-reduced-motion")
    ) {
      if (!notifications.classList.contains("is-reanchoring")) {
        notifications.classList.add("is-reanchoring");
      }
    } else {
      notifications.classList.remove("is-reanchoring");
    }
  }

  function createHudRefs(): HudRefs {
    const root = hudRoot!;
    const hoverAvatar = requiredHudImage("sow-hud-hover-avatar");
    bindAvatarFallback(hoverAvatar);
    return {
      fps: requiredHudElement("sow-hud-fps"),
      ping: requiredHudElement("sow-hud-ping"),
      diagnostics: requiredHudQuery(root, ".sow-hud__diagnostics"),
      matchStatus: requiredHudQuery(root, ".sow-hud__match-status"),
      nameplate: requiredHudElement("sow-hud-nameplate"),
      mobileHoverName: requiredHudElement("sow-hud-hover-mobile-name"),
      mobileHoverEra: requiredHudElement("sow-hud-hover-mobile-era"),
      mobileHoverMetrics: requiredHudElement("sow-hud-hover-mobile-metrics"),
      plateAvatar: requiredHudImage("sow-hud-nameplate-avatar"),
      plateName: requiredHudElement("sow-hud-nameplate-name"),
      plateFill: requiredHudElement("sow-hud-nameplate-fill"),
      plateTroops: requiredHudElement("sow-hud-nameplate-troops"),
      plateGold: requiredHudElement("sow-hud-nameplate-gold"),
      plateGoldWrap: requiredHudQuery(root, ".sow-hud__nameplate-stat--gold"),
      plateGoldRate: requiredHudElement("sow-hud-nameplate-gold-rate"),
      plateTroopRate: requiredHudElement("sow-hud-nameplate-troop-rate"),
      inboxCount: requiredHudElement("sow-hud-inbox-count"),
      hoverCard: requiredHudElement("sow-hud-hover-card"),
      hoverAvatar: hoverAvatar,
      hoverEmblem: requiredHudElement("sow-hud-hover-emblem"),
      hoverName: requiredHudElement("sow-hud-hover-name"),
      hoverBadges: requiredHudElement("sow-hud-hover-badges"),
      hoverEra: requiredHudElement("sow-hud-hover-era"),
      hoverPct: requiredHudElement("sow-hud-hover-pct"),
      hoverTroops: requiredHudElement("sow-hud-hover-troops"),
      hoverTroopRate: requiredHudElement("sow-hud-hover-troop-rate"),
      hoverGold: requiredHudElement("sow-hud-hover-gold"),
      hoverGoldRate: requiredHudElement("sow-hud-hover-gold-rate"),
      hoverKillsWrap: requiredHudElement("sow-hud-hover-kills-wrap"),
      hoverKills: requiredHudElement("sow-hud-hover-kills"),
      hoverBlds: requiredHudElement("sow-hud-hover-blds"),
      hoverBuildingPreview: requiredHudElement("sow-hud-hover-building-preview"),
      leftRail: requiredHudElement("sow-hud-left-rail"),
      slider: requiredHudInput("sow-hud-slider"),
      armyAllocation: requiredHudElement("sow-hud-army-allocation"),
      armyRatio: requiredHudElement("sow-hud-army-ratio"),
      rightRail: requiredHudElement("sow-hud-right-rail"),
      devSidebar: requiredHudElement("sow-hud-dev-sidebar"),
      devBtn: requiredHudElement("sow-hud-dev-btn"),
      settings: requiredHudElement("sow-hud-settings"),
      deployBtn: requiredHudElement("sow-hud-deploy-btn"),
      deployTimer: requiredHudElement("sow-hud-deploy-timer"),
      deployFill: requiredHudElement("sow-hud-deploy-fill"),
      deployStatus: requiredHudElement("sow-hud-deploy-status"),
      deployLocate: requiredHudElement("sow-hud-deploy-locate"),
      buildingsStrip: requiredHudElement("sow-hud-buildings-strip"),
      worldCelebrationsOverlay: requiredHudElement(
        "sow-hud-world-celebrations-overlay",
      ),
      buildingButtons: Array.from(
        root.querySelectorAll<HTMLButtonElement>(
          "[data-command='select_building']",
        ),
      ),
      panelButtons: Array.from(
        root.querySelectorAll<HTMLButtonElement>(
          ".sow-hud__topbar [data-command^='toggle_']",
        ),
      ),
      leaderboard: requiredHudElement("sow-hud-leaderboard"),
      rows: requiredHudElement("sow-hud-lb-rows"),
      lbSearch: requiredHudInput("sow-hud-lb-search"),
      lbEmpty: requiredHudElement("sow-hud-lb-empty"),
      lbToolbar: requiredHudElement("sow-hud-lb-toolbar"),
      lbTeamWrap: requiredHudElement("sow-hud-lb-team-wrap"),
      inbox: requiredHudElement("sow-hud-inbox"),
      inboxRows: requiredHudElement("sow-hud-inbox-rows"),
      inboxFilters: requiredHudElement("sow-hud-inbox-filters"),
      inboxFilterButtons: Array.from(
        root.querySelectorAll<HTMLButtonElement>("[data-inbox-filter]"),
      ),
      inboxBulk: requiredHudElement("sow-hud-inbox-bulk"),
      inboxAcceptAll: requiredHudButton("sow-hud-inbox-accept-all"),
      inboxRejectAll: requiredHudButton("sow-hud-inbox-reject-all"),
      inboxClose: requiredHudElement("sow-hud-inbox-close"),
      inboxButton: requiredHudQuery(root, ".sow-hud__inbox-pill"),
      inboxTotal: requiredHudElement("sow-hud-inbox-total"),
      inboxEmpty: requiredHudElement("sow-hud-inbox-empty"),
      inboxRequests: Object.create(null),
      inboxRequestKeys: [],
      inboxRenderKey: "",
      requestToasts: document.createElement("div"),
      requestToastStack: document.createElement("div"),
      requestToastMore: document.createElement("button"),
      requestToastCards: [],
      transfer: requiredHudElement("sow-hud-transfer"),
      transferTitle: requiredHudElement("sow-hud-transfer-title"),
      transferTarget: requiredHudElement("sow-hud-transfer-target"),
      transferClose: requiredHudElement("sow-hud-transfer-close"),
      transferReturnFocus: null,
      transferGold: requiredHudInput("sow-hud-transfer-gold"),
      transferTroops: requiredHudInput("sow-hud-transfer-troops"),
      transferHint: requiredHudElement("sow-hud-transfer-hint"),
      transferSend: requiredHudButton("sow-hud-transfer-send"),
      transferRequest: requiredHudButton("sow-hud-transfer-request"),
      transferTrade: requiredHudButton("sow-hud-transfer-trade"),
      transferDirTroops: requiredHudButton("sow-hud-transfer-dir-troops"),
      transferDirGold: requiredHudButton("sow-hud-transfer-dir-gold"),
      transferStockTroops: requiredHudElement("sow-hud-transfer-stock-troops"),
      transferStockMaxTroops: requiredHudElement(
        "sow-hud-transfer-stock-max-troops",
      ),
      transferStockGold: requiredHudElement("sow-hud-transfer-stock-gold"),
      transferIdentity: createPlayerIdentity(),
      betrayal: requiredHudElement("sow-hud-betrayal-modal"),
      betrayalTitle: requiredHudElement("sow-hud-betrayal-title"),
      betrayalCopy: requiredHudElement("sow-hud-betrayal-copy"),
      betrayalTarget: requiredHudElement("sow-hud-betrayal-target"),
      betrayalCancel: requiredHudElement("sow-hud-betrayal-cancel"),
      betrayalConfirmLabel: requiredHudElement("sow-hud-betrayal-confirm-label"),
      betrayalReturnFocus: null,
      betrayalIdentity: createPlayerIdentity(),
      surrender: requiredHudElement("sow-hud-surrender-modal"),
      surrenderCard: requiredHudQuery(
        document,
        "#sow-hud-surrender-modal .sow-hud__exit-card",
      ),
      surrenderTitle: requiredHudElement("sow-hud-surrender-title"),
      surrenderPlaceWrap: requiredHudElement("sow-hud-surrender-place-wrap"),
      surrenderPlaceLabel: requiredHudElement("sow-hud-surrender-place-label"),
      surrenderPlace: requiredHudElement("sow-hud-surrender-place"),
      surrenderNote: requiredHudElement("sow-hud-surrender-note"),
      surrenderStats: requiredHudElement("sow-hud-surrender-stats"),
      surrenderStatValues: endgameStatRefs("surrender"),
      surrenderPortrait: requiredHudImage("sow-hud-surrender-portrait"),
      surrenderCancel: requiredHudElement("sow-hud-surrender-cancel"),
      surrenderActionLabel: requiredHudElement(
        "sow-hud-surrender-action-label",
      ),
      endgame: requiredHudElement("sow-hud-endgame-modal"),
      endgameCard: requiredHudQuery(
        document,
        "#sow-hud-endgame-modal .sow-hud__endgame-card",
      ),
      endgameBanner: requiredHudElement("sow-hud-endgame-banner"),
      endgamePortrait: requiredHudImage("sow-hud-endgame-portrait"),
      endgameStatValues: endgameStatRefs("endgame"),
      endgameObserve: requiredHudButton("sow-hud-endgame-observe"),
      mapMenu: requiredHudElement("sow-hud-map-menu"),
      placementOverlay: requiredHudElement("sow-hud-placement-overlay"),
      placementPanel: requiredHudElement("sow-hud-placement-panel"),
      placementArrows: {
        up: requiredHudButtonQuery(
          root,
          "#sow-hud-placement-overlay [data-placement-nudge='up']",
        ),
        right: requiredHudButtonQuery(
          root,
          "#sow-hud-placement-overlay [data-placement-nudge='right']",
        ),
        down: requiredHudButtonQuery(
          root,
          "#sow-hud-placement-overlay [data-placement-nudge='down']",
        ),
        left: requiredHudButtonQuery(
          root,
          "#sow-hud-placement-overlay [data-placement-nudge='left']",
        ),
      },
      operations: requiredHudElement("sow-hud-operations"),
      operationRows: requiredHudElement("sow-hud-operations-list"),
      combatOperationRows: Object.create(null),
      combatOperationsOrderKey: "",
      notifications: document.createElement("div"),
      topbar: requiredHudQuery(root, ".sow-hud__topbar"),
      dock: requiredHudElement("sow-hud-dock"),
      dockStack: requiredHudElement("sow-hud-dock-stack"),
      mapFeedback: document.createElement("div"),
    };
  }

  function renderLeaderboardToolbar(): string {
    const teamNames = lastLeaderboardTeams.length
      ? lastLeaderboardTeams.map((entry) => entry.team)
      : ["Red", "Blue"];
    const teamDropdown = SOW_renderDropdown({
      key: "lb-team",
      name: "lb_team",
      label: SOW_t("hud.filter_team") || "Team",
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22s8-4 8-11V5l-8-3-8 3v6c0 7 8 11 8 11Z"/></svg>',
      value: leaderboardTeamFilter,
      options: [
        {
          value: "all",
          label: SOW_t("hud.filter_all_teams") || "All Teams",
          shortLabel: SOW_t("hud.filter_team") || "Team",
        },
        ...teamNames.map((team) => ({
          value: team,
          label: teamDisplayName(team),
        })),
      ],
    });

    const typeDropdown = SOW_renderDropdown({
      key: "lb-type",
      name: "lb_type",
      label: SOW_t("hud.filter_type") || "Players",
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/></svg>',
      value: leaderboardTypeFilter,
      options: [
        {
          value: "all",
          label: SOW_t("hud.filter_all_types") || "All",
          shortLabel: SOW_t("hud.filter_type") || "Players",
        },
        {
          value: "humans",
          label: SOW_t("hud.filter_humans") || "Humans",
        },
        {
          value: "bots",
          label: SOW_t("hud.filter_bots") || "Bots",
        },
      ],
    });

    const sortDropdown = SOW_renderDropdown({
      key: "lb-sort",
      name: "lb_sort",
      label: SOW_t("hud.filter_sort") || "Sort",
      icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m3 16 4 4 4-4"/><path d="M7 20V4"/><path d="m21 8-4-4-4 4"/><path d="M17 4v16"/></svg>',
      value: leaderboardSortMode,
      options: [
        {
          value: "rank",
          label: SOW_t("hud.sort_rank") || "Rank",
          shortLabel: SOW_t("hud.filter_sort") || "Sort",
        },
        {
          value: "troops",
          label: SOW_t("hud.sort_troops") || "Troops",
        },
        {
          value: "gold",
          label: SOW_t("hud.sort_gold") || "Gold",
        },
        {
          value: "troop_rate",
          label: SOW_t("hud.sort_troop_rate") || "Troops/s",
        },
        {
          value: "gold_rate",
          label: SOW_t("hud.sort_gold_rate") || "Gold/s",
        },
        {
          value: "kills",
          label: SOW_t("hud.sort_kills") || "Kills",
        },
        {
          value: "alpha",
          label: SOW_t("hud.sort_alpha") || "A-Z",
        },
      ],
    });

    return (
      '<div class="sow-hud__leaderboard-toolbar" id="sow-hud-lb-toolbar">' +
      '  <div class="sow-hud__lb-filter-item sow-hud__lb-filter-team" id="sow-hud-lb-team-wrap" hidden>' +
      teamDropdown +
      "  </div>" +
      '  <div class="sow-hud__lb-filter-item sow-hud__lb-filter-type">' +
      typeDropdown +
      "  </div>" +
      '  <div class="sow-hud__lb-filter-item sow-hud__lb-filter-sort">' +
      sortDropdown +
      "  </div>" +
      "</div>"
    );
  }

  function ensureHudDom() {
    if (!hudRoot || (hudInitialized && hudRefs)) return;
    hudInitialized = false;
    hudRoot.toggleAttribute("data-dock-hotkeys", browserZoomInputMode() !== "pinch");
    emoteTextKey = "";
    const initialMusicVol =
      hudState && hudState.settings && hudState.settings.music_volume != null
        ? Number(hudState.settings.music_volume)
        : 0.4;
    const initialMusicPct = Math.round(
      Math.max(0, Math.min(1, initialMusicVol)) * 100,
    );
    const initialSfxVol =
      hudState && hudState.settings && hudState.settings.sfx_volume != null
        ? Number(hudState.settings.sfx_volume)
        : 0.6;
    const initialSfxPct = Math.round(
      Math.max(0, Math.min(1, initialSfxVol)) * 100,
    );
    // Rebuilding the HUD drops the era overlay; the next render recreates it.
    eraView = null;
    hudRoot.innerHTML =
      "" +
      '<header class="sow-hud__topbar">' +
      '<div class="sow-hud__match-status">' +
      '<span class="sow-hud__match-clock" id="sow-hud-match-clock" hidden></span>' +
      "</div>" +
      '  <div class="sow-hud__status-right">' +
      '    <button class="sow-hud__icon-btn sow-hud__exit-pill" type="button" data-command="prompt_surrender" aria-label="' +
      esc(SOW_t("hud.leave")) +
      '" data-sow-tooltip="' +
      esc(SOW_t("hud.leave")) +
      '" data-sow-tooltip-placement="bottom" data-sow-tooltip-tone="danger">' +
      hudIcon("leave", "sow-hud__action-icon") +
      "</button>" +
      '    <button class="sow-hud__icon-btn" type="button" data-command="toggle_settings" aria-label="' +
      esc(SOW_t("menu.settings")) +
      '" data-sow-tooltip="' +
      esc(SOW_t("menu.settings")) +
      '" data-sow-tooltip-placement="bottom">' +
      hudIcon("options", "sow-hud__action-icon") +
      "</button>" +
      '    <button class="sow-hud__icon-btn sow-hud__inbox-pill" type="button" data-command="toggle_inbox" aria-label="' +
      esc(SOW_t("hud.inbox")) +
      '" data-sow-tooltip="' +
      esc(SOW_t("hud.inbox")) +
      '" data-sow-tooltip-placement="bottom">' +
      hudIcon("inbox") +
      '<span class="sow-hud__inbox-badge" id="sow-hud-inbox-count" hidden>0</span></button>' +
      '    <button class="sow-hud__icon-btn hidden" type="button" data-command="toggle_dev_sidebar" id="sow-hud-dev-btn" hidden aria-label="' +
      esc(SOW_t("hud.dev_tools")) +
      '" data-sow-tooltip="' +
      esc(SOW_t("hud.dev_tools")) +
      '" data-sow-tooltip-placement="bottom">' +
      hudIcon("tools", "sow-hud__action-icon") +
      "</button>" +
      '    <div class="sow-hud__diagnostics" id="sow-hud-diagnostics">' +
      '      <span class="sow-hud__fps" id="sow-hud-fps">' +
      SOW_t("hud.fps", { fps: "--" }) +
      "</span>" +
      '      <span class="sow-hud__ping" id="sow-hud-ping"></span>' +
      "    </div>" +
      "  </div>" +
      "</header>" +
      '<div class="sow-hud__nameplate sow-hud__player-panel-surface" id="sow-hud-nameplate" data-command="center_camera" role="button" tabindex="0" aria-label="' +
      SOW_t("hud.center_camera") +
      '" hidden>' +
      '  <div class="sow-hud__nameplate-avatar-wrap"><img class="sow-hud__nameplate-avatar" id="sow-hud-nameplate-avatar" alt="" draggable="false"></div>' +
      '  <div class="sow-hud__nameplate-copy"><strong id="sow-hud-nameplate-name"></strong>' +
      '  <div class="sow-hud__nameplate-bar"><i id="sow-hud-nameplate-fill"></i><span class="sow-hud__nameplate-readout"><span id="sow-hud-nameplate-troops"></span>' +
      hudIcon("troops", "sow-hud__inline-icon") +
      "</span></div>" +
      '  <div class="sow-hud__nameplate-economy">' +
      '    <span class="sow-hud__nameplate-stat sow-hud__nameplate-stat--gold" data-sow-tooltip="' +
      esc(SOW_t("hud.gold_treasury")) +
      '" data-sow-tooltip-tone="gold" aria-label="' +
      esc(SOW_t("hud.gold_treasury")) +
      '"><img class="sow-hud__currency-icon sow-hud__currency-icon--gold" src="' +
      currencyAsset("gold") +
      '" alt="" aria-hidden="true"><b id="sow-hud-nameplate-gold">0</b></span>' +
      '    <span class="sow-hud__nameplate-stat sow-hud__nameplate-stat--gold-rate" data-sow-tooltip="' +
      esc(SOW_t("hud.gold_net_rate")) +
      '" data-sow-tooltip-tone="gold" aria-label="' +
      esc(SOW_t("hud.gold_net_rate")) +
      '"><img class="sow-hud__currency-icon sow-hud__currency-icon--gold" src="' +
      currencyAsset("gold") +
      '" alt="" aria-hidden="true"><b id="sow-hud-nameplate-gold-rate">0/s</b></span>' +
      '    <span class="sow-hud__nameplate-stat sow-hud__nameplate-stat--troop-rate" data-sow-tooltip="' +
      esc(SOW_t("hud.troop_production_rate")) +
      '" aria-label="' +
      esc(SOW_t("hud.troop_production_rate")) +
      '">' +
      hudIcon("troops", "sow-hud__inline-icon") +
      '<b id="sow-hud-nameplate-troop-rate">0/s</b></span>' +
      "  </div></div>" +
      "</div>" +
      '<div class="sow-hud__hover-card sow-hud__player-panel-surface hidden" id="sow-hud-hover-card" role="tooltip" aria-hidden="true">' +
      '  <div class="sow-hud__hover-plate">' +
      '    <span class="sow-hud__hover-avatar-wrap">' +
      '      <img class="sow-hud__hover-avatar" id="sow-hud-hover-avatar" alt="" draggable="false">' +
      '      <span class="sow-hud__notification-emblem" id="sow-hud-hover-emblem" hidden></span>' +
      "    </span>" +
      '    <div class="sow-hud__hover-identity">' +
      '      <div class="sow-hud__hover-name-row">' +
      '        <b class="sow-hud__hover-name" id="sow-hud-hover-name">' +
      SOW_t("hud.territory") +
      "</b>" +
      "      </div>" +
      '      <div class="sow-hud__hover-header">' +
      '        <span class="sow-hud__hover-badges" id="sow-hud-hover-badges"></span>' +
      '        <div class="sow-hud__hover-era" id="sow-hud-hover-era" hidden></div>' +
      "      </div>" +
      "    </div>" +
      "  </div>" +
      '  <div class="sow-hud__hover-stats">' +
      '    <span>' + territoryHudIcon() + '<b id="sow-hud-hover-pct">0%</b></span>' +
      "    <span>" +
      hudIcon("troops", "sow-hud__inline-icon") +
      '<b id="sow-hud-hover-troops">0</b>' +
      '<small class="sow-hud__hover-rate" id="sow-hud-hover-troop-rate" hidden></small></span>' +
      '    <span><img class="sow-hud__currency-icon sow-hud__currency-icon--gold" src="' +
      currencyAsset("gold") +
      '" alt="" aria-hidden="true"><b id="sow-hud-hover-gold">0</b>' +
      '<small class="sow-hud__hover-rate" id="sow-hud-hover-gold-rate" hidden></small></span>' +
      '    <span id="sow-hud-hover-kills-wrap" hidden>' +
      statusIcon("death", "sow-hud__inline-icon") +
      '<b id="sow-hud-hover-kills">0</b></span>' +
      "  </div>" +
      '  <div class="sow-hud__hover-buildings" id="sow-hud-hover-blds" hidden></div>' +
      '  <div class="sow-hud__hover-building-preview" id="sow-hud-hover-building-preview" hidden></div>' +
      '  <div class="sow-hud__mobile-hover-summary" aria-live="polite">' +
      '    <div class="sow-hud__mobile-hover-heading">' +
      '      <strong id="sow-hud-hover-mobile-name"></strong>' +
      '      <span class="sow-hud__hover-era-pill sow-hud__mobile-hover-era" id="sow-hud-hover-mobile-era" hidden></span>' +
      "    </div>" +
      '    <div class="sow-hud__ring-target-summary" id="sow-hud-hover-mobile-metrics"></div>' +
      "  </div>" +
      "</div>" +
      '<aside class="sow-hud__left-rail" id="sow-hud-left-rail">' +
      '  <div class="sow-hud__rail-card">' +
      '    <div class="sow-hud__slider-vertical-wrap">' +
      '      <input type="range" min="1" max="100" value="' +
      String(DEFAULT_ATTACK_RATIO * 100) +
      '" step="1" class="sow-hud__range-vertical" id="sow-hud-slider" aria-label="' +
      SOW_t("hud.map_action_attack") +
      '">' +
      "    </div>" +
      '    <div class="sow-hud__army-allocation">' +
      '      <strong id="sow-hud-army-ratio" aria-hidden="true">' +
      String(DEFAULT_ATTACK_RATIO * 100) +
      "%</strong>" +
      "    </div>" +
      "  </div>" +
      '  <output class="sow-hud__allocation-detail" id="sow-hud-army-allocation" for="sow-hud-slider" aria-hidden="true"></output>' +
      "</aside>" +
      '<aside class="sow-hud__right-rail" id="sow-hud-right-rail">' +
      '  <button type="button" class="sow-hud__icon-btn" data-command="toggle_leaderboard" aria-label="' +
      esc(SOW_t("hud.rankings")) +
      '" data-sow-tooltip="' +
      esc(SOW_t("hud.rankings")) +
      '" data-sow-tooltip-placement="start" data-sow-tooltip-tone="gold">' +
      hudIcon("rankings", "sow-hud__action-icon") +
      "</button>" +
      '  <button type="button" class="sow-hud__icon-btn sow-hud__era-entry" aria-label="' +
      esc(SOW_t("hud.era_automation")) +
      '" data-sow-tooltip="' +
      esc(SOW_t("hud.era_automation")) +
      '" data-sow-tooltip-placement="start">' +
      hudIcon("council") +
      "</button>" +
      '  <button type="button" class="sow-hud__icon-btn" data-command="center_camera" aria-label="' +
      esc(SOW_t("hud.center_camera")) +
      '" data-sow-tooltip="' +
      esc(SOW_t("hud.center_camera")) +
      '" data-sow-tooltip-placement="start">' +
      hudIcon("home", "sow-hud__action-icon") +
      "</button>" +
      "</aside>" +
      '<aside class="sow-hud__sheet sow-hud__dev-sidebar hidden" id="sow-hud-dev-sidebar">' +
      '  <div class="sow-hud__sheet-header sow-hud__dev-header">' +
      '    <div class="sow-hud__sheet-title-group">' +
      '      <span class="sow-hud__sheet-title-badge" aria-hidden="true">' +
      hudIcon("tools", "sow-hud__sheet-title-icon") +
      "      </span>" +
      '      <h3 class="sow-hud__sheet-title">' +
      SOW_t("hud.dev_tools") +
      "      </h3>" +
      "    </div>" +
      '    <button type="button" class="sow-hud__sheet-btn sow-hud__dev-save-btn" data-command="dev_save_settings" aria-label="' +
      esc(SOW_t("hud.save_settings") || "Descargar ajustes JSON") +
      '" data-sow-tooltip="' +
      esc(SOW_t("hud.save_settings") || "Descargar ajustes JSON") +
      '">' +
      DEV_SAVE_ICON +
      "</button>" +
      '    <button type="button" class="sow-hud__sheet-btn sow-hud__dev-more-btn" data-command="dev_menu" aria-label="More" aria-expanded="false">⋯</button>' +
      '    <button class="sow-hud__close-btn sow-hud__sheet-btn" type="button" data-command="toggle_dev_sidebar" aria-label="' +
      SOW_t("hud.close_developer_tools") +
      '">' +
      hudIcon("close", "sow-hud__close-icon") +
      "    </button>" +
      '    <div class="sow-hud__dev-menu" id="sow-hud-dev-menu" hidden>' +
      '      <button type="button" data-command="dev_copy_settings">Copiar ajustes JSON</button>' +
      '      <button type="button" data-command="dev_vfx_all" data-on="1">All effects on</button>' +
      '      <button type="button" data-command="dev_vfx_all" data-on="0">All effects off</button>' +
      '      <button type="button" data-command="dev_reset_all" id="sow-hud-dev-reset-all">Reset all</button>' +
      "    </div>" +
      "  </div>" +
      '  <div class="sow-hud__dev-category-bar">' +
      '    <label class="sow-hud__dev-category-label" for="sow-hud-dev-category-select">' +
      '      <span class="sow-hud__dev-category-title">' +
      (SOW_t("hud.category") || "Category") +
      "</span>" +
      '      <i class="sow-hud__dev-category-dot" id="sow-hud-dev-category-dot" hidden></i>' +
      "    </label>" +
      '    <div class="sow-hud__dev-category-field">' +
      '      <select class="sow-hud__dev-category-select" id="sow-hud-dev-category-select" data-dev-category-select aria-label="' +
      (SOW_t("hud.category") || "Category") +
      '"></select>' +
      '      <svg class="sow-hud__dev-category-chevron" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" aria-hidden="true"><polyline points="6 9 12 15 18 9"/></svg>' +
      "    </div>" +
      "  </div>" +
      '  <div class="sow-hud__dev-transport" id="sow-hud-dev-transport" hidden>' +
      '    <input type="range" min="0" max="1" step="0.01" data-dev-preview="phase" aria-label="Preview position">' +
      '    <label class="sow-hud__dev-chip"><input type="checkbox" data-dev-preview="paused"><span>Pause</span></label>' +
      '    <label class="sow-hud__dev-chip"><input type="checkbox" data-dev-preview="repeat"><span>Loop</span></label>' +
      "  </div>" +
      '  <div class="sow-hud__dev-search-bar">' +
      hudIcon("search", "sow-hud__dev-search-icon") +
      '    <input class="sow-hud__dev-search sow-control-search__input" type="search" data-dev-search placeholder="Search" aria-label="Find shader setting">' +
      "  </div>" +
      '  <div class="sow-hud__sheet-body sow-hud__dev-body">' +
      '    <div class="sow-hud__dev-perf-actions" id="sow-hud-dev-perf-actions" hidden><button type="button" class="sow-hud__dev-perf-open" id="sow-hud-dev-perf-open">Live Profiler (Shift+F3)</button></div>' +
      '    <div class="sow-hud__dev-perf" id="sow-hud-dev-perf" role="group" aria-label="Frame cost switches" hidden></div>' +
      '    <div class="sow-hud__dev-controls" id="sow-hud-dev-controls"></div>' +
      "  </div>" +
      "</aside>" +
      '<aside class="sow-hud__panel sow-hud__settings sow-hud__sheet hidden" id="sow-hud-settings">' +
      '  <div class="sow-hud__sheet-header">' +
      '    <div class="sow-hud__sheet-title-group">' +
      '      <span class="sow-hud__sheet-title-badge" aria-hidden="true">' +
      hudIcon("options", "sow-hud__sheet-title-icon") +
      "      </span>" +
      '      <h3 class="sow-hud__sheet-title">' +
      SOW_t("menu.settings") +
      "      </h3>" +
      "    </div>" +
      '    <button class="sow-hud__close-btn sow-hud__sheet-btn" type="button" data-command="toggle_settings" aria-label="' +
      SOW_t("hud.close_settings") +
      '">' +
      hudIcon("close", "sow-hud__close-icon") +
      "</button>" +
      "  </div>" +
      '  <div class="sow-hud__sheet-body sow-hud__settings-body">' +
      '    <section class="sow-menu__settings-section sow-hud__settings-section">' +
      '      <label class="sow-hud__setting-row sow-menu__settings-switch-row"><span class="sow-menu__settings-row-label">' +
      SOW_t("hud.sound") +
      '</span><input class="sow-hud__switch" type="checkbox" role="switch" data-hud-setting="mute_all"></label>' +
      '      <label class="sow-hud__setting-row sow-hud__setting-row--slider sow-hud__setting-card sow-hud__setting-card--slider">' +
      '        <div class="sow-menu__slider-label"><span class="sow-menu__settings-row-label">' +
      SOW_t("hud.music") +
      '</span><b id="sow-hud-music-value">' +
      initialMusicPct +
      "%</b></div>" +
      '        <input type="range" min="0" max="1" step="0.01" value="' +
      initialMusicVol +
      '" data-hud-setting="music_volume" style="--sow-slider-fill: ' +
      initialMusicPct +
      "%; --sow-music-fill: " +
      initialMusicPct +
      '%;" aria-label="' +
      SOW_t("hud.music") +
      '">' +
      "      </label>" +
      '      <label class="sow-hud__setting-row sow-hud__setting-row--slider sow-hud__setting-card sow-hud__setting-card--slider">' +
      '        <div class="sow-menu__slider-label"><span class="sow-menu__settings-row-label">' +
      SOW_t("hud.sfx") +
      '</span><b id="sow-hud-sfx-value">' +
      initialSfxPct +
      "%</b></div>" +
      '        <input type="range" min="0" max="1" step="0.01" value="' +
      initialSfxVol +
      '" data-hud-setting="sfx_volume" style="--sow-slider-fill: ' +
      initialSfxPct +
      '%;" aria-label="' +
      SOW_t("hud.sfx") +
      '">' +
      "      </label>" +
      '      <label class="sow-hud__setting-row sow-menu__settings-switch-row"><span class="sow-menu__settings-row-label">' +
      SOW_t("hud.reduced_motion") +
      '</span><input class="sow-hud__switch" type="checkbox" role="switch" data-hud-setting="reduced_motion"></label>' +
      '      <label class="sow-hud__setting-row sow-menu__settings-switch-row"><span class="sow-menu__settings-row-label">' +
      SOW_t("hud.free_zoom_out") +
      '</span><input class="sow-hud__switch" type="checkbox" role="switch" data-hud-setting="free_zoom_out"></label>' +
      '      <label class="sow-hud__setting-row sow-menu__settings-switch-row"><span class="sow-menu__settings-row-label">' +
      SOW_t("hud.show_fps_ping") +
      '</span><input class="sow-hud__switch" type="checkbox" role="switch" data-hud-setting="show_fps_ping"></label>' +
      '      <label class="sow-hud__setting-row sow-menu__settings-switch-row"><span class="sow-menu__settings-row-label">' +
      esc(SOW_t("hud.show_match_clock")) +
      '</span><input class="sow-hud__switch" type="checkbox" role="switch" data-hud-setting="show_match_clock"></label>' +
      (hapticsSupported()
        ? '      <label class="sow-hud__setting-row sow-menu__settings-switch-row"><span class="sow-menu__settings-row-label">' +
          esc(SOW_t("hud.haptics")) +
          '</span><input class="sow-hud__switch" type="checkbox" role="switch" data-hud-setting="haptics"></label>'
        : "") +
      (hudState &&
      hudState.settings &&
      hudState.settings.show_dev_tools_available
        ? '      <label class="sow-hud__setting-row sow-menu__settings-switch-row"><span class="sow-menu__settings-row-label">' +
          SOW_t("hud.show_dev_tools") +
          '</span><input class="sow-hud__switch" type="checkbox" role="switch" data-hud-setting="show_dev_tools"></label>'
        : "") +
      renderLocaleSettingRow("hud-settings-language") +
      renderGraphicsQualitySettingRow(
        resolveGraphicsQuality(hudState?.settings),
        Boolean(hudState?.settings?.graphics_textures_pending),
        "hud-settings-graphics",
      ) +
      renderAutoPlaceDistrictsSettingRow(hudState?.settings?.auto_place_districts !== false) +
      renderWikiSettingRow() +
      "    </section>" +
      "  </div>" +
      "</aside>" +
      '<div class="sow-hud__dock-stack" id="sow-hud-dock-stack">' +
      '<footer class="sow-hud__dock" id="sow-hud-dock">' +
      '  <div class="sow-hud__dock-inner" id="sow-hud-dock-inner">' +
      '    <div class="sow-hud__dock-actions">' +
      '      <div class="sow-hud__deploy-panel hidden" id="sow-hud-deploy-btn" data-spawned="false" data-urgency="normal">' +
      '        <span class="sow-hud__deploy-badge" aria-hidden="true">' +
      hudIcon("spawn", "sow-hud__deploy-icon") +
      "        </span>" +
      '        <div class="sow-hud__deploy-body">' +
      '          <div class="sow-hud__deploy-header">' +
      '            <span class="sow-hud__deploy-title">' +
      SOW_t("hud.choose_spawn") +
      "</span>" +
      '            <span class="sow-hud__deploy-status" id="sow-hud-deploy-status" hidden>' +
      SOW_t("hud.ready") +
      "</span>" +
      '            <button type="button" class="sow-hud__deploy-locate" id="sow-hud-deploy-locate" hidden>' +
      hudIcon("search", "sow-hud__deploy-locate-icon") +
      '<span class="sow-hud__deploy-locate-label"></span></button>' +
      "          </div>" +
      '          <div class="sow-hud__deploy-track" aria-hidden="true">' +
      '            <i class="sow-hud__deploy-fill" id="sow-hud-deploy-fill"></i>' +
      "          </div>" +
      "        </div>" +
      '        <div class="sow-hud__deploy-timer-wrap">' +
      '          <b class="sow-hud__deploy-timer" id="sow-hud-deploy-timer" role="timer" aria-live="off">' +
      SOW_t("hud.ready") +
      "</b>" +
      "        </div>" +
      "      </div>" +
      '      <div class="sow-hud__buildings-strip" id="sow-hud-buildings-strip">' +
      ["City"].map((kind, index) => {
        const hotkey = index + 1;
        return '<button type="button" class="sow-hud__building-btn" data-command="select_building" data-kind="' +
          kind + '" aria-label="' + escapeHudText(SOW_t("hud.map_action_" + (kind.toLowerCase() === "militarycamp" ? "military_camp" : kind.toLowerCase() === "tradingpost" ? "trading_post" : kind.toLowerCase()))) +
          '" aria-keyshortcuts="' + hotkey + '">' +
          buildingIcon(kind) + tileCost(true) + dockHotkey(hotkey) + "</button>";
      }).join("") +
      "</div>" +
      '<div class="sow-hud__buildings-strip" id="sow-hud-nuclear-strip" style="display:none">' +
      [
        ["AtomBomb", "0", "atom-bomb"],
        ["HydrogenBomb", "9", "hydrogen-bomb"],
        ["MIRV", "8", "mirv"],
      ].map(([kind, hotkey, iconName], index) =>
        '<button type="button" class="sow-hud__building-btn" data-command="select_nuke" data-kind="' +
        kind + '" data-nuclear-index="' + index + '" aria-keyshortcuts="' + hotkey + '">' +
        unitIcon(iconName, "sow-hud__building-icon") +
        '<span class="sow-hud__nuclear-label">' +
        escapeHudText(SOW_t("hud.nuclear_" + kind.toLowerCase())) + "</span>" +
        tileCost(true) + dockHotkey(hotkey) + "</button>"
      ).join("") +
      "      </div>" +
      "    </div>" +
      "  </div>" +
      "</footer>" +
      '<aside class="sow-hud__operations" id="sow-hud-operations" hidden aria-label="' +
      SOW_t("hud.combat_operations") +
      '">' +
      '  <div class="sow-hud__operations-list" id="sow-hud-operations-list"></div>' +
      "</aside>" +
      "</div>" +
      '<aside class="sow-hud__panel sow-hud__leaderboard sow-hud__sheet hidden" id="sow-hud-leaderboard">' +
      '  <div class="sow-hud__sheet-header sow-hud__leaderboard-header">' +
      '    <div class="sow-hud__sheet-title-group">' +
      '      <span class="sow-hud__sheet-title-badge" aria-hidden="true">' +
      hudIcon("rankings", "sow-hud__sheet-title-icon") +
      "      </span>" +
      '      <h3 class="sow-hud__sheet-title">' +
      SOW_t("hud.rankings_title") +
      "      </h3>" +
      "    </div>" +
      '    <div class="sow-hud__leaderboard-search-wrap sow-control-search">' +
      '      <span class="sow-hud__leaderboard-search-icon sow-control-search__icon" aria-hidden="true">' +
      hudIcon("search", "sow-hud__inline-icon") +
      "</span>" +
      '      <input class="sow-hud__leaderboard-search sow-control-search__input" id="sow-hud-lb-search" type="search" placeholder="' +
      SOW_t("hud.search_rankings") +
      '" aria-label="' +
      SOW_t("hud.search_rankings") +
      '" autocomplete="off" spellcheck="false" />' +
      "    </div>" +
      '    <button class="sow-hud__close-btn sow-hud__sheet-btn" type="button" data-command="toggle_leaderboard" aria-label="' +
      SOW_t("hud.close_rankings") +
      '">' +
      hudIcon("close", "sow-hud__close-icon") +
      "</button>" +
      "  </div>" +
      renderLeaderboardToolbar() +
      '  <div class="sow-hud__sheet-body sow-hud__leaderboard-rows" id="sow-hud-lb-rows"></div>' +
      '  <p class="sow-hud__leaderboard-empty" id="sow-hud-lb-empty" hidden>' +
      SOW_t("hud.no_rankings_found") +
      "</p>" +
      "</aside>" +
      '<aside class="sow-hud__inbox sow-hud__sheet hidden" id="sow-hud-inbox" role="dialog" aria-modal="false" aria-labelledby="sow-hud-inbox-title">' +
      '  <div class="sow-hud__sheet-header sow-hud__inbox-header">' +
      '    <div class="sow-hud__sheet-title-group">' +
      '      <span class="sow-hud__sheet-title-badge" aria-hidden="true">' +
      hudIcon("ring_request", "sow-hud__sheet-title-icon") +
      "      </span>" +
      '      <h3 class="sow-hud__sheet-title" id="sow-hud-inbox-title">' +
      SOW_t("hud.inbox") +
      "      </h3>" +
      "    </div>" +
      '<span class="sow-hud__inbox-total" id="sow-hud-inbox-total" aria-hidden="true">0</span>' +
      '<button class="sow-hud__close-btn sow-hud__sheet-btn" id="sow-hud-inbox-close" type="button" data-command="toggle_inbox" aria-label="' +
      SOW_t("hud.close_inbox") +
      '">' +
      hudIcon("close", "sow-hud__close-icon") +
      "</button></div>" +
      '  <div class="sow-hud__inbox-filters" id="sow-hud-inbox-filters" role="tablist" aria-label="' +
      SOW_t("hud.inbox") +
      '">' +
      '    <button class="sow-hud__inbox-filter is-active" type="button" role="tab" aria-selected="true" data-command="filter_inbox" data-inbox-filter="all">' +
      '      <span class="sow-hud__inbox-filter-label">' +
      SOW_t("hud.inbox_filter_all") +
      "</span>" +
      '      <span class="sow-hud__inbox-filter-count" data-filter-count>0</span>' +
      "    </button>" +
      '    <button class="sow-hud__inbox-filter" type="button" role="tab" aria-selected="false" data-command="filter_inbox" data-inbox-filter="alliance">' +
      '      <span class="sow-hud__inbox-filter-label">' +
      SOW_t("hud.inbox_filter_alliances") +
      "</span>" +
      '      <span class="sow-hud__inbox-filter-count" data-filter-count>0</span>' +
      "    </button>" +
      '    <button class="sow-hud__inbox-filter" type="button" role="tab" aria-selected="false" data-command="filter_inbox" data-inbox-filter="aid">' +
      '      <span class="sow-hud__inbox-filter-label">' +
      SOW_t("hud.inbox_filter_aid") +
      "</span>" +
      '      <span class="sow-hud__inbox-filter-count" data-filter-count>0</span>' +
      "    </button>" +
      "  </div>" +
      '  <div class="sow-hud__inbox-bulk" id="sow-hud-inbox-bulk" hidden>' +
      '    <button class="sow-hud__request-reject sow-hud__inbox-bulk-btn" id="sow-hud-inbox-reject-all" type="button" data-command="reject_all_inbox">' +
      SOW_t("hud.reject_all") +
      "</button>" +
      '    <button class="sow-hud__request-accept sow-hud__inbox-bulk-btn" id="sow-hud-inbox-accept-all" type="button" data-command="accept_all_inbox">' +
      SOW_t("hud.accept_all") +
      "</button>" +
      "  </div>" +
      '  <div class="sow-hud__sheet-body sow-hud__inbox-body" id="sow-hud-inbox-body">' +
      '    <div class="sow-hud__inbox-list" id="sow-hud-inbox-rows"></div>' +
      '    <p class="sow-hud__inbox-empty" id="sow-hud-inbox-empty" hidden>' +
      SOW_t("hud.no_pending_requests") +
      "</p>" +
      "  </div>" +
      "</aside>" +
      '<aside class="sow-hud__panel sow-hud__sheet sow-hud__fleet-control hidden" id="sow-hud-fleet-control" role="region" aria-labelledby="sow-hud-fleet-title">' +
      '  <div class="sow-hud__sheet-header sow-hud__fleet-header">' +
      '    <div class="sow-hud__sheet-title-group">' +
      '      <span class="sow-hud__sheet-title-badge" aria-hidden="true">' +
      unitIcon("warship", "sow-hud__fleet-control-icon") +
      "      </span>" +
      '      <h3 class="sow-hud__sheet-title" id="sow-hud-fleet-title">' +
      escapeHudText(SOW_t("hud.fleet_title")) +
      "      </h3>" +
      "    </div>" +
      '    ' +
      wikiInfoButton("ships") +
      '<button class="sow-hud__close-btn sow-hud__sheet-btn" type="button" data-fleet-order="clear" aria-label="' +
      escapeHudText(SOW_t("hud.fleet_clear_selection")) +
      '">' +
      hudIcon("close", "sow-hud__close-icon") +
      "</button>" +
      "  </div>" +
      '  <div class="sow-hud__sheet-body sow-hud__fleet-body">' +
      '    <div class="sow-hud__fleet-control-head">' +
      '      <strong class="sow-hud__fleet-control-count" data-fleet-count>×1</strong>' +
      '      <span class="sow-hud__fleet-control-mode" data-fleet-mode></span>' +
      "    </div>" +
      '    <div class="sow-hud__fleet-control-actions">' +
      '      <button type="button" class="sow-hud__fleet-order-btn" data-fleet-order="move">' +
      '        <span class="sow-hud__fleet-order-label">' + escapeHudText(SOW_t("hud.fleet_order_move")) + "</span>" +
      '        <kbd class="sow-hud__fleet-order-key">M</kbd>' +
      "      </button>" +
      '      <button type="button" class="sow-hud__fleet-order-btn" data-fleet-order="patrol">' +
      '        <span class="sow-hud__fleet-order-label">' + escapeHudText(SOW_t("hud.fleet_order_patrol")) + "</span>" +
      '        <kbd class="sow-hud__fleet-order-key">P</kbd>' +
      "      </button>" +
      "    </div>" +
      '    <div class="sow-hud__fleet-control-hint hidden" data-fleet-hint>' +
      escapeHudText(SOW_t("hud.fleet_order_move_hint")) +
      "    </div>" +
      "  </div>" +
      "</aside>" +
      '<aside class="sow-hud__dialog sow-hud__transfer hidden" id="sow-hud-transfer" role="dialog" aria-modal="false" aria-labelledby="sow-hud-transfer-title">' +
      '  <div class="sow-hud__sheet-header sow-hud__transfer-header">' +
      '    <div class="sow-hud__sheet-title-group">' +
      '      <span class="sow-hud__sheet-title-badge" aria-hidden="true">' +
      hudIcon("transfer", "sow-hud__sheet-title-icon") +
      "      </span>" +
      '      <h3 class="sow-hud__sheet-title" id="sow-hud-transfer-title">' +
      SOW_t("hud.resource_transfer") +
      "      </h3>" +
      "    </div>" +
      '<button class="sow-hud__close-btn sow-hud__sheet-btn" id="sow-hud-transfer-close" type="button" data-command="close_transfer" aria-label="' +
      SOW_t("hud.close_resource_transfer") +
      '">' +
      hudIcon("close", "sow-hud__close-icon") +
      "</button></div>" +
      '  <div class="sow-hud__dialog-body">' +
      '  <div class="sow-hud__dialog-participant" id="sow-hud-transfer-target"></div>' +
      '  <p class="sow-hud__transfer-stock">' +
      '<span class="sow-hud__transfer-stock-item">' +
      hudIcon("troops", "sow-hud__inline-icon") +
      '<b id="sow-hud-transfer-stock-troops">0</b><small>/ <span id="sow-hud-transfer-stock-max-troops">0</span></small></span>' +
      '<span class="sow-hud__transfer-stock-item"><img class="sow-hud__currency-icon sow-hud__currency-icon--gold" src="' +
      currencyAsset("gold") +
      '" alt=""><b id="sow-hud-transfer-stock-gold">0</b></span>' +
      "</p>" +
      '  <div class="sow-hud__transfer-fields">' +
      '    <div class="sow-hud__transfer-field">' +
      transferDirButton("troops") +
      "<label><span>" +
      hudIcon("troops", "sow-hud__inline-icon") +
      SOW_t("hud.troops") +
      '</span><input id="sow-hud-transfer-troops" type="number" inputmode="numeric" min="0" step="1" value="0"></label>' +
      transferPresetButtons("troops") +
      "</div>" +
      '    <div class="sow-hud__transfer-field">' +
      transferDirButton("gold") +
      '<label><span><img class="sow-hud__currency-icon sow-hud__currency-icon--gold" src="' +
      currencyAsset("gold") +
      '" alt="">' +
      SOW_t("hud.gold") +
      '</span><input id="sow-hud-transfer-gold" type="number" inputmode="numeric" min="0" step="1" value="0"></label>' +
      transferPresetButtons("gold") +
      "</div>" +
      "  </div>" +
      "  </div>" +
      '  <p class="sow-hud__transfer-hint" id="sow-hud-transfer-hint" aria-live="polite" hidden></p>' +
      '  <div class="sow-hud__transfer-actions">' +
      '<button class="sow-hud__transfer-cta sow-hud__transfer-send" id="sow-hud-transfer-send" type="button" data-command="send_resources">' +
      hudIcon("send", "sow-hud__cta-icon") +
      "<span>" +
      SOW_t("hud.send") +
      "</span></button>" +
      '<button class="sow-hud__transfer-cta sow-hud__transfer-request" id="sow-hud-transfer-request" type="button" data-command="request_resources">' +
      hudIcon("ring_request", "sow-hud__cta-icon") +
      "<span>" +
      SOW_t("hud.request") +
      "</span></button>" +
      '<button class="sow-hud__transfer-cta sow-hud__transfer-trade" id="sow-hud-transfer-trade" type="button" data-command="offer_trade">' +
      hudIcon("ring_send", "sow-hud__cta-icon") +
      "<span>" +
      SOW_t("hud.trade") +
      "</span></button>" +
      "</div>" +
      "</aside>" +
      '<div class="sow-hud__modal-backdrop sow-hud__betrayal-backdrop sow-layer hidden" id="sow-hud-betrayal-modal">' +
      '  <section class="sow-hud__dialog sow-hud__betrayal" role="dialog" aria-modal="true" aria-labelledby="sow-hud-betrayal-title" aria-describedby="sow-hud-betrayal-copy">' +
      '    <div class="sow-hud__sheet-header sow-hud__transfer-header">' +
      '      <div class="sow-hud__sheet-title-group">' +
      '        <span class="sow-hud__sheet-title-badge sow-hud__betrayal-mark" aria-hidden="true">' +
      statusIcon("traitor", "sow-hud__sheet-title-icon") +
      "        </span>" +
      '        <h3 class="sow-hud__sheet-title" id="sow-hud-betrayal-title">' +
      SOW_t("hud.break_alliance") +
      "        </h3>" +
      "      </div>" +
      '<button class="sow-hud__close-btn sow-hud__sheet-btn" id="sow-hud-betrayal-close" type="button" data-command="cancel_betrayal" aria-label="' +
      SOW_t("endgame.cancel") +
      '">' +
      hudIcon("close", "sow-hud__close-icon") +
      "</button></div>" +
      '    <div class="sow-hud__dialog-body"><div class="sow-hud__dialog-participant" id="sow-hud-betrayal-target"></div><p class="sow-hud__betrayal-copy" id="sow-hud-betrayal-copy">' +
      SOW_t("hud.break_alliance_body") +
      "</p></div>" +
      '    <div class="sow-hud__transfer-actions sow-hud__betrayal-actions"><button class="sow-hud__transfer-request" id="sow-hud-betrayal-cancel" type="button" data-command="cancel_betrayal">' +
      SOW_t("hud.keep_alliance") +
      '</button><button class="sow-hud__betrayal-confirm" id="sow-hud-betrayal-confirm" type="button" data-command="confirm_betrayal">' +
      statusIcon("traitor", "sow-hud__inline-icon") +
      '<span id="sow-hud-betrayal-confirm-label">' +
      SOW_t("hud.betray") +
      "</span>" +
      "</button></div>" +
      "  </section>" +
      "</div>" +
      '<div class="sow-hud__endgame-backdrop sow-layer hidden" id="sow-hud-surrender-modal">' +
      '  <section class="sow-hud__endgame-card sow-hud__exit-card" data-result="exit" role="dialog" aria-modal="true" aria-labelledby="sow-hud-surrender-banner" aria-describedby="sow-hud-surrender-note">' +
      '    <div class="sow-hud__endgame-hero">' +
      '      <div class="sow-hud__endgame-portrait-wrap">' +
      '        <img class="sow-hud__endgame-portrait" id="sow-hud-surrender-portrait" src="" alt="' +
      SOW_t("hud.leader_avatar") +
      '" />' +
      "      </div>" +
      '      <div class="sow-hud__endgame-hero-copy">' +
      '        <h2 class="sow-hud__endgame-banner" id="sow-hud-surrender-banner">' +
      hudIcon("surrender", "sow-hud__inline-icon") +
      ' <span id="sow-hud-surrender-title">' +
      SOW_t("endgame.leave") +
      "</span></h2>" +
      '        <div class="sow-hud__exit-place-wrap hidden" id="sow-hud-surrender-place-wrap" aria-live="polite" aria-atomic="true">' +
      '          <span class="sow-hud__exit-place-badge">' +
      '            <span class="sow-hud__exit-live-dot" aria-hidden="true"></span>' +
      '            <span id="sow-hud-surrender-place-label"></span>' +
      "          </span>" +
      '          <div class="sow-hud__exit-place-banner" id="sow-hud-surrender-place"></div>' +
      '          <p class="sow-hud__endgame-reason sow-hud__exit-place-note" id="sow-hud-surrender-note" hidden></p>' +
      "        </div>" +
      "      </div>" +
      "    </div>" +
      "    " +
      endgameStatsMarkup("surrender") +
      '    <div class="sow-hud__endgame-actions">' +
      '      <button class="sow-hud__endgame-secondary" type="button" data-command="close_surrender_modal" id="sow-hud-surrender-cancel">' +
      SOW_t("endgame.cancel") +
      "</button>" +
      '      <button class="sow-hud__endgame-primary" type="button" data-command="confirm_surrender">' +
      hudIcon("surrender", "sow-hud__inline-icon") +
      ' <span id="sow-hud-surrender-action-label">' +
      SOW_t("endgame.leave") +
      "</span></button>" +
      "    </div>" +
      "  </section>" +
      "</div>" +
      '<div class="sow-hud__endgame-backdrop sow-layer hidden" id="sow-hud-endgame-modal">' +
      '  <section class="sow-hud__endgame-card" role="dialog" aria-modal="true" aria-labelledby="sow-hud-endgame-banner" aria-describedby="sow-hud-endgame-reason">' +
      '    <div class="sow-hud__endgame-fx" aria-hidden="true">' +
      '      <span class="sow-hud__endgame-rays"></span>' +
      '      <span class="sow-hud__endgame-shockwave"></span>' +
      "    </div>" +
      '    <div class="sow-hud__endgame-crest" aria-hidden="true">' +
      '      <span class="sow-hud__endgame-ribbon is-left"></span>' +
      '      <svg class="sow-hud__endgame-emblem is-victory" viewBox="0 0 64 40" fill="none">' +
      '        <path d="M8 24C14 22 19 18 22 12C19 20 15 26 8 29Z" fill="currentColor" opacity="0.85"/>' +
      '        <path d="M56 24C50 22 45 18 42 12C45 20 49 26 56 29Z" fill="currentColor" opacity="0.85"/>' +
      '        <path d="M32 4L39 14L48 11L43 24H21L16 11L25 14Z" stroke="currentColor" stroke-width="2" fill="currentColor" fill-opacity="0.22"/>' +
      '        <polygon points="32,12 36,19 32,26 28,19" fill="currentColor"/>' +
      "      </svg>" +
      '      <svg class="sow-hud__endgame-emblem is-defeat" viewBox="0 0 64 40" fill="none">' +
      '        <path d="M10 15C16 18 21 22 23 28C18 24 14 20 10 18Z" fill="currentColor" opacity="0.75"/>' +
      '        <path d="M54 15C48 18 43 22 41 28C46 24 50 20 54 18Z" fill="currentColor" opacity="0.75"/>' +
      '        <path d="M22 8H42L40 23L32 33L24 23Z" stroke="currentColor" stroke-width="2" fill="currentColor" fill-opacity="0.18"/>' +
      '        <path d="M34 9L29 18L35 22L30 31" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>' +
      "      </svg>" +
      '      <span class="sow-hud__endgame-ribbon is-right"></span>' +
      "    </div>" +
      '    <div class="sow-hud__endgame-hero">' +
      '      <div class="sow-hud__endgame-portrait-wrap">' +
      '        <img class="sow-hud__endgame-portrait" id="sow-hud-endgame-portrait" src="" alt="' +
      SOW_t("hud.leader_avatar") +
      '" />' +
      "      </div>" +
      '      <div class="sow-hud__endgame-hero-copy">' +
      '        <h2 class="sow-hud__endgame-banner" id="sow-hud-endgame-banner">' +
      SOW_t("hud.defeat") +
      "</h2>" +
      '<p class="sow-hud__endgame-reason" id="sow-hud-endgame-reason" hidden></p>' +
      "      </div>" +
      "    </div>" +
      "    " +
      endgameStatsMarkup("endgame") +
      '    <button class="sow-hud__endgame-analytics-toggle" type="button" id="sow-hud-match-analytics-toggle" aria-expanded="false" aria-controls="sow-hud-match-analytics-panel" hidden>' +
      SOW_t("endgame.match_analytics") +
      "</button>" +
      '    <section class="sow-hud__endgame-analytics" id="sow-hud-match-analytics-panel" aria-label="' +
      esc(SOW_t("endgame.match_analytics")) +
      '" hidden><header><h2>' +
      esc(SOW_t("endgame.match_analytics")) +
      '</h2><div><button type="button" data-match-analytics-export="json">JSON</button><button type="button" data-match-analytics-export="csv">CSV</button></div></header><div id="sow-hud-match-analytics-content"></div></section>' +
      '    <div class="sow-hud__endgame-actions">' +
      '      <button class="sow-hud__endgame-secondary hidden" type="button" data-command="continue_observing" id="sow-hud-endgame-observe">' +
      hudIcon("eye", "sow-hud__inline-icon") +
      " " +
      SOW_t("hud.continue_observing") +
      "</button>" +
      '      <button class="sow-hud__endgame-secondary hidden" type="button" data-jest-share-result id="sow-hud-endgame-share">' +
      SOW_t("hud.share") +
      "</button>" +
      '      <button class="sow-hud__endgame-primary" type="button" data-command="confirm_endgame_leave">' +
      hudIcon("home", "sow-hud__inline-icon") +
      " " +
      SOW_t("hud.back_to_menu") +
      "</button>" +
      "    </div>" +
      "  </section>" +
      "</div>" +
      '<div class="sow-hud__map-menu hidden" id="sow-hud-map-menu" role="menu" aria-label="' +
      SOW_t("hud.map_actions") +
      '"></div>' +
      '<div class="sow-hud__placement-overlay hidden" id="sow-hud-placement-overlay">' +
      '  <button type="button" class="sow-hud__placement-arrow-btn is-up" data-placement-nudge="up" aria-label="Nudge up">▲</button>' +
      '  <button type="button" class="sow-hud__placement-arrow-btn is-right" data-placement-nudge="right" aria-label="Nudge right">▶</button>' +
      '  <button type="button" class="sow-hud__placement-arrow-btn is-down" data-placement-nudge="down" aria-label="Nudge down">▼</button>' +
      '  <button type="button" class="sow-hud__placement-arrow-btn is-left" data-placement-nudge="left" aria-label="Nudge left">◀</button>' +
      '  <div class="sow-hud__placement-panel" id="sow-hud-placement-panel" role="region" aria-label="' +
      SOW_t("hud.build_placement") +
      '"></div>' +
      "</div>" +
      '<div class="sow-hud__world-celebrations-overlay" id="sow-hud-world-celebrations-overlay" aria-hidden="true"></div>';

    if (hudDevLayer) {
      hudDevLayer.appendChild(
        requiredHudQuery(hudRoot, "#sow-hud-dev-sidebar"),
      );
    }

    hudRefs = createHudRefs();

    hudRefs.transferTarget!.appendChild(hudRefs.transferIdentity.element);
    hudRefs.betrayalTarget!.appendChild(hudRefs.betrayalIdentity.element);

    hudRefs.notifications.className = "sow-hud__notifications";
    hudRefs.notifications.setAttribute("aria-live", "polite");
    hudRoot!.appendChild(hudRefs.notifications);
    hudRefs.requestToasts.id = "sow-hud-request-toasts";
    hudRefs.requestToasts.className = "sow-hud__request-toasts";
    hudRefs.requestToasts.setAttribute("role", "region");
    hudRefs.requestToasts.setAttribute("aria-live", "polite");
    hudRefs.requestToasts.setAttribute("aria-label", SOW_t("hud.inbox"));
    hudRefs.requestToasts.hidden = true;
    hudRefs.requestToastStack.className = "sow-hud__request-toast-stack";
    hudRefs.requestToastMore.type = "button";
    hudRefs.requestToastMore.className = "sow-hud__request-toast-more";
    hudRefs.requestToastMore.dataset.command = "open_inbox_from_toast";
    hudRefs.requestToastMore.hidden = true;
    hudRefs.requestToasts.append(
      hudRefs.requestToastStack,
      hudRefs.requestToastMore,
    );
    hudRoot!.appendChild(hudRefs.requestToasts);
    hudRefs.mapFeedback.className = "sow-hud__map-feedback";
    hudRefs.mapFeedback.setAttribute("aria-live", "polite");
    hudRefs.mapFeedback.hidden = true;
    hudRoot!.appendChild(hudRefs.mapFeedback);
    notificationCards = [];
    notificationCardsByKey.clear();
    leavingNotificationCards.forEach(function (entry) {
      if (entry.timer !== null) window.clearTimeout(entry.timer);
    });
    leavingNotificationCards.clear();
    mapFeedbackCard = createNotificationCard(hudRefs.mapFeedback, true);
    observeNotificationLayout();

    if (hudRefs.slider)
      hudRefs.slider.style.setProperty(
        "--sow-crossed-swords",
        'url("' + asset(HUD_ICONS.troops) + '")',
      );
    if (hudRefs.slider) {
      const allocationRail = hudRefs.leftRail;
      const refreshAllocationDetail = function () {
        const currentHud = hudState?.hud;
        const ratio = Number(hudRefs!.slider.value) / 100;
        updateArmyAllocation(currentHud?.troops, ratio, true);
      };
      hudRefs.slider.addEventListener("pointerdown", function () {
        if (allocationRail) allocationRail.classList.add("is-adjusting");
        refreshAllocationDetail();
      });
      hudRefs.slider.addEventListener("pointerup", function () {
        if (allocationRail) allocationRail.classList.remove("is-adjusting");
      });
      hudRefs.slider.addEventListener("pointercancel", function () {
        if (allocationRail) allocationRail.classList.remove("is-adjusting");
      });
      hudRefs.slider.addEventListener("keydown", function () {
        if (allocationRail) allocationRail.classList.add("is-adjusting");
      });
      hudRefs.slider.addEventListener("keyup", function () {
        if (allocationRail) allocationRail.classList.remove("is-adjusting");
      });
      hudRefs.slider.addEventListener("blur", function () {
        if (allocationRail) allocationRail.classList.remove("is-adjusting");
      });
      hudRefs.slider.addEventListener("input", function (e) {
        const input = e.currentTarget;
        if (!(input instanceof HTMLInputElement)) return;
        const val = parseFloat(input.value);
        const ratio = val / 100.0;
        const bucket = Math.round(val);
        if (input.dataset.lastTickBucket !== String(bucket)) {
          input.dataset.lastTickBucket = String(bucket);
          playUiCue(AudioCue.UiSliderTick, 0, ratio);
        }
        const currentHud = hudState?.hud;
        updateArmyAllocation(currentHud?.troops, ratio);
        send("set_attack_ratio", { ratio: ratio });
      });
      if (allocationRail) {
        allocationRail.addEventListener("pointerenter", function (event) {
          if (event.pointerType !== "touch") refreshAllocationDetail();
        });
        allocationRail.addEventListener("focusin", function () {
          if (!allocationHoverNone || !allocationHoverNone.matches)
            refreshAllocationDetail();
        });
      }
    }
    hudDevLayer!.addEventListener("input", function (event) {
      const target = event.target;
      if (!(target instanceof Element)) return;
      const previewInput =
        target.closest<HTMLInputElement>("[data-dev-preview]");
      if (previewInput) {
        if (!(previewInput instanceof HTMLInputElement)) return;
        const field = previewInput.dataset.devPreview;
        if (!field || field === "target") return;
        const value =
          previewInput.type === "checkbox"
            ? previewInput.checked
            : Number(previewInput.value);
        if (typeof value === "number" && !Number.isFinite(value)) return;
        if (field === "phase") {
          hudDevLayer!
            .querySelectorAll<HTMLInputElement>('[data-dev-preview="phase"]')
            .forEach(function (sibling) {
              if (sibling !== previewInput) sibling.value = previewInput.value;
            });
        }
        const previewUpdate: HudCommandPayload = {};
        previewUpdate[field] = value;
        send("set_dev_vfx_preview", previewUpdate);
        return;
      }
      if (target.matches("[data-dev-search]")) {
        renderDevControls(
          (hudState && hudState.hud && hudState.hud.dev_tools) || {},
        );
        return;
      }
      if (
        target.matches("[data-dev-picker]") &&
        target instanceof HTMLInputElement
      ) {
        sendDevControl(target);
        return;
      }
      const input = target.closest("[data-dev]");
      if (!(input instanceof HTMLInputElement)) return;
      sendDevControl(input);
    });
    hudDevLayer!.addEventListener("change", function (event) {
      const target = event.target;
      if (!(target instanceof Element)) return;
      if (target.matches("[data-dev-category-select]")) {
        const select = target as HTMLSelectElement;
        devTab = select.value;
        try {
          window.localStorage.setItem("sow_dev_tab", devTab);
        } catch {
          /* storage unavailable */
        }
        const devSearch =
          hudRefs!.devSidebar!.querySelector<HTMLInputElement>(
            "[data-dev-search]",
          );
        if (devSearch) devSearch.value = "";
        renderDevControls(
          (hudState && hudState.hud && hudState.hud.dev_tools) || {},
        );
        const devBody =
          hudRefs!.devSidebar.querySelector<HTMLElement>(".sow-hud__dev-body");
        if (devBody) devBody.scrollTop = 0;
      }
    });
    hudDevLayer!.addEventListener("pointerdown", function (event) {
      const target = event.target;
      if (!(target instanceof Element)) return;
      const button = target.closest('[data-command="dev_step"]');
      if (!(button instanceof HTMLButtonElement)) return;
      event.preventDefault();
      devStepOnce(button);
      let delay = 380;
      const repeat = function () {
        devStepTimer = window.setTimeout(function () {
          devStepOnce(button);
          delay = 70;
          repeat();
        }, delay);
      };
      repeat();
    });

    const handleDevWheel = function (event: WheelEvent) {
      const target = event.target;
      if (!(target instanceof Element)) return;
      const sidebar = target.closest<HTMLElement>("#sow-hud-dev-sidebar");
      if (!sidebar) return;
      event.stopPropagation();
      const body = sidebar.querySelector<HTMLElement>(".sow-hud__dev-body");
      if (!body) return;
      // Let native scrollable overflow handle wheels inside .sow-hud__dev-body without lag;
      // prevent wheel bubbling to the map canvas and forward wheels on the header/bars.
      if (target.closest(".sow-hud__dev-body") && body.scrollHeight > body.clientHeight) {
        return;
      }
      const deltaY =
        event.deltaMode === 1
          ? event.deltaY * 24
          : event.deltaMode === 2
            ? event.deltaY * body.clientHeight
            : event.deltaY;
      body.scrollTop += deltaY;
      if (event.cancelable) event.preventDefault();
    };

    if (hudDevLayer) {
      hudDevLayer.addEventListener("wheel", handleDevWheel, { passive: false });
    }

    ["pointerup", "pointercancel"].forEach(function (type) {
      window.addEventListener(
        type,
        function (event) {
          window.clearTimeout(devStepTimer);
          if (
            event instanceof PointerEvent &&
            activeHudAudioSliderPointerId === event.pointerId
          ) {
            activeHudAudioSlider = null;
            activeHudAudioSliderPointerId = null;
          }
        },
        { passive: true },
      );
    });

    hudRoot.addEventListener(
      "wheel",
      function (event: WheelEvent) {
        const target = event.target;
        if (!(target instanceof Element)) return;
        if (target.closest("#sow-hud-dev-sidebar")) {
          handleDevWheel(event);
          return;
        }
        const sheet = target.closest<HTMLElement>(".sow-hud__sheet");
        if (sheet) {
          event.stopPropagation();
          const body = sheet.querySelector<HTMLElement>(".sow-hud__sheet-body");
          if (body) {
            const deltaY =
              event.deltaMode === 1
                ? event.deltaY * 24
                : event.deltaMode === 2
                  ? event.deltaY * body.clientHeight
                  : event.deltaY;
            body.scrollTop += deltaY;
            event.preventDefault();
          }
        }
      },
      { passive: false },
    );
    const syncHudSliderVisual = (
      input: HTMLInputElement,
      valueSelector: string,
    ) => {
      const pct = Math.round(
        Math.max(0, Math.min(1, Number(input.value))) * 100,
      );
      input.style.setProperty("--sow-slider-fill", pct + "%");
      input.style.setProperty("--sow-music-fill", pct + "%");
      const valEl =
        hudRefs?.settings?.querySelector<HTMLElement>(valueSelector);
      if (valEl) {
        valEl.textContent = pct + "%";
      }
    };
    hudRoot.addEventListener(
      "pointerdown",
      function (event: PointerEvent) {
        const target = event.target;
        if (!(target instanceof Element)) return;
        const input = target.closest<HTMLInputElement>(
          '[data-hud-setting="music_volume"], [data-hud-setting="sfx_volume"]',
        );
        if (!input) return;
        activeHudAudioSlider = input;
        activeHudAudioSliderPointerId = event.pointerId;
      },
      true,
    );
    hudRoot.addEventListener("input", function (event) {
      const target = event.target;
      if (!(target instanceof Element)) return;
      const transferInput = target.closest<HTMLInputElement>(
        "#sow-hud-transfer-troops, #sow-hud-transfer-gold",
      );
      if (transferInput) {
        transferFollowsMax[
          transferInput.id === "sow-hud-transfer-troops" ? "troops" : "gold"
        ] = false;
        return;
      }
      const searchInput =
        target.closest<HTMLInputElement>("#sow-hud-lb-search");
      if (searchInput) {
        leaderboardFilterQuery = searchInput.value.trim().toLowerCase();
        resetLeaderboardView();
        return;
      }
      const input = target.closest<HTMLInputElement>(
        '[data-hud-setting="music_volume"], [data-hud-setting="sfx_volume"]',
      );
      if (input) {
        syncHudSliderVisual(
          input,
          input.dataset.hudSetting === "sfx_volume"
            ? "#sow-hud-sfx-value"
            : "#sow-hud-music-value",
        );
      }
    });
    hudRoot.addEventListener("search", function (event) {
      const target = event.target;
      if (!(target instanceof Element)) return;
      const searchInput =
        target.closest<HTMLInputElement>("#sow-hud-lb-search");
      if (searchInput) {
        leaderboardFilterQuery = searchInput.value.trim().toLowerCase();
        resetLeaderboardView();
      }
    });
    // Only a window of rows exists, so scrolling (captured, it does not bubble) asks for the next.
    hudRoot.addEventListener(
      "scroll",
      function (event) {
        if (event.target === hudRefs?.rows) scheduleLeaderboardFrame();
      },
      { capture: true, passive: true },
    );
    hudRoot.addEventListener("change", function (event) {
      const target = event.target;
      if (!(target instanceof Element)) return;
      const lbTeamInput = target.closest<HTMLInputElement>(
        "input[name='lb_team']",
      );
      if (lbTeamInput) {
        leaderboardTeamFilter =
          lbTeamInput.value || "all";
        const dropdown = lbTeamInput.closest<HTMLElement>(
          ".sow-control-dropdown",
        );
        if (dropdown)
          dropdown.classList.toggle(
            "is-filtered",
            leaderboardTeamFilter !== "all",
          );
        resetLeaderboardView();
        return;
      }
      const lbTypeInput = target.closest<HTMLInputElement>(
        "input[name='lb_type']",
      );
      if (lbTypeInput) {
        leaderboardTypeFilter =
          (lbTypeInput.value as "all" | "humans" | "bots") || "all";
        const dropdown = lbTypeInput.closest<HTMLElement>(
          ".sow-control-dropdown",
        );
        if (dropdown)
          dropdown.classList.toggle(
            "is-filtered",
            leaderboardTypeFilter !== "all",
          );
        resetLeaderboardView();
        return;
      }
      const lbSortInput = target.closest<HTMLInputElement>(
        "input[name='lb_sort']",
      );
      if (lbSortInput) {
        leaderboardSortMode =
          (lbSortInput.value as LeaderboardSortMode) || "rank";
        const dropdown = lbSortInput.closest<HTMLElement>(
          ".sow-control-dropdown",
        );
        if (dropdown)
          dropdown.classList.toggle(
            "is-filtered",
            leaderboardSortMode !== "rank",
          );
        resetLeaderboardView();
        return;
      }
      const localeInput = target.closest<HTMLInputElement>(
        "[data-setting='locale']",
      );
      if (localeInput) {
        if (typeof window.SOW_setLocale === "function")
          void window.SOW_setLocale(localeInput.value);
        return;
      }
      if (target instanceof HTMLInputElement && target.dataset.setting === "graphics_quality") {
        syncGpuPerfTierFromGraphicsQuality(target.value);
        send("set_graphics_quality", { value: target.value });
        return;
      }
      if (target instanceof HTMLInputElement && target.dataset.setting === "auto_place_districts") {
        MenuSfx.toggleSwitch(target.checked);
        send("set_auto_place_districts", { value: target.checked });
        return;
      }
      const input = target.closest("[data-hud-setting]");
      if (!(input instanceof HTMLInputElement)) return;
      const setting = input.dataset.hudSetting;
      if (setting === "mute_all") {
        if (!input.checked) MenuSfx.toggleSwitch(false);
        syncAudioSettings({ mute_all: !input.checked });
        if (input.checked) MenuSfx.toggleSwitch(true);
        send("set_mute", { value: !input.checked });
      }
      if (setting === "music_volume") {
        const val = Number(input.value);
        syncAudioSettings({ music_volume: val });
        syncHudSliderVisual(input, "#sow-hud-music-value");
        send("set_music_volume", { value: val });
      }
      if (setting === "sfx_volume") {
        const val = Number(input.value);
        syncAudioSettings({ sfx_volume: val });
        syncHudSliderVisual(input, "#sow-hud-sfx-value");
        const bucket = Math.round(val * 20);
        if (input.dataset.lastTickBucket !== String(bucket)) {
          input.dataset.lastTickBucket = String(bucket);
          playUiCue(AudioCue.UiSliderTick, 0, val);
        }
        send("set_sfx_volume", { value: val });
      }
      if (setting === "reduced_motion") {
        MenuSfx.toggleSwitch(input.checked);
        send("set_reduced_motion", { value: input.checked });
      }
      if (setting === "free_zoom_out") {
        MenuSfx.toggleSwitch(input.checked);
        send("set_free_zoom_out", { value: input.checked });
      }
      if (setting === "haptics") {
        syncAudioSettings({ haptics: input.checked });
        MenuSfx.toggleSwitch(input.checked);
        send("set_haptics", { value: input.checked });
      }
      if (setting === "show_match_clock") {
        MenuSfx.toggleSwitch(input.checked);
        send("set_show_match_clock", { value: input.checked });
      }
      if (setting === "show_fps_ping") {
        MenuSfx.toggleSwitch(input.checked);
        send("set_show_fps_ping", { value: input.checked });
      }
      if (setting === "show_dev_tools") {
        MenuSfx.toggleSwitch(input.checked);
        if (!input.checked) {
          devSidebarOpen = false;
        }
        send("set_show_dev_tools", { value: input.checked });
      }
    });
    hudInitialized = true;
  }

  const mapActionLabels: Record<
    string,
    { icon?: string; key: string }
  > = {
    emote: { icon: "ring_emote", key: "hud.map_action_emote" },
    spawn: { icon: "ring_spawn", key: "hud.map_action_deploy" },
    attack: { icon: "ring_attack", key: "hud.map_action_attack" },
    betray: { icon: "traitor", key: "hud.betray" },
    fleet: { icon: "ring_fleet", key: "hud.map_action_fleet" },
    airdrop: { icon: "ring_spawn", key: "hud.map_action_airdrop" },
    send: { icon: "ring_send", key: "hud.map_action_send" },
    request: { icon: "ring_request", key: "hud.map_action_request" },
    request_allies: { icon: "ring_request", key: "hud.map_action_request_allies" },
    alliance: { icon: "ring_alliance", key: "hud.map_action_alliance" },
    build_city: { key: "hud.map_action_city" },
    build_farm: { key: "hud.map_action_farm" },
    build_factory: { key: "hud.map_action_factory" },
    build_trading_post: { key: "hud.map_action_trading_post" },
    build_port: { key: "hud.map_action_port" },
    build_tower: { key: "hud.map_action_tower" },
    build_military_camp: { key: "hud.map_action_military_camp" },
    build_sam: { key: "hud.map_action_sam" },
    build_missile_silo: { key: "hud.map_action_missilesilo" },
    upgrade_structure: { icon: "ring_upgrade", key: "hud.map_action_upgrade" },
    nuke: { icon: "ring_nuke", key: "hud.map_action_nuke" },
  };

  const allianceActionLabels: Record<
    string,
    { state: string; key: string; icon: string; disabled: boolean }
  > = {
    request: {
      state: "request",
      key: "hud.map_action_request_alliance",
      icon: "request",
      disabled: false,
    },
    accept: {
      state: "accept",
      key: "hud.map_action_accept_alliance",
      icon: "ring_alliance",
      disabled: false,
    },
    pending: {
      state: "pending",
      key: "hud.map_action_alliance_pending",
      icon: "ring_pending",
      disabled: true,
    },
    cooldown: {
      state: "cooldown",
      key: "hud.transfer_request_cooldown",
      icon: "ring_pending",
      disabled: true,
    },
    active: {
      state: "active",
      key: "hud.map_action_alliance_active",
      icon: "ring_alliance",
      disabled: true,
    },
    renew: {
      state: "renew",
      key: "hud.map_action_renew_alliance",
      icon: "ring_alliance",
      disabled: false,
    },
  };

  function mapLabel(action: string): string {
    const label = mapActionLabels[action];
    return label ? SOW_t(label.key) : action;
  }

  function updateArmyAllocation(
    totalTroops: number | undefined,
    ratio: number,
    forceDetails = false,
  ): void {
    if (!hudRefs) return;
    const troopCount = Math.max(0, Number(totalTroops) || 0);
    const total = Math.floor(troopCount);
    let share = Number(ratio);
    if (!Number.isFinite(share)) share = 0.5;
    share = Math.max(0, Math.min(1, share));
    const percent = Math.round(share * 100);
    if (hudRefs.armyRatio && hudRefs.armyRatio.textContent !== percent + "%")
      hudRefs.armyRatio.textContent = percent + "%";
    const fill = ((Math.max(1, percent) - 1) / 99) * 100 + "%";
    if (
      hudRefs.slider &&
      hudRefs.slider.style.getPropertyValue("--sow-ratio") !== fill
    )
      hudRefs.slider.style.setProperty("--sow-ratio", fill);
    const allocationRail = hudRefs.leftRail;
    const detailsVisible =
      forceDetails ||
      (allocationRail &&
        (allocationRail.classList.contains("is-adjusting") ||
          (!(allocationHoverNone && allocationHoverNone.matches) &&
            (allocationRail.matches(":hover") ||
              allocationRail.contains(document.activeElement)))));
    if (!detailsVisible) return;
    const allocationKey =
      total + ":" + share + ":" + String(window.SOW_LOCALE || "en");
    if (allocationKey === lastAllocationKey) return;
    lastAllocationKey = allocationKey;
    const sent = Math.min(total, Math.floor(troopCount * share));
    const kept = total - sent;
    const text = SOW_t("hud.attack_allocation", {
      send: sent.toLocaleString(),
      keep: kept.toLocaleString(),
      ratio: Math.round(share * 100),
    });
    if (hudRefs.armyAllocation && hudRefs.armyAllocation.textContent !== text) {
      hudRefs.armyAllocation.textContent = text;
    }
    if (
      hudRefs.slider &&
      hudRefs.slider.getAttribute("aria-valuetext") !== text
    ) {
      hudRefs.slider.setAttribute("aria-valuetext", text);
    }
  }

  function mapActionReason(
    item: HudActionReasonItem,
    availableGold: number | undefined,
  ): string {
    if (item.reason_key) {
      let reason = SOW_t(
        item.reason_key,
        item.reason_troops == null
          ? {}
          : { troops: Math.ceil(Number(item.reason_troops)).toLocaleString() },
      );
      if (item.reason_level != null || item.reason_seconds != null) {
        if (item.reason_key !== "lobbies.locked")
          reason = SOW_t("lobbies.locked") + " · " + reason;
        if (item.reason_level != null)
          reason += " " + Math.floor(Number(item.reason_level));
        if (item.reason_seconds != null)
          reason +=
            " · " + Math.max(1, Math.ceil(Number(item.reason_seconds))) + "s";
      }
      return reason;
    }
    if (!item.disabled || item.cost == null) return "";
    return SOW_t("hud.not_enough_gold", {
      cost: formatHudMetric(Math.ceil(item.cost)),
      available: formatHudMetric(Math.floor(Number(availableGold) || 0)),
    });
  }

  function formatAllianceCountdown(value: number): string {
    const seconds = Math.max(0, Math.ceil(value));
    const minutesText = String(Math.floor(seconds / 60)).padStart(2, "0");
    const secondsText = String(seconds % 60).padStart(2, "0");
    return minutesText + ":" + secondsText;
  }

  function campaignUnlocks(
    hud: MenuHudPayload | null | undefined,
  ): { buildings: Record<string, number>; actions: string[] } | null {
    return hud && hud.tutorial && hud.tutorial.active
      ? hud.tutorial.effective_unlocks || EMPTY_CAMPAIGN_UNLOCKS
      : null;
  }
  function campaignAllowsBuilding(
    unlocks: { buildings: Record<string, number>; actions: string[] } | null,
    kind: string,
    level: number,
  ): boolean {
    return (
      unlocks === null ||
      window.SOWCampaign.campaignAllowsBuilding(unlocks, kind, level)
    );
  }

  function mapItems(mapMenu: HudMapMenu): HudMapMenuItem[] {
    const actions = Array.isArray(mapMenu.actions) ? mapMenu.actions : [];
    const supplied = Array.isArray(mapMenu.items) ? mapMenu.items : [];
    return actions.map(function (action) {
      const item = supplied.find(function (candidate) {
        return candidate && candidate.action === action;
      });
      return {
        action: action,
        cost:
          item && item.cost != null && Number.isFinite(Number(item.cost))
            ? Number(item.cost)
            : null,
        level:
          item && item.level != null && Number.isFinite(Number(item.level))
            ? Number(item.level)
            : null,
        disabled: Boolean(item && item.disabled),
        reason_key: (item && item.reason_key) || null,
        reason_level:
          item &&
          item.reason_level != null &&
          Number.isFinite(Number(item.reason_level))
            ? Number(item.reason_level)
            : null,
        reason_seconds:
          item &&
          item.reason_seconds != null &&
          Number.isFinite(Number(item.reason_seconds))
            ? Number(item.reason_seconds)
            : null,
        reason_troops:
          item &&
          item.reason_troops != null &&
          Number.isFinite(Number(item.reason_troops))
            ? Number(item.reason_troops)
            : null,
      };
    });
  }

  function patchBuildingProductionButtons(
    menu: HTMLElement,
    production: HudBuildingProduction,
    busy: boolean,
    availableGold: number | undefined,
  ): void {
    const warshipBtn = menu.querySelector<HTMLButtonElement>(
      '[data-production-kind="Warship"]',
    );
    if (warshipBtn && production.warship) {
      const warship = production.warship;
      const costText = formatHudMetric(Math.max(0, Math.ceil(Number(warship.cost) || 0)));
      const timeText = Math.max(1, Math.ceil(Number(warship.seconds) || 0)) + "s";
      const cost = warshipBtn.querySelector<HTMLElement>("[data-production-cost]");
      const time = warshipBtn.querySelector<HTMLElement>("[data-production-time]");
      if (cost && cost.textContent !== costText) cost.textContent = costText;
      if (time && time.textContent !== timeText) time.textContent = timeText;
      const queueLen = Math.max(0, Math.floor(Number(warship.queue_len) || 0));
      const queueFull = Boolean(warship.queue_full);
      const badgeEl = warshipBtn.querySelector<HTMLElement>("[data-warship-badge]");
      if (badgeEl) {
        const badgeText = queueLen > 0 ? "×" + queueLen : "";
        if (badgeEl.textContent !== badgeText) badgeEl.textContent = badgeText;
        badgeEl.classList.toggle("hidden", queueLen === 0);
      }
      const enabled = Boolean(warship.enabled);
      const warshipAffordable = warship.affordable !== false;
      warshipBtn.disabled = false;
      warshipBtn.classList.toggle("is-locked", !enabled);
      warshipBtn.classList.toggle("is-unaffordable", !warshipAffordable);
      warshipBtn.classList.toggle("is-queued", queueLen > 0);
      warshipBtn.setAttribute("aria-disabled", String(!enabled));
      const reason = !warship.campaign_unlocked
        ? SOW_t("hud.campaign_unlock_required")
        : queueFull
          ? SOW_t("hud.warship_queue_full")
          : !warship.capacity_ok
            ? SOW_t("hud.fleet_capacity_full")
            : !warship.affordable
              ? mapActionReason({ disabled: true, cost: warship.cost }, availableGold) || ""
              : "";
      const title = SOW_t("hud.map_action_build_warship");
      const tip = reason || costText + "g · " + timeText;
      const label = title + " · " + tip;
      if (warshipBtn.getAttribute("aria-label") !== label) warshipBtn.setAttribute("aria-label", label);
      if (warshipBtn.dataset.sowTooltipKey !== tip) {
        warshipBtn.dataset.sowTooltipKey = tip;
        SOWTooltip.set(warshipBtn, {
          title,
          text: tip,
          tone: reason ? "danger" : "gold",
          actions: wikiTooltipActions("ships#warships"),
        });
      }

      const maxBtn = menu.querySelector<HTMLButtonElement>('[data-production-max="Warship"]');
      if (maxBtn) {
        const maxCount = Math.max(0, Math.floor(Number(warship.max_count) || 0));
        const maxCost = Math.max(0, Math.ceil(Number(warship.max_cost) || 0));
        const maxEnabled = maxCount > 0;
        const maxLabelEl = maxBtn.querySelector<HTMLElement>("[data-production-max-count]");
        const maxCountText = maxEnabled ? "×" + maxCount : "";
        if (maxLabelEl && maxLabelEl.textContent !== maxCountText) maxLabelEl.textContent = maxCountText;
        const maxCostEl = maxBtn.querySelector<HTMLElement>("[data-production-max-cost]");
        const maxCostText = maxEnabled ? formatHudMetric(maxCost) : "-";
        if (maxCostEl && maxCostEl.textContent !== maxCostText) maxCostEl.textContent = maxCostText;
        maxBtn.classList.toggle("is-locked", !maxEnabled);
        maxBtn.classList.toggle("is-unaffordable", !maxEnabled && warship.affordable === false);
        maxBtn.setAttribute("aria-disabled", String(!maxEnabled));
      }

      const queueItems = Array.isArray(warship.queue) ? warship.queue : [];
      menu.querySelectorAll<HTMLButtonElement>("[data-cancel-warship-index]").forEach(function (slotBtn) {
        const idx = Number(slotBtn.dataset.cancelWarshipIndex);
        const item = queueItems[idx];
        const filled = Boolean(item);
        slotBtn.classList.toggle("is-filled", filled);
        slotBtn.classList.toggle("is-active", idx === 0 && filled);
        slotBtn.disabled = !filled;
        const bar = slotBtn.querySelector<HTMLElement>("[data-queue-progress]");
        if (bar) {
          const pct = idx === 0 && item ? Math.max(0, Math.min(100, (Number(item.progress) || 0) * 100)) : 0;
          bar.style.width = pct.toFixed(1) + "%";
        }
        const remEl = slotBtn.querySelector<HTMLElement>("[data-queue-time]");
        if (remEl) {
          const remText = idx === 0 && item ? Math.max(1, Math.ceil(Number(item.remaining_seconds) || 0)) + "s" : "";
          if (remEl.textContent !== remText) remEl.textContent = remText;
        }
        if (item) {
          const refundText = SOW_t("hud.warship_cancel_refund", {
            gold: formatHudMetric(Math.max(0, Math.round(Number(item.paid_gold) || 0))),
          });
          if (slotBtn.dataset.sowTooltipKey !== refundText) {
            slotBtn.dataset.sowTooltipKey = refundText;
            SOWTooltip.set(slotBtn, { title: SOW_t("hud.fleet_warship_label"), text: refundText });
          }
        } else if (slotBtn.dataset.sowTooltipKey) {
          delete slotBtn.dataset.sowTooltipKey;
          SOWTooltip.clear(slotBtn);
        }
      });
    }

    const nukeBtn = menu.querySelector<HTMLButtonElement>(
      '[data-production-kind="Nuke"], [data-command="select_nuke"]',
    );
    if (nukeBtn && production.nuke) {
      const nuke = production.nuke;
      const title = SOW_t("hud.map_action_nuke");
      if (nuke.can_launch) {
        nukeBtn.disabled = false;
        nukeBtn.classList.remove("is-locked", "is-unaffordable");
        nukeBtn.classList.add("is-ready");
        nukeBtn.classList.toggle("active", Boolean(nuke.selected));
        nukeBtn.setAttribute("aria-disabled", "false");
        nukeBtn.setAttribute("aria-pressed", String(Boolean(nuke.selected)));
        const readyText = SOW_t("hud.ready");
        const status = nukeBtn.querySelector<HTMLElement>("[data-production-status]");
        if (status && status.textContent !== readyText) status.textContent = readyText;
        const label = title + " · " + readyText;
        if (nukeBtn.getAttribute("aria-label") !== label) nukeBtn.setAttribute("aria-label", label);
        if (nukeBtn.dataset.sowTooltipKey !== readyText) {
          nukeBtn.dataset.sowTooltipKey = readyText;
          SOWTooltip.set(nukeBtn, {
            title,
            text: readyText,
            tone: "gold",
            actions: wikiTooltipActions("bombs"),
          });
        }
      } else {
        const costText = formatHudMetric(Math.max(0, Math.ceil(Number(nuke.cost) || 0)));
        const timeText = Math.max(1, Math.ceil(Number(nuke.seconds) || 0)) + "s";
        const cost = nukeBtn.querySelector<HTMLElement>("[data-production-cost]");
        const time = nukeBtn.querySelector<HTMLElement>("[data-production-time]");
        if (cost && cost.textContent !== costText) cost.textContent = costText;
        if (time && time.textContent !== timeText) time.textContent = timeText;
        const enabled = Boolean(nuke.can_build) && !busy;
        const nukeAffordable = nuke.affordable !== false;
        nukeBtn.disabled = false;
        nukeBtn.classList.remove("is-ready", "active");
        nukeBtn.classList.toggle("is-locked", !enabled);
        nukeBtn.classList.toggle("is-unaffordable", !nukeAffordable);
        nukeBtn.setAttribute("aria-disabled", String(!enabled));
        const reason = !nuke.campaign_unlocked
          ? SOW_t("hud.campaign_unlock_required")
          : busy
            ? SOW_t("hud.building_in_progress")
            : !nuke.affordable
              ? mapActionReason({ disabled: true, cost: nuke.cost }, availableGold) || ""
              : "";
        const tip = reason || costText + "g · " + timeText;
        const label = title + " · " + tip;
        if (nukeBtn.getAttribute("aria-label") !== label) nukeBtn.setAttribute("aria-label", label);
        if (nukeBtn.dataset.sowTooltipKey !== tip) {
          nukeBtn.dataset.sowTooltipKey = tip;
          SOWTooltip.set(nukeBtn, {
            title,
            text: tip,
            tone: reason ? "danger" : "gold",
            actions: wikiTooltipActions("bombs"),
          });
        }
      }
    }
  }

  function resolveBuildingStatName(
    chip: HudBuildingChip,
    copy: ReturnType<typeof buildingPageText>,
  ): string {
    if (!chip.stat_key) return "";
    if (chip.stat_key === "cart_stop_bonus") return copy.codex.cartStopBonus;
    return copy.stats[chip.stat_key] || "";
  }

  function formatBuildingStatValue(raw: string | undefined, statKey?: string): string {
    const text = String(raw || "").trim();
    if (!text) return "";
    if (statKey === "reserve") return text.replace(/\s+cap$/i, "");
    if (statKey === "docks") return text.replace(/\s+docks$/i, "");
    if (statKey === "repair") return text.replace(/\s+heal\/s$/i, "/s");
    if (statKey === "defense") return text.replace(/%\s+tower defense$/i, "%");
    if (statKey === "range") {
      const towerRange = /^Tower\s+(.+?)\s+range$/i.exec(text);
      if (towerRange) return towerRange[1];
    }
    return text;
  }

  function formatBuildingStatGain(
    rawGain: string | undefined,
    nextLevel: number | undefined,
    statKey?: string,
  ): string {
    const gain = formatBuildingStatValue(rawGain, statKey);
    if (!gain) return "";
    return nextLevel && nextLevel > 0 ? "▲ Lv." + nextLevel + " " + gain : "▲ " + gain;
  }

  function patchBuildingDetailsCard(
    menu: HTMLElement,
    building: HudMapMenuBuilding,
    availableGold: number | undefined,
  ): void {
    const chips = Array.isArray(building.chips) ? building.chips : [];
    const nextUpgradeLevel = building.upgrade?.next_level;
    for (let i = 0; i < chips.length; i++) {
      const chipEl = menu.querySelector<HTMLElement>(
        '[data-chip-index="' + i + '"]',
      );
      if (!chipEl) continue;
      const chip = chips[i];
      const valueEl = chipEl.querySelector<HTMLElement>("[data-chip-value]");
      const nextLabel = formatBuildingStatValue(chip?.label, chip?.stat_key);
      if (valueEl) {
        if (valueEl.textContent !== nextLabel) valueEl.textContent = nextLabel;
        if (valueEl.hidden !== !nextLabel) valueEl.hidden = !nextLabel;
      }
      const gainEl = chipEl.querySelector<HTMLElement>("[data-chip-gain]");
      const nextGain = formatBuildingStatGain(chip?.gain, nextUpgradeLevel, chip?.stat_key);
      if (gainEl) {
        if (gainEl.textContent !== nextGain) gainEl.textContent = nextGain;
        if (gainEl.hidden !== !nextGain) gainEl.hidden = !nextGain;
      }
    }
    const construction = building.construction;
    const warshipLoader = menu.querySelector<HTMLElement>("[data-port-warship-progress]");
    if (warshipLoader) {
      const activeWarship = building.production?.warship?.queue?.[0];
      warshipLoader.classList.toggle("is-idle", !activeWarship);
      if (activeWarship)
        patchBuildingProgressBar(warshipLoader, activeWarship.remaining_seconds, activeWarship.progress);
    } else if (
      construction ||
      building.under_construction ||
      building.remaining_seconds != null
    ) {
      const selfRow = menu.querySelector<HTMLElement>('[data-progress-key="self"]') || menu;
      patchBuildingProgressBar(
        selfRow,
        construction ? construction.remaining_seconds : building.remaining_seconds,
        construction ? construction.progress : building.progress,
      );
    }
    if (Array.isArray(building.districts)) {
      building.districts.forEach(function (d) {
        if (!d.under_construction) return;
        const distRow = menu.querySelector<HTMLElement>(
          '[data-progress-key="district:' + String(d.building_id) + '"]',
        );
        if (distRow) {
          patchBuildingProgressBar(distRow, d.remaining_seconds, d.progress);
        }
      });
    }
    if (Array.isArray(building.district_options)) {
      building.district_options.forEach(function (opt) {
        if (!opt.pending) return;
        const pendRow = menu.querySelector<HTMLElement>(
          '[data-progress-key="pending:' + opt.kind + '"]',
        );
        if (pendRow) {
          patchBuildingProgressBar(pendRow, null, 0, true);
        }
      });
    }
    const busy = Boolean(construction || building.under_construction);
    const upgradeBusy = Boolean(
      construction
        ? construction.kind !== "Warship"
        : building.under_construction,
    );
    if (building.production) {
      patchBuildingProductionButtons(menu, building.production, busy, availableGold);
    }
    if (Array.isArray(building.district_options)) {
      const pending = building.district_options.some((option) => option.pending);
      building.district_options.forEach(function (opt) {
        const distBtn = menu.querySelector<HTMLButtonElement>(
          '[data-select-district="' + opt.kind + '"]',
        );
        if (!distBtn) return;
        const enabled = Boolean(opt.enabled);
        const affordable =
          opt.affordable !== undefined
            ? Boolean(opt.affordable)
            : !Number.isFinite(Number(opt.cost)) ||
              availableGold == null ||
              availableGold >= Number(opt.cost);
        distBtn.disabled = !enabled;
        const busy = String(Boolean(opt.pending));
        if (distBtn.getAttribute("aria-busy") !== busy) distBtn.setAttribute("aria-busy", busy);
        distBtn.classList.toggle("is-at-limit", Boolean(opt.at_limit));
        distBtn.classList.toggle("is-coast-locked", Boolean(opt.coast_required));
        distBtn.classList.toggle("is-unaffordable", !affordable);
        distBtn.classList.toggle(
          "is-locked",
          !enabled && !pending && !opt.at_limit && !opt.coast_required,
        );
        distBtn.setAttribute("aria-disabled", String(!enabled));
        const optCount = Number(opt.count) || 0;
        const optLimit = Number(opt.limit) || 0;
        const countEl = distBtn.querySelector<HTMLElement>("[data-district-count]");
        if (countEl) {
          const countText = optLimit > 0 ? String(optCount) + "/" + String(optLimit) : "";
          if (countEl.textContent !== countText) countEl.textContent = countText;
          countEl.hidden = optLimit <= 0;
        }
        const optLevel = Math.max(1, Math.floor(Number(opt.foundation_level) || 1));
        if (distBtn.dataset.artLevel !== String(optLevel)) {
          const art = distBtn.querySelector(".sow-hud__city-district-art");
          if (art) art.outerHTML = buildingIcon(opt.kind, optLevel, "sow-hud__city-district-art");
          distBtn.dataset.artLevel = String(optLevel);
        }
        const lvlBadge = distBtn.querySelector<HTMLElement>("[data-district-level]");
        if (lvlBadge) {
          const lvlText = optLevel > 1 ? "Lv." + String(optLevel) : "";
          if (lvlBadge.textContent !== lvlText) lvlBadge.textContent = lvlText;
          lvlBadge.hidden = optLevel <= 1;
        }
        const costEl = distBtn.querySelector<HTMLElement>("[data-district-cost]");
        if (costEl) {
          const optCost = Number.isFinite(Number(opt.cost))
            ? formatHudMetric(Math.ceil(Number(opt.cost)))
            : "";
          if (costEl.textContent !== optCost) costEl.textContent = optCost;
          if (costEl.parentElement) costEl.parentElement.hidden = optCost === "";
        }
        const optLabel = buildingTierTitle(opt.kind, optLevel);
        const nameEl = distBtn.querySelector<HTMLElement>("[data-district-name]");
        if (nameEl && nameEl.textContent !== optLabel) nameEl.textContent = optLabel;
        const optTooltip = opt.at_limit
          ? optLabel + " · " + SOW_t("hud.build_city_district_limit")
          : opt.coast_required
            ? optLabel + " · " + SOW_t("hud.build_coast_required")
            : optLabel;
        if (distBtn.getAttribute("title") !== optTooltip) {
          distBtn.setAttribute("title", optTooltip);
        }
      });
    }
    if (Array.isArray(building.districts)) {
      building.districts.forEach(function (d) {
        const row = menu.querySelector<HTMLElement>(
          '[data-district-row-id="' + String(d.building_id) + '"]',
        );
        if (!row) return;
        if (d.under_construction) {
          const timerEl = row.querySelector<HTMLElement>("[data-district-timer]");
          if (timerEl) {
            const secsText =
              Math.max(1, Math.ceil(Number(d.remaining_seconds) || 0)) + "s";
            if (timerEl.textContent !== secsText) timerEl.textContent = secsText;
          }
        } else if (d.upgrade) {
          const upBtn = row.querySelector<HTMLButtonElement>("[data-upgrade-building]");
          if (upBtn) {
            const canUpgrade = Boolean(d.upgrade.enabled);
            const upAffordable =
              d.upgrade.affordable !== undefined ? Boolean(d.upgrade.affordable) : canUpgrade;
            upBtn.disabled = !canUpgrade;
            upBtn.classList.toggle("is-locked", !canUpgrade);
            upBtn.classList.toggle("is-unaffordable", !upAffordable);
            upBtn.setAttribute("aria-disabled", String(!canUpgrade));
            const upCostEl = upBtn.querySelector<HTMLElement>(
              "[data-district-upgrade-cost]",
            );
            const upCostText = formatHudMetric(
              Math.max(0, Math.ceil(Number(d.upgrade.cost) || 0)),
            );
            if (upCostEl && upCostEl.textContent !== upCostText) {
              upCostEl.textContent = upCostText;
            }
          }
          const maxBtn = row.querySelector<HTMLButtonElement>("[data-upgrade-building-max]");
          if (maxBtn) {
            const dMax = d.upgrade.max;
            const canMax = Boolean(dMax) && Boolean(d.upgrade.enabled);
            maxBtn.disabled = !canMax;
            maxBtn.classList.toggle("is-locked", !canMax);
            maxBtn.classList.toggle("is-unaffordable", !canMax);
            maxBtn.setAttribute("aria-disabled", String(!canMax));
            if (dMax) {
              const maxLvlEl = maxBtn.querySelector<HTMLElement>(
                "[data-district-max-level]",
              );
              const maxLvlText = "Lv." + String(dMax.target_level);
              if (maxLvlEl && maxLvlEl.textContent !== maxLvlText) {
                maxLvlEl.textContent = maxLvlText;
              }
              const maxCostEl = maxBtn.querySelector<HTMLElement>(
                "[data-district-max-cost]",
              );
              const maxCostText = formatHudMetric(
                Math.max(0, Math.ceil(Number(dMax.cost) || 0)),
              );
              if (maxCostEl && maxCostEl.textContent !== maxCostText) {
                maxCostEl.textContent = maxCostText;
              }
            }
          }
        }
      });
    }
    // "Upgrade all" buttons: on when gold buys a level; "(n)" is upgrades started now (or
    // upgradable buildings when none fit), and the pill shows this press's cost (or the next tier).
    const patchUpgradeAll = (
      btn: HTMLButtonElement | null,
      info: HudMapMenuBuilding["upgrade_all_max"],
    ): void => {
      if (!btn) return;
      const can = Boolean(info && info.enabled && info.count > 0);
      btn.disabled = !can;
      btn.classList.toggle("is-locked", !can);
      btn.classList.toggle("is-unaffordable", !can);
      btn.setAttribute("aria-disabled", String(!can));
      const countEl = btn.querySelector<HTMLElement>("[data-upgrade-all-count]");
      const countText = info
        ? "(" + String(info.count > 0 ? info.count : info.upgradable_count) + ")"
        : "";
      if (countEl && countEl.textContent !== countText) countEl.textContent = countText;
      const costEl = btn.querySelector<HTMLElement>("[data-upgrade-all-cost]");
      const displayCost = info
        ? info.count > 0
          ? info.cost
          : (info.next_cost ?? info.full_cost)
        : 0;
      const costText = info
        ? formatHudMetric(Math.max(0, Math.ceil(Number(displayCost) || 0)))
        : "";
      if (costEl && costEl.textContent !== costText) costEl.textContent = costText;
      if (costEl && costEl.parentElement) costEl.parentElement.hidden = costText === "";
    };
    patchUpgradeAll(
      menu.querySelector<HTMLButtonElement>("[data-upgrade-city-all-max]"),
      building.upgrade_all_max,
    );
    patchUpgradeAll(
      menu.querySelector<HTMLButtonElement>("[data-upgrade-all-max-global]"),
      building.upgrade_all_global,
    );
    const upgrade = building.upgrade;
    if (!upgrade) return;
    const levelEl = menu.querySelector<HTMLElement>("[data-card-upgrade-level]");
    if (levelEl) {
      const nextLvlText = "Lv." + upgrade.next_level;
      if (levelEl.textContent !== nextLvlText) levelEl.textContent = nextLvlText;
    }
    const ctaLvlEl = menu.querySelector<HTMLElement>("[data-building-upgrade-level]");
    if (ctaLvlEl) {
      const ctaLvlText = "Lv." + upgrade.next_level;
      if (ctaLvlEl.textContent !== ctaLvlText) ctaLvlEl.textContent = ctaLvlText;
    }
    const costVal = Math.max(0, Math.ceil(Number(upgrade.cost) || 0));
    const costText = formatHudMetric(costVal);
    const timeText = Math.max(1, Math.ceil(Number(upgrade.seconds) || 0)) + "s";
    const enabled = Boolean(upgrade.enabled) && !upgradeBusy;
    const costEl = menu.querySelector<HTMLElement>("[data-building-cost]");
    if (costEl && costEl.textContent !== costText) {
      costEl.textContent = costText;
    }
    const timeEl = menu.querySelector<HTMLElement>("[data-building-time]");
    if (timeEl && timeEl.textContent !== timeText) {
      timeEl.textContent = timeText;
    }
    const button = menu.querySelector<HTMLButtonElement>(
      ".sow-hud__building-upgrade-btn:not(.is-max-offer)",
    );
    if (button) {
      const affordable =
        upgrade.affordable !== undefined
          ? Boolean(upgrade.affordable)
          : Boolean(upgrade.enabled);
      button.disabled = !enabled;
      button.classList.toggle("is-busy", upgradeBusy);
      button.classList.toggle("is-locked", !enabled);
      button.classList.toggle("is-unaffordable", !affordable && !upgradeBusy);
      button.setAttribute("aria-disabled", String(!enabled));
      const costPill = button.querySelector<HTMLElement>(
        ".sow-hud__building-upgrade-cost",
      );
      if (costPill) costPill.hidden = upgradeBusy;
      const baseLabel =
        SOW_t("hud.map_action_upgrade") + " Lv." + upgrade.next_level;
      const reason = upgradeBusy
        ? SOW_t("hud.building_in_progress") + " · " + timeText
        : !enabled
          ? mapActionReason({ disabled: true, cost: upgrade.cost }, availableGold)
          : costText + "g · " + timeText;
      const accessibleLabel = reason ? baseLabel + ". " + reason : baseLabel;
      if (button.getAttribute("aria-label") !== accessibleLabel) {
        button.setAttribute("aria-label", accessibleLabel);
      }
    }
    const maxButton = menu.querySelector<HTMLButtonElement>(
      ".sow-hud__building-upgrade-btn.is-max-offer",
    );
    if (maxButton) {
      const maxOffer = upgrade.max;
      const maxEnabled = Boolean(maxOffer) && !upgradeBusy;
      maxButton.disabled = !maxEnabled;
      maxButton.classList.toggle("is-busy", upgradeBusy);
      maxButton.classList.toggle("is-locked", !maxEnabled);
      maxButton.classList.toggle("is-unaffordable", false);
      maxButton.setAttribute("aria-disabled", String(!maxEnabled));
      const maxCostPill = maxButton.querySelector<HTMLElement>(
        ".sow-hud__building-upgrade-cost",
      );
      if (maxCostPill) maxCostPill.hidden = upgradeBusy;
      if (maxOffer) {
        const maxCta = maxButton.querySelector<HTMLElement>("[data-building-max-cta]");
        const maxCtaText = maxOffer.is_cap_max
          ? SOW_t("hud.map_action_upgrade_max")
          : "→";
        if (maxCta && maxCta.textContent !== maxCtaText) {
          maxCta.textContent = maxCtaText;
        }
        const maxLvlEl = maxButton.querySelector<HTMLElement>("[data-building-max-level]");
        const maxLvlText = "Lv." + maxOffer.target_level;
        if (maxLvlEl && maxLvlEl.textContent !== maxLvlText) {
          maxLvlEl.textContent = maxLvlText;
        }
        const maxCostEl = maxButton.querySelector<HTMLElement>("[data-building-max-cost]");
        const maxCostText = formatHudMetric(
          Math.max(0, Math.ceil(Number(maxOffer.cost) || 0)),
        );
        if (maxCostEl && maxCostEl.textContent !== maxCostText) {
          maxCostEl.textContent = maxCostText;
        }
        const maxTimeEl = maxButton.querySelector<HTMLElement>("[data-building-max-time]");
        const maxTimeText = Math.max(1, Math.ceil(Number(maxOffer.seconds) || 0)) + "s";
        if (maxTimeEl && maxTimeEl.textContent !== maxTimeText) {
          maxTimeEl.textContent = maxTimeText;
        }
      }
    }
  }

  function renderBuildingProgressBarMarkup(
    kind: string,
    level: number,
    options?: { progressKey?: string; label?: string; pending?: boolean },
  ): string {
    const keyAttr = options?.progressKey
      ? ' data-progress-key="' + escapeHudText(options.progressKey) + '"'
      : "";
    const pendingCls = options?.pending ? " is-pending" : "";
    const labelHtml = options?.label
      ? '<span class="sow-hud__building-progress-label">' +
        escapeHudText(options.label) +
        "</span>"
      : "";
    const trackCls = options?.label
      ? "sow-hud__building-progress-track has-label"
      : "sow-hud__building-progress-track";
    return (
      '<div class="sow-hud__building-progress-row' +
      pendingCls +
      '" role="status"' +
      keyAttr +
      ">" +
      '<span class="sow-hud__building-card-thumb" aria-hidden="true">' +
      structureOrUnitIcon(
        kind,
        Math.max(1, level),
        "sow-hud__building-card-art",
      ) +
      "</span>" +
      '<div class="' +
      trackCls +
      '" role="progressbar" aria-valuemin="0" aria-valuemax="100">' +
      '<div class="sow-hud__building-progress-fill" data-building-progress-fill></div>' +
      labelHtml +
      '<b class="sow-hud__building-progress-time" data-building-timer></b>' +
      "</div>" +
      "</div>"
    );
  }

  function patchBuildingProgressBar(
    container: ParentNode,
    remainingSeconds: number | null | undefined,
    progress: number | null | undefined,
    pending?: boolean,
  ): void {
    const timerEl = container.querySelector<HTMLElement>(
      "[data-building-timer]",
    );
    const secsText = pending
      ? "…"
      : Math.max(1, Math.ceil(Number(remainingSeconds) || 0)) + "s";
    if (timerEl && timerEl.textContent !== secsText) {
      timerEl.textContent = secsText;
    }
    const fillEl = container.querySelector<HTMLElement>(
      "[data-building-progress-fill]",
    );
    if (fillEl) {
      const ratio = pending ? 0 : Math.max(0, Math.min(1, Number(progress) || 0));
      const scaleText = "scaleX(" + ratio.toFixed(4) + ")";
      if (fillEl.style.transform !== scaleText) {
        fillEl.style.transform = scaleText;
      }
    }
  }

  function renderBuildingProductionGrid(
    buildingId: number,
    production: HudBuildingProduction,
  ): string {
    const buttons: string[] = [];
    if (production.warship) {
      const queueSlots = [0, 1, 2, 3, 4]
        .map(
          (idx) =>
            '<button type="button" class="sow-hud__warship-slot" data-cancel-warship-index="' +
            idx +
            '" data-building-id="' +
            buildingId +
            '" disabled>' +
            unitIcon("warship", "sow-hud__warship-slot-art") +
            '<span class="sow-hud__warship-slot-time" data-queue-time></span>' +
            '<span class="sow-hud__warship-slot-x">×</span>' +
            '<span class="sow-hud__warship-slot-bar"><i data-queue-progress></i></span>' +
            "</button>",
        )
        .join("");
      buttons.push(
        '<div class="sow-hud__warship-prod-row">' +
          '<button type="button" class="sow-hud__city-arsenal-btn sow-hud__warship-build-btn" data-production-kind="Warship" data-building-id="' +
          buildingId +
          '">' +
          unitIcon("warship", "sow-hud__city-arsenal-art") +
          '<span class="sow-hud__warship-queue-badge hidden" data-warship-badge></span>' +
          '<span class="sow-hud__city-arsenal-name">' +
          escapeHudText(SOW_t("hud.fleet_warship_label")) +
          "</span>" +
          '<span class="sow-hud__city-arsenal-meta">' +
          hudIcon("gold", "sow-hud__building-upgrade-meta-icon") +
          "<b data-production-cost></b>" +
          '<span class="sow-hud__city-arsenal-sep">·</span>' +
          "<b data-production-time></b>" +
          "</span>" +
          "</button>" +
          '<button type="button" class="sow-hud__city-arsenal-btn sow-hud__warship-max-btn" data-production-max="Warship" data-building-id="' +
          buildingId +
          '">' +
          '<span class="sow-hud__city-arsenal-name">' +
          escapeHudText(SOW_t("hud.warship_max_label")) +
          ' <em data-production-max-count></em></span>' +
          '<span class="sow-hud__city-arsenal-meta">' +
          hudIcon("gold", "sow-hud__building-upgrade-meta-icon") +
          "<b data-production-max-cost></b>" +
          "</span>" +
          "</button>" +
          "</div>" +
          '<div class="sow-hud__warship-queue" role="group" aria-label="Warship queue">' +
          queueSlots +
          "</div>",
      );
    }
    if (production.nuke) {
      const attrs = production.nuke.can_launch
        ? 'data-command="select_nuke"'
        : 'data-production-kind="Nuke" data-building-id="' + buildingId + '"';
      const meta = production.nuke.can_launch
        ? '<span class="sow-hud__city-arsenal-meta is-ready" data-production-status></span>'
        : '<span class="sow-hud__city-arsenal-meta">' +
          hudIcon("gold", "sow-hud__building-upgrade-meta-icon") +
          "<b data-production-cost></b>" +
          '<span class="sow-hud__city-arsenal-sep">·</span>' +
          "<b data-production-time></b>" +
          "</span>";
      buttons.push(
        '<button type="button" class="sow-hud__city-arsenal-btn" ' +
          attrs +
          ">" +
          unitIcon("atom-bomb", "sow-hud__city-arsenal-art") +
          '<span class="sow-hud__city-arsenal-name">' +
          escapeHudText(SOW_t("hud.map_action_nuke")) +
          "</span>" +
          meta +
          "</button>",
      );
    }
    return buttons.length
      ? '<div class="sow-hud__city-arsenal-grid">' + buttons.join("") + "</div>"
      : "";
  }

  function isHudMotionReduced(): boolean {
    return (
      Boolean(
        hudState && hudState.settings && hudState.settings.reduced_motion,
      ) || isRequestToastReducedMotion()
    );
  }

  function cancelMapMenuClose(menu: HTMLElement): void {
    if (mapMenuCloseTimer) {
      window.clearTimeout(mapMenuCloseTimer);
      mapMenuCloseTimer = 0;
    }
    menu.classList.remove("is-closing");
  }

  function finalizeMapMenuClose(menu: HTMLElement): void {
    mapMenuCloseTimer = 0;
    if (mapMenuAnimTimer) {
      window.clearTimeout(mapMenuAnimTimer);
      mapMenuAnimTimer = 0;
    }
    menu.classList.add("hidden");
    menu.classList.remove(
      "is-closing",
      "is-building-card",
      "is-building-entering",
      "is-ring-switching",
      "has-tether",
      "sow-hud__sheet",
    );
    if (menu.dataset.renderKey) menu.replaceChildren();
    menu.dataset.renderKey = "";
    delete menu.dataset.level;
    delete menu.dataset.ringSwitchDir;
    lastBuildingCardSession = "";
    lastRadialView = "";
  }

  function startMapMenuClose(menu: HTMLElement): void {
    if (menu.classList.contains("hidden")) {
      finalizeMapMenuClose(menu);
      return;
    }
    if (menu.classList.contains("is-closing") && mapMenuCloseTimer) {
      return;
    }
    if (isHudMotionReduced()) {
      finalizeMapMenuClose(menu);
      return;
    }
    if (mapMenuAnimTimer) {
      window.clearTimeout(mapMenuAnimTimer);
      mapMenuAnimTimer = 0;
    }
    menu.classList.remove("is-building-entering", "is-ring-switching");
    delete menu.dataset.ringSwitchDir;
    menu.classList.add("is-closing");
    lastBuildingCardSession = "";
    lastRadialView = "";
    window.clearTimeout(mapMenuCloseTimer);
    mapMenuCloseTimer = window.setTimeout(function () {
      finalizeMapMenuClose(menu);
    }, 110);
  }

  function renderBuildingDetailsCard(
    menu: HTMLElement,
    mapMenu: HudMapMenu,
    hud: HudRingState,
  ): boolean {
    const building = mapMenu.building;
    if (!building || !building.kind) {
      startMapMenuClose(menu);
      return false;
    }
    const kind = String(building.kind);
    const level = Math.max(0, Math.floor(Number(building.level) || 0));
    const visualLevel = Math.max(
      1,
      Math.floor(Number(building.visual_level || level) || 1),
    );
    const maxLevel = Math.max(
      level,
      Math.floor(Number(building.max_level) || level),
    );
    const construction = building.construction || null;
    const underConstruction =
      Boolean(building.under_construction) ||
      Boolean(construction) ||
      building.remaining_seconds != null;
    const production = building.production || null;
    const hasProductionPanel = Boolean(production);
    const chips = Array.isArray(building.chips) ? building.chips : [];
    const upgrade = building.upgrade || null;
    const session = String(mapMenu.session) + ":" + String(mapMenu.tile_idx);
    const wasHiddenOrClosing =
      menu.classList.contains("hidden") || menu.classList.contains("is-closing");
    if (wasHiddenOrClosing && activeHudPanel !== "building") {
      // Opening the building sheet goes through the same panel slot as the
      // other sheets, so mutual exclusion (era/dev/leaderboard/inbox/settings)
      // is handled in one place.
      setHudPanel("building");
    }
    cancelMapMenuClose(menu);
    menu.dataset.session = String(mapMenu.session);
    menu.dataset.tileIdx = String(mapMenu.tile_idx);
    delete menu.dataset.level;
    delete menu.dataset.ringSwitchDir;
    lastRadialView = "";
    menu.classList.remove("hidden", "has-tether", "is-ring-switching");
    menu.classList.add("is-building-card", "sow-hud__sheet");
    if (menu.getAttribute("role") !== "region") {
      menu.setAttribute("role", "region");
      menu.setAttribute("aria-label", SOW_t("site.buildings"));
    }
    menu.style.removeProperty("left");
    menu.style.removeProperty("top");
    menu.style.removeProperty("--caret-offset-x");

    const productionSig = production
      ? [
          production.warship ? "W" : "",
          production.nuke ? (production.nuke.can_launch ? "L" : "N") : "",
        ].join(":")
      : "";

    const districtOptions = Array.isArray(building.district_options)
      ? building.district_options
      : [];
    const districts =
      kind === "City" && Array.isArray(building.districts)
        ? sortCityDistrictsForDisplay(building.districts)
        : [];
    const districtSig =
      kind === "City"
        ? String(building.city_radius || 0) +
          ":" +
          (building.upgrade_all_max ? "allmax" : "noallmax") +
          (building.upgrade_all_global ? "+global" : "") +
          ":" +
          districts
            .map(function (d) {
              return (
                String(d.building_id) +
                "." +
                d.kind +
                "." +
                String(d.level) +
                "." +
                (d.under_construction
                  ? "c" + String(d.target_level || d.level)
                  : d.upgrade
                    ? "u" +
                      String(d.upgrade.next_level) +
                      (d.upgrade.max ? "m" + String(d.upgrade.max.target_level) : "")
                    : d.city_capped
                      ? "x"
                      : "m")
              );
            })
            .join(",") +
          "|" +
          districtOptions
            .map(function (o) {
              return o.kind + "." + (o.unlocked ? "1" : "0") + (o.pending ? ".p" : "");
            })
            .join(",")
        : "";

    const renderKey = [
      window.SOW_LOCALE || "en",
      "building_details",
      session,
      kind,
      level,
      visualLevel,
      maxLevel,
      hasProductionPanel ? "production" : "building",
      building.building_id ?? "",
      building.coastal ? 1 : 0,
      building.railway_connected ? 1 : 0,
      production?.warship
        ? upgrade
          ? "u"
          : "m"
        : construction
          ? "c:" + construction.kind + ":" + construction.target_level
          : underConstruction
            ? "constructing"
            : upgrade
              ? "u"
              : "m",
      upgrade?.max ? "max" : "single",
      upgrade?.next_level ?? 0,
      chips
        .map(function (chip) {
          return (
            chip.icon +
            ":" +
            (chip.stat_key || "") +
            ":" +
            (chip.label ? "1" : "0") +
            ":" +
            (chip.gain ? "1" : "0")
          );
        })
        .join("|"),
      productionSig,
      districtSig,
    ].join(":");

    if (menu.dataset.renderKey !== renderKey) {
      const card = document.createElement("div");
      card.dataset.buildingKind = kind.toLowerCase();
      const locale = window.SOW_LOCALE || "en";
      const tier = buildingLine(kind, locale)[visualLevel - 1];
      if (tier) applyEraScene(card, ERA_IDS[tier.eraIndex]);
      const title = tier?.name ?? buildingTierTitle(kind, visualLevel);
      const titleHtml = '<div class="sow-hud__building-card-names">' +
        (tier ? '<span class="sow-era__kicker">' + escapeHudText(tier.era) + '</span>' : '') +
        '<strong class="sow-hud__building-card-title">' + escapeHudText(title) + '</strong></div>';
      const statCopy = buildingPageText(locale);
      const nextUpgradeLevel = upgrade?.next_level;
      const chipsHtml = chips.length
        ? '<div class="sow-hud__building-card-stats">' +
          chips
            .map(function (chip, idx) {
              const statName = resolveBuildingStatName(chip, statCopy);
              const chipValue = formatBuildingStatValue(chip.label, chip.stat_key);
              const chipGain = formatBuildingStatGain(chip.gain, nextUpgradeLevel, chip.stat_key);
              const hasLabel = Boolean(chipValue);
              const hasGain = Boolean(chipGain);
              const valueHtml =
                '<b class="sow-hud__building-stat-value" data-chip-value' +
                (hasLabel ? "" : " hidden") +
                ">" +
                escapeHudText(chipValue) +
                "</b>";
              const gainHtml =
                '<em class="sow-hud__building-stat-gain" data-chip-gain' +
                (hasGain ? "" : " hidden") +
                ">" +
                escapeHudText(chipGain) +
                "</em>";
              const nameHtml = statName
                ? '<small class="sow-hud__building-stat-name">' +
                  escapeHudText(statName) +
                  "</small>"
                : "";
              return (
                '<span class="sow-hud__building-stat-pill' +
                (!hasLabel && hasGain ? " is-gain" : "") +
                '" data-stat-icon="' +
                escapeHudText(chip.icon) +
                '" data-chip-index="' +
                idx +
                '"' +
                (statName ? ' title="' + escapeHudText(statName) + '"' : "") +
                ">" +
                statusIcon(chip.icon, "sow-hud__building-stat-icon") +
                '<span class="sow-hud__building-stat-copy">' +
                valueHtml +
                nameHtml +
                gainHtml +
                "</span></span>"
              );
            })
            .join("") +
          "</div>"
        : "";

      // One control per row: Max is the wide principal button, +1 the square addon at its end.
      // Without a separate max offer the single affordable level is the max, so +1 stays wide.
      const plusOneWideBtnHtml = upgrade
        ? '<button type="button" class="sow-hud__building-upgrade-btn" data-map-action="upgrade_structure" aria-keyshortcuts="+">' +
          '<span class="sow-hud__building-upgrade-cta">' +
          statusIcon("arrow-up", "sow-hud__building-upgrade-arrow") +
          '<span class="sow-hud__building-upgrade-label">' +
          escapeHudText(SOW_t("hud.map_action_upgrade")) +
          ' <em data-building-upgrade-level>Lv.' +
          upgrade.next_level +
          "</em></span>" +
          '<kbd class="sow-hud__card-hotkey" aria-hidden="true">+</kbd>' +
          "</span>" +
          '<span class="sow-hud__building-upgrade-meta">' +
          '<span class="sow-hud__building-upgrade-pill sow-hud__building-upgrade-cost">' +
          hudIcon("gold", "sow-hud__building-upgrade-meta-icon") +
          "<b data-building-cost></b>" +
          "</span>" +
          '<span class="sow-hud__building-upgrade-pill sow-hud__building-upgrade-time">' +
          statusIcon("clock", "sow-hud__building-upgrade-meta-icon") +
          "<b data-building-time></b>" +
          "</span>" +
          "</span>" +
          "</button>"
        : "";
      const plusOneAddonBtnHtml =
        '<button type="button" class="sow-hud__building-upgrade-btn is-plus-one" data-map-action="upgrade_structure" aria-keyshortcuts="+">' +
        '<span class="sow-hud__building-upgrade-cta">' +
        '<span class="sow-hud__building-upgrade-label">+1</span>' +
        '<kbd class="sow-hud__card-hotkey" aria-hidden="true">+</kbd>' +
        "</span>" +
        '<span class="sow-hud__building-upgrade-meta">' +
        '<span class="sow-hud__building-upgrade-pill sow-hud__building-upgrade-cost">' +
        "<b data-building-cost></b>" +
        "</span>" +
        "</span>" +
        "</button>";
      const maxPrincipalBtnHtml =
        upgrade && upgrade.max
        ? '<button type="button" class="sow-hud__building-upgrade-btn is-max-offer" data-map-action="upgrade_structure_max" aria-keyshortcuts="u">' +
          '<span class="sow-hud__building-upgrade-cta">' +
          statusIcon("arrow-up", "sow-hud__building-upgrade-arrow") +
          '<span class="sow-hud__building-upgrade-label">' +
          '<span data-building-max-cta>' +
          escapeHudText(
            upgrade.max.is_cap_max
              ? SOW_t("hud.map_action_upgrade_max")
              : "→",
          ) +
          "</span> " +
          '<em data-building-max-level>Lv.' +
          upgrade.max.target_level +
          '</em></span>' +
          '<kbd class="sow-hud__card-hotkey" aria-hidden="true">U</kbd>' +
          "</span>" +
          '<span class="sow-hud__building-upgrade-meta">' +
          '<span class="sow-hud__building-upgrade-pill sow-hud__building-upgrade-cost">' +
          hudIcon("gold", "sow-hud__building-upgrade-meta-icon") +
          "<b data-building-max-cost>" +
          escapeHudText(
            formatHudMetric(
              Math.max(0, Math.ceil(Number(upgrade.max.cost) || 0)),
            ),
          ) +
          "</b></span>" +
          '<span class="sow-hud__building-upgrade-pill sow-hud__building-upgrade-time">' +
          statusIcon("clock", "sow-hud__building-upgrade-meta-icon") +
          "<b data-building-max-time>" +
          Math.max(1, Math.ceil(Number(upgrade.max.seconds) || 0)) +
          "s</b></span></span></button>"
        : "";
      const footerHtml = upgrade
        ? '<div class="sow-hud__building-upgrade-row">' +
          maxPrincipalBtnHtml +
          (upgrade.max ? plusOneAddonBtnHtml : plusOneWideBtnHtml) +
          "</div>"
        : "";

      if (hasProductionPanel) {
        const traitsHtml =
          (building.coastal
            ? '<span class="sow-hud__city-trait is-coastal" title="Coastal">' +
              hudIcon("anchor", "sow-hud__city-trait-icon") +
              "</span>"
            : "") +
          (building.railway_connected
            ? '<span class="sow-hud__city-trait is-rail" title="Railway">' +
              hudIcon("speed", "sow-hud__city-trait-icon") +
              "</span>"
            : "");
        // The production queue shows its progress here; upgrading production buildings also
        // show their construction bar cleanly inside the sheet.
        const isArsenalBuild = Boolean(
          construction && (construction.kind === "Warship" || construction.kind === "Nuke"),
        );
        const constructionHtml = production?.warship
          ? '<div class="sow-hud__city-construction is-idle" data-port-warship-progress>' +
            renderBuildingProgressBarMarkup("Warship", 1) +
            "</div>"
          : isArsenalBuild && construction
          ? '<div class="sow-hud__city-construction">' +
            renderBuildingProgressBarMarkup(
              construction.kind,
              construction.target_level,
            ) +
            "</div>"
          : underConstruction && construction
          ? '<div class="sow-hud__building-progress">' +
            renderBuildingProgressBarMarkup(
              construction.kind,
              Math.max(1, Number(construction.target_level) || visualLevel),
              {
                progressKey: "self",
                label:
                  buildingTierTitle(
                    construction.kind,
                    Math.max(1, Number(construction.target_level) || visualLevel),
                  ) +
                  " · Lv." +
                  String(Math.max(1, Number(construction.target_level) || visualLevel)),
              },
            ) +
            "</div>"
          : "";
        const productionHtml = renderBuildingProductionGrid(
          Number(building.building_id) || 0,
          production || {},
        );
        const closeBtnHtml =
          '<button type="button" class="sow-hud__close-btn sow-hud__sheet-btn sow-hud__building-card-close" data-command="close_map_context_menu" aria-label="Close">' + hudIcon("close", "sow-hud__close-icon") + "</button>";
        card.className = "sow-hud__building-card sow-era-scene is-city-card";
        card.innerHTML =
          '<div class="sow-hud__building-card-head">' +
          '<span class="sow-hud__building-card-thumb" aria-hidden="true">' +
          buildingIcon(
            kind,
            Math.max(1, visualLevel),
            "sow-hud__building-card-art",
          ) +
          "</span>" +
          '<div class="sow-hud__building-card-identity">' +
          titleHtml +
          '<div class="sow-hud__city-badges">' +
          traitsHtml +
          '<span class="sow-hud__building-card-level' +
          (maxLevel > 0 && visualLevel >= maxLevel ? " is-max" : "") +
          '">Lv.' +
          visualLevel +
          "</span>" +
          "</div>" +
          "</div>" +
          wikiInfoButton("buildings#" + kind.toLowerCase()) +
          closeBtnHtml +
          "</div>" +
          '<div class="sow-hud__building-sheet-body">' +
          constructionHtml +
          chipsHtml +
          (production?.warship ? productionHtml + footerHtml : footerHtml + productionHtml) +
          "</div>";
      } else {
        const isMax = !upgrade && !underConstruction && maxLevel > 0 && level >= maxLevel;
        const levelBadgeHtml = upgrade
          ? "Lv." +
            level +
            ' <span class="sow-hud__building-card-level-arrow">→</span> <em data-card-upgrade-level>Lv.' +
            upgrade.next_level +
            "</em>"
          : underConstruction && construction && construction.target_level > level
            ? level > 0
              ? "Lv." +
                level +
                ' <span class="sow-hud__building-card-level-arrow">→</span> <em>Lv.' +
                construction.target_level +
                "</em>"
              : "Lv." + construction.target_level
            : "Lv." + Math.max(1, level) + (isMax ? " · MAX" : "");
        const isCityOverview = kind === "City" && building.building_id != null;
        const progressRows: string[] = [];
        if (underConstruction && construction) {
          const selfTarget = Math.max(1, Number(construction.target_level) || visualLevel);
          progressRows.push(
            renderBuildingProgressBarMarkup(construction.kind, selfTarget, {
              progressKey: "self",
              label: buildingTierTitle(construction.kind, selfTarget) + " · Lv." + String(selfTarget),
            }),
          );
        }
        if (isCityOverview) {
          districts.forEach(function (d) {
            if (!d.under_construction) return;
            const dTarget = Math.max(1, Number(d.target_level) || Math.max(1, d.level));
            progressRows.push(
              renderBuildingProgressBarMarkup(d.kind, dTarget, {
                progressKey: "district:" + String(d.building_id),
                label: buildingTierTitle(d.kind, dTarget) + " · Lv." + String(dTarget),
              }),
            );
          });
          districtOptions.forEach(function (opt) {
            if (!opt.pending) return;
            const pTarget = Math.max(1, Math.floor(Number(opt.foundation_level) || 1));
            progressRows.push(
              renderBuildingProgressBarMarkup(opt.kind, pTarget, {
                progressKey: "pending:" + opt.kind,
                label: buildingTierTitle(opt.kind, pTarget) + " · Lv." + String(pTarget),
                pending: true,
              }),
            );
          });
        }
        const sheetConstructionHtml = progressRows.length
          ? '<div class="sow-hud__building-progress">' + progressRows.join("") + "</div>"
          : "";
        const radiusPillHtml =
          isCityOverview && building.city_radius
            ? '<span class="sow-hud__city-radius-pill">' +
              escapeHudText(
                SOW_t("hud.city_radius_badge", {
                  radius: String(building.city_radius),
                }),
              ) +
              "</span>"
            : "";
        const closeBtnHtml =
          '<button type="button" class="sow-hud__close-btn sow-hud__sheet-btn sow-hud__building-card-close" data-command="close_map_context_menu" aria-label="Close">' + hudIcon("close", "sow-hud__close-icon") + "</button>";
        const upgradeAllBtnHtml =
          isCityOverview && building.upgrade_all_max
            ? '<button type="button" class="sow-hud__city-upgrade-all-btn" data-upgrade-city-all-max="' +
              String(building.building_id) +
              '">' +
              statusIcon("arrow-up", "sow-hud__building-upgrade-arrow") +
              '<span class="sow-hud__city-upgrade-all-label">' +
              escapeHudText(
                SOW_t("hud.city_upgrade_all_max") || "Upgrade All in Range",
              ) +
              ' <em data-upgrade-all-count></em></span>' +
              '<span class="sow-hud__building-upgrade-pill sow-hud__building-upgrade-cost">' +
              hudIcon("gold", "sow-hud__building-upgrade-meta-icon") +
              "<b data-upgrade-all-cost></b></span></button>"
            : "";
        const upgradeAllGlobalBtnHtml =
          isCityOverview && building.upgrade_all_global
            ? '<button type="button" class="sow-hud__city-upgrade-all-btn is-global" data-upgrade-all-max-global="1">' +
              statusIcon("arrow-up", "sow-hud__building-upgrade-arrow") +
              '<span class="sow-hud__city-upgrade-all-label">' +
              escapeHudText(SOW_t("hud.upgrade_all_max_global") || "MAX ALL") +
              " <em data-upgrade-all-count></em></span>" +
              '<span class="sow-hud__building-upgrade-pill sow-hud__building-upgrade-cost">' +
              hudIcon("gold", "sow-hud__building-upgrade-meta-icon") +
              "<b data-upgrade-all-cost></b></span></button>"
            : "";

        const cityDistrictsHtml =
          isCityOverview && (districtOptions.length > 0 || districts.length > 0)
            ? '<div class="sow-hud__city-districts-section">' +
              '<div class="sow-hud__city-districts-head">' +
              "<span>" +
              escapeHudText(SOW_t("hud.city_build_district")) +
              "</span>" +
              "</div>" +
              '<div class="sow-hud__city-district-build-grid">' +
              districtOptions
                .map(function (opt, idx) {
                  const hotkey = idx + 1;
                  const artLevel = Math.max(1, Math.floor(Number(opt.foundation_level) || 1));
                  return (
                    '<button type="button" class="sow-hud__city-district-btn" data-select-district="' +
                    escapeHudText(opt.kind) +
                    '" data-building-kind="' +
                    escapeHudText(opt.kind.toLowerCase()) +
                    '" data-art-level="' +
                    String(artLevel) +
                    '" data-city-id="' +
                    String(building.building_id) +
                    '" aria-keyshortcuts="' +
                    hotkey +
                    '">' +
                    buildingIcon(opt.kind, artLevel, "sow-hud__city-district-art") +
                    '<span class="sow-hud__city-district-name" data-district-name></span>' +
                    '<span class="sow-hud__city-district-meta">' +
                    '<span class="sow-hud__city-district-lvl-badge" data-district-level hidden></span>' +
                    '<span class="sow-hud__city-district-cost">' +
                    hudIcon("gold", "sow-hud__city-district-cost-icon") +
                    "<b data-district-cost></b></span></span>" +
                    '<span class="sow-hud__city-district-count" data-district-count hidden></span>' +
                    dockHotkey(hotkey) +
                    "</button>"
                  );
                })
                .join("") +
              "</div>" +
              (districts.length
                ? '<div class="sow-hud__city-districts-head is-built-head">' +
                  "<span>" +
                  escapeHudText(SOW_t("hud.city_districts_title")) +
                  " (" +
                  String(districts.length) +
                  ")</span>" +
                  upgradeAllBtnHtml +
                  upgradeAllGlobalBtnHtml +
                  "</div>" +
                  '<div class="sow-hud__city-district-list">' +
                  districts
                    .map(function (d) {
                      const dTarget = Math.max(1, Number(d.target_level) || Math.max(1, d.level));
                      const dVisualLevel = d.under_construction ? dTarget : Math.max(1, d.level);
                      const title = buildingTierTitle(d.kind, dVisualLevel);
                      const dLevelText = d.under_construction
                        ? d.level > 0 && dTarget > d.level
                          ? "Lv." + String(d.level) + " → Lv." + String(dTarget)
                          : "Lv." + String(dTarget)
                        : "Lv." + String(Math.max(1, d.level));
                      const maxBtnHtml =
                        d.upgrade && d.upgrade.max
                          ? '<button type="button" class="sow-hud__city-district-upgrade-btn is-max-offer" data-upgrade-building-max="' +
                            String(d.building_id) +
                            '">' +
                            '<span class="sow-hud__building-upgrade-cta">' +
                            '<span class="sow-hud__building-upgrade-label">' +
                            escapeHudText(SOW_t("hud.map_action_upgrade_max") || "Max") +
                            ' <em data-district-max-level>Lv.' +
                            String(d.upgrade.max.target_level) +
                            "</em></span></span>" +
                            '<span class="sow-hud__building-upgrade-meta">' +
                            '<span class="sow-hud__building-upgrade-pill sow-hud__building-upgrade-cost">' +
                            hudIcon("gold", "sow-hud__building-upgrade-meta-icon") +
                            "<b data-district-max-cost></b></span></span></button>"
                          : "";
                      // Same combo as the building card: Max principal, square +1 addon last.
                      const plusOneWideHtml = d.upgrade
                        ? '<button type="button" class="sow-hud__city-district-upgrade-btn" data-upgrade-building="' +
                          String(d.building_id) +
                          '">' +
                          '<span class="sow-hud__building-upgrade-cta">' +
                          statusIcon("arrow-up", "sow-hud__building-upgrade-arrow") +
                          '<span class="sow-hud__building-upgrade-label">Lv.' +
                          String(d.upgrade.next_level) +
                          "</span></span>" +
                          '<span class="sow-hud__building-upgrade-meta">' +
                          '<span class="sow-hud__building-upgrade-pill sow-hud__building-upgrade-cost">' +
                          hudIcon("gold", "sow-hud__building-upgrade-meta-icon") +
                          "<b data-district-upgrade-cost></b></span></span></button>"
                        : "";
                      const plusOneAddonHtml =
                        '<button type="button" class="sow-hud__city-district-upgrade-btn is-plus-one" data-upgrade-building="' +
                        String(d.building_id) +
                        '" aria-keyshortcuts="+">' +
                        '<span class="sow-hud__building-upgrade-cta">' +
                        '<span class="sow-hud__building-upgrade-label">+1</span></span>' +
                        '<span class="sow-hud__building-upgrade-meta">' +
                        '<span class="sow-hud__building-upgrade-pill sow-hud__building-upgrade-cost">' +
                        "<b data-district-upgrade-cost></b></span></span></button>";
                      const rightHtml = d.under_construction
                        ? '<span class="sow-hud__city-district-status is-building" data-district-timer></span>'
                        : d.upgrade
                          ? '<div class="sow-hud__city-district-actions">' +
                            maxBtnHtml +
                            (d.upgrade.max ? plusOneAddonHtml : plusOneWideHtml) +
                            "</div>"
                          : d.city_capped
                            ? '<span class="sow-hud__city-district-status is-capped">' +
                              escapeHudText(SOW_t("hud.city_capped_badge")) +
                              "</span>"
                            : '<span class="sow-hud__city-district-status is-max">MAX</span>';
                      return (
                        '<div class="sow-hud__city-district-row" data-district-row-id="' +
                        String(d.building_id) +
                        '" data-building-kind="' +
                        escapeHudText(d.kind.toLowerCase()) +
                        '">' +
                        buildingIcon(
                          d.kind,
                          dVisualLevel,
                          "sow-hud__city-district-row-icon",
                        ) +
                        '<div class="sow-hud__city-district-info">' +
                        '<strong class="sow-hud__city-district-name">' +
                        escapeHudText(title) +
                        "</strong>" +
                        '<span class="sow-hud__city-district-lvl">' +
                        escapeHudText(dLevelText) +
                        "</span>" +
                        "</div>" +
                        rightHtml +
                        "</div>"
                      );
                    })
                    .join("") +
                  "</div>"
                : "") +
              "</div>"
            : "";

        card.className = "sow-hud__building-card sow-era-scene" + (isCityOverview ? " is-city-overview" : "");
        card.innerHTML =
          '<div class="sow-hud__building-card-head">' +
          '<span class="sow-hud__building-card-thumb" aria-hidden="true">' +
          buildingIcon(kind, visualLevel, "sow-hud__building-card-art") +
          "</span>" +
          '<div class="sow-hud__building-card-identity">' +
          titleHtml +
          '<div class="sow-hud__city-badges">' +
          radiusPillHtml +
          '<span class="sow-hud__building-card-level' +
          (isMax ? " is-max" : upgrade ? " is-upgradable" : "") +
          '">' +
          levelBadgeHtml +
          "</span>" +
          "</div>" +
          "</div>" +
          wikiInfoButton("buildings#" + kind.toLowerCase()) +
          closeBtnHtml +
          "</div>" +
          '<div class="sow-hud__building-sheet-body">' +
          sheetConstructionHtml +
          chipsHtml +
          (isCityOverview
            ? footerHtml + cityDistrictsHtml
            : cityDistrictsHtml + footerHtml) +
          "</div>";
      }
      menu.replaceChildren(card);
      menu.dataset.renderKey = renderKey;
    }
    const buildingSession = session + ":" + kind;
    if (lastBuildingCardSession !== buildingSession) {
      lastBuildingCardSession = buildingSession;
      if (!isHudMotionReduced()) {
        if (mapMenuAnimTimer) window.clearTimeout(mapMenuAnimTimer);
        if (wasHiddenOrClosing) {
          menu.classList.add("is-building-entering");
        } else {
          menu.classList.remove("is-building-entering");
          window.requestAnimationFrame(function () {
            if (
              !menu.classList.contains("hidden") &&
              !menu.classList.contains("is-closing") &&
              menu.classList.contains("is-building-card")
            ) {
              menu.classList.add("is-building-entering");
            }
          });
        }
        mapMenuAnimTimer = window.setTimeout(function () {
          mapMenuAnimTimer = 0;
          menu.classList.remove("is-building-entering");
        }, 180);
      } else {
        menu.classList.remove("is-building-entering");
      }
    }

    patchBuildingDetailsCard(menu, building, hud.gold);
    return true;
  }

  function positionPlacementOverlay(
    overlay: HTMLElement,
    placement: HudBuildingPlacement,
  ): void {
    const viewport = window.visualViewport;
    const viewLeft = (viewport && viewport.offsetLeft) || 0;
    const viewTop = (viewport && viewport.offsetTop) || 0;
    const vw = (viewport && viewport.width) || window.innerWidth || 800;
    const vh = (viewport && viewport.height) || window.innerHeight || 600;
    const anchorX = Number.isFinite(Number(placement.anchor_x))
      ? Number(placement.anchor_x)
      : viewLeft + vw * 0.5;
    const anchorY = Number.isFinite(Number(placement.anchor_y))
      ? Number(placement.anchor_y)
      : viewTop + vh * 0.5;
    const clamp = (value: number, min: number, max: number) =>
      Math.min(Math.max(value, min), Math.max(min, max));

    // Batch DOM reads before writing arrow styles to avoid forced synchronous reflow
    const panel = hudRefs && hudRefs.placementPanel;
    const width = panel ? panel.offsetWidth || 230 : 230;
    const height = panel ? panel.offsetHeight || 96 : 96;
    const halfW = width * 0.5;
    const halfH = height * 0.5;

    // HUD surfaces the card must not land on: the dock and the top-left/top-right chrome.
    const blockers: DOMRect[] = [];
    if (hudRefs) {
      [
        hudRefs.dock,
        hudRefs.nameplate,
        hudRefs.topbar.querySelector<HTMLElement>(".sow-hud__status-right"),
      ].forEach(function (element) {
        if (!element || element.hidden || !element.getClientRects().length) return;
        const rect = element.getBoundingClientRect();
        if (rect.width > 0 && rect.height > 0) blockers.push(rect);
      });
    }

    // Position 4 arrows around the building footprint
    const arrows = placement.arrows;
    const refs = hudRefs && hudRefs.placementArrows;
    if (arrows && refs) {
      const minX = viewLeft + 20;
      const maxX = viewLeft + vw - 20;
      const minY = viewTop + 20;
      const maxY = viewTop + vh - 20;
      refs.up.style.left = clamp(arrows.up[0], minX, maxX).toFixed(1) + "px";
      refs.up.style.top = clamp(arrows.up[1], minY, maxY).toFixed(1) + "px";
      refs.right.style.left =
        clamp(arrows.right[0], minX, maxX).toFixed(1) + "px";
      refs.right.style.top =
        clamp(arrows.right[1], minY, maxY).toFixed(1) + "px";
      refs.down.style.left =
        clamp(arrows.down[0], minX, maxX).toFixed(1) + "px";
      refs.down.style.top = clamp(arrows.down[1], minY, maxY).toFixed(1) + "px";
      refs.left.style.left =
        clamp(arrows.left[0], minX, maxX).toFixed(1) + "px";
      refs.left.style.top = clamp(arrows.left[1], minY, maxY).toFixed(1) + "px";
    }

    if (!panel) return;

    // The card must never cover the building (the box the nudge arrows frame)
    // or the dock. Try below, above, right, left; on each side slide it along
    // the edge to stay on screen, and take the first spot that fits.
    const gap = 14;
    const margin = 10;
    const footprint = {
      left: arrows ? arrows.left[0] : anchorX - 48,
      right: arrows ? arrows.right[0] : anchorX + 48,
      top: arrows ? arrows.up[1] : anchorY - 48,
      bottom: arrows ? arrows.down[1] : anchorY + 48,
    };
    const minCX = viewLeft + halfW + margin;
    const maxCX = viewLeft + vw - halfW - margin;
    const minCY = viewTop + halfH + margin;
    const maxCY = viewTop + vh - halfH - margin;
    const overlaps = (
      cx: number,
      cy: number,
      box: { left: number; right: number; top: number; bottom: number },
    ) =>
      cx - halfW < box.right &&
      cx + halfW > box.left &&
      cy - halfH < box.bottom &&
      cy + halfH > box.top;
    const fits = (cx: number, cy: number) =>
      cx >= minCX - 0.5 &&
      cx <= maxCX + 0.5 &&
      cy >= minCY - 0.5 &&
      cy <= maxCY + 0.5 &&
      !overlaps(cx, cy, footprint) &&
      !blockers.some((rect) => overlaps(cx, cy, rect));
    const candidates: Array<{ side: string; x: number; y: number }> = [
      {
        side: "below",
        x: clamp(anchorX, minCX, maxCX),
        y: footprint.bottom + gap + halfH,
      },
      {
        side: "above",
        x: clamp(anchorX, minCX, maxCX),
        y: footprint.top - gap - halfH,
      },
      {
        side: "right",
        x: footprint.right + gap + halfW,
        y: clamp(anchorY, minCY, maxCY),
      },
      {
        side: "left",
        x: footprint.left - gap - halfW,
        y: clamp(anchorY, minCY, maxCY),
      },
    ];
    let chosen = candidates.find((c) => fits(c.x, c.y));
    if (!chosen) {
      // Nothing fits cleanly: take the side with the most room, clamped on screen.
      const room = {
        below: viewTop + vh - footprint.bottom,
        above: footprint.top - viewTop,
        right: viewLeft + vw - footprint.right,
        left: footprint.left - viewLeft,
      } as Record<string, number>;
      const best = candidates.reduce((a, b) => (room[b.side] > room[a.side] ? b : a));
      chosen = {
        side: best.side,
        x: clamp(best.x, minCX, maxCX),
        y: clamp(best.y, minCY, maxCY),
      };
    }
    panel.style.left = chosen.x.toFixed(1) + "px";
    panel.style.top = chosen.y.toFixed(1) + "px";
    panel.dataset.placement = chosen.side;
  }

  function renderPlacementPanel(
    placement: HudBuildingPlacement | null | undefined,
  ): boolean {
    const overlay = hudRefs && hudRefs.placementOverlay;
    const panel = hudRefs && hudRefs.placementPanel;
    if (!overlay || !panel) return false;
    if (!placement || placement.pending) {
      overlay.classList.add("hidden");
      if (panel.dataset.renderKey) panel.replaceChildren();
      panel.dataset.renderKey = "";
      delete panel.dataset.placement;
      return false;
    }

    const kind = String(placement.kind || "City");
    const level = Math.max(1, Number(placement.level) || 1);
    const tileIdx =
      placement.tile_idx != null ? String(placement.tile_idx) : "0";
    const canConfirm = Boolean(placement.can_confirm);
    const cost = Number(placement.cost || 0);
    const reasonKey = placement.reason || "";
    const traits = placement.site_traits || null;
    const traitsSig = traits
      ? [
          traits.coastal ? 1 : 0,
          traits.mountain_bonus ? 1 : 0,
          traits.forest_bonus ? 1 : 0,
          traits.too_close_to_city ? 1 : 0,
        ].join("")
      : "";
    const locale = window.SOW_LOCALE || "en";
    const renderKey = [
      locale,
      kind,
      level,
      tileIdx,
      canConfirm ? "1" : "0",
      String(cost),
      reasonKey,
      traitsSig,
    ].join(":");

    overlay.classList.remove("hidden");

    if (panel.dataset.renderKey !== renderKey) {
      const buildingTitle = buildingTierTitle(kind, level);
      const reason = reasonKey ? SOW_t(reasonKey) : null;
      const cancelLabel = SOW_t("lobbies.cancel");
      const buildLabel = SOW_t("hud.build_confirm");
      const traitPills: string[] = [];
      if (traits) {
        traitPills.push(
          '<span class="sow-hud__site-trait ' +
            (traits.coastal ? "is-pro" : "is-con") +
            '">' +
            escapeHudText(
              SOW_t(
                traits.coastal
                  ? "hud.site_trait_coastal"
                  : "hud.site_trait_landlocked",
              ),
            ) +
            "</span>",
        );
        if (traits.mountain_bonus) {
          traitPills.push(
            '<span class="sow-hud__site-trait is-pro">' +
              escapeHudText(SOW_t("hud.site_trait_mountain")) +
              "</span>",
          );
        }
        if (traits.forest_bonus) {
          traitPills.push(
            '<span class="sow-hud__site-trait">' +
              escapeHudText(SOW_t("hud.site_trait_forest")) +
              "</span>",
          );
        }
        if (traits.too_close_to_city) {
          traitPills.push(
            '<span class="sow-hud__site-trait is-con">' +
              escapeHudText(SOW_t("hud.site_trait_too_close")) +
              "</span>",
          );
        }
      }
      const traitsHtml = traitPills.length
        ? '<div class="sow-hud__site-traits">' + traitPills.join("") + "</div>"
        : "";

      panel.innerHTML =
        '<div class="sow-hud__placement-panel-head">' +
        '<span class="sow-hud__placement-panel-thumb" aria-hidden="true">' +
        buildingIcon(kind, level, "sow-hud__placement-panel-art") +
        "</span>" +
        '<div class="sow-hud__placement-panel-identity">' +
        '<strong class="sow-hud__placement-panel-title">' +
        escapeHudText(buildingTitle) +
        "</strong>" +
        (reason
          ? '<span class="sow-hud__placement-panel-reason">' +
            escapeHudText(reason) +
            "</span>"
          : '<span class="sow-hud__placement-panel-cost">' +
            hudIcon("gold", "sow-hud__inline-icon") +
            " <b>" +
            formatHudMetric(Math.max(0, Math.ceil(Number(cost) || 0))) +
            "</b></span>") +
        traitsHtml +
        "</div>" +
        "</div>" +
        '<div class="sow-hud__placement-panel-controls">' +
        '<button type="button" class="sow-hud__placement-action-btn is-cancel" data-placement-action="cancel" aria-label="' +
        escapeHudText(cancelLabel) +
        '">' +
        '<span class="sow-hud__placement-btn-icon" aria-hidden="true">✕</span>' +
        "<span>" +
        escapeHudText(cancelLabel) +
        "</span>" +
        "</button>" +
        '<button type="button" class="sow-hud__placement-action-btn is-confirm' +
        (canConfirm ? "" : " is-disabled") +
        '" data-placement-action="confirm"' +
        (canConfirm ? "" : " disabled") +
        ' aria-label="' +
        escapeHudText(buildLabel) +
        '">' +
        '<span class="sow-hud__placement-btn-icon" aria-hidden="true">✓</span>' +
        "<span>" +
        escapeHudText(buildLabel) +
        "</span>" +
        "</button>" +
        "</div>";
      panel.dataset.renderKey = renderKey;
    }

    positionPlacementOverlay(overlay, placement);
    return true;
  }

  const activeCelebrations: Set<string> = new Set();

  function renderWorldBuildingCelebrations(
    items: HudBuildingCelebrationItem[] | null | undefined,
  ): void {
    const overlay = hudRefs && hudRefs.worldCelebrationsOverlay;
    if (!overlay || !items || items.length === 0) return;

    const isMobileCoarse = Boolean(
      window.matchMedia && window.matchMedia("(hover: none) and (pointer: coarse)").matches,
    );
    const maxConcurrent = isMobileCoarse ? 3 : 8;
    const offsets = isMobileCoarse
      ? [
          [-28, -28, 0],
          [28, -28, 40],
          [0, -44, 80],
        ]
      : [
          [-30, -32, 0],
          [30, -30, 40],
          [-18, -48, 80],
          [18, -46, 60],
          [-38, -14, 100],
          [38, -16, 90],
        ];

    for (let i = 0; i < items.length; i++) {
      if (activeCelebrations.size >= maxConcurrent) break;
      const item = items[i];
      const celebrationKey = item.tile_idx + ":" + item.level;
      if (activeCelebrations.has(celebrationKey) || item.visible === false) {
        continue;
      }
      activeCelebrations.add(celebrationKey);

      const container = document.createElement("div");
      container.className = "sow-hud__world-celebration";
      container.style.transform =
        "translate3d(" +
        item.screen_x.toFixed(1) +
        "px, " +
        item.screen_y.toFixed(1) +
        "px, 0) translate(-50%, -50%)";

      let sparklesHtml = "";
      for (let j = 0; j < offsets.length; j++) {
        const [dx, dy, delay] = offsets[j];
        sparklesHtml +=
          '<span class="sow-hud__celebration-sparkle" style="--dx:' +
          dx +
          "px;--dy:" +
          dy +
          "px;--delay:" +
          delay +
          'ms;"></span>';
      }

      container.innerHTML =
        '<span class="sow-hud__celebration-ring"></span>' +
        sparklesHtml +
        '<div class="sow-hud__celebration-badge">' +
        '<span class="sow-hud__celebration-badge-thumb" aria-hidden="true">' +
        buildingIcon(
          item.kind,
          Math.max(1, item.level),
          "sow-hud__celebration-badge-art",
        ) +
        "</span>" +
        '<b class="sow-hud__celebration-badge-text">LV ' +
        item.level +
        "</b>" +
        "</div>";

      overlay.appendChild(container);

      setTimeout(function () {
        container.remove();
        activeCelebrations.delete(celebrationKey);
      }, 1200);
    }
  }

  // Slot priorities preserve clockwise order from the top in each view.
  const RING_HOLD_MS = 600;
  const RING_HUB_RADIUS = 19;
  const RING_INNER_RADIUS = 21;
  const RING_OUTER_RADIUS = 48;
  const RING_ICON_RADIUS = 34.5;
  const RING_ROOT_SLOTS: Record<string, number> = {
    attack: 0,
    betray: 0,
    spawn: 0,
    upgrade_structure: 0,
    build: 0,
    fleet: 1,
    nuke: 2,
    airdrop: 6,
    alliance: 3,
    send: 4,
    request: 5,
    request_allies: 4,
    emote: 5,
  };
  const RING_BUILD_SLOTS: Record<string, number> = {
    build_city: 0,
    build_farm: 1,
    build_factory: 2,
    build_trading_post: 3,
    build_port: 4,
    build_tower: 5,
    build_military_camp: 6,
    build_sam: 7,
    build_missile_silo: 8,
  };
  const RING_EMOTE_SLOTS: Record<string, number> = {
    greet: 0,
    celebrate: 1,
    threat: 2,
    help: 3,
  };
  const RING_ACCENTS: Record<string, string> = {
    attack: "red",
    betray: "red",
    nuke: "red",
    airdrop: "red",
    spawn: "green",
    alliance: "green",
    send: "green",
    request: "green",
    request_allies: "green",
    fleet: "cyan",
  };
  const RING_HOLD_ACTIONS: Record<string, boolean> = {};
  const FACE_EXPRESSIONS: readonly string[] = [
    "happy",
    "calm",
    "fear",
    "angry",
  ];

  function ringSlots(
    mapMenu: HudMapMenu,
    items: HudMapMenuItem[],
    hud: HudRingState,
  ): RingSlot[] {
    const slots: RingSlot[] = [];
    if (mapMenuView === "emote") {
      (window.SOW_EMOTE_CATALOG?.emotes || []).forEach(function (definition) {
        const index = RING_EMOTE_SLOTS[definition.kind];
        if (index != null)
          slots[index] = { type: "emote", definition: definition };
      });
      return slots.filter(Boolean);
    }
    if (mapMenuView === "build") {
      items.forEach(function (item) {
        const index = RING_BUILD_SLOTS[item.action];
        if (index != null)
          slots[index] = { type: "action", item: item, presentation: null };
      });
      return slots.filter(Boolean);
    }
    items.forEach(function (item) {
      if (RING_BUILD_SLOTS[item.action] != null)
        slots[0] = { type: "group", group: "build" };
      else if (item.action === "emote")
        slots[5] = { type: "group", group: "emote" };
      else if (RING_ROOT_SLOTS[item.action] != null) {
        slots[RING_ROOT_SLOTS[item.action]] = {
          type: "action",
          item: item,
          presentation:
            item.action === "alliance" && mapMenu.alliance_state
              ? allianceActionLabels[mapMenu.alliance_state]
              : null,
        };
      }
    });
    return slots.filter(Boolean);
  }

  function ringSlotIdentity(slot: RingSlot): string {
    if (slot.type === "action") return slot.item.action;
    if (slot.type === "group") return "group:" + slot.group;
    return "emote:" + slot.definition.kind;
  }

  function ringSlotAccent(slot: RingSlot): string {
    if (slot.type === "action")
      return RING_ACCENTS[slot.item.action] || "gold";
    return "gold";
  }

  function ringSlotLabel(slot: RingSlot): string {
    if (slot.type === "action")
      return slot.presentation
        ? SOW_t(slot.presentation.key)
        : mapLabel(slot.item.action);
    if (slot.type === "group")
      return SOW_t(
        slot.group === "emote"
          ? "hud.map_action_emote"
          : "hud.map_action_build",
      );
    return SOW_t(slot.definition.menu_key);
  }

  function emoteCooldownSeconds(): number {
    const server = Number(hudState?.hud?.emote_cooldown_seconds || 0);
    const local = Math.max(
      0,
      Math.ceil((localEmoteCooldownUntil - performance.now()) / 1000),
    );
    const seconds = Math.max(Number.isFinite(server) ? server : 0, local);
    if (!seconds && localEmoteLocked) {
      localEmoteSendsInCycle = 0;
      localEmoteLocked = false;
    }
    return seconds;
  }

  function emoteCooldownFillDurationMs(): number {
    const local = Math.max(
      0,
      localEmoteCooldownUntil - performance.now(),
    );
    if (local > 0) return local;
    const server = Number(hudState?.hud?.emote_cooldown_seconds || 0);
    return Math.max(1, Number.isFinite(server) ? server * 1000 : 1);
  }

  function emoteCycleLocked(): boolean {
    return Boolean(hudState?.hud?.emote_locked) || localEmoteLocked;
  }

  function emoteCooldownLabel(seconds = emoteCooldownSeconds()): string {
    return SOW_t("hero_emotes.cooldown_eta", { seconds: String(seconds) });
  }

  function ringSlotDisabled(slot: RingSlot): boolean {
    if (slot.type === "emote") return emoteCooldownSeconds() > 0;
    return Boolean(
      slot.type === "action" &&
      (slot.item.disabled || slot.presentation?.disabled),
    );
  }

  function ringSlotReason(
    slot: RingSlot,
    availableGold: number | undefined,
  ): string {
    if (slot.type === "action") return mapActionReason(slot.item, availableGold);
    if (slot.type === "emote") {
      const cooldown = emoteCooldownSeconds();
      if (cooldown > 0) return emoteCooldownLabel(cooldown);
    }
    return "";
  }

  function ringSlotDetail(
    slot: RingSlot,
    availableGold: number | undefined,
  ): string {
    if (slot.type !== "action" && slot.type !== "emote") return "";
    const reason = ringSlotReason(slot, availableGold);
    if (reason) return escapeHudText(reason);
    if (slot.type !== "action") return "";
    const parts = [];
    if (slot.item.level != null)
      parts.push("Lv " + slot.item.level + " → " + (slot.item.level + 1));
    if (slot.item.cost != null)
      parts.push(
        hudIcon("gold", "sow-hud__ring-readout-icon") +
          escapeHudText(formatHudMetric(Math.ceil(slot.item.cost))),
      );
    return parts.join(" · ");
  }

  function ringPoint(angle: number, radius: number): string {
    const radians = (angle * Math.PI) / 180;
    return (
      (50 + Math.sin(radians) * radius).toFixed(2) +
      " " +
      (50 - Math.cos(radians) * radius).toFixed(2)
    );
  }

  function ringSectorMarkup(slot: RingSlot, index: number, span: number): string {
    const largeArc = span > 180 ? "1" : "0";
    const start = index * span - span / 2 + 1.6;
    const end = index * span + span / 2 - 1.6;
    const wedge =
      "M" +
      ringPoint(start, RING_OUTER_RADIUS) +
      " A" +
      RING_OUTER_RADIUS +
      " " +
      RING_OUTER_RADIUS +
      " 0 " +
      largeArc +
      " 1 " +
      ringPoint(end, RING_OUTER_RADIUS) +
      " L" +
      ringPoint(end, RING_INNER_RADIUS) +
      " A" +
      RING_INNER_RADIUS +
      " " +
      RING_INNER_RADIUS +
      " 0 " +
      largeArc +
      " 0 " +
      ringPoint(start, RING_INNER_RADIUS) +
      " Z";
    const rimRadius = RING_OUTER_RADIUS - 1.6;
    const rim =
      "M" +
      ringPoint(start + 1, rimRadius) +
      " A" +
      rimRadius +
      " " +
      rimRadius +
      " 0 " +
      largeArc +
      " 1 " +
      ringPoint(end - 1, rimRadius);
    return (
      '<g class="sow-hud__ring-sector" data-slot="' +
      index +
      '" data-accent="' +
      ringSlotAccent(slot) +
      '">' +
      '<path class="sow-hud__ring-wedge" d="' +
      wedge +
      '"/>' +
      '<path class="sow-hud__ring-rim" d="' +
      rim +
      '" pathLength="1"/><path class="sow-hud__ring-hold" d="' +
      rim +
      '" pathLength="1"/>' +
      "</g>"
    );
  }

  function ringFace(expression: string): HTMLElement {
    const slug = hudState?.hud?.player_art_slug;
    const face = document.createElement("span");
    face.className = "sow-hud__ring-face";
    face.innerHTML = hudIcon("ring_emote", "sow-hud__ring-icon");
    if (!FACE_EXPRESSIONS.includes(expression) || !slug) return face;
    const image = document.createElement("img");
    image.alt = "";
    image.onerror = function () {
      this.remove();
    };
    setAvatarImage(
      image,
      avatarAssetUrl(avatarPortraitPath(slug, expression as AvatarExpression)),
    );
    face.appendChild(image);
    return face;
  }

  function ringSlotIcon(slot: RingSlot, mapMenu: HudMapMenu): HTMLElement {
    if (slot.type === "emote") return ringFace(slot.definition.expression);
    const title = document.createElement("span");
    if (slot.type === "group")
      title.innerHTML = hudIcon(
        slot.group === "emote" ? "ring_emote" : "ring_build",
        "sow-hud__ring-icon",
      );
    else {
      const action = slot.item.action;
      const icon =
        slot.presentation?.icon || mapActionLabels[action]?.icon || "plus";
      let building =
        RING_BUILD_SLOTS[action] != null
          ? buildingIcon(
              action.slice(6).replace(/_/g, ""),
              1,
              "sow-hud__building-icon sow-hud__ring-icon",
            )
          : "";
      if (action === "upgrade_structure" && mapMenu.building)
        building = buildingIcon(
          mapMenu.building.kind,
          mapMenu.building.level,
          "sow-hud__building-icon sow-hud__ring-icon",
        );
      title.innerHTML =
        building ||
        (icon === "request" || icon === "traitor"
          ? renderStatusIcon(icon, "sow-hud__ring-icon")
          : hudIcon(icon, "sow-hud__ring-icon"));
    }
    return title;
  }

  function emoteRefillIndicator(className: string): SVGSVGElement {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.classList.add(className);
    svg.setAttribute("viewBox", "0 0 100 100");
    svg.setAttribute("aria-hidden", "true");
    for (const [name, pathLength] of [
      ["track", false],
      ["progress", true],
    ] as const) {
      const circle = document.createElementNS(
        "http://www.w3.org/2000/svg",
        "circle",
      );
      circle.setAttribute(
        "class",
        "sow-hud__emote-refill-" + name,
      );
      circle.setAttribute("cx", "50");
      circle.setAttribute("cy", "50");
      circle.setAttribute("r", "46");
      if (pathLength) circle.setAttribute("pathLength", "1");
      svg.appendChild(circle);
    }
    return svg;
  }

  function ringSlotButton(
    slot: RingSlot,
    index: number,
    span: number,
    mapMenu: HudMapMenu,
  ): HTMLButtonElement {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "sow-hud__ring-slot";
    button.dataset.slot = String(index);
    button.dataset.accent = ringSlotAccent(slot);
    button.setAttribute("role", "menuitem");
    const angle = (index * span * Math.PI) / 180;
    button.style.left =
      (50 + Math.sin(angle) * RING_ICON_RADIUS).toFixed(2) + "%";
    button.style.top =
      (50 - Math.cos(angle) * RING_ICON_RADIUS).toFixed(2) + "%";
    button.style.setProperty("--slot-angle", index * span + "deg");
    button.style.setProperty("--slot-index", String(index));
    if (slot.type === "action") {
      button.dataset.mapAction = slot.item.action;
      if (RING_HOLD_ACTIONS[slot.item.action]) button.dataset.ringHold = "true";
      if (slot.presentation && slot.presentation.state)
        button.dataset.allianceState = slot.presentation.state;
    } else if (slot.type === "group") button.dataset.mapGroup = slot.group;
    else button.dataset.emoteKind = slot.definition.kind;
    const icon = ringSlotIcon(slot, mapMenu);
    icon.classList.add("sow-hud__map-action-title");
    button.appendChild(icon);
    if (slot.type === "emote")
      button.appendChild(
        emoteRefillIndicator("sow-hud__ring-slot-emote-refill"),
      );
    if (slot.type === "action" && slot.item.action === "alliance") {
      const eta = document.createElement("span");
      eta.className = "sow-hud__ring-slot-eta";
      eta.setAttribute("role", "timer");
      eta.hidden = true;
      button.appendChild(eta);
    }
    const badge = document.createElement("span");
    badge.className = "sow-hud__ring-badge";
    badge.setAttribute("aria-hidden", "true");
    button.appendChild(badge);
    return button;
  }

  function ringHub(mapMenu: HudMapMenu): HTMLElement {
    let hub;
    if (mapMenuView === "root") {
      hub = document.createElement("span");
      if (mapMenu.target_avatar) {
        const image = document.createElement("img");
        image.className = "sow-hud__ring-portrait";
        image.alt = "";
        const emblem = document.createElement("span");
        emblem.className = "sow-hud__ring-emblem";
        bindAvatarFallback(image);
        renderAvatarIdentity(image, emblem, mapMenu.target_avatar);
        hub.append(image, emblem);
      } else hub.innerHTML = hudIcon("home", "sow-hud__ring-icon");
    } else {
      hub = document.createElement("button");
      hub.type = "button";
      hub.dataset.mapBack = "true";
      hub.setAttribute("aria-label", SOW_t("hud.map_action_back"));
      hub.innerHTML =
        hudIcon(
          mapMenuView === "emote" ? "ring_emote" : "ring_build",
          "sow-hud__ring-icon",
        ) + '<span class="sow-hud__ring-back" aria-hidden="true"></span>';
      if (mapMenuView === "emote") {
        const eta = document.createElement("span");
        eta.className = "sow-hud__ring-emote-eta";
        eta.setAttribute("aria-hidden", "true");
        eta.hidden = true;
        eta.innerHTML =
          hudIcon("clock", "sow-hud__ring-emote-clock") +
          '<b class="sow-hud__ring-emote-seconds"></b>';
        const charges = document.createElement("span");
        charges.className = "sow-hud__ring-emote-charges";
        for (let index = 0; index < LOCAL_EMOTE_CYCLE_SIZE; index++) {
          const charge = document.createElement("i");
          charge.className = "sow-hud__ring-emote-charge";
          charges.appendChild(charge);
        }
        eta.appendChild(charges);
        hub.appendChild(
          emoteRefillIndicator("sow-hud__ring-emote-refill"),
        );
        hub.appendChild(eta);
      }
    }
    hub.className = "sow-hud__ring-hub";
    hub.dataset.relation = mapMenu.relation || "neutral";
    return hub;
  }

  function ringTargetSummaryMarkup(
    info: NonNullable<HudMapMenu["target_info"]>,
    includeEra = true,
  ): string {
    const metric = (label: string, icon: string, value: string) =>
      '<span title="' +
      esc(label) +
      '" aria-label="' +
      esc(label + " " + value) +
      '">' +
      icon +
      "<b>" +
      esc(value) +
      "</b></span>";
    const metrics = [
      metric(
        SOW_t("hud.territory"),
        territoryHudIcon("sow-hud__ring-target-icon"),
        Math.round((info.territory_pct || 0) * 100) + "%",
      ),
      metric(
        SOW_t("hud.troops"),
        hudIcon("troops", "sow-hud__ring-target-icon"),
        formatCompactHudMetric(Math.floor(info.troops || 0)),
      ),
      metric(
        SOW_t("hud.gold"),
        '<img class="sow-hud__ring-target-icon sow-hud__currency-icon sow-hud__currency-icon--gold" src="' +
          currencyAsset("gold") +
          '" alt="" aria-hidden="true">',
        formatHudMetric(Math.floor(info.gold || 0)),
      ),
    ];
    if (
      includeEra &&
      typeof info.era_index === "number" &&
      info.era_index >= 0
    ) {
      const era = eraName(info.era_index, window.SOW_LOCALE || "en");
      metrics.push(
        metric(era, hudIcon("upgrade", "sow-hud__ring-target-icon"), era),
      );
    }
    return metrics.join("");
  }

  function hideMobileEntitySummary(): void {
    if (!hudRefs || !supportsTouchHud()) return;
    const card = hudRefs.hoverCard;
    // The radial is an overlay on touch layouts and its CSS hides the hover
    // card. Keep target stats in the radial readout instead of moving them
    // here based on stale data-overlay-open from the previous HUD render.
    card.classList.remove("is-mobile-summary");
    card.classList.add("hidden");
    card.setAttribute("aria-hidden", "true");
    if (hudRefs.mobileHoverMetrics.innerHTML) {
      hudRefs.mobileHoverMetrics.innerHTML = "";
    }
  }

  function renderRingTargetSummary(mapMenu: HudMapMenu): boolean {
    const summary = ring.targetSummary;
    if (!summary) return false;
    const info =
      supportsTouchHud() &&
      mapMenu.open &&
      mapMenu.view === "radial" &&
      Number(mapMenu.target_player_id) > 0
        ? mapMenu.target_info
        : null;
    if (supportsTouchHud()) hideMobileEntitySummary();
    const hidden = !info;
    const html = info ? ringTargetSummaryMarkup(info) : "";
    let changed = false;
    if (summary.hidden !== hidden) {
      summary.hidden = hidden;
      changed = true;
    }
    if (summary.innerHTML !== html) {
      summary.innerHTML = html;
      changed = true;
    }
    if (changed) ring.positionMetricsDirty = true;
    return changed;
  }

  function renderRingReadout(): boolean {
    const readout = ring.readout;
    if (!readout) return false;
    const hud: HudRingState = hudState?.hud || {};
    const mapMenu = hud.map_menu || {};
    const slot = ring.hot >= 0 ? ring.slots[ring.hot] : null;
    let title, detail;
    if (slot) {
      title = ringSlotLabel(slot);
      detail = ringSlotDetail(slot, hud.gold);
      if (slot.type === "emote" && emoteCooldownSeconds() > 0)
        detail = escapeHudText(emoteCooldownLabel());
    } else if (mapMenuView !== "root") {
      title = SOW_t(
        mapMenuView === "emote"
          ? "hud.map_action_emote"
          : "hud.map_action_build",
      );
      detail =
        mapMenuView === "emote" && emoteCooldownSeconds() > 0
          ? escapeHudText(emoteCooldownLabel())
          : "";
    } else {
      const relation =
        mapMenu.relation === "teammate"
          ? ""
          : SOW_t("hud.map_relation_" + (mapMenu.relation || "neutral"));
      title = mapMenu.target_name || relation;
      detail = mapMenu.alliance_state === "pending"
        ? escapeHudText(SOW_t("hud.map_action_alliance_pending"))
        : relation && title !== relation ? escapeHudText(relation) : "";
    }
    const state = slot
      ? ringSlotDisabled(slot)
        ? "blocked"
        : "action"
      : "target";
    const titleNode = ring.readoutTitle;
    const detailNode = ring.readoutDetail;
    if (!titleNode || !detailNode) return false;
    let changed = false;
    if (readout.dataset.state !== state) {
      readout.dataset.state = state;
      changed = true;
    }
    if (titleNode.textContent !== title) {
      titleNode.textContent = title;
      changed = true;
    }
    if (detailNode.innerHTML !== detail) {
      detailNode.innerHTML = detail;
      changed = true;
    }
    if (detailNode.hidden !== !detail) {
      detailNode.hidden = !detail;
      changed = true;
    }
    if (changed) ring.positionMetricsDirty = true;
    return changed;
  }

  function buildRing(
    menu: HTMLElement,
    slots: RingSlot[],
    mapMenu: HudMapMenu,
    hud: HudRingState,
  ): void {
    menu.replaceChildren();
    menu.dataset.level = mapMenuView;
    menu.style.setProperty("--ring-hold-ms", RING_HOLD_MS + "ms");
    const readout = document.createElement("div");
    readout.className = "sow-hud__ring-readout";
    readout.setAttribute("aria-live", "polite");
    readout.append(
      document.createElement("strong"),
      document.createElement("small"),
    );
    const targetSummary = document.createElement("div");
    targetSummary.className = "sow-hud__ring-target-summary";
    targetSummary.hidden = true;
    readout.appendChild(targetSummary);
    const span = 360 / slots.length;
    const radial = document.createElement("div");
    radial.className = "sow-hud__map-radial";
    radial.innerHTML =
      '<svg class="sow-hud__ring-art" viewBox="0 0 100 100" aria-hidden="true">' +
      '<defs>' +
      '<radialGradient id="sow-ring-sheen" cx="50" cy="50" r="50" gradientUnits="userSpaceOnUse">' +
      '<stop offset="0.38" stop-color="#fff" stop-opacity="0"/>' +
      '<stop offset="0.82" stop-color="#fff" stop-opacity="0.045"/>' +
      '<stop offset="0.96" stop-color="#fff" stop-opacity="0.095"/>' +
      '<stop offset="1" stop-color="#fff" stop-opacity="0"/>' +
      '</radialGradient>' +
      '<radialGradient id="sow-ring-depth" cx="50" cy="44" r="52" gradientUnits="userSpaceOnUse">' +
      '<stop offset="0" stop-color="#1c202a" stop-opacity="0.96"/>' +
      '<stop offset="0.68" stop-color="#0b0d12" stop-opacity="0.96"/>' +
      '<stop offset="1" stop-color="#06070a" stop-opacity="0.98"/>' +
      "</radialGradient>" +
      "</defs>" +
      '<circle class="sow-hud__ring-bezel" cx="50" cy="50" r="49.5"/>' +
      '<circle class="sow-hud__ring-compass" cx="50" cy="50" r="48.2"/>' +
      slots.map((slot, index) => ringSectorMarkup(slot, index, span)).join("") +
      '<circle class="sow-hud__ring-sheen" cx="50" cy="50" r="' +
      RING_OUTER_RADIUS +
      '" fill="url(#sow-ring-sheen)"/>' +
      '<circle class="sow-hud__ring-hub-plate" cx="50" cy="50" r="' +
      RING_HUB_RADIUS +
      '"/>' +
      '<circle class="sow-hud__ring-hub-trim" cx="50" cy="50" r="' +
      (RING_HUB_RADIUS - 1.6).toFixed(1) +
      '"/></svg>';
    slots.forEach(function (slot, index) {
      radial.appendChild(ringSlotButton(slot, index, span, mapMenu));
    });
    radial.appendChild(ringHub(mapMenu));
    const tether = document.createElement("span");
    tether.className = "sow-hud__ring-tether";
    tether.setAttribute("aria-hidden", "true");
    menu.append(readout, radial, tether);
    ring.radial = radial;
    ring.readout = readout;
    ring.readoutTitle = readout.querySelector<HTMLElement>("strong");
    ring.readoutDetail = readout.querySelector<HTMLElement>("small");
    ring.targetSummary = targetSummary;
    ring.hub = radial.querySelector<HTMLElement>(".sow-hud__ring-hub");
    ring.portrait = radial.querySelector<HTMLImageElement>(
      ".sow-hud__ring-portrait",
    );
    ring.emblem = radial.querySelector<HTMLElement>(".sow-hud__ring-emblem");
    ring.buttons = Array.from(
      radial.querySelectorAll<HTMLButtonElement>(".sow-hud__ring-slot"),
    );
    ring.sectors = Array.from(
      radial.querySelectorAll<HTMLElement>(".sow-hud__ring-sector"),
    );
    ring.badges = ring.buttons.map(function (button) {
      return button.querySelector<HTMLElement>(".sow-hud__ring-badge");
    });
    ring.etas = ring.buttons.map(function (button) {
      return button.querySelector<HTMLElement>(".sow-hud__ring-slot-eta");
    });
    ring.radialRect = null;
    ring.geometryAnimatedUntil = performance.now() + (isHudMotionReduced() ? 0 : 145);
    ring.positionKey = "";
    ring.positionMetricsDirty = true;
    ring.positionX = null;
    ring.positionY = null;
    ring.positionViewportWidth = -1;
    ring.positionViewportHeight = -1;
  }

  // Live values (cost, reason, countdown) patch the built ring in place, so a
  // ticking timer never rebuilds it and hover/focus survive.
  function patchRing(
    menu: HTMLElement,
    slots: RingSlot[],
    availableGold: number | undefined,
    targetAvatar: HudAvatarIdentity | null | undefined = undefined,
  ): void {
    if (ring.portrait && ring.emblem)
      renderAvatarIdentity(ring.portrait, ring.emblem, targetAvatar);
    const mapMenu: HudMapMenu = hudState?.hud?.map_menu || {};
    renderRingTargetSummary(mapMenu);
    if (ring.hub) {
      const relation = mapMenu.relation || "neutral";
      if (ring.hub.dataset.relation !== relation)
        ring.hub.dataset.relation = relation;
      if (mapMenuView === "emote") {
        const cooldown = emoteCooldownSeconds();
        const wasCooling = ring.hub.classList.contains(
          "has-emote-cooldown",
        );
        if (cooldown > 0 && !wasCooling)
          ring.hub.style.setProperty(
            "--emote-recharge-duration",
            emoteCooldownFillDurationMs() + "ms",
          );
        const eta = ring.hub.querySelector<HTMLElement>(
          ".sow-hud__ring-emote-eta",
        );
        if (eta) {
          eta.hidden = cooldown <= 0;
          const seconds = eta.querySelector<HTMLElement>(
            ".sow-hud__ring-emote-seconds",
          );
          if (seconds && seconds.textContent !== String(cooldown))
            seconds.textContent = String(cooldown);
          const usedCharges = emoteCycleLocked()
            ? LOCAL_EMOTE_CYCLE_SIZE
            : localEmoteSendsInCycle;
          eta
            .querySelectorAll<HTMLElement>(".sow-hud__ring-emote-charge")
            .forEach(function (charge, index) {
              charge.classList.toggle("is-spent", index < usedCharges);
            });
        }
        ring.hub.classList.toggle("has-emote-cooldown", cooldown > 0);
        if (ring.hub instanceof HTMLButtonElement) {
          const label = cooldown > 0
            ? emoteCooldownLabel(cooldown) + ". " + SOW_t("hud.map_action_back")
            : SOW_t("hud.map_action_back");
          if (ring.hub.getAttribute("aria-label") !== label)
            ring.hub.setAttribute("aria-label", label);
        }
      }
    }
    const seconds = Number(mapMenu.alliance_remaining_seconds);
    const pendingRequest =
      mapMenu.alliance_state === "pending" && mapMenu.relation !== "ally";
    const allianceTimed =
      (pendingRequest || mapMenu.relation === "ally") &&
      Number.isFinite(seconds) &&
      seconds > 0;
    const allianceEtaText = allianceTimed ? formatAllianceCountdown(seconds) : "";
    slots.forEach(function (slot, index) {
      const button = ring.buttons[index];
      if (!button) return;
      if (slot.type === "action" && slot.item.action === "alliance") {
        button.classList.toggle("has-eta", allianceTimed);
        const etaNode = ring.etas[index];
        if (etaNode) {
          if (etaNode.hidden !== !allianceTimed) etaNode.hidden = !allianceTimed;
          if (etaNode.textContent !== allianceEtaText)
            etaNode.textContent = allianceEtaText;
        }
      }
      const disabled = ringSlotDisabled(slot);
      if (slot.type === "emote") {
        const wasCooling = button.classList.contains(
          "has-emote-cooldown",
        );
        if (disabled && !wasCooling)
          button.style.setProperty(
            "--emote-recharge-duration",
            emoteCooldownFillDurationMs() + "ms",
          );
        button.classList.toggle("has-emote-cooldown", disabled);
      }
      const name = ringSlotLabel(slot);
      const reason = ringSlotReason(slot, availableGold);
      const accessibleLabel = reason ? name + ". " + reason : name;
      const nativelyDisabled = disabled && slot.type !== "emote";
      if (button.disabled !== nativelyDisabled) button.disabled = nativelyDisabled;
      const ariaDisabled = String(disabled);
      if (button.getAttribute("aria-disabled") !== ariaDisabled)
        button.setAttribute("aria-disabled", ariaDisabled);
      if (button.getAttribute("aria-label") !== accessibleLabel)
        button.setAttribute("aria-label", accessibleLabel);
      let blocked = "";
      if (slot.type === "action" && slot.item.disabled && !slot.presentation?.disabled)
        blocked =
          slot.item.reason_seconds != null
            ? "clock"
            : slot.item.reason_key
              ? "lock"
              : "gold";
      else if (slot.type === "emote" && disabled) blocked = "clock";
      if (button.dataset.blocked !== blocked) {
        button.dataset.blocked = blocked;
        const badge = ring.badges[index];
        if (badge)
          badge.innerHTML = blocked
            ? hudIcon(blocked, "sow-hud__ring-badge-icon")
            : "";
      }
      const sector = ring.sectors[index];
      if (sector) sector.classList.toggle("is-disabled", disabled);
    });
    ring.slots = slots;
    renderRingReadout();
  }

  function positionRing(menu: HTMLElement, mapMenu: HudMapMenu): void {
    const x = Number(mapMenu.x || 0);
    const y = Number(mapMenu.y || 0);
    const viewportWidth = window.innerWidth;
    const viewportHeight = window.innerHeight;
    const positionKey =
      x + ":" + y + ":" + viewportWidth + ":" + viewportHeight;
    if (ring.positionKey === positionKey && !ring.positionMetricsDirty) return;
    const viewportChanged =
      ring.positionViewportWidth !== viewportWidth ||
      ring.positionViewportHeight !== viewportHeight;
    if (ring.positionMetricsDirty) {
      ring.positionHalf = menu.offsetWidth * 0.5;
      ring.readoutSpace = ring.readout ? ring.readout.offsetHeight + 10 : 0;
      ring.positionMetricsDirty = false;
    }
    const half = ring.positionHalf;
    const minX = half + 8;
    const minY = half + 8;
    const maxX = Math.max(minX, viewportWidth - half - 8);
    const maxY = Math.max(minY, viewportHeight - half - 8);
    const left = Math.min(Math.max(x, minX), maxX);
    const top = Math.min(Math.max(y, minY), maxY);
    const leftValue = left.toFixed(1) + "px";
    const topValue = top.toFixed(1) + "px";
    const moved = ring.positionX !== left || ring.positionY !== top;
    if (viewportChanged) ring.radialRect = null;
    if (moved) {
      menu.style.setProperty("--ring-x", leftValue);
      menu.style.setProperty("--ring-y", topValue);
      if (
        ring.radialRect &&
        !viewportChanged &&
        ring.positionX != null &&
        ring.positionY != null
      ) {
        ring.radialRect.left += left - ring.positionX;
        ring.radialRect.top += top - ring.positionY;
      } else {
        ring.radialRect = null;
      }
    }
    ring.positionX = left;
    ring.positionY = top;
    ring.positionViewportWidth = viewportWidth;
    ring.positionViewportHeight = viewportHeight;
    const readoutSide = top - half - ring.readoutSpace < 8 ? "below" : "above";
    if (menu.dataset.readout !== readoutSide) menu.dataset.readout = readoutSide;
    const dx = x - left;
    const dy = y - top;
    const distance = Math.sqrt(dx * dx + dy * dy);
    const hasTether = distance > half * 0.2;
    if (menu.classList.contains("has-tether") !== hasTether)
      menu.classList.toggle("has-tether", hasTether);
    const tetherX = dx.toFixed(1) + "px";
    const tetherY = dy.toFixed(1) + "px";
    const tetherAngle = Math.atan2(dy, dx).toFixed(4) + "rad";
    const tetherLength = Math.max(0, distance - half).toFixed(1) + "px";
    if (menu.style.getPropertyValue("--tether-x") !== tetherX)
      menu.style.setProperty("--tether-x", tetherX);
    if (menu.style.getPropertyValue("--tether-y") !== tetherY)
      menu.style.setProperty("--tether-y", tetherY);
    if (menu.style.getPropertyValue("--tether-angle") !== tetherAngle)
      menu.style.setProperty("--tether-angle", tetherAngle);
    if (menu.style.getPropertyValue("--tether-length") !== tetherLength)
      menu.style.setProperty("--tether-length", tetherLength);
    ring.positionKey = positionKey;
  }

  // Returns "hub", a slot index, or null. Direction picks the slot; while a
  // drag that opened the ring is in progress any distance past the hub counts.
  function ringSlotAt(
    clientX: number,
    clientY: number,
    unbounded: boolean,
  ): "hub" | number | null {
    const radial = ring.radial;
    const count = ring.slots.length;
    if (!radial || !count) return null;
    let rect = ring.radialRect;
    if (!rect || performance.now() < ring.geometryAnimatedUntil) {
      const bounds = radial.getBoundingClientRect();
      rect = {
        left: bounds.left,
        top: bounds.top,
        width: bounds.width,
        height: bounds.height,
      };
      if (performance.now() >= ring.geometryAnimatedUntil)
        ring.radialRect = rect;
    }
    if (!rect.width || !rect.height) return null;
    const dx = ((clientX - rect.left) / rect.width) * 100 - 50;
    const dy = ((clientY - rect.top) / rect.height) * 100 - 50;
    const distance = Math.sqrt(dx * dx + dy * dy);
    if (distance <= RING_HUB_RADIUS) return "hub";
    if (!unbounded && distance > 50) return null;
    const angle = ((Math.atan2(dx, -dy) * 180) / Math.PI + 360) % 360;
    return Math.round(angle / (360 / count)) % count;
  }

  function ringSlotButtonAt(index: number): HTMLButtonElement | null {
    return ring.buttons[index] || null;
  }

  function setRingHot(menu: HTMLElement, index: number): void {
    if (ring.hold && ring.hold.index !== index) ringHoldCancel(menu);
    if (ring.hot === index) return;
    const previous = ring.hot;
    ring.hot = index;
    if (previous >= 0) {
      ring.sectors[previous]?.classList.remove("is-hot");
      ring.buttons[previous]?.classList.remove("is-hot");
    }
    if (index >= 0) {
      ring.sectors[index]?.classList.add("is-hot");
      ring.buttons[index]?.classList.add("is-hot");
    }
    if (renderRingReadout())
      positionRing(menu, hudState?.hud?.map_menu || {});
  }

  function ringHoldStart(menu: HTMLElement, index: number): void {
    if (ring.hold && ring.hold.index === index) return;
    ringHoldCancel(menu);
    ring.hold = { index: index, started: performance.now() };
    const sector = ring.sectors[index];
    if (sector) sector.classList.add("is-arming");
  }

  function ringHoldCancel(menu: HTMLElement | null): void {
    const heldIndex = ring.hold?.index;
    ring.hold = null;
    if (menu && heldIndex != null)
      ring.sectors[heldIndex]?.classList.remove("is-arming");
  }

  function ringActivate(
    menu: HTMLElement,
    target: "hub" | number | null,
  ): void {
    if (target === "hub") {
      // The center goes back inside a submenu; at the root it focuses the nameplate and closes.
      const back = ring.hub?.matches("[data-map-back]")
        ? (ring.hub as HTMLButtonElement)
        : null;
      if (back) back.click();
      else {
        send("center_radial_home");
        send("close_map_context_menu");
      }
      return;
    }
    if (typeof target !== "number") return;
    setRingHot(menu, target);
    const button = ringSlotButtonAt(target);
    if (!button || button.disabled) return;
    if (button.dataset.ringHold === "true") {
      const held =
        ring.hold &&
        ring.hold.index === target &&
        performance.now() - ring.hold.started >= RING_HOLD_MS;
      ringHoldCancel(menu);
      if (!held) return;
      ring.holdConfirmed = true;
      button.click();
      ring.holdConfirmed = false;
      return;
    }
    button.click();
  }

  function renderMapMenu(mapMenu: HudMapMenu | null | undefined): boolean {
    if (!hudRefs || !hudRefs.mapMenu) return false;
    const menu = hudRefs.mapMenu;
    const open = Boolean(mapMenu && mapMenu.open);
    if (open && mapMenu && mapMenu.view === "building_details") {
      cancelRingPointerFrame();
      ring.session = "";
      mapMenuView = "root";
      ring.hot = -1;
      ring.press = null;
      ringHoldCancel(null);
      return renderBuildingDetailsCard(menu, mapMenu, hudState?.hud || {});
    }
    const showRadial = Boolean(open && mapMenu && mapMenu.view === "radial");
    if (!showRadial) {
      cancelRingPointerFrame();
      if (ring.session) {
        playUiCue(AudioCue.UiRadialClose);
      }
      ring.session = "";
      mapMenuView = "root";
      ring.hot = -1;
      ring.press = null;
      ringHoldCancel(null);
      startMapMenuClose(menu);
      return false;
    }
    if (!mapMenu) return false;
    cancelMapMenuClose(menu);
    if (menu.getAttribute("role") !== "menu") {
      menu.setAttribute("role", "menu");
      menu.setAttribute("aria-label", SOW_t("hud.map_actions"));
    }
    menu.classList.remove(
      "is-building-card",
      "sow-hud__sheet",
      "has-tether",
      "is-building-entering",
    );
    lastBuildingCardSession = "";
    const hud: HudRingState = hudState?.hud || {};
    const session = String(mapMenu.session) + ":" + String(mapMenu.tile_idx);
    const newSession = ring.session !== session;
    if (newSession) {
      cancelRingPointerFrame();
      playUiCue(AudioCue.UiRadialOpen);
      ring.session = session;
      menu.dataset.session = String(mapMenu.session);
      menu.dataset.tileIdx = String(mapMenu.tile_idx);
      mapMenuView = "root";
      lastRadialView = "";
      menu.classList.remove("is-ring-switching");
      delete menu.dataset.ringSwitchDir;
      ring.hot = -1;
      ringHoldCancel(null);
      ring.press = ring.pointerDown
        ? { id: ring.pointerId, fromOpen: true }
        : null;
    }
    const items = mapItems(mapMenu);
    let slots = ringSlots(mapMenu, items, hud);
    if (mapMenuView !== "root" && !slots.length) {
      mapMenuView = "root";
      slots = ringSlots(mapMenu, items, hud);
    }
    if (!slots.length) {
      ring.slots = [];
      ring.hot = -1;
      ring.press = null;
      ringHoldCancel(null);
      startMapMenuClose(menu);
      return false;
    }
    menu.classList.remove("hidden");
    const layout = slots.map(ringSlotIdentity).join(",");
    if (!newSession && layout !== ring.slots.map(ringSlotIdentity).join(",")) {
      ring.hot = -1;
      ring.press = null;
      ringHoldCancel(menu);
    }
    ring.slots = slots;
    const renderKey =
      [
        window.SOW_LOCALE || "en",
        session,
        mapMenuView,
        mapMenu.alliance_state,
        mapMenu.relation,
        mapMenu.target_player_id,
        hud.player_leader,
        mapMenu.building && mapMenu.building.level,
      ].join(":") +
      ":" +
      layout;
    const viewChanged =
      !newSession && Boolean(lastRadialView) && lastRadialView !== mapMenuView;
    if (menu.dataset.renderKey !== renderKey) {
      buildRing(menu, slots, mapMenu, hud);
      menu.dataset.renderKey = renderKey;
      if (viewChanged && !isHudMotionReduced()) {
        ring.radialRect = null;
        ring.geometryAnimatedUntil = performance.now() + 150;
        if (mapMenuAnimTimer) window.clearTimeout(mapMenuAnimTimer);
        menu.dataset.ringSwitchDir =
          mapMenuView === "root" ? "back" : "forward";
        menu.classList.add("is-ring-switching");
        mapMenuAnimTimer = window.setTimeout(function () {
          mapMenuAnimTimer = 0;
          menu.classList.remove("is-ring-switching");
          delete menu.dataset.ringSwitchDir;
        }, 150);
      }
      const hot = ring.hot;
      ring.hot = -1;
      if (hot >= 0 && slots[hot]) setRingHot(menu, hot);
    }
    lastRadialView = mapMenuView;
    patchRing(menu, slots, hud.gold, mapMenu.target_avatar);
    positionRing(menu, mapMenu);
    return true;
  }

  function openRingMenu(): HTMLElement | null {
    const menu = hudRefs && hudRefs.mapMenu;
    return menu &&
      !menu.classList.contains("hidden") &&
      !menu.classList.contains("is-closing") &&
      menu.dataset.level
      ? menu
      : null;
  }

  function ringPointer(
    menu: HTMLElement,
    x: number,
    y: number,
    pointerType: string,
  ): void {
    const target = ringSlotAt(x, y, Boolean(ring.press && ring.press.fromOpen));
    const index = typeof target === "number" ? target : -1;
    if (pointerType === "mouse" || ring.press) setRingHot(menu, index);
    if (!ring.press || index < 0) return;
    const button = ringSlotButtonAt(index);
    if (button && !button.disabled && button.dataset.ringHold === "true")
      ringHoldStart(menu, index);
  }

  function cancelRingPointerFrame(): void {
    if (ring.pointerFrame) window.cancelAnimationFrame(ring.pointerFrame);
    ring.pointerFrame = 0;
    ring.pendingPointerMove = null;
  }

  function scheduleRingPointer(menu: HTMLElement, event: PointerEvent): void {
    ring.pendingPointerMove = {
      menu: menu,
      x: event.clientX,
      y: event.clientY,
      pointerType: event.pointerType,
    };
    if (ring.pointerFrame) return;
    ring.pointerFrame = window.requestAnimationFrame(function () {
      ring.pointerFrame = 0;
      const move = ring.pendingPointerMove;
      ring.pendingPointerMove = null;
      if (move && openRingMenu() === move.menu)
        ringPointer(move.menu, move.x, move.y, move.pointerType);
    });
  }

  function isPortraitViewport(): boolean {
    if (typeof window === "undefined") return false;
    if (
      typeof window.matchMedia === "function" &&
      window.matchMedia("(orientation: portrait)").matches
    ) {
      return true;
    }
    return (window.innerHeight || 0) > (window.innerWidth || 0);
  }

  function supportsDesktopHoverTooltip(): boolean {
    return (
      typeof window !== "undefined" &&
      typeof window.matchMedia === "function" &&
      window.matchMedia("(hover: hover) and (pointer: fine)").matches
    );
  }

  function supportsTouchHud(): boolean {
    return (
      typeof window !== "undefined" &&
      typeof window.matchMedia === "function" &&
      (window.matchMedia("(hover: none)").matches ||
        window.matchMedia("(pointer: coarse)").matches)
    );
  }

  function positionHoverCard(card: HTMLElement): boolean {
    if (!hudRefs || typeof window === "undefined") return false;
    const vw = window.innerWidth || 0;
    const vh = window.innerHeight || 0;
    if (vw <= 0 || vh <= 0) return false;
    if (isPortraitViewport()) {
      card.classList.add("is-space-constrained");
      card.setAttribute("aria-hidden", "true");
      return false;
    }
    const gutter = 8;
    const topbar = hudRefs.topbar;
    const topbarRect = topbar?.getBoundingClientRect();
    const plateRect = hudRefs.nameplate.getBoundingClientRect();
    const topRightMenu = topbar?.querySelector<HTMLElement>(
      ".sow-hud__status-right",
    );
    const menuRect = topRightMenu?.getBoundingClientRect();
    const plate = plateRect.width > 0 ? plateRect : null;
    const menu = menuRect && menuRect.width > 0 ? menuRect : null;
    const safeLeft = Math.max(gutter, topbarRect?.left ?? 0);
    const safeRight = Math.min(vw - gutter, topbarRect?.right || vw);
    const menuCenter = menu ? (menu.left + menu.right) / 2 : vw / 2;
    const plateOnLeft = plate
      ? (plate.left + plate.right) / 2 < menuCenter
      : menuCenter >= vw / 2;
    const menuLeft = !plateOnLeft && menu ? menu.right + gutter : safeLeft;
    const menuRight = plateOnLeft && menu ? menu.left - gutter : safeRight;
    let left = plateOnLeft && plate ? plate.right + gutter : menuLeft;
    let right = !plateOnLeft && plate ? plate.left - gutter : menuRight;
    let top = plate?.top ?? Math.max(gutter, topbarRect?.top ?? 0);
    const mobileSummary = card.classList.contains("is-mobile-summary");
    const below = !!plate && right - left < (mobileSummary ? 128 : 320);
    if (below && plate) {
      left = menuLeft;
      right = menuRight;
      top = Math.max(top, plate.bottom + gutter);
      // These HUD elements can already occupy the row below the nameplate.
      const obstacles = [
        topbar?.querySelector("#sow-hud-match-clock"),
        document.querySelector("#sow-story .sow-story__objective"),
        hudRefs.notifications,
      ];
      for (const element of obstacles) {
        const rect = element?.getBoundingClientRect();
        if (rect && rect.height > 0 && rect.left < right && rect.right > left)
          top = Math.max(top, rect.bottom + gutter);
      }
    }
    left = Math.max(safeLeft, left);
    right = Math.min(safeRight, right);
    const width = Math.floor(right - left);
    card.classList.toggle("is-below-nameplate", below);
    let fits = width >= (mobileSummary ? 128 : 200) && top + 64 <= vh;
    if (fits) {
      card.style.setProperty("--hover-x", (left + right) / 2 + "px");
      card.style.setProperty("--hover-space", width + "px");
      card.style.setProperty("--hover-y", top + "px");
      if (!mobileSummary) {
        if (plate) card.style.setProperty("--hover-height", plate.height + "px");
        else card.style.removeProperty("--hover-height");
      }
      if (mobileSummary || below)
        fits = Math.ceil(top) + card.offsetHeight <= vh - gutter;
      if (mobileSummary && hudRoot?.dataset.overlayOpen === "true")
        fits = false;
    }
    card.classList.toggle("is-space-constrained", !fits);
    card.setAttribute("aria-hidden", String(!fits));
    return fits;
  }

  function bindRingInput() {
    const invalidateRingGeometry = function () {
      ring.positionKey = "";
      ring.positionMetricsDirty = true;
      ring.radialRect = null;
      ring.positionViewportWidth = -1;
      ring.positionViewportHeight = -1;
      if (supportsTouchHud() && ring.targetSummary) {
        const mapMenu = hudState?.hud?.map_menu || {};
        renderRingTargetSummary(mapMenu);
        const menu = openRingMenu();
        if (menu) positionRing(menu, mapMenu);
      } else if (
        hudRefs?.hoverCard &&
        !hudRefs.hoverCard.classList.contains("hidden")
      ) {
        positionHoverCard(hudRefs.hoverCard);
        fitHoverNameToAvailableWidth();
      }
    };
    window.addEventListener("resize", invalidateRingGeometry, { passive: true });
    window.visualViewport?.addEventListener(
      "resize",
      invalidateRingGeometry,
      { passive: true },
    );
    window.addEventListener(
      "pointerdown",
      function (event) {
        // Only the primary button (touch/pen contact reports button 0) drives
        // the radial; middle/right clicks must not press or activate a slot.
        if (event.button !== 0) return;
        ring.pointerDown = true;
        ring.pointerId = event.pointerId;
        const menu = openRingMenu();
        if (!menu || !menu.contains(event.target as Node)) return;
        event.preventDefault();
        ring.press = { id: event.pointerId, fromOpen: false };
        ringPointer(menu, event.clientX, event.clientY, event.pointerType);
      },
      true,
    );
    window.addEventListener(
      "pointermove",
      function (event) {
        const menu = openRingMenu();
        if (menu) scheduleRingPointer(menu, event);
      },
      true,
    );
    window.addEventListener(
      "pointerup",
      function (event) {
        if (event.button !== 0) return;
        ring.pointerDown = false;
        cancelRingPointerFrame();
        const menu = openRingMenu();
        const press = ring.press;
        ring.press = null;
        if (!menu || !press || press.id !== event.pointerId) {
          if (menu) ringHoldCancel(menu);
          return;
        }
        const target = ringSlotAt(
          event.clientX,
          event.clientY,
          press.fromOpen,
        );
        // Releasing the opening press on the hub leaves the ring open for taps.
        if (press.fromOpen && typeof target !== "number") return;
        ringActivate(menu, target);
      },
      true,
    );
    window.addEventListener(
      "pointercancel",
      function () {
        ring.pointerDown = false;
        cancelRingPointerFrame();
        ring.press = null;
        const menu = openRingMenu();
        if (menu) ringHoldCancel(menu);
      },
      true,
    );
  }

  function escapeHudText(
    value: string | number | boolean | null | undefined,
  ): string {
    return String(value).replace(/[&<>"']/g, function (character) {
      return (
        { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[
          character
        ] || character
      );
    });
  }

  function devColorHex(value: number[], linear: boolean): string {
    function channel(v: number): string {
      v = Math.max(0, Math.min(1, Number(v) || 0));
      if (linear)
        v = v <= 0.0031308 ? v * 12.92 : 1.055 * Math.pow(v, 1 / 2.4) - 0.055;
      return Math.round(v * 255)
        .toString(16)
        .padStart(2, "0");
    }
    return "#" + channel(value[0]) + channel(value[1]) + channel(value[2]);
  }

  function devColorFromHex(hex: string, linear: boolean): number[] {
    const value = [1, 3, 5].map(function (offset) {
      const v = parseInt(hex.slice(offset, offset + 2), 16) / 255;
      return linear
        ? v <= 0.04045
          ? v / 12.92
          : Math.pow((v + 0.055) / 1.055, 2.4)
        : v;
    });
    return value;
  }

  const DEV_RESET_ICON =
    '<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 12a8 8 0 1 0 2.6-5.9"/><path d="M4 4v5h5"/></svg>';
  const DEV_SAVE_ICON =
    '<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/><polyline points="17 21 17 13 7 13 7 21"/><polyline points="7 3 7 8 15 8"/></svg>';

  function devDecimals(step: number): number {
    const text = String(step);
    const dot = text.indexOf(".");
    return dot < 0 ? 0 : Math.min(2, text.length - dot - 1);
  }

  // At most 2 decimals; a nonzero value never reads as 0.00.
  function devFormat(value: number | string, decimals: number): string {
    const number = Number(value);
    if (!Number.isFinite(number)) return "";
    const text = number.toFixed(decimals);
    return number !== 0 && Number(text) === 0 ? number.toFixed(3) : text;
  }

  function devIsDirty(
    def: HudDevParameter,
    current: boolean | number | number[] | undefined,
  ): boolean {
    const now = Array.isArray(current) ? current : [current];
    const base = Array.isArray(def.default) ? def.default : [def.default];
    return now.some(function (part, index) {
      return Math.abs(Number(part) - Number(base[index])) > 1e-6;
    });
  }

  function sendDevControl(input: HTMLInputElement): void {
    const control = input.closest<HTMLElement>("[data-dev-control]");
    if (!control) return;
    const id = control.dataset.devControl;
    const kind = control.dataset.devKind;
    if (!id || !kind) return;
    const decimals = Number(control.dataset.devDecimals) || 0;
    let value: boolean | number | number[];
    if (kind === "bool") {
      value = input.checked;
    } else if (kind === "number" || kind === "select") {
      value = Number(input.value);
      if (!Number.isFinite(value)) return;
      if (kind === "number") {
        const range = control.querySelector<HTMLInputElement>(
          'input[type="range"]',
        );
        if (range && input.type !== "range") {
          const rangeMin = Number(range.dataset.devMin);
          const rangeMax = Number(range.dataset.devMax);
          const margin = Math.max(
            (rangeMax - rangeMin) * 0.1,
            Number(range.step) || 0.01,
          );
          range.min = String(value < rangeMin ? value - margin : rangeMin);
          range.max = String(value > rangeMax ? value + margin : rangeMax);
        }
        control
          .querySelectorAll<HTMLInputElement>('[data-dev="' + id + '"]')
          .forEach(function (sibling) {
            if (sibling !== input)
              sibling.value =
                sibling.type === "range"
                  ? input.value
                  : devFormat(input.value, decimals);
          });
      }
    } else {
      const config = hudState?.hud?.dev_tools?.config || {};
      const configuredValue = config[id];
      const vector = Array.isArray(configuredValue)
        ? configuredValue.slice()
        : kind === "color"
          ? [1, 1, 1, 1]
          : [0, 0, 0];
      value = vector;
      if (input.hasAttribute("data-dev-picker")) {
        const rgb = devColorFromHex(
          input.value,
          input.dataset.devLinear === "1",
        );
        vector[0] = rgb[0];
        vector[1] = rgb[1];
        vector[2] = rgb[2];
        control
          .querySelectorAll<HTMLInputElement>("[data-dev-channel]")
          .forEach(function (channel) {
            const channelIndex = Number(channel.dataset.devChannel);
            if (channelIndex < 3) channel.value = String(vector[channelIndex]);
          });
      } else {
        const index = Number(input.dataset.devChannel);
        vector[index] = Number(input.value);
        if (!Number.isFinite(vector[index])) return;
        devReadout(input, decimals);
        const picker =
          control.querySelector<HTMLInputElement>("[data-dev-picker]");
        if (picker && index < 3)
          picker.value = devColorHex(vector, picker.dataset.devLinear === "1");
      }
    }
    send("set_dev_config", { field: id, value: value });
    saveDevOverride(id, value);
  }

  function getStoredDevOverrides(): Record<
    string,
    boolean | number | number[]
  > {
    try {
      const raw = window.localStorage.getItem("sow_dev_overrides");
      return raw ? JSON.parse(raw) : {};
    } catch {
      return {};
    }
  }

  function saveDevOverride(
    id: string,
    value: boolean | number | number[],
  ): void {
    try {
      const overrides = getStoredDevOverrides();
      const devTools = hudState && hudState.hud && hudState.hud.dev_tools;
      const def =
        devTools && devTools.schema
          ? devTools.schema.find(function (item) {
              return item.id === id;
            })
          : undefined;
      if (def && !devIsDirty(def, value)) {
        delete overrides[id];
      } else {
        overrides[id] = value;
      }
      if (Object.keys(overrides).length > 0) {
        window.localStorage.setItem(
          "sow_dev_overrides",
          JSON.stringify(overrides),
        );
      } else {
        window.localStorage.removeItem("sow_dev_overrides");
      }
    } catch {
      /* storage unavailable */
    }
  }

  function removeDevOverride(opts: {
    field?: string | null;
    section?: string | null;
  }): void {
    try {
      if (!opts.field && !opts.section) {
        window.localStorage.removeItem("sow_dev_overrides");
        return;
      }
      const overrides = getStoredDevOverrides();
      if (opts.field) {
        delete overrides[opts.field];
      } else if (opts.section) {
        const devTools = hudState && hudState.hud && hudState.hud.dev_tools;
        if (devTools && devTools.schema) {
          devTools.schema.forEach(function (def) {
            if (def.section === opts.section) {
              delete overrides[def.id];
            }
          });
        }
      }
      if (Object.keys(overrides).length > 0) {
        window.localStorage.setItem(
          "sow_dev_overrides",
          JSON.stringify(overrides),
        );
      } else {
        window.localStorage.removeItem("sow_dev_overrides");
      }
    } catch {
      /* storage unavailable */
    }
  }

  let devOverridesRestored = false;
  function restoreDevOverridesIfNeeded(_devTools: CompleteHudDevTools): void {
    if (devOverridesRestored) return;
    const overrides = getStoredDevOverrides();
    const keys = Object.keys(overrides);
    devOverridesRestored = true;
    if (keys.length === 0) return;
    keys.forEach(function (id) {
      const val = overrides[id];
      if (val !== undefined) {
        send("set_dev_config", { field: id, value: val });
      }
    });
  }

  function getDevSettingsExport(): { json: string; count: number } {
    const devTools = hudState && hudState.hud && hudState.hud.dev_tools;
    const schema = (devTools && devTools.schema) || [];
    const config = (devTools && devTools.config) || {};
    const changes: Record<string, boolean | number | number[]> = {};
    let count = 0;

    schema.forEach(function (def) {
      const current = config[def.id];
      if (current !== undefined && devIsDirty(def, current)) {
        changes[def.id] = current;
        count++;
      }
    });

    const payload = {
      version: 1,
      exported_at: new Date().toISOString(),
      changes_count: count,
      changes: changes,
    };

    return { json: JSON.stringify(payload, null, 2), count };
  }

  function downloadDevSettings(): void {
    const exported = getDevSettingsExport();
    const blob = new Blob([exported.json], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = "sow_dev_settings.json";
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
    URL.revokeObjectURL(url);

    const saveBtn =
      hudRefs &&
      hudRefs.devSidebar &&
      hudRefs.devSidebar.querySelector<HTMLButtonElement>(
        '[data-command="dev_save_settings"]',
      );
    if (saveBtn) {
      saveBtn.classList.add("is-saved");
      window.setTimeout(function () {
        saveBtn.classList.remove("is-saved");
      }, 1200);
    }
  }

  function copyDevSettings(button?: HTMLElement | null): void {
    const exported = getDevSettingsExport();
    const originalText = button ? button.textContent : "";
    const onSuccess = function () {
      if (button) {
        button.textContent = "¡Copiado!";
        window.setTimeout(function () {
          if (button) button.textContent = originalText;
          setDevMenu(false);
        }, 800);
      } else {
        setDevMenu(false);
      }
    };

    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(exported.json).then(onSuccess, function () {
        fallbackCopy(exported.json, onSuccess);
      });
    } else {
      fallbackCopy(exported.json, onSuccess);
    }
  }

  function fallbackCopy(text: string, cb: () => void): void {
    try {
      const textarea = document.createElement("textarea");
      textarea.value = text;
      textarea.style.position = "fixed";
      textarea.style.opacity = "0";
      document.body.appendChild(textarea);
      textarea.focus();
      textarea.select();
      document.execCommand("copy");
      document.body.removeChild(textarea);
      cb();
    } catch {
      setDevMenu(false);
    }
  }

  function disarmDevReset() {
    window.clearTimeout(devResetTimer);
    devResetTimer = 0;
    const button =
      hudRefs &&
      hudRefs.devSidebar &&
      hudRefs.devSidebar.querySelector("#sow-hud-dev-reset-all");
    if (button) button.textContent = "Reset all";
  }

  function setDevMenu(open: boolean): void {
    disarmDevReset();
    const menu =
      hudRefs!.devSidebar.querySelector<HTMLElement>("#sow-hud-dev-menu");
    const trigger = hudRefs!.devSidebar.querySelector<HTMLElement>(
      '[data-command="dev_menu"]',
    );
    if (menu) menu.hidden = !open;
    if (trigger) trigger.setAttribute("aria-expanded", open ? "true" : "false");
  }

  function devReadout(input: HTMLInputElement, decimals: number): void {
    const readout =
      input.parentElement && input.parentElement.querySelector("output");
    if (readout) readout.textContent = devFormat(input.value, decimals);
  }

  function devStepOnce(button: HTMLButtonElement): void {
    const control = button.closest<HTMLElement>("[data-dev-control]");
    const range =
      control && control.querySelector<HTMLInputElement>('input[type="range"]');
    const chip =
      control &&
      control.querySelector<HTMLInputElement>('input[type="text"][data-dev]');
    if (!range || !chip) return;
    const next =
      Number(range.value) +
      Number(button.dataset.devStepDir) * (Number(range.step) || 0.01);
    if (!Number.isFinite(next)) return;
    chip.value = String(Number(next.toFixed(6)));
    sendDevControl(chip);
    chip.value = devFormat(next, Number(control.dataset.devDecimals) || 0);
  }

  function devControlMarkup(def: HudDevParameter): string {
    const id = escapeHudText(def.id);
    const label = escapeHudText(def.label);
    const decimals =
      def.kind === "color" || def.kind === "vector" ? 2 : devDecimals(def.step);
    const attrs =
      ' data-dev-control="' +
      id +
      '" data-dev-kind="' +
      def.kind +
      '" data-dev-decimals="' +
      decimals +
      '" data-dev-search-text="' +
      escapeHudText(
        (def.section + " " + def.label + " " + def.id).toLowerCase(),
      ) +
      '"';
    const name = '<span class="sow-hud__dev-label">' + label + "</span>";
    const reset =
      '<button type="button" class="sow-hud__dev-reset" data-command="reset_dev_config" data-dev-field="' +
      id +
      '" aria-label="Reset ' +
      label +
      '">' +
      DEV_RESET_ICON +
      "</button>";
    const channel = function (
      text: string,
      index: number,
      min: number,
      max: number,
      step: number,
      tone: string,
      readout = false,
    ): string {
      return (
        '<label class="sow-hud__dev-channel" data-tone="' +
        tone +
        '"><b>' +
        text +
        "</b>" +
        '<input type="range" min="' +
        min +
        '" max="' +
        max +
        '" step="' +
        step +
        '" data-dev="' +
        id +
        '" data-dev-channel="' +
        index +
        '" aria-label="' +
        label +
        " " +
        text +
        '">' +
        (readout ? "<output></output>" : "") +
        "</label>"
      );
    };
    if (def.kind === "bool") {
      return (
        '<label class="sow-hud__dev-control sow-hud__dev-control--bool"' +
        attrs +
        ">" +
        name +
        reset +
        '<input class="sow-hud__switch" type="checkbox" data-dev="' +
        id +
        '"></label>'
      );
    }
    let html =
      '<div class="sow-hud__dev-control"' +
      attrs +
      '><div class="sow-hud__dev-head">' +
      name;
    if (def.kind === "number") {
      const unit = ({ s: "s", "screen px": "px", "%": "%" } as Record<string, string>)[
        def.unit
      ];
      html +=
        '<input class="sow-hud__dev-chip-input" type="text" inputmode="decimal" autocomplete="off" data-dev="' +
        id +
        '" aria-label="' +
        label +
        ' value">' +
        (unit ? '<span class="sow-hud__dev-unit">' + unit + "</span>" : "") +
        reset +
        "</div>" +
        '<div class="sow-hud__dev-slide"><button type="button" data-command="dev_step" data-dev-step-dir="-1" aria-label="Decrease ' +
        label +
        '">−</button>' +
        '<input type="range" min="' +
        def.min +
        '" max="' +
        def.max +
        '" data-dev-min="' +
        def.min +
        '" data-dev-max="' +
        def.max +
        '" step="' +
        def.step +
        '" data-dev="' +
        id +
        '" aria-label="' +
        label +
        '">' +
        '<button type="button" data-command="dev_step" data-dev-step-dir="1" aria-label="Increase ' +
        label +
        '">+</button></div>';
    } else if (def.kind === "select") {
      html +=
        reset +
        '</div><div class="sow-hud__dev-seg" role="radiogroup" aria-label="' +
        label +
        '">' +
        (def.options || [])
          .map(function (option) {
            return (
              '<label><input type="radio" name="dev-' +
              id +
              '" value="' +
              option.value +
              '" data-dev="' +
              id +
              '"><span>' +
              escapeHudText(option.label) +
              "</span></label>"
            );
          })
          .join("") +
        "</div>";
    } else if (def.kind === "color") {
      html +=
        '<input class="sow-hud__dev-color-picker" type="color" data-dev-picker="' +
        id +
        '" data-dev-linear="' +
        (def.unit === "linear RGB" ? "1" : "0") +
        '" aria-label="' +
        label +
        ' color">' +
        reset +
        "</div>" +
        channel("R", 0, def.min, def.max, def.step, "r") +
        channel("G", 1, def.min, def.max, def.step, "g") +
        channel("B", 2, def.min, def.max, def.step, "b") +
        (def.alpha ? channel("A", 3, 0, 1, 0.01, "a") : "");
    } else {
      html +=
        reset +
        "</div>" +
        channel("X", 0, def.min, def.max, def.step, "x", true) +
        channel("Y", 1, def.min, def.max, def.step, "x", true) +
        channel("Z", 2, def.min, def.max, def.step, "x", true);
    }
    return html + "</div>";
  }

  function buildDevPanel(
    devTools: CompleteHudDevTools,
    sidebar: HTMLElement,
    host: HTMLElement,
  ): void {
    const bySection: Record<
      string,
      NonNullable<HudDevTools["schema"]>
    > = Object.create(null);
    devTools.schema.forEach(function (def) {
      (bySection[def.section] || (bySection[def.section] = [])).push(def);
    });
    devControlIndex = Object.create(null);
    let options = "";
    let html = "";
    devTools.groups.forEach(function (group) {
      const groupName = escapeHudText(group.name);
      options +=
        '<option value="' +
        groupName +
        '" data-dev-tab="' +
        groupName +
        '">' +
        groupName +
        "</option>";
      group.sections.forEach(function (section, index) {
        const defs = bySection[section.name];
        if (!defs) return;
        const sectionName = escapeHudText(section.name);
        html +=
          '<details class="sow-hud__dev-section" data-dev-group="' +
          groupName +
          '" data-dev-name="' +
          sectionName +
          '"' +
          (index === 0 ? " open" : "") +
          "><summary>" +
          '<span class="sow-hud__dev-section-name">' +
          sectionName +
          "</span>" +
          (section.preview
            ? '<button type="button" class="sow-hud__dev-play" data-command="dev_preview" data-dev-target="' +
              section.preview +
              '" aria-label="Preview ' +
              sectionName +
              '"></button>'
            : "") +
          '<button type="button" class="sow-hud__dev-section-reset" data-command="reset_dev_config" data-dev-section="' +
          sectionName +
          '">Reset</button></summary>' +
          defs.map(devControlMarkup).join("") +
          "</details>";
      });
    });
    if (Array.isArray(devTools.perf) && devTools.perf.length) {
      options += '<option value="Perf" data-dev-tab="Perf">Perf</option>';
    }
    const select = sidebar.querySelector<HTMLSelectElement>(
      "#sow-hud-dev-category-select",
    );
    if (select) select.innerHTML = options;
    host.innerHTML = html;
    host
      .querySelectorAll<HTMLElement>("[data-dev-control]")
      .forEach(function (control) {
        const id = control.dataset.devControl;
        if (id) devControlIndex[id] = control;
      });
  }

  function renderDevControls(devTools: Partial<HudDevTools>): void {
    const sidebar = hudRefs && hudRefs.devSidebar;
    const host =
      sidebar && sidebar.querySelector<HTMLElement>("#sow-hud-dev-controls");
    if (!host || !devTools.schema || !devTools.groups) return;
    const completeDevTools: CompleteHudDevTools = {
      open: devTools.open === true,
      config: devTools.config,
      schema: devTools.schema,
      groups: devTools.groups,
      perf: devTools.perf,
      preview: devTools.preview,
    };
    const key =
      completeDevTools.schema
        .map(function (def) {
          return [
            def.id,
            def.kind,
            def.section,
            def.label,
            def.min,
            def.max,
            def.step,
            def.unit,
          ].join(":");
        })
        .join("|") +
      "#" +
      JSON.stringify(completeDevTools.groups) +
      (Array.isArray(completeDevTools.perf) && completeDevTools.perf.length
        ? "#perf"
        : "");
    if (key !== devToolsSchemaKey) {
      buildDevPanel(completeDevTools, sidebar, host);
      devToolsSchemaKey = key;
    }
    restoreDevOverridesIfNeeded(completeDevTools);
    const perfHost = sidebar.querySelector<HTMLElement>("#sow-hud-dev-perf");
    const perf = Array.isArray(completeDevTools.perf)
      ? completeDevTools.perf
      : [];
    if (perfHost) {
      if (
        perfHost.children.length !== perf.length ||
        perf.some(function (item, index) {
          return (
            perfHost.querySelectorAll<HTMLButtonElement>(
              "button[data-dev-perf]",
            )[index]?.dataset.devPerf !== item.name
          );
        })
      ) {
        perfHost.innerHTML = perf
          .map(function (item) {
            const name = escapeHudText(item.name);
            return (
              '<button type="button" data-command="dev_perf" data-dev-perf="' +
              name +
              '">' +
              name +
              "</button>"
            );
          })
          .join("");
      }
      perfHost
        .querySelectorAll<HTMLButtonElement>("button[data-dev-perf]")
        .forEach(function (button, index) {
          const item = perf[index];
          if (!item) return;
          if (button.dataset.state !== item.state)
            button.dataset.state = item.state;
          button.setAttribute(
            "aria-pressed",
            item.state === "on"
              ? "true"
              : item.state === "mixed"
                ? "mixed"
                : "false",
          );
        });
    }
    const categorySelect = sidebar.querySelector<HTMLSelectElement>(
      "#sow-hud-dev-category-select",
    );
    const options = categorySelect ? Array.from(categorySelect.options) : [];
    if (
      options.length &&
      !options.some(function (opt) {
        return opt.value === devTab;
      })
    ) {
      devTab = options[0]?.value || "";
      try {
        const saved = window.localStorage.getItem("sow_dev_tab");
        if (
          saved &&
          options.some(function (opt) {
            return opt.value === saved;
          })
        )
          devTab = saved;
      } catch {
        /* storage unavailable */
      }
    }
    if (categorySelect && categorySelect.value !== devTab) {
      categorySelect.value = devTab;
    }
    const search = sidebar.querySelector<HTMLInputElement>("[data-dev-search]");
    const query = search ? search.value.trim().toLowerCase() : "";
    const perfTab = devTab === "Perf" && query === "";
    if (perfHost) perfHost.hidden = !perfTab;
    const perfActionsHost = sidebar.querySelector<HTMLElement>(
      "#sow-hud-dev-perf-actions",
    );
    if (perfActionsHost) {
      perfActionsHost.hidden = !perfTab;
      const openBtn = perfActionsHost.querySelector<HTMLButtonElement>(
        "#sow-hud-dev-perf-open",
      );
      if (openBtn && !openBtn.dataset.bound) {
        openBtn.dataset.bound = "1";
        openBtn.addEventListener("click", function () {
          window.SOW_profiler?.toggle();
        });
      }
    }
    const config = completeDevTools.config || {};
    const dirtyBySection: Record<string, number> = Object.create(null);
    completeDevTools.schema.forEach(function (def) {
      const control = devControlIndex[def.id];
      if (!control) return;
      const current = config[def.id];
      const dirty = devIsDirty(def, current);
      if (dirty)
        dirtyBySection[def.section] = (dirtyBySection[def.section] || 0) + 1;
      const flag = dirty ? "true" : "false";
      if (control.dataset.dirty !== flag) control.dataset.dirty = flag;
      if (def.id.indexOf("water.") === 0 && /_limit$/.test(def.id)) {
        control.dataset.warn =
          Number(current) > Number(config["water.depth_cap"])
            ? "true"
            : "false";
      }
      if (def.kind === "number") {
        const range = control.querySelector<HTMLInputElement>(
          'input[type="range"]',
        );
        const active = document.activeElement;
        const editingControl =
          active &&
          active.matches &&
          active.matches("[data-dev]") &&
          active.closest("[data-dev-control]") === control;
        if (range && !editingControl) {
          const value = Number(current);
          const min = Number(range.dataset.devMin);
          const max = Number(range.dataset.devMax);
          const margin = Math.max(
            (max - min) * 0.1,
            Number(range.step) || 0.01,
          );
          range.min = String(value < min ? value - margin : min);
          range.max = String(value > max ? value + margin : max);
        }
      }
    });
    const dirtyByGroup: Record<string, boolean> = Object.create(null);
    host
      .querySelectorAll<HTMLDetailsElement>(".sow-hud__dev-section")
      .forEach(function (section) {
        const sectionName = section.dataset.devName;
        const groupName = section.dataset.devGroup;
        if (!sectionName || !groupName) return;
        const count = dirtyBySection[sectionName] || 0;
        section.dataset.dirty = count ? "true" : "false";
        if (count) dirtyByGroup[groupName] = true;
        let matches = 0;
        section
          .querySelectorAll<HTMLElement>("[data-dev-control]")
          .forEach(function (control) {
            const hide =
              query !== "" && control.dataset.devSearchText!.indexOf(query) < 0;
            control.hidden = hide;
            if (!hide) matches++;
          });
        section.hidden =
          query !== ""
            ? matches === 0
            : perfTab || section.dataset.devGroup !== devTab;
        if (query && matches) section.open = true;
      });
    dirtyByGroup.Perf = perf.some(function (item) {
      return item.state !== "on";
    });
    options.forEach(function (option) {
      const tabName = option.value;
      const isDirty = Boolean(dirtyByGroup[tabName]);
      option.dataset.dirty = isDirty ? "true" : "false";
      option.textContent = tabName + (isDirty ? " •" : "");
    });
    const currentDirty = Boolean(dirtyByGroup[devTab]);
    const dot = sidebar.querySelector<HTMLElement>("#sow-hud-dev-category-dot");
    if (dot) dot.hidden = !currentDirty;
    const field = sidebar.querySelector<HTMLElement>(
      ".sow-hud__dev-category-field",
    );
    if (field) field.dataset.dirty = currentDirty ? "true" : "false";
    const preview = completeDevTools.preview || {
      target: null,
      phase: 0,
      paused: false,
      repeat: false,
      active: false,
      playing: false,
    };
    const transport = sidebar.querySelector<HTMLElement>(
      "#sow-hud-dev-transport",
    );
    if (transport) transport.hidden = !preview.active;
    sidebar
      .querySelectorAll<HTMLInputElement>("[data-dev-preview]")
      .forEach(function (input) {
        if (document.activeElement === input) return;
        const field = input.dataset.devPreview;
        if (!field) return;
        const previewValues: Record<string, string | number | boolean | null> =
          {
            target: preview.target,
            phase: preview.phase,
            paused: preview.paused,
            repeat: preview.repeat,
          };
        const value = previewValues[field];
        if (value == null) return;
        if (input.type === "checkbox") input.checked = Boolean(value);
        else input.value = String(value);
      });
    sidebar
      .querySelectorAll<HTMLButtonElement>(".sow-hud__dev-play")
      .forEach(function (button) {
        button.classList.toggle(
          "is-playing",
          Boolean(preview.active) &&
            Number(button.dataset.devTarget) === preview.target,
        );
      });
  }

  // Canonical trade/transfer icon for leaderboard actions.
  // Prepared so it can be swapped for a custom SVG template or asset directly in one place.
  const LEADERBOARD_TRADE_CUSTOM_SVG: string | null = null;

  function leaderboardTradeIcon(cls?: string): string {
    if (LEADERBOARD_TRADE_CUSTOM_SVG) {
      return LEADERBOARD_TRADE_CUSTOM_SVG;
    }
    return hudIcon("ring_send", cls || "sow-hud__btn-icon");
  }

  function leaderboardGpsIcon(cls?: string): string {
    return hudIcon("home", cls || "sow-hud__btn-icon");
  }

  function leaderboardPlayerAvatar(
    player: HudLeaderboardPlayer,
  ): HudAvatarIdentity {
    return {
      kind: "portrait",
      slug: player.avatar_slug || "null",
      expression: player.avatar_expression || undefined,
      transition: player.avatar_transition,
    };
  }

  function avatarTransitionKey(
    transition: HudAvatarTransition | null | undefined,
  ): string {
    return transition
      ? transition.id +
          ":" +
          transition.from +
          ":" +
          transition.to +
          ":" +
          transition.stage
      : "";
  }

  /** Rows kept drawn beyond each edge of the view, so a flick does not show a gap. */
  const LEADERBOARD_OVERSCAN = 10;

  /** Asks the engine for this window of the rankings; sorting and filtering happen there. */
  function sendLeaderboardView(): void {
    send("set_leaderboard_view", {
      view: {
        sort: leaderboardSortMode,
        team: leaderboardTeamFilter === "all" ? null : leaderboardTeamFilter,
        players: leaderboardTypeFilter,
        query: leaderboardFilterQuery,
        first: leaderboardFirst,
        count: leaderboardCount,
      },
    });
  }

  /** A new panel, sort, filter or search starts from the top. */
  function resetLeaderboardView(): void {
    leaderboardFirst = 0;
    if (hudRefs?.rows) hudRefs.rows.scrollTop = 0;
    sendLeaderboardView();
  }

  function updateLeaderboard(board: HudLeaderboard): void {
    if (!hudRefs || !hudRefs.rows) return;
    leaderboardBoard = board;
    lastLeaderboardTeams = board.teams;
    leaderboardIs1v1 = board.is_1v1;
    if (hudRefs.lbTeamWrap) {
      hudRefs.lbTeamWrap.hidden = !board.has_teams;
      if (!board.has_teams && leaderboardTeamFilter !== "all") {
        leaderboardTeamFilter = "all";
        const teamInput = hudRefs.lbTeamWrap.querySelector<HTMLInputElement>(
          "input[name='lb_team']",
        );
        if (teamInput) teamInput.value = "all";
        const teamDropdown = hudRefs.lbTeamWrap.querySelector<HTMLElement>(
          ".sow-control-dropdown",
        );
        if (teamDropdown) teamDropdown.classList.remove("is-filtered");
        resetLeaderboardView();
      }
    }
    renderLeaderboardView();
  }

  /** Every player row has the same height, so one drawn row places all of them. */
  function leaderboardRowPitch(list: HTMLElement): number {
    const sample = list.firstElementChild as HTMLElement | null;
    if (!sample?.offsetHeight) return 0;
    return sample.offsetHeight + (parseFloat(window.getComputedStyle(list).rowGap) || 0);
  }

  /** Team cards are few and all drawn; player rows exist only for the window received. */
  function renderLeaderboardView(): void {
    const board = leaderboardBoard;
    if (!board || !hudRefs || !hudRefs.rows || activeHudPanel !== "leaderboard")
      return;
    const rows = hudRefs.rows;

    const teamIds = new Set(board.teams.map((team) => String(team.team)));
    for (const id of Object.keys(leaderboardTeamRows)) {
      if (teamIds.has(id)) continue;
      leaderboardTeamRows[id].card.remove();
      delete leaderboardTeamRows[id];
    }
    let visibleTeams = 0;
    board.teams.forEach(function (team, index) {
      const key = String(team.team);
      const row =
        leaderboardTeamRows[key] ||
        (leaderboardTeamRows[key] = createLeaderboardTeamRow());
      updateLeaderboardTeamRow(row, team, index);
      insertLeaderboardCard(rows, index, row.card);
      updateLeaderboardTeamFilter(row.card);
      if (!row.card.hidden) visibleTeams++;
    });

    let list = rows.querySelector<HTMLElement>(".sow-hud__leaderboard-list");
    if (!list) {
      list = document.createElement("div");
      list.className = "sow-hud__leaderboard-list";
      rows.append(list);
    }
    const keep = new Set(board.rows.map((player) => String(player.id)));
    for (const id of Object.keys(leaderboardRows)) {
      if (!keep.has(id)) dropLeaderboardRow(id);
    }
    board.rows.forEach(function (player, index) {
      const key = String(player.id);
      const row =
        leaderboardRows[key] ||
        (leaderboardRows[key] = createLeaderboardRow(player));
      updateLeaderboardRow(row, player, (player.rank || 1) - 1);
      insertLeaderboardCard(list, index, row.card);
    });
    const pitch = leaderboardRowPitch(list);
    const below = Math.max(0, board.total - board.first - board.rows.length);
    list.style.paddingTop = board.first * pitch + "px";
    list.style.paddingBottom = below * pitch + "px";

    updateLeaderboardEmptyState(visibleTeams + board.total);
  }

  /** Asks for another window once the view nears an edge of the drawn rows. */
  function followLeaderboardScroll(): void {
    const board = leaderboardBoard;
    const rows = hudRefs?.rows;
    const list = rows?.querySelector<HTMLElement>(".sow-hud__leaderboard-list");
    if (!board || !rows || !list) return;
    const pitch = leaderboardRowPitch(list);
    if (!pitch) return;
    const scrolled =
      rows.getBoundingClientRect().top - list.getBoundingClientRect().top;
    const top = Math.floor(Math.max(0, scrolled) / pitch);
    const inView = Math.ceil(rows.clientHeight / pitch);
    const end = board.first + board.rows.length;
    const nearStart = board.first > 0 && top < board.first + 2;
    const nearEnd = end < board.total && top + inView > end - 2;
    if (!nearStart && !nearEnd) return;
    const first = Math.max(0, top - LEADERBOARD_OVERSCAN);
    const count = inView + LEADERBOARD_OVERSCAN * 2;
    if (first === leaderboardFirst && count === leaderboardCount) return;
    leaderboardFirst = first;
    leaderboardCount = count;
    sendLeaderboardView();
  }

  function updateLeaderboardTeamFilter(card: HTMLElement): void {
    const q = leaderboardFilterQuery;
    if (leaderboardTeamFilter !== "all" && (card.dataset.team || "") !== leaderboardTeamFilter) {
      card.hidden = true;
      return;
    }
    const name = (
      card.querySelector(".sow-hud__player-name")?.textContent || ""
    ).toLowerCase();
    const rank = (
      card.querySelector(".sow-hud__player-rank")?.textContent || ""
    ).toLowerCase();
    card.hidden = Boolean(q) && !name.includes(q) && !rank.includes(q);
  }

  function updateLeaderboardEmptyState(visibleCount: number): void {
    if (!hudRefs || !hudRefs.lbEmpty) return;
    const isFiltered = Boolean(
      leaderboardFilterQuery ||
      leaderboardTeamFilter !== "all" ||
      leaderboardTypeFilter !== "all",
    );
    hudRefs.lbEmpty.hidden = visibleCount > 0 || !isFiltered;
  }

  function createLeaderboardTeamRow(): LeaderboardTeamRow {
    const card = document.createElement("div");
    const rank = document.createElement("span");
    const name = document.createElement("b");
    const territory = document.createElement("span");
    card.className = "sow-hud__player-card sow-hud__team-summary";
    // Click or Enter sends locate_team: the Rust side moves the camera to this team's spawn zone.
    card.dataset.command = "locate_team";
    card.setAttribute("role", "button");
    card.tabIndex = 0;
    rank.className = "sow-hud__player-rank";
    name.className = "sow-hud__player-name";
    territory.className = "sow-hud__player-land";
    card.append(rank, name, territory);
    return { card, rank, name, territory, key: "" };
  }

  /** Scoreboard team title with the member count: "RED TEAM (3)", "TEAM 3 (2)". */
  function teamCountTitle(team: string, members: number): string {
    if (team === "Red") return SOW_t("lobbies.red_team", { count: members });
    if (team === "Blue") return SOW_t("lobbies.blue_team", { count: members });
    return SOW_t("lobbies.numbered_team", {
      number: team.replace("Team ", ""),
      count: members,
    });
  }

  /** Deploy-phase locate button: my team in team modes, else the rival in a 1v1. */
  function deployLocateTarget(target: MenuHudPayload["deploy_locate"]): {
    labelKey: string;
    command: "locate_team" | "focus_player";
    team?: string;
    playerId?: number;
    enabled: boolean;
  } | null {
    if (!target) return null;
    return target.team
      ? { labelKey: "hud.locate_team", command: "locate_team", team: target.team, enabled: target.enabled }
      : { labelKey: "hud.locate_rival", command: "focus_player", playerId: target.player_id, enabled: target.enabled };
  }

  function updateLeaderboardTeamRow(
    row: LeaderboardTeamRow,
    team: HudLeaderboardTeam,
    index: number,
  ): void {
    const key = [
      index,
      team.team,
      team.tile_count,
      team.territory_pct,
      team.members,
    ].join("|");
    if (row.key !== key) {
      row.key = key;
      row.rank.textContent = "#" + (index + 1);
      row.name.textContent = teamCountTitle(team.team, team.members);
      row.territory.textContent =
        Math.round((team.territory_pct || 0) * 100) + "%";
      row.card.dataset.team = team.team;
      row.card.classList.toggle("is-team-red", team.team === "Red");
      row.card.classList.toggle("is-team-blue", team.team === "Blue");
      setTeamTint(row.card, team.team_rgb);
    }
  }

  /** Tints a leaderboard card with its team's map color; red and blue keep their classes. */
  function setTeamTint(card: HTMLElement, rgb: [number, number, number] | null | undefined) {
    if (rgb) {
      card.style.setProperty("--sow-team-rgb", rgb.join(", "));
      card.classList.add("has-team-rgb");
    } else {
      card.style.removeProperty("--sow-team-rgb");
      card.classList.remove("has-team-rgb");
    }
  }

  function createLeaderboardRow(player: HudLeaderboardPlayer): LeaderboardRow {
    const card = document.createElement("div");
    const left = document.createElement("div");
    const rank = document.createElement("span");
    const avatarWrap = document.createElement("span");
    const avatarImg = document.createElement("img");
    const avatarBadge = document.createElement("span");
    const nameWrap = document.createElement("div");
    const name = document.createElement("b");
    const botBadge = document.createElement("span");
    botBadge.className = "sow-hud__bot-badge";
    botBadge.textContent = "BOT";
    botBadge.hidden = true;
    const duelistBadge = document.createElement("span");
    duelistBadge.className = "sow-hud__duelist-badge";
    duelistBadge.textContent = "1v1";
    duelistBadge.hidden = true;
    const meta = document.createElement("div");
    const stats = document.createElement("div");
    const territory = document.createElement("span");
    const troops = document.createElement("span");
    const actions = document.createElement("div");
    const gps = document.createElement("button");
    const transfer = document.createElement("button");

    card.className = "sow-hud__player-card";
    card.dataset.command = "focus_player";
    card.dataset.playerId = String(player.id);
    left.className = "sow-hud__player-identity";
    rank.className = "sow-hud__player-rank";
    avatarWrap.className = "sow-hud__player-avatar-wrap";
    avatarImg.className = "sow-hud__player-avatar";
    avatarImg.alt = "";
    avatarImg.draggable = false;
    avatarImg.loading = "lazy";
    avatarImg.decoding = "async";
    bindAvatarFallback(avatarImg, () => leaderboardPanelOpen, true);
    avatarBadge.className = "sow-hud__player-avatar-badge";
    avatarBadge.hidden = true;
    avatarWrap.append(avatarImg, avatarBadge);
    nameWrap.className = "sow-hud__player-name-wrap";
    name.className = "sow-hud__player-name";
    nameWrap.append(name, botBadge, duelistBadge);
    left.append(rank, avatarWrap, nameWrap);
    meta.className = "sow-hud__player-meta";
    stats.className = "sow-hud__player-stats";
    territory.className = "sow-hud__player-land";
    troops.className = "sow-hud__player-troops";
    stats.append(territory, troops);
    actions.className = "sow-hud__player-actions";
    gps.type = "button";
    gps.className =
      "sow-hud__row-action sow-hud__row-action--icon sow-hud__row-action--gps";
    gps.dataset.command = "focus_player";
    gps.dataset.playerId = String(player.id);
    gps.setAttribute("aria-label", SOW_t("hud.center_camera") || "Locate");
    SOWTooltip.set(gps, SOW_t("hud.center_camera") || "Locate");
    gps.innerHTML = leaderboardGpsIcon();
    transfer.type = "button";
    transfer.className =
      "sow-hud__row-action sow-hud__row-action--icon sow-hud__row-action--trade";
    transfer.dataset.command = "open_transfer";
    transfer.dataset.playerId = String(player.id);
    transfer.setAttribute(
      "aria-label",
      SOW_t("hud.map_action_transfer") || "Trade",
    );
    SOWTooltip.set(transfer, SOW_t("hud.map_action_transfer") || "Trade");
    transfer.innerHTML = leaderboardTradeIcon();
    actions.append(gps, transfer);
    meta.append(stats, actions);
    card.append(left, meta);
    return {
      card,
      rank,
      avatarWrap,
      avatarImg,
      avatarBadge,
      name,
      botBadge,
      duelistBadge,
      territory,
      troops,
      gpsBtn: gps,
      transferBtn: transfer,
      key: "",
    };
  }

  function updateLeaderboardRow(
    row: LeaderboardRow,
    player: HudLeaderboardPlayer,
    index: number,
  ): void {
    const displayName = player.name || SOW_t("hud.player_name");
    const rowKey = [
      player.rank,
      index,
      displayName,
      player.troops,
      player.gold,
      player.troop_rate,
      player.gold_rate,
      player.kills,
      leaderboardSortMode,
      player.tile_count,
      player.territory_pct,
      player.is_alive,
      player.is_me,
      player.is_bot,
      player.team,
      leaderboardIs1v1,
      player.can_trade,
      player.leader,
      player.avatar,
      player.avatar_expression,
      avatarTransitionKey(player.avatar_transition),
    ].join("|");
    if (row.key === rowKey) return;
    row.key = rowKey;

    const isBot = !!player.is_bot;
    const isDuelist = leaderboardIs1v1 && !isBot;
    row.card.dataset.team = player.team || "";
    row.card.dataset.isBot = String(isBot);
    row.card.dataset.isHuman = String(!isBot);
    row.card.classList.toggle("is-me", !!player.is_me);
    row.card.classList.toggle("is-dead", !player.is_alive);
    row.card.classList.toggle("is-bot", isBot);
    row.card.classList.toggle("is-duelist", isDuelist);
    if (row.botBadge) row.botBadge.hidden = !isBot;
    if (row.duelistBadge) row.duelistBadge.hidden = !isDuelist;
    if (player.team) {
      row.card.classList.toggle("is-team-red", player.team === "Red");
      row.card.classList.toggle("is-team-blue", player.team === "Blue");
    } else {
      row.card.classList.remove("is-team-red", "is-team-blue");
    }
    setTeamTint(row.card, player.team_rgb);

    const displayRank = index + 1;
    row.card.classList.toggle("is-top-1", displayRank === 1);
    row.card.classList.toggle("is-top-2", displayRank === 2);
    row.card.classList.toggle("is-top-3", displayRank === 3);
    row.rank.textContent = "#" + displayRank;
    row.name.textContent = displayName;
    renderAvatarIdentity(
      row.avatarImg,
      row.avatarBadge,
      leaderboardPlayerAvatar(player),
      true,
    );
    row.territory.textContent =
      Math.round((player.territory_pct || 0) * 100) + "%";
    let statText =
      player.troops > 1000
        ? (player.troops / 1000).toFixed(1) + "k"
        : String(Math.floor(player.troops));
    let statIcon = hudIcon("troops", "sow-hud__inline-icon");
    if (leaderboardSortMode === "gold") {
      statText = formatHudMetric(player.gold);
      statIcon = hudIcon("gold", "sow-hud__inline-icon");
    } else if (leaderboardSortMode === "troop_rate") {
      statText = formatHudRate(player.troop_rate);
    } else if (leaderboardSortMode === "gold_rate") {
      statText = formatHudRate(player.gold_rate);
      statIcon = hudIcon("gold", "sow-hud__inline-icon");
    } else if (leaderboardSortMode === "kills") {
      statText = String(player.kills || 0);
      statIcon = hudIcon("attack", "sow-hud__inline-icon");
    }
    row.troops.innerHTML = escapeHudText(statText) + " " + statIcon;
    row.gpsBtn.dataset.playerId = String(player.id);
    row.transferBtn.dataset.playerId = String(player.id);
    row.transferBtn.hidden = !player.can_trade;
    row.transferBtn.disabled = !player.is_alive;
    row.gpsBtn.disabled = !player.is_alive;
  }

  function insertLeaderboardCard(parent: HTMLElement, index: number, card: HTMLElement): void {
    const before = parent.children.item(index);
    if (before !== card) parent.insertBefore(card, before);
  }

  function dropLeaderboardRow(id: string): void {
    const row = leaderboardRows[id];
    if (!row) return;
    avatarIdentityKeys.delete(row.avatarImg);
    clearAvatarPortrait(row.avatarImg);
    row.card.remove();
    delete leaderboardRows[id];
  }

  function scheduleLeaderboardFrame(): void {
    if (!leaderboardBoard || leaderboardFrame) return;
    leaderboardFrame = window.requestAnimationFrame(function () {
      leaderboardFrame = 0;
      followLeaderboardScroll();
    });
  }

  function cancelLeaderboardWork(): void {
    if (leaderboardFrame) window.cancelAnimationFrame(leaderboardFrame);
    leaderboardFrame = 0;
    leaderboardBoard = null;
  }

  function closeLeaderboard(): void {
    const wasOpen = leaderboardPanelOpen;
    leaderboardPanelOpen = false;
    cancelLeaderboardWork();
    if (wasOpen) Object.keys(leaderboardRows).forEach(dropLeaderboardRow);
  }

  function createNotificationCard(
    container: HTMLElement,
    contextual: boolean,
  ): HudNotificationCard {
    const card = document.createElement("div");
    card.className =
      "sow-hud__notification sow-hud__notification--premium" +
      (contextual ? " sow-hud__notification--contextual" : "");
    card.hidden = true;
    const seal = document.createElement("span");
    seal.className = "sow-hud__notification-seal";
    seal.setAttribute("aria-hidden", "true");
    const portraits = document.createElement("span");
    portraits.className = "sow-hud__notification-portraits";
    const avatars = [];
    for (let index = 0; index < 2; index += 1) {
      const wrapper = document.createElement("span");
      wrapper.className = "sow-hud__notification-avatar";
      wrapper.hidden = true;
      const image = document.createElement("img");
      image.className = "sow-hud__notification-portrait";
      image.alt = "";
      image.draggable = false;
      image.hidden = true;
      bindAvatarFallback(image);
      const emblem = document.createElement("span");
      emblem.className = "sow-hud__notification-emblem";
      emblem.hidden = true;
      wrapper.append(image, emblem);
      portraits.appendChild(wrapper);
      avatars.push({ wrapper: wrapper, image: image, emblem: emblem });
    }
    const copy = document.createElement("span");
    copy.className = "sow-hud__notification-copy";
    const locate = document.createElement("button");
    locate.type = "button";
    locate.className = "sow-hud__notification-locate";
    locate.hidden = true;
    locate.dataset.command = "focus_world";
    locate.dataset.focusX = "0";
    locate.dataset.focusY = "0";
    locate.dataset.requireOwnedFleet = "true";
    card.append(seal, portraits, copy, locate);
    container.appendChild(card);
    return {
      card: card,
      seal: seal,
      avatars: avatars,
      locate: locate,
      copy: copy,
      renderKey: "",
    };
  }

  function bindAvatarFallback(
    image: HTMLImageElement,
    isActive: () => boolean = () => true,
    deferLoad = false,
  ): void {
    image.onerror = function () {
      if (!isActive()) return;
      const fallback = avatarAssetUrl("gameplay/avatars/null.webp");
      if (this.getAttribute("src") !== fallback) {
        this.hidden = false;
        this.crossOrigin = "anonymous";
        setAvatarImage(this, fallback);
        if (!deferLoad) void loadAvatarImage(fallback).catch(() => undefined);
      } else {
        this.hidden = true;
        this.removeAttribute("src");
      }
    };
  }

  function renderAvatarIdentity(
    image: HTMLImageElement,
    emblem: HTMLElement,
    presentation: HudAvatarIdentity | null | undefined,
    deferLoad = false,
  ): void {
    const reducedMotion = Boolean(
      typeof document !== "undefined" &&
      typeof document.getElementById === "function" &&
      document
        .getElementById("sow-hud")
        ?.classList.contains("is-reduced-motion"),
    );
    const identityKey =
      (presentation ? JSON.stringify(presentation) : "") + ":" + reducedMotion;
    if (avatarIdentityKeys.get(image) === identityKey) return;
    avatarIdentityKeys.set(image, identityKey);
    emblem.hidden = true;
    emblem.textContent = "";
    if (!presentation) {
      image.hidden = true;
      setAvatarPortrait(image, "", null, true);
      return;
    }

    if (presentation.kind === "wilderness") {
      image.hidden = true;
      setAvatarPortrait(image, "", null, true);
      emblem.innerHTML = statusIcon("wilderness", "sow-hud__avatar-badge");
      emblem.hidden = false;
      return;
    }

    const slug =
      presentation.kind === "portrait" &&
      /^[a-z][a-z0-9_]*$/.test(presentation.slug || "")
        ? presentation.slug || "null"
        : "null";
    const src = avatarAssetUrl(
      avatarPortraitPath(slug, presentation.expression),
    );
    const reducedSource = avatarAssetUrl(
      avatarPortraitPath(
        slug,
        presentation.transition
          ? presentation.transition.to
          : presentation.expression,
      ),
    );
    setAvatarPortrait(
      image,
      src,
      presentation.transition,
      reducedMotion,
      reducedSource,
      deferLoad,
    );
    image.hidden = false;
  }

  function clearNotificationCard(parts: HudNotificationCard): void {
    clearNotificationEnterAnimation(parts.card);
    parts.card.hidden = true;
    parts.renderKey = "";
    parts.seal.innerHTML = "";
    parts.locate.hidden = true;
    parts.copy.textContent = "";
    parts.avatars.forEach(function (avatar) {
      avatar.wrapper.hidden = true;
      avatar.wrapper.className = "sow-hud__notification-avatar";
      avatar.image.hidden = true;
      avatarIdentityKeys.delete(avatar.image);
      setAvatarPortrait(avatar.image, "", null, true);
      if (avatar.image.removeAttribute) avatar.image.removeAttribute("src");
      else avatar.image.src = "";
      avatar.emblem.hidden = true;
      avatar.emblem.textContent = "";
    });
  }

  // A notice may name a hero ability by its catalog key; that name fills {ability}.
  function withAbilityName(
    values: Record<string, string>,
  ): Record<string, string> {
    if (!values.ability_key) return values;
    return Object.assign({}, values, {
      ability: SOW_t(values.ability_key, {}),
    });
  }

  function notificationIcon(
    key: string,
    values: Record<string, string>,
  ): string {
    // A notice that names the hero whose ability fired shows that ability's icon, keyed by the hero's art slug.
    if (values.hero_art) {
      return abilityIconMarkup(
        values.hero_art,
        "sow-hud__notification-ability",
        "draggable='false'",
      );
    }
    if (key.indexOf("nuke") >= 0)
      return hudIcon("ring_nuke", "sow-hud__notification-icon");
    if (key.indexOf("betrayal") >= 0)
      return statusIcon("traitor", "sow-hud__notification-icon");
    if (/elimination/.test(key))
      return statusIcon("death", "sow-hud__notification-icon");
    if (/attack/.test(key))
      return hudIcon("ring_attack", "sow-hud__notification-icon");
    if (key.indexOf("fleet") >= 0 || key === "hud.warship_ready")
      return hudIcon("ring_fleet", "sow-hud__notification-icon");
    if (key.indexOf("alliance") >= 0)
      return hudIcon("ring_alliance", "sow-hud__notification-icon");
    if (key.indexOf("request") >= 0)
      return hudIcon("ring_request", "sow-hud__notification-icon");
    if (key.indexOf("resource") >= 0)
      return hudIcon("ring_send", "sow-hud__notification-icon");
    if (/build|building|gold/.test(key))
      return hudIcon("tools", "sow-hud__notification-icon");
    return '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"></circle><path d="M12 7v10M7 12h10"></path></svg>';
  }

  function renderNotificationCard(
    parts: HudNotificationCard,
    item: NotificationRenderItem,
    contextual: boolean,
  ): void {
    const entry = item.entry || {};
    const key = String(entry.key || "hud.event");
    const avatars = contextual
      ? []
      : "avatars" in entry && Array.isArray(entry.avatars)
        ? entry.avatars
        : [];
    const renderKey =
      String(entry.id) +
      ":" +
      key +
      ":" +
      JSON.stringify(entry.values || {}) +
      ":" +
      JSON.stringify(avatars) +
      ":" +
      item.priority;
    const fleetId = "fleet_id" in entry ? entry.fleet_id : null;
    parts.locate.hidden = contextual || fleetId == null;
    if (!parts.locate.hidden) {
      parts.locate.dataset.fleetId = String(fleetId);
      parts.locate.disabled = !("fleet_available" in entry && entry.fleet_available);
      const label = SOW_t("hud.warship_locate");
      if (parts.locate.textContent !== label) parts.locate.textContent = label;
    }
    parts.card.hidden = false;
    if (parts.renderKey === renderKey) return;
    parts.renderKey = renderKey;
    const wasEntering = parts.card.classList.contains("is-entering");
    parts.card.className =
      "sow-hud__notification sow-hud__notification--premium" +
      (contextual ? " sow-hud__notification--contextual" : "") +
      (item.priority >= 4 ? " sow-hud__notification--urgent" : "") +
      (/resource_(received|sent)|ally_support/.test(key)
        ? " sow-hud__notification--support"
        : "") +
      (wasEntering ? " is-entering" : "");
    parts.seal.innerHTML = notificationIcon(key, entry.values || {});
    // An under-attack notice goes to the front, whichever part of it is tapped.
    const underAttack = key === "hud.attack_incoming";
    if (underAttack) parts.card.dataset.attackFront = "true";
    else delete parts.card.dataset.attackFront;
    const primaryPlayerId =
      !contextual && avatars[0] && avatars[0].player_id != null
        ? Number(avatars[0].player_id)
        : NaN;
    if (Number.isFinite(primaryPlayerId)) {
      parts.card.dataset.command = "focus_player";
      parts.card.dataset.playerId = String(primaryPlayerId);
    } else {
      delete parts.card.dataset.command;
      delete parts.card.dataset.playerId;
    }
    parts.avatars.forEach(function (slot, index) {
      const presentation = avatars[index] || null;
      slot.wrapper.hidden = !presentation;
      slot.wrapper.className =
        "sow-hud__notification-avatar" +
        (index > 0 && avatars[index - 1]
          ? " sow-hud__notification-avatar--overlap"
          : "");
      const slotPlayerId =
        !contextual && presentation && presentation.player_id != null
          ? underAttack
            ? primaryPlayerId
            : Number(presentation.player_id)
          : NaN;
      if (Number.isFinite(slotPlayerId)) {
        slot.wrapper.dataset.command = "focus_player";
        slot.wrapper.dataset.playerId = String(slotPlayerId);
      } else {
        delete slot.wrapper.dataset.command;
        delete slot.wrapper.dataset.playerId;
      }
      renderAvatarIdentity(slot.image, slot.emblem, presentation);
    });
    parts.copy.textContent = SOW_t(key, withAbilityName(entry.values || {}));
    const descriptionKey = (entry.values || {}).description_key;
    if (descriptionKey && key === "hud.ability_notice") {
      parts.copy.textContent += " · " + SOW_t(descriptionKey, {});
    }
  }

  function positionMapFeedback(
    entry: HudMapFeedback,
    card: HudNotificationCard,
  ): void {
    const width = Math.max(1, window.innerWidth || 1);
    const height = Math.max(1, window.innerHeight || 1);
    const rect = card.card.getBoundingClientRect
      ? card.card.getBoundingClientRect()
      : null;
    const cardWidth = Math.min(
      rect && rect.width ? rect.width : 320,
      width - 16,
    );
    const cardHeight = rect && rect.height ? rect.height : 52;
    let dockReserve = 0;
    if (width <= 720 && window.getComputedStyle && hudRoot) {
      dockReserve =
        Number.parseFloat(
          window
            .getComputedStyle(hudRoot)
            .getPropertyValue("--sow-dock-reserve"),
        ) || 128;
    }
    let x = Number(entry.x);
    let y = Number(entry.y);
    if (!Number.isFinite(x)) x = width * 0.5;
    if (!Number.isFinite(y)) y = height * 0.5;
    const halfWidth = cardWidth * 0.5;
    const maxLeft = Math.max(halfWidth + 8, width - halfWidth - 8);
    const left = Math.max(halfWidth + 8, Math.min(maxLeft, x));
    const safeTop = Math.min(72, Math.max(8, height - cardHeight - 8));
    const maxTop = Math.max(safeTop, height - cardHeight - dockReserve - 8);
    let top = y - cardHeight - 14;
    if (top < safeTop) top = y + 14;
    top = Math.max(safeTop, Math.min(maxTop, top));
    hudRefs!.mapFeedback.style.left = left + "px";
    hudRefs!.mapFeedback.style.top = top + "px";
  }

  function measureHudScreen(): HudScreenSize {
    hudScreenSize = {
      width: (hudRoot && hudRoot.clientWidth) || window.innerWidth || 0,
      height: (hudRoot && hudRoot.clientHeight) || window.innerHeight || 0,
    };
    return hudScreenSize;
  }

  // Observers reuse the reading from the last update or viewport change instead of forcing another layout.
  function cachedHudScreen(): HudScreenSize {
    return hudScreenSize || measureHudScreen();
  }

  function compactHudDensity(width: number, height: number): number {
    width = Number(width);
    height = Number(height);
    if (
      !Number.isFinite(width) ||
      !Number.isFinite(height) ||
      width <= height ||
      width <= 0 ||
      height <= 0
    )
      return 1;
    return Math.max(0.65, Math.min(1, width / 960, height / 720));
  }

  function writeHudDensity(
    target: HTMLElement | null,
    density: number,
    storyRoot: boolean,
  ): void {
    if (!target) return;
    if (density < 1) {
      if (target.dataset.compact !== "true") target.dataset.compact = "true";
      const values: Record<string, string> = {
        "--sow-hud-density": density.toFixed(4),
        "--sow-hud-hit-target-zoom": (1 / density).toFixed(4),
        "--sow-hud-text-primary-size": (12 / density).toFixed(2) + "px",
        "--sow-hud-text-secondary-size": (11 / density).toFixed(2) + "px",
        "--sow-player-panel-height":
          (storyRoot ? 92 * density : 92).toFixed(2) + "px",
      };
      if (!storyRoot) {
        values["--sow-tutorial-progress-height"] = "24px";
        values["--sow-tutorial-progress-label-size"] =
          (14 / density).toFixed(2) + "px";
      }
      Object.keys(values).forEach(function (property) {
        if (target.style.getPropertyValue(property) !== values[property])
          target.style.setProperty(property, values[property]);
      });
    } else {
      if (target.dataset.compact) delete target.dataset.compact;
      [
        "--sow-hud-density",
        "--sow-hud-hit-target-zoom",
        "--sow-hud-text-primary-size",
        "--sow-hud-text-secondary-size",
        "--sow-player-panel-height",
        "--sow-tutorial-progress-height",
        "--sow-tutorial-progress-label-size",
      ].forEach(function (property) {
        if (target.style.getPropertyValue(property))
          target.style.removeProperty(property);
      });
    }
  }

  let compactHudDensityValue: number | null = null;

  function syncCompactHudDensity(hudScreen = cachedHudScreen()) {
    if (!hudRoot) return 1;
    const active = document.activeElement;
    const isEditingHudField =
      active &&
      hudRoot.contains(active) &&
      /^(INPUT|TEXTAREA|SELECT)$/.test(active.tagName || "");
    const density =
      isEditingHudField && compactHudDensityValue !== null
        ? compactHudDensityValue
        : compactHudDensity(hudScreen.width, hudScreen.height);
    compactHudDensityValue = density;
    writeHudDensity(hudRoot, density, false);
    writeHudDensity(document.getElementById("sow-story"), density, true);
    if (density < 1) {
      const operationCap =
        Math.max(0, (hudScreen.height * 0.28) / density).toFixed(1) + "px";
      if (
        hudRoot.style.getPropertyValue(
          "--sow-hud-layout-operations-max-height",
        ) !== operationCap
      ) {
        hudRoot.style.setProperty(
          "--sow-hud-layout-operations-max-height",
          operationCap,
        );
      }
    } else if (
      hudRoot.style.getPropertyValue("--sow-hud-layout-operations-max-height")
    ) {
      hudRoot.style.removeProperty("--sow-hud-layout-operations-max-height");
    }
    return density;
  }

  function clearCompactHudDensity() {
    compactHudDensityValue = null;
    writeHudDensity(hudRoot, 1, false);
    writeHudDensity(document.getElementById("sow-story"), 1, true);
    if (
      hudRoot &&
      hudRoot.style.getPropertyValue("--sow-hud-layout-operations-max-height")
    ) {
      hudRoot.style.removeProperty("--sow-hud-layout-operations-max-height");
    }
    if (
      hudRoot &&
      hudRoot.style.getPropertyValue("--sow-hud-layout-operations-bottom")
    ) {
      hudRoot.style.removeProperty("--sow-hud-layout-operations-bottom");
    }
  }

  function syncDefaultDockReserve() {
    if (hudRefs!.dock && hudRefs!.dock.hidden) {
      hudRoot!.style.setProperty("--sow-dock-reserve", "0px");
    } else {
      hudRoot!.style.removeProperty("--sow-dock-reserve");
    }
  }

  function syncCompactHudBounds(hudScreen = cachedHudScreen()) {
    if (!hudRoot || !hudRefs) return;
    const viewport = window.visualViewport;
    const viewHeight = (viewport && viewport.height) || hudScreen.height;
    const viewTop = (viewport && viewport.offsetTop) || 0;
    const viewBottom = Math.max(0, hudScreen.height - viewHeight - viewTop);
    const viewportValues: Record<string, string> = {
      "--sow-hud-dialog-view-height": viewHeight + "px",
      "--sow-hud-dialog-view-top": viewTop + "px",
      "--sow-hud-dialog-view-bottom": viewBottom + "px",
    };
    Object.keys(viewportValues).forEach(function (key) {
      if (hudRoot.style.getPropertyValue(key) !== viewportValues[key])
        hudRoot.style.setProperty(key, viewportValues[key]);
    });
    const density = syncCompactHudDensity(hudScreen);
    const coarsePointer =
      window.matchMedia &&
      window.matchMedia("(hover: none) and (pointer: coarse)").matches;
    const compact = coarsePointer && density < 1;
    // Measure before writing. The stack rects below are read after the writes they depend on.
    const dockInnerEl =
      hudRefs.dock &&
      hudRefs.dock.querySelector<HTMLElement>(".sow-hud__dock-inner");
    let operationAnchorTop = window.innerHeight;
    [dockInnerEl || hudRefs.dock].forEach(function (element) {
      if (!element || element.hidden || !element.getClientRects().length)
        return;
      if (hudRefs!.dock && hudRefs!.dock.hidden) return;
      operationAnchorTop = Math.min(
        operationAnchorTop,
        element.getBoundingClientRect().top,
      );
    });
    let top = 0;
    let actionTop = 56;
    if (compact) {
      [
        hudRefs.topbar,
        hudRefs.nameplate,
        document.querySelector<HTMLElement>("#sow-story .sow-story__objective"),
      ].forEach(function (element) {
        if (!element || element.hidden || !element.getClientRects().length)
          return;
        top = Math.max(top, element.getBoundingClientRect().bottom);
      });
      if (hudRefs.topbar && hudRefs.topbar.getClientRects().length)
        actionTop = Math.ceil(
          hudRefs.topbar.getBoundingClientRect().bottom + 8,
        );
    }
    const setPropIfChanged = function (property: string, value: string): void {
      if (hudRoot.style.getPropertyValue(property) !== value) {
        hudRoot.style.setProperty(property, value);
      }
    };
    const removePropIfPresent = function (property: string): void {
      if (hudRoot.style.getPropertyValue(property)) {
        hudRoot.style.removeProperty(property);
      }
    };
    if (operationAnchorTop < window.innerHeight) {
      setPropIfChanged(
        "--sow-hud-layout-operations-bottom",
        Math.ceil(window.innerHeight - operationAnchorTop + 6) + "px",
      );
    } else {
      removePropIfPresent("--sow-hud-layout-operations-bottom");
    }
    if (!compact) {
      ["--sow-hud-layout-top-reserve", "--sow-hud-layout-bottom-edge"].forEach(
        function (property) {
          removePropIfPresent(property);
        },
      );
      syncDefaultDockReserve();
      return;
    }
    setPropIfChanged(
      "--sow-hud-layout-top-reserve",
      Math.ceil(top + 8) + "px",
    );
    const dockInner =
      hudRefs.dock &&
      hudRefs.dock.querySelector<HTMLElement>(".sow-hud__dock-inner");
    const safeBottom =
      Number.parseFloat(
        window.getComputedStyle(hudRoot).getPropertyValue("--sow-sab"),
      ) || 0;
    let stackTop = window.innerHeight;
    let stackBottom = 0;
    [dockInner, hudRefs.operations].forEach(function (element) {
      if (!element || element.hidden || !element.getClientRects().length)
        return;
      const rect = element.getBoundingClientRect();
      stackTop = Math.min(stackTop, rect.top);
      stackBottom = Math.max(stackBottom, rect.bottom);
    });
    if (stackBottom === 0) stackBottom = window.innerHeight;
    const stackHeight = Math.max(0, Math.ceil(stackBottom - stackTop));
    const dockReserve =
      stackHeight > 0 ? stackHeight + Math.max(8, safeBottom) + 8 : 0;
    setPropIfChanged("--sow-dock-reserve", dockReserve + "px");
    setPropIfChanged(
      "--sow-hud-layout-bottom-edge",
      Math.floor(stackTop - 8) + "px",
    );
    const freeOperationsHeight = Math.max(
      0,
      operationAnchorTop - Math.max(actionTop, top + 8) - safeBottom - 6,
    );
    const operationCap =
      Math.max(
        0,
        Math.min(window.innerHeight * 0.28, freeOperationsHeight) / density,
      ).toFixed(1) + "px";
    if (
      hudRoot.style.getPropertyValue(
        "--sow-hud-layout-operations-max-height",
      ) !== operationCap
    ) {
      hudRoot.style.setProperty(
        "--sow-hud-layout-operations-max-height",
        operationCap,
      );
    }
    if (
      activeMapFeedback &&
      mapFeedbackCard &&
      hudRefs.mapFeedback &&
      !hudRefs.mapFeedback.hidden
    )
      positionMapFeedback(activeMapFeedback.entry, mapFeedbackCard);
  }

  function clearMapFeedback() {
    if (mapFeedbackTimer) window.clearTimeout(mapFeedbackTimer);
    mapFeedbackTimer = null;
    activeMapFeedback = null;
    if (hudRefs && hudRefs.mapFeedback) {
      hudRefs.mapFeedback.hidden = true;
      hudRefs.mapFeedback.style.removeProperty("left");
      hudRefs.mapFeedback.style.removeProperty("top");
    }
    if (mapFeedbackCard) {
      mapFeedbackCard.card.classList.remove(
        "sow-hud__map-feedback-card--visible",
      );
      clearNotificationCard(mapFeedbackCard);
    }
  }

  function renderMapFeedback(entry: HudMapFeedback | null): void {
    if (!hudRefs || !hudRefs.mapFeedback || !mapFeedbackCard) return;
    const card = mapFeedbackCard;
    if (!entry) {
      if (activeMapFeedback || mapFeedbackTimer) clearMapFeedback();
      return;
    }
    const id = Number(entry.id);
    if (!Number.isSafeInteger(id) || id <= mapFeedbackCursor) return;
    mapFeedbackCursor = id;
    const age = Math.max(0, Number(entry.age_ms) || 0);
    clearMapFeedback();
    if (age >= MAP_FEEDBACK_DURATION_MS) return;
    const now = Date.now();
    const feedback: ActiveMapFeedback = {
      entry: entry,
      priority: 1,
      expiresAt: now + MAP_FEEDBACK_DURATION_MS - age,
    };
    activeMapFeedback = feedback;
    hudRefs.mapFeedback.hidden = false;
    renderNotificationCard(card, feedback, true);
    positionMapFeedback(entry, card);
    card.card.classList.remove("sow-hud__map-feedback-card--visible");
    void card.card.offsetWidth;
    card.card.classList.add("sow-hud__map-feedback-card--visible");
    mapFeedbackTimer = window.setTimeout(
      function () {
        card.card.classList.remove("sow-hud__map-feedback-card--visible");
        mapFeedbackTimer = window.setTimeout(function () {
          mapFeedbackTimer = null;
          clearMapFeedback();
        }, MAP_FEEDBACK_FADE_OUT_MS);
      },
      Math.max(0, feedback.expiresAt - Date.now()),
    );
  }

  function createPlayerIdentity(): PlayerIdentityParts {
    const identity = document.createElement("div");
    identity.className = "sow-hud__request-identity";
    const avatar = document.createElement("span");
    avatar.className = "sow-hud__notification-avatar";
    const portrait = document.createElement("img");
    portrait.className = "sow-hud__notification-portrait";
    portrait.alt = "";
    portrait.draggable = false;
    bindAvatarFallback(portrait);
    const emblem = document.createElement("span");
    emblem.className = "sow-hud__notification-emblem";
    avatar.append(portrait, emblem);
    const copy = document.createElement("div");
    copy.className = "sow-hud__request-copy";
    const name = document.createElement("bdi");
    name.className = "sow-hud__request-name";
    copy.appendChild(name);
    identity.append(avatar, copy);
    return {
      element: identity,
      portrait: portrait,
      emblem: emblem,
      copy: copy,
      name: name,
    };
  }

  function renderPlayerIdentity(
    parts: PlayerIdentityParts,
    name: string | null | undefined,
    avatar: HudAvatarIdentity | null | undefined,
  ): void {
    const displayName = name || SOW_t("hud.player_name");
    if (parts.name.textContent !== displayName)
      parts.name.textContent = displayName;
    renderAvatarIdentity(
      parts.portrait,
      parts.emblem,
      avatar || { kind: "fallback" },
    );
  }

  function restoreHudFocus(target: HTMLElement | null): void {
    if (target && !target.isConnected && target.id)
      target = document.getElementById(target.id);
    if (!target || !target.isConnected || !target.getClientRects().length)
      target = document.getElementById("blade");
    if (target && typeof target.focus === "function")
      target.focus({ preventScroll: true });
  }

  function tWithFallback(
    key: string,
    vars?: Record<string, string>,
    fallback?: string,
  ): string {
    const text = SOW_t(key, vars);
    if (text === key && fallback) {
      return fallback.replace(/\{(\w+)\}/g, function (_m, name) {
        return vars && vars[name] != null ? vars[name] : "";
      });
    }
    return text;
  }

  function createInboxRequest(
    request: HudInboxRequest,
    variant: "inbox" | "toast" = "inbox",
  ): InboxRequestParts {
    const element = document.createElement("article");
    element.className =
      "sow-hud__request-card" +
      (variant === "toast" ? " sow-hud__request-toast" : "");
    const identity = createPlayerIdentity();
    const headerRow = document.createElement("div");
    headerRow.className = "sow-hud__request-header-row";
    const type = document.createElement("span");
    type.className = "sow-hud__request-type";
    const timer = document.createElement("span");
    timer.className = "sow-hud__request-timer";
    timer.hidden = true;
    headerRow.append(type, timer);
    const resources = document.createElement("div");
    resources.className = "sow-hud__request-resources";
    // A trade's price sits after the swap mark: what they ask ⇄ what they give.
    const swap = document.createElement("span");
    swap.className = "sow-hud__request-swap";
    swap.setAttribute("aria-hidden", "true");
    swap.textContent = "⇄";
    const metric = function (kind: InboxAmount) {
      const element = document.createElement("span");
      element.className =
        "sow-hud__request-metric" + (kind.startsWith("pay_") ? " is-gain" : "");
      if (kind === "pay_gold") resources.appendChild(swap);
      if (kind === "gold" || kind === "pay_gold") {
        const icon = document.createElement("img");
        icon.className = "sow-hud__currency-icon sow-hud__currency-icon--gold";
        icon.src = currencyAsset("gold");
        icon.alt = "";
        element.appendChild(icon);
      } else element.innerHTML = hudIcon("troops", "sow-hud__inline-icon");
      const value = document.createElement("bdi");
      element.appendChild(value);
      resources.appendChild(element);
      return { element: element, value: value };
    };
    const amounts = {
      gold: metric("gold"),
      troops: metric("troops"),
      pay_gold: metric("pay_gold"),
      pay_troops: metric("pay_troops"),
    };
    identity.copy.append(headerRow, resources);
    const actions = document.createElement("div");
    actions.className = "sow-hud__request-actions";
    const buttons = (["accept", "reject"] as const).map(function (action) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "sow-hud__request-" + action;
      actions.appendChild(button);
      return button;
    });
    const timerBar = document.createElement("span");
    timerBar.className = "sow-hud__request-timer-bar";
    timerBar.setAttribute("aria-hidden", "true");
    const progressFill = document.createElement("span");
    progressFill.className = "sow-hud__request-timer-fill";
    timerBar.appendChild(progressFill);
    element.append(identity.element, actions, timerBar);
    return {
      element: element,
      portrait: identity.portrait,
      emblem: identity.emblem,
      copy: identity.copy,
      name: identity.name,
      type: type,
      timer: timer,
      progressFill: progressFill,
      resources: resources,
      amounts: amounts,
      swap: swap,
      accept: buttons[0],
      reject: buttons[1],
      requestKey: requestKey(request),
      patchedSignature: "",
      lastTimerSeconds: -1,
      lastTimerUrgent: null,
      countdownAnchorKey: "",
      countdownAnimAlt: false,
    };
  }

  function getInboxNumberFormat(): Intl.NumberFormat {
    const locale = String(window.SOW_LOCALE || "en");
    if (!cachedIntegerFormatter || cachedIntegerLocale !== locale) {
      cachedIntegerLocale = locale;
      cachedIntegerFormatter = new Intl.NumberFormat(locale, {
        maximumFractionDigits: 0,
      });
    }
    return cachedIntegerFormatter;
  }

  function patchRequestCardCountdown(
    row: InboxRequestParts,
    key: string,
    nowMs: number,
    reducedMotion = isRequestToastReducedMotion(),
  ): void {
    const countdown = readRequestCountdown(key, requestCountdowns, nowMs);
    if (!countdown) {
      if (!row.timer.hidden) row.timer.hidden = true;
      if (row.lastTimerUrgent !== false) {
        row.element.classList.remove("is-expiring");
        row.lastTimerUrgent = false;
      }
      if (row.countdownAnchorKey !== "") {
        row.countdownAnchorKey = "";
        row.progressFill.style.animation = "none";
        row.progressFill.style.transform = "scaleX(1)";
      }
      row.lastTimerSeconds = -1;
      return;
    }
    if (row.lastTimerSeconds !== countdown.remainingSeconds) {
      row.lastTimerSeconds = countdown.remainingSeconds;
      const label = tWithFallback(
        "hud.request_expires_in",
        { seconds: String(countdown.remainingSeconds) },
        countdown.remainingSeconds + "s",
      );
      if (row.timer.textContent !== label) row.timer.textContent = label;
    }
    if (row.timer.hidden) row.timer.hidden = false;
    if (row.lastTimerUrgent !== countdown.urgent) {
      row.lastTimerUrgent = countdown.urgent;
      row.element.classList.toggle("is-expiring", countdown.urgent);
    }
    const record = requestCountdowns.get(key);
    if (reducedMotion || !record) {
      if (row.countdownAnchorKey !== "reduced") {
        row.countdownAnchorKey = "reduced";
        row.progressFill.style.animation = "none";
      }
      const nextScale = "scaleX(" + countdown.progress.toFixed(3) + ")";
      if (row.progressFill.style.transform !== nextScale) {
        row.progressFill.style.transform = nextScale;
      }
      return;
    }
    const anchorKey =
      record.signature + ":" + Math.round(record.expiresAtMs) + ":" + record.ttlMs;
    if (row.countdownAnchorKey !== anchorKey) {
      row.countdownAnchorKey = anchorKey;
      row.countdownAnimAlt = !row.countdownAnimAlt;
      const elapsedMs = Math.max(0, record.ttlMs - countdown.remainingMs);
      const animName = row.countdownAnimAlt
        ? "sow-request-timer-drain-b"
        : "sow-request-timer-drain-a";
      row.progressFill.style.transform = "";
      row.progressFill.style.animation =
        animName + " " + record.ttlMs + "ms linear -" + elapsedMs + "ms 1 forwards";
    }
  }

  function patchInboxRequestCard(
    row: InboxRequestParts,
    request: HudInboxRequest,
    numbers: Intl.NumberFormat,
    nowMs: number,
    reducedMotion = isRequestToastReducedMotion(),
  ): void {
    const key = requestKey(request);
    const locale = String(window.SOW_LOCALE || "en");
    const sig =
      request.kind +
      ":" +
      request.requester_id +
      ":" +
      (request.is_renewal ? "1" : "0") +
      ":" +
      (request.call_id ?? 0) +
      ":" +
      (request.gold ?? 0) +
      ":" +
      (request.troops ?? 0) +
      ":" +
      (request.pay_gold ?? 0) +
      ":" +
      (request.pay_troops ?? 0) +
      ":" +
      (request.active === false ? "0" : "1") +
      ":" +
      (request.name || "") +
      ":" +
      (request.avatar
        ? request.avatar.kind +
          ":" +
          (request.avatar.slug || "") +
          ":" +
          (request.avatar.player_id ?? "") +
          ":" +
          (request.avatar.expression || "") +
          ":" +
          avatarTransitionKey(request.avatar.transition)
        : "") +
      ":" +
      locale;
    if (row.patchedSignature === sig && row.requestKey === key) {
      patchRequestCardCountdown(row, key, nowMs, reducedMotion);
      return;
    }
    row.patchedSignature = sig;
    row.requestKey = key;
    if (row.element.dataset.requestKey !== key) {
      row.element.dataset.requestKey = key;
    }
    const name = request.name || SOW_t("hud.player_name");
    renderPlayerIdentity(row, name, request.avatar);
    const values: Record<string, string> = { name: name };
    let trade = false;
    (["gold", "troops", "pay_gold", "pay_troops"] as const).forEach(
      function (kind) {
        let value = Number(request[kind]);
        value = Number.isFinite(value) ? Math.max(0, Math.floor(value)) : 0;
        if (value > 0 && kind.startsWith("pay_")) trade = true;
        values[kind] = numbers.format(value);
        row.amounts[kind].value.textContent = values[kind];
        row.amounts[kind].element.hidden = value === 0;
        row.amounts[kind].element.setAttribute(
          "aria-label",
          SOW_t(kind.endsWith("gold") ? "hud.gold" : "hud.troops") +
            ": " +
            values[kind],
        );
      },
    );
    row.swap.hidden = !trade;
    const isRenewal = request.kind === "alliance" && Boolean(request.is_renewal);
    const isHelp = request.kind === "help";
    const isResources = request.kind === "resources";
    const hasResourceAmounts = values.gold !== "0" || values.troops !== "0";
    row.type.textContent = isHelp
      ? tWithFallback(
          "hud.help_call_title",
          undefined,
          SOW_t("hud.resource_request_title"),
        )
      : isResources
        ? trade
          ? SOW_t("hud.trade_offer_title")
          : SOW_t("hud.resource_request_title")
        : isRenewal
          ? tWithFallback(
              "hud.alliance_renew_prompt",
              undefined,
              SOW_t("hud.alliance_request_title"),
            )
          : SOW_t("hud.alliance_request_title");
    row.element.classList.toggle("is-renewal", isRenewal);
    row.resources.hidden = isHelp ? !hasResourceAmounts : !isResources;
    row.element.setAttribute(
      "aria-label",
      isHelp
        ? tWithFallback(
            "hud.help_call_aria",
            values,
            SOW_t("hud.resource_request", values),
          )
        : SOW_t(
            !isResources
              ? "hud.alliance_request"
              : trade
                ? "hud.trade_offer"
                : "hud.resource_request",
            values,
          ),
    );
    const suffix = isHelp
      ? "_help_call"
      : isResources
        ? "_resource_request"
        : "_alliance";
    row.accept.dataset.command = "accept" + suffix;
    row.accept.dataset.playerId = String(request.requester_id);
    row.reject.dataset.command = "reject" + suffix;
    row.reject.dataset.playerId = String(request.requester_id);
    row.accept.textContent = SOW_t(
      isHelp || (isResources && !trade) ? "hud.send" : "hud.accept",
    );
    row.reject.textContent = SOW_t(
      isHelp || isResources ? "hud.ignore_request" : "hud.reject",
    );
    row.accept.disabled = request.active === false;
    SOWTooltip.set(
      row.accept,
      row.accept.disabled ? SOW_t("hud.action_unavailable") : null,
    );
    row.element.classList.toggle("is-inactive", row.accept.disabled);
    patchRequestCardCountdown(row, key, nowMs, reducedMotion);
  }

  function syncAllRequestCountdowns(): void {
    if (!hudRefs) return;
    const nowMs = Date.now();
    const reducedMotion = isRequestToastReducedMotion();
    if (activeHudPanel === "inbox") {
      for (const key of hudRefs.inboxRequestKeys) {
        const row = hudRefs.inboxRequests[key];
        if (row) patchRequestCardCountdown(row, key, nowMs, reducedMotion);
      }
    }
    for (const card of hudRefs.requestToastCards) {
      patchRequestCardCountdown(card, card.requestKey, nowMs, reducedMotion);
    }
  }

  function stopRequestTimers(): void {
    if (requestToastExpiryTimer) {
      window.clearTimeout(requestToastExpiryTimer);
      requestToastExpiryTimer = null;
    }
    if (requestCountdownTimer) {
      window.clearTimeout(requestCountdownTimer);
      requestCountdownTimer = null;
    }
  }

  function nextCountdownDelayMs(nowMs: number): number | null {
    if (!hudRefs || requestCountdowns.size === 0) return null;
    let minDelay = Infinity;
    const observeKey = function (key: string): void {
      const record = requestCountdowns.get(key);
      if (!record) return;
      const remainingMs = Math.max(0, record.expiresAtMs - nowMs);
      if (remainingMs <= 0) return;
      const rem = remainingMs % 1000;
      const delay = rem > 0 ? rem : 1000;
      if (delay < minDelay) minDelay = delay;
    };
    if (activeHudPanel === "inbox") {
      for (const key of hudRefs.inboxRequestKeys) observeKey(key);
    }
    for (const card of hudRefs.requestToastCards) observeKey(card.requestKey);
    if (!Number.isFinite(minDelay)) return null;
    return Math.max(80, Math.min(1050, Math.ceil(minDelay) + 15));
  }

  function ensureRequestCountdownLoop(): void {
    if (!visibilityListenerBound && typeof document !== "undefined") {
      visibilityListenerBound = true;
      document.addEventListener("visibilitychange", function () {
        if (!document.hidden && hudRefs) {
          syncAllRequestCountdowns();
          ensureRequestCountdownLoop();
        } else if (document.hidden && requestCountdownTimer) {
          window.clearTimeout(requestCountdownTimer);
          requestCountdownTimer = null;
        }
      });
    }
    if (requestCountdownTimer) {
      window.clearTimeout(requestCountdownTimer);
      requestCountdownTimer = null;
    }
    const isHidden = typeof document !== "undefined" && document.hidden;
    const needsTick =
      Boolean(hudRefs) &&
      !isHidden &&
      requestCountdowns.size > 0 &&
      (activeHudPanel === "inbox" || requestToastDeck.entries.length > 0);
    if (!needsTick) return;
    const delayMs = nextCountdownDelayMs(Date.now());
    if (delayMs === null) return;
    requestCountdownTimer = window.setTimeout(function () {
      requestCountdownTimer = null;
      syncAllRequestCountdowns();
      ensureRequestCountdownLoop();
    }, delayMs);
  }

  function isRequestToastReducedMotion(): boolean {
    if (hudRoot && hudRoot.classList.contains("is-reduced-motion")) return true;
    return Boolean(
      typeof window !== "undefined" &&
      window.matchMedia &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches,
    );
  }

  function syncRequestToastsContainerVisibility(
    inboxOpen: boolean,
    visibleCount: number,
  ): void {
    if (!hudRefs || !hudRefs.requestToasts) return;
    const visible = !inboxOpen && (visibleCount > 0 || leavingToastCards.size > 0);
    if (lastRequestToastsVisible !== visible) {
      lastRequestToastsVisible = visible;
      hudRefs.requestToasts.hidden = !visible;
      if (hudRoot) {
        hudRoot.dataset.requestToastsVisible = String(visible);
      }
    }
    if (lastRequestToastsStackCount !== visibleCount) {
      lastRequestToastsStackCount = visibleCount;
      hudRefs.requestToasts.dataset.stackCount = String(visibleCount);
    }
  }

  function finalizeLeavingToastCard(key: string): void {
    const active = leavingToastCards.get(key);
    if (!active) return;
    if (active.timer !== null) {
      window.clearTimeout(active.timer);
    }
    leavingToastCards.delete(key);
    active.element.remove();
    syncRequestToastsContainerVisibility(
      activeHudPanel === "inbox",
      hudRefs ? hudRefs.requestToastCards.length : 0,
    );
  }

  function clearLeavingRequestToasts(): void {
    pendingToastExitModes.clear();
    for (const [key, active] of Array.from(leavingToastCards.entries())) {
      if (active.timer !== null) {
        window.clearTimeout(active.timer);
      }
      leavingToastCards.delete(key);
      active.element.remove();
    }
  }

  function startLeavingToastCard(
    card: RequestToastCardParts,
    mode: RequestToastExitMode,
  ): void {
    finalizeLeavingToastCard(card.requestKey);
    const el = card.element;
    el.classList.remove("is-entering", "is-front", "is-stacked");
    if (
      activeHudPanel === "inbox" ||
      isRequestToastReducedMotion() ||
      leavingToastCards.size >= 3
    ) {
      el.remove();
      return;
    }
    el.classList.add("is-leaving", "is-leaving-" + mode);
    el.style.zIndex = String(MAX_TOAST_Z_BASE + 2);
    const onDone = function (event?: AnimationEvent): void {
      if (
        event &&
        (event.target !== el ||
          !event.animationName ||
          event.animationName.indexOf("sow-request-toast-leave-") !== 0)
      ) {
        return;
      }
      el.removeEventListener("animationend", onDone as EventListener);
      finalizeLeavingToastCard(card.requestKey);
    };
    el.addEventListener("animationend", onDone as EventListener);
    const timer = window.setTimeout(function () {
      finalizeLeavingToastCard(card.requestKey);
    }, 320);
    leavingToastCards.set(card.requestKey, { element: el, timer });
  }

  function triggerRequestToastEnterAnimation(el: HTMLElement): void {
    if (isRequestToastReducedMotion()) {
      el.classList.remove("is-entering");
      return;
    }
    el.classList.add("is-entering");
    const onDone = function (event?: AnimationEvent): void {
      if (
        event &&
        (event.target !== el ||
          !event.animationName ||
          event.animationName.indexOf("sow-request-toast-enter") !== 0)
      ) {
        return;
      }
      el.removeEventListener("animationend", onDone as EventListener);
      el.classList.remove("is-entering");
    };
    el.addEventListener("animationend", onDone as EventListener);
    window.setTimeout(function () {
      el.classList.remove("is-entering");
    }, 320);
  }

  function renderRequestToasts(
    requests: HudInboxRequest[],
    inboxOpen: boolean,
    hudScreen: HudScreenSize = cachedHudScreen(),
    force = false,
  ): void {
    if (!hudRefs || !hudRefs.requestToasts || !hudRefs.requestToastStack) return;
    if (
      !force &&
      !inboxOpen &&
      requests.length === 0 &&
      requestToastDeck.entries.length === 0 &&
      hudRefs.requestToastCards.length === 0 &&
      leavingToastCards.size === 0 &&
      lastRequestToastsVisible === false
    ) {
      return;
    }
    const maxVisible = resolveRequestToastMaxVisible(
      hudScreen.width,
      hudScreen.height,
      Boolean(hudRoot && hudRoot.dataset.compact === "true"),
    );
    const inputKey =
      String(window.SOW_LOCALE || "en") +
      ":" +
      requestToastStateVersion +
      ":" +
      (inboxOpen ? "1" : "0") +
      ":" +
      (allianceOfferToastPinned ? "1" : "0") +
      ":" +
      maxVisible;
    if (!force && inputKey === requestToastRenderKey) {
      return;
    }
    requestToastRenderKey = inputKey;

    if (inboxOpen) {
      clearLeavingRequestToasts();
    }
    const nowMs = Date.now();
    const view = reconcileRequestToastDeck(
      requestToastDeck,
      requests,
      requestCountdowns,
      nowMs,
      {
        inboxOpen: inboxOpen,
        maxVisible: maxVisible,
        pinAllianceToasts: allianceOfferToastPinned,
      },
    );
    if (requestToastExpiryTimer) {
      window.clearTimeout(requestToastExpiryTimer);
      requestToastExpiryTimer = null;
    }
    if (view.nextExpiryMs != null && view.visible.length > 0) {
      requestToastExpiryTimer = window.setTimeout(
        function () {
          requestToastExpiryTimer = null;
          requestToastStateVersion++;
          renderRequestToasts(latestInboxRequests, activeHudPanel === "inbox");
        },
        Math.max(20, view.nextExpiryMs - nowMs),
      );
    }
    const reducedMotion = isRequestToastReducedMotion();
    const existingByKey = new Map<string, RequestToastCardParts>();
    for (const card of hudRefs.requestToastCards) {
      existingByKey.set(card.requestKey, card);
    }
    const numbers = view.visible.length > 0 ? getInboxNumberFormat() : null;
    const nextCards: RequestToastCardParts[] = [];
    const visibleKeys = new Set<string>();
    view.visible.forEach(function (entry: RequestToastEntry, index: number) {
      visibleKeys.add(entry.key);
      if (leavingToastCards.has(entry.key)) {
        finalizeLeavingToastCard(entry.key);
      }
      let card = existingByKey.get(entry.key);
      const isNew = !card;
      if (!card) {
        card = Object.assign(
          createInboxRequest(entry.request, "toast"),
          { stackIndex: index },
        );
      }
      card.stackIndex = index;
      patchInboxRequestCard(
        card,
        entry.request,
        numbers!,
        nowMs,
        reducedMotion,
      );
      card.element.dataset.stackIndex = String(index);
      card.element.style.setProperty("--stack-i", String(index));
      card.element.classList.toggle("is-front", index === 0);
      card.element.classList.toggle("is-stacked", index > 0);
      if (index > 0) {
        // Clear any leftover entrance lock immediately when pushed back into the 3D deck.
        card.element.classList.remove("is-entering");
      } else if (isNew) {
        triggerRequestToastEnterAnimation(card.element);
      }
      nextCards.push(card);
    });
    for (const [key, oldCard] of existingByKey.entries()) {
      if (!visibleKeys.has(key)) {
        const mode = pendingToastExitModes.get(key) || "expire";
        pendingToastExitModes.delete(key);
        startLeavingToastCard(oldCard, mode);
      }
    }
    // Insert active deck cards back-to-front at indices 0..N-1; leaving cards remain at >= N while flying out.
    nextCards.forEach(function (card, index) {
      card.element.style.zIndex = String(MAX_TOAST_Z_BASE - index);
      const before = hudRefs!.requestToastStack.children[index] || null;
      if (before !== card.element) {
        hudRefs!.requestToastStack.insertBefore(card.element, before);
      }
    });
    hudRefs.requestToastCards = nextCards;
    const serverAllianceCount = Number(hudState?.hud?.alliance_inbox_count || 0);
    const overflowCount = Math.max(
      view.overflowCount,
      Math.max(0, serverAllianceCount - view.visible.length),
    );
    if (overflowCount > 0) {
      hudRefs.requestToastMore.textContent = tWithFallback(
        "hud.request_stack_more",
        { count: String(overflowCount) },
        "+" + overflowCount,
      );
      hudRefs.requestToastMore.hidden = false;
    } else {
      hudRefs.requestToastMore.hidden = true;
    }
    syncRequestToastsContainerVisibility(inboxOpen, view.visible.length);
    ensureRequestCountdownLoop();
  }

  const MAX_TOAST_Z_BASE = 10;

  function matchesInboxFilter(
    request: HudInboxRequest,
    filter: InboxCategoryFilter,
  ): boolean {
    if (filter === "all") return true;
    if (filter === "alliance") return request.kind === "alliance";
    return request.kind === "resources" || request.kind === "help";
  }

  function inboxRequestIntent(
    request: HudInboxRequest,
    accept: boolean,
  ): string {
    if (request.kind === "alliance") {
      return accept ? "accept_alliance" : "reject_alliance";
    }
    if (request.kind === "resources") {
      return accept ? "accept_resource_request" : "reject_resource_request";
    }
    return accept ? "accept_help_call" : "reject_help_call";
  }

  const MAX_INBOX_DOM_ROWS = 48;

  function renderInbox(requests: HudInboxRequest[]): void {
    if (!hudRefs || !hudRefs.inboxRows || !Array.isArray(requests)) return;
    const serverTotalCount = Number(hudState?.hud?.inbox_count || 0);
    const serverAllianceCount = Number(hudState?.hud?.alliance_inbox_count || 0);
    const renderKey =
      String(window.SOW_LOCALE || "en") +
      ":" +
      inboxFilter +
      ":" +
      inboxDataVersion +
      ":" +
      serverTotalCount +
      ":" +
      serverAllianceCount;
    if (renderKey === hudRefs.inboxRenderKey) return;
    const nowMs = Date.now();
    const reducedMotion = isRequestToastReducedMotion();
    const previous = hudRefs.inboxRequests;
    const previousKeys = hudRefs.inboxRequestKeys;
    const focusedKey = previousKeys.find(function (key) {
      return previous[key].element.contains(document.activeElement);
    });
    const next: Record<string, InboxRequestParts> = Object.create(null);
    const seenKeys = new Set<string>();
    const keys: string[] = [];
    let totalCount = 0;
    let allianceCount = 0;
    let aidCount = 0;
    const numbers = getInboxNumberFormat();
    for (let i = 0; i < requests.length; i++) {
      const request = requests[i];
      if (!isValidInboxRequest(request)) continue;
      const key = requestKey(request);
      if (seenKeys.has(key)) continue;
      seenKeys.add(key);
      totalCount += 1;
      if (request.kind === "alliance") {
        allianceCount += 1;
      } else {
        aidCount += 1;
      }
      if (!matchesInboxFilter(request, inboxFilter)) continue;
      if (keys.length >= MAX_INBOX_DOM_ROWS) continue;
      const row = previous[key] || createInboxRequest(request, "inbox");
      patchInboxRequestCard(row, request, numbers, nowMs, reducedMotion);
      next[key] = row;
      keys.push(key);
    }
    previousKeys.forEach(function (key) {
      if (!next[key]) previous[key].element.remove();
    });
    keys.forEach(function (key, index) {
      const row = next[key].element;
      const before = hudRefs!.inboxRows!.children[index] || null;
      if (before !== row) hudRefs!.inboxRows.insertBefore(row, before);
    });
    hudRefs.inboxRequests = next;
    hudRefs.inboxRequestKeys = keys;
    hudRefs.inboxRenderKey = renderKey;
    const displayTotalCount = Math.max(totalCount, serverTotalCount);
    const displayAllianceCount = Math.max(allianceCount, serverAllianceCount);
    const displayAidCount = Math.max(
      aidCount,
      Math.max(0, displayTotalCount - displayAllianceCount),
    );
    const filterCounts: Record<InboxCategoryFilter, number> = {
      all: displayTotalCount,
      alliance: displayAllianceCount,
      aid: displayAidCount,
    };
    hudRefs.inboxFilterButtons.forEach(function (tab) {
      const tabFilter = tab.dataset.inboxFilter as
        | InboxCategoryFilter
        | undefined;
      if (!tabFilter) return;
      const isSelected = tabFilter === inboxFilter;
      tab.classList.toggle("is-active", isSelected);
      tab.setAttribute("aria-selected", String(isSelected));
      const badge = tab.querySelector<HTMLElement>("[data-filter-count]");
      if (badge) {
        badge.textContent = numbers.format(filterCounts[tabFilter] || 0);
      }
    });
    const hasAcceptable = keys.some(function (key) {
      return !next[key].accept.disabled;
    });
    hudRefs.inboxBulk.hidden = keys.length < 2;
    hudRefs.inboxAcceptAll.disabled = !hasAcceptable;
    hudRefs.inboxRejectAll.disabled = false;
    hudRefs.inboxRows.hidden = keys.length === 0;
    if (hudRefs.inboxEmpty) {
      hudRefs.inboxEmpty.hidden = keys.length !== 0;
      hudRefs.inboxEmpty.textContent =
        displayTotalCount === 0
          ? SOW_t("hud.no_pending_requests")
          : tWithFallback(
              "hud.no_filtered_requests",
              {},
              "No requests in this category.",
            );
    }
    hudRefs.inboxTotal!.textContent = numbers.format(displayTotalCount);
    ensureRequestCountdownLoop();
    if (focusedKey && !next[focusedKey]) {
      const nextRow =
        next[keys[Math.min(previousKeys.indexOf(focusedKey), keys.length - 1)]];
      (nextRow
        ? nextRow.accept.disabled
          ? nextRow.reject
          : nextRow.accept
        : hudRefs.inboxClose
      ).focus();
    }
  }

  function triggerBellAnimation(): void {
    if (!hudRefs || !hudRefs.inboxButton) return;
    const btn = hudRefs.inboxButton;
    if (
      (btn.classList &&
        typeof btn.classList.contains === "function" &&
        btn.classList.contains("is-ringing")) ||
      (typeof bellRingTimer !== "undefined" && bellRingTimer !== null)
    ) {
      return;
    }
    const clearRinging = function (): void {
      if (hudRefs && hudRefs.inboxButton && hudRefs.inboxButton.classList) {
        const activeBtn = hudRefs.inboxButton;
        if (typeof activeBtn.classList.remove === "function") {
          activeBtn.classList.remove("is-ringing");
        } else if (typeof activeBtn.classList.toggle === "function") {
          activeBtn.classList.toggle("is-ringing", false);
        }
      }
      if (typeof bellRingTimer !== "undefined" && bellRingTimer) {
        if (typeof clearTimeout === "function") clearTimeout(bellRingTimer);
        bellRingTimer = null;
      }
    };
    if (btn.classList) {
      if (typeof btn.classList.add === "function") {
        btn.classList.add("is-ringing");
      } else if (typeof btn.classList.toggle === "function") {
        btn.classList.toggle("is-ringing", true);
      }
    }
    if (typeof btn.addEventListener === "function") {
      btn.addEventListener("animationend", clearRinging, { once: true });
    }
    if (typeof setTimeout === "function") {
      const timer = setTimeout(clearRinging, 850) as unknown as number;
      if (typeof bellRingTimer !== "undefined") {
        bellRingTimer = timer;
      }
    }
  }
  if (typeof window !== "undefined") {
    window.SOW_triggerBellAlert = triggerBellAnimation;
  }

  function syncNotificationsVisibleDataset(): void {
    if (!hudRoot) return;
    hudRoot.dataset.notificationsVisible = String(
      notificationCardsByKey.size > 0 || leavingNotificationCards.size > 0,
    );
  }

  function finalizeLeavingNotificationCard(key: string): void {
    const entry = leavingNotificationCards.get(key);
    if (!entry) return;
    if (entry.timer !== null) window.clearTimeout(entry.timer);
    leavingNotificationCards.delete(key);
    clearNotificationCard(entry.parts);
    entry.parts.card.remove();
    syncNotificationsVisibleDataset();
  }

  function finishLeavingNotificationCard(key: string): void {
    finalizeLeavingNotificationCard(key);
    if (compactNotificationPending && leavingNotificationCards.size === 0) {
      compactNotificationPending = false;
      renderNotifications([], true);
    }
  }

  function clearAllNotificationCards(): void {
    if (notificationTimer) {
      window.clearTimeout(notificationTimer);
      notificationTimer = null;
    }
    leavingNotificationCards.forEach(function (entry) {
      if (entry.timer !== null) window.clearTimeout(entry.timer);
      clearNotificationCard(entry.parts);
      entry.parts.card.remove();
    });
    leavingNotificationCards.clear();
    compactNotificationPending = false;
    notificationCardsByKey.forEach(function (parts) {
      clearNotificationCard(parts);
      parts.card.remove();
    });
    notificationCardsByKey.clear();
    notificationCards = [];
    syncNotificationsVisibleDataset();
  }

  function clearNotificationEnterAnimation(el: HTMLElement): void {
    const active = notificationEnterAnimations.get(el);
    if (!active) {
      el.classList.remove("is-entering");
      return;
    }
    if (active.frame !== null) window.cancelAnimationFrame(active.frame);
    if (active.timer !== null) window.clearTimeout(active.timer);
    if (active.listener) {
      el.removeEventListener("animationend", active.listener);
    }
    notificationEnterAnimations.delete(el);
    el.classList.remove("is-entering");
  }

  function triggerNotificationEnterAnimation(
    el: HTMLElement,
    restart = false,
  ): void {
    clearNotificationEnterAnimation(el);
    if (isRequestToastReducedMotion()) {
      return;
    }
    el.classList.remove("is-leaving");
    const start = function (): void {
      el.classList.add("is-entering");
      const active = {
        frame: null as number | null,
        timer: null as number | null,
        listener: null as EventListener | null,
      };
      const onDone: EventListener = function (event): void {
        const animation = event as AnimationEvent;
        if (
          animation.target !== el ||
          !animation.animationName ||
          animation.animationName.indexOf("sow-notification-enter") !== 0
        ) {
          return;
        }
        clearNotificationEnterAnimation(el);
      };
      active.listener = onDone;
      active.timer = window.setTimeout(function () {
        clearNotificationEnterAnimation(el);
      }, 320);
      notificationEnterAnimations.set(el, active);
      el.addEventListener("animationend", onDone);
    };
    if (!restart) {
      start();
      return;
    }
    const active = {
      frame: null as number | null,
      timer: null as number | null,
      listener: null as EventListener | null,
    };
    active.frame = window.requestAnimationFrame(function () {
      if (notificationEnterAnimations.get(el) !== active) return;
      notificationEnterAnimations.delete(el);
      if (!el.isConnected || el.hidden || isRequestToastReducedMotion()) return;
      start();
    });
    notificationEnterAnimations.set(el, active);
  }

  function startLeavingNotificationCard(
    key: string,
    parts: HudNotificationCard,
  ): void {
    finalizeLeavingNotificationCard(key);
    const el = parts.card;
    clearNotificationEnterAnimation(el);
    if (isRequestToastReducedMotion() || leavingNotificationCards.size >= 3) {
      clearNotificationCard(parts);
      el.remove();
      syncNotificationsVisibleDataset();
      return;
    }
    el.classList.add("is-leaving");
    const onDone = function (event?: AnimationEvent): void {
      if (
        event &&
        (event.target !== el ||
          !event.animationName ||
          event.animationName.indexOf("sow-notification-leave") !== 0)
      ) {
        return;
      }
      el.removeEventListener("animationend", onDone as EventListener);
      finishLeavingNotificationCard(key);
    };
    el.addEventListener("animationend", onDone as EventListener);
    const timer = window.setTimeout(function () {
      finishLeavingNotificationCard(key);
    }, 340);
    leavingNotificationCards.set(key, { parts, timer });
  }

  function renderNotifications(
    entries: HudNotification[],
    forceRefresh: boolean,
    hudScreen: HudScreenSize = cachedHudScreen(),
  ): void {
    if (!hudRefs || !hudRefs.notifications || !Array.isArray(entries)) return;
    let changed = Boolean(forceRefresh);
    const now = Date.now();
    const compact = window.SOWCampaignView.isCompactViewport(
      hudRoot,
      hudScreen.width,
      hudScreen.height,
    );
    const limit = compact ? 1 : 3;
    const repeatedGroups = new Set<string>();
    const unexpired = activeNotifications.filter(function (item) {
      return item.expiresAt > now;
    });
    if (unexpired.length !== activeNotifications.length) changed = true;
    activeNotifications = unexpired;
    if (activeNotifications.length > limit) {
      activeNotifications.sort(function (a, b) {
        return b.priority - a.priority || b.createdAt - a.createdAt;
      });
      activeNotifications.length = limit;
      changed = true;
    }
    let admittedAudioPriority: number | null = null;
    entries.forEach(function (entry) {
      const id = Number(entry && entry.id);
      if (!Number.isSafeInteger(id)) return;
      if (id <= notificationCursor) {
        if (entry.fleet_id != null) {
          const active = activeNotifications.find((item) => item.entry.id === id);
          if (active && "fleet_available" in active.entry &&
              active.entry.fleet_available !== entry.fleet_available) {
            active.entry = entry;
            changed = true;
          }
        }
        return;
      }
      notificationCursor = id;
      const age = Math.max(0, Number(entry.age_ms) || 0);
      if (age >= 3600) return;
      const createdAt = Date.now();
      const prio = Math.max(0, Number(entry.priority) || 0);
      const shouldCue =
        entry.key !== "hud.ability_notice" &&
        entry.key !== "hud.elimination" &&
        entry.key !== "hud.attack_incoming";
      const item = {
        entry: entry,
        priority: prio,
        group: entry.group ? String(entry.group) : "event:" + id,
        sumValues: Boolean(entry.sum_values),
        expiresAt: createdAt + 3600 - age,
        createdAt: createdAt,
        totals: null,
      };
      const existing = activeNotifications.find(function (candidate) {
        return candidate.group === item.group;
      });
      if (existing) {
        if (item.sumValues) {
          const merged = Object.assign({}, existing.entry.values || {});
          const totals = existing.totals || Object.create(null);
          const numberFmt = getInboxNumberFormat();
          ["gold", "troops", "count", "attackers"].forEach(function (key) {
            const addedRaw = (entry.values || {})[key];
            if (totals[key] == null && merged[key] != null) {
              totals[key] = Number(String(merged[key]).replace(/,/g, "")) || 0;
            }
            if (addedRaw != null) {
              const added = Number(String(addedRaw).replace(/,/g, ""));
              if (Number.isFinite(added))
                totals[key] = (totals[key] || 0) + added;
            }
            if (totals[key] != null) {
              merged[key] = numberFmt.format(totals[key]);
            }
          });
          let mergedKey = entry.key;
          if (item.group.indexOf("resource:") === 0) {
            const direction = item.group.split(":")[1];
            const hasGold = Number(totals.gold || 0) > 0;
            const hasTroops = Number(totals.troops || 0) > 0;
            const resourceSuffix =
              hasGold && hasTroops ? "both" : hasGold ? "gold" : "troops";
            mergedKey = "hud.resource_" + direction + "_" + resourceSuffix;
          }
          item.entry = Object.assign({}, entry, {
            key: mergedKey,
            values: merged,
          });
          item.totals = totals;
        }
        existing.entry = item.entry;
        existing.priority = Math.max(existing.priority, item.priority);
        existing.expiresAt = item.expiresAt;
        existing.createdAt = item.createdAt;
        existing.sumValues = item.sumValues;
        existing.group = item.group;
        existing.totals = item.totals;
        repeatedGroups.add(item.group);
        if (shouldCue) {
          admittedAudioPriority =
            admittedAudioPriority === null ? prio : Math.max(admittedAudioPriority, prio);
        }
        changed = true;
        return;
      }
      if (activeNotifications.length < limit) {
        activeNotifications.push(item);
        if (shouldCue) {
          admittedAudioPriority =
            admittedAudioPriority === null ? prio : Math.max(admittedAudioPriority, prio);
        }
        changed = true;
        return;
      }
      let replaceIndex = 0;
      for (let i = 1; i < activeNotifications.length; i += 1) {
        const current = activeNotifications[i];
        const candidate = activeNotifications[replaceIndex];
        if (
          current.priority < candidate.priority ||
          (current.priority === candidate.priority &&
            current.createdAt < candidate.createdAt)
        )
          replaceIndex = i;
      }
      if (item.priority > activeNotifications[replaceIndex].priority) {
        activeNotifications[replaceIndex] = item;
        if (shouldCue) {
          admittedAudioPriority =
            admittedAudioPriority === null ? prio : Math.max(admittedAudioPriority, prio);
        }
        changed = true;
      }
    });
    if (admittedAudioPriority !== null) {
      playUiCue(AudioCue.UiToast, admittedAudioPriority);
    }
    if (!changed) {
      syncNotificationsVisibleDataset();
      return;
    }
    activeNotifications.sort(function (a, b) {
      return (
        b.priority - a.priority ||
        a.createdAt - b.createdAt ||
        Number(a.entry.id) - Number(b.entry.id)
      );
    });
    if (!compact || activeNotifications.length === 0) {
      compactNotificationPending = false;
    }
    const container = hudRefs.notifications;
    const activeKeys = new Set<string>();
    activeNotifications.forEach(function (item) {
      activeKeys.add(item.group);
    });
    for (const [key, oldParts] of Array.from(notificationCardsByKey.entries())) {
      if (!activeKeys.has(key)) {
        notificationCardsByKey.delete(key);
        startLeavingNotificationCard(key, oldParts);
      }
    }
    const orderedActiveCards: HudNotificationCard[] = [];
    activeNotifications.forEach(function (item) {
      if (leavingNotificationCards.has(item.group)) {
        finalizeLeavingNotificationCard(item.group);
        if (leavingNotificationCards.size === 0) {
          compactNotificationPending = false;
        }
      }
      if (compact && leavingNotificationCards.size > 0) {
        compactNotificationPending = true;
        return;
      }
      let parts = notificationCardsByKey.get(item.group);
      const isNew = !parts;
      if (!parts) {
        parts = createNotificationCard(container, false);
        notificationCardsByKey.set(item.group, parts);
      }
      renderNotificationCard(parts, item, false);
      if (isNew) {
        triggerNotificationEnterAnimation(parts.card);
      } else if (repeatedGroups.has(item.group)) {
        triggerNotificationEnterAnimation(parts.card, true);
      }
      orderedActiveCards.push(parts);
    });
    for (let i = orderedActiveCards.length - 1; i >= 0; i -= 1) {
      const card = orderedActiveCards[i].card;
      const nextActive =
        i + 1 < orderedActiveCards.length ? orderedActiveCards[i + 1].card : null;
      if (
        card.parentNode !== container ||
        (nextActive &&
          !(card.compareDocumentPosition(nextActive) & Node.DOCUMENT_POSITION_FOLLOWING))
      ) {
        container.insertBefore(card, nextActive);
      }
    }
    notificationCards = orderedActiveCards;
    syncNotificationsVisibleDataset();
    if (notificationTimer) window.clearTimeout(notificationTimer);
    notificationTimer = null;
    if (activeNotifications.length) {
      const nextExpiry = Math.min(
        ...activeNotifications.map(function (item) {
          return item.expiresAt;
        }),
      );
      notificationTimer = window.setTimeout(
        function () {
          notificationTimer = null;
          renderNotifications([], true);
        },
        Math.max(0, nextExpiry - Date.now()),
      );
    }
  }

  function createCombatOperationRow(kind: HudCombatOperation["kind"]): CombatOperationRow {
    const element = document.createElement("article");
    const portrait = document.createElement("img");
    const glyph = document.createElement("span");
    const avatar = document.createElement("span");
    const copy = document.createElement("span");
    const name = document.createElement("b");
    const details = document.createElement("small");
    const detailsLabel = document.createElement("span");
    const detailsSeparator = document.createElement("span");
    const detailsEta = document.createElement("span");
    const troops = document.createElement("b");
    const actions = document.createElement("span");
    const emblem = document.createElement("span");
    element.className = "sow-hud__operation";
    avatar.className = "sow-hud__operation-avatar";
    portrait.className = "sow-hud__operation-portrait";
    portrait.alt = "";
    portrait.draggable = false;
    portrait.loading = "lazy";
    bindAvatarFallback(portrait);
    emblem.className = "sow-hud__operation-emblem sow-hud__notification-emblem";
    emblem.hidden = true;
    glyph.className = "sow-hud__operation-glyph";
    glyph.innerHTML = hudIcon(kind === "fleet" ? "ring_fleet" : "ring_attack");
    copy.className = "sow-hud__operation-copy";
    name.className = "sow-hud__operation-name";
    details.className = "sow-hud__operation-details";
    detailsLabel.className = "sow-hud__operation-details-label";
    detailsSeparator.className = "sow-hud__operation-details-separator";
    detailsSeparator.hidden = true;
    detailsEta.className = "sow-hud__operation-details-eta";
    detailsEta.hidden = true;
    troops.className = "sow-hud__operation-troops";
    actions.className = "sow-hud__operation-actions";
    avatar.append(portrait, emblem, glyph);
    details.append(detailsLabel, detailsSeparator, detailsEta);
    copy.append(name, details);
    element.append(avatar, copy, troops, actions);
    return {
      element: element,
      portrait: portrait,
      emblem: emblem,
      glyph: glyph,
      name: name,
      details: details,
      detailsLabel: detailsLabel,
      detailsSeparator: detailsSeparator,
      detailsEta: detailsEta,
      troops: troops,
      actions: actions,
      focusButton: null,
      counterButton: null,
      actionKey: "",
      presentationKey: -1,
    };
  }

  function operationAction(
    command: string,
    glyph: string,
    label: string,
    operation: HudCombatOperation,
  ): HTMLButtonElement {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "sow-hud__operation-action";
    button.dataset.command = command;
    button.setAttribute("aria-label", label);
    SOWTooltip.set(button, label);
    button.innerHTML =
      command === "scuttle_fleet"
        ? statusIcon("death", "sow-hud__operation-action-icon")
        : hudIcon(glyph, "sow-hud__operation-action-icon");
    if (command === "focus_world") {
      button.dataset.focusX = String(operation.focus_x);
      button.dataset.focusY = String(operation.focus_y);
      const fleetId = operation.focus_fleet_id ??
        (operation.kind === "fleet" && operation.direction === "outgoing"
          ? operation.id
          : null);
      if (fleetId != null) button.dataset.fleetId = String(fleetId);
    } else if (command === "counter_attack") {
      button.dataset.playerId = String(operation.player_id);
      button.dataset.incomingTroops = String(
        operation.incoming_troops || operation.troops || 0,
      );
    } else if (command === "cancel_attack") {
      button.dataset.attackId = String(operation.id);
    } else if (command === "recall_fleet") {
      button.dataset.fleetId = String(operation.id);
    } else if (command === "scuttle_fleet") {
      button.dataset.fleetId = String(operation.id);
    }
    return button;
  }

  function renderCombatOperations(operations: HudCombatOperation[]): void {
    if (!hudRefs || !hudRefs.operations || !hudRefs.operationRows) return;
    operations = Array.isArray(operations) ? operations : [];
    const incomingTotals: Record<string, number> = Object.create(null);
    operations.forEach(function (operation) {
      if (operation.direction === "incoming" && !operation.retreating) {
        const playerId = String(operation.player_id);
        incomingTotals[playerId] =
          (incomingTotals[playerId] || 0) +
          Math.max(0, Number(operation.troops) || 0);
      }
    });
    Object.keys(pendingCounterAttacks).forEach(function (playerId) {
      if (
        (incomingTotals[playerId] || 0) <
        pendingCounterAttacks[playerId] - 0.5
      ) {
        delete pendingCounterAttacks[playerId];
      }
    });

    const nextRows: Record<string, CombatOperationRow> = Object.create(null);
    const nextKeys: string[] = [];
    operations.forEach(function (operation) {
      if (
        !operation ||
        (operation.kind !== "attack" && operation.kind !== "fleet")
      )
        return;
      const key = operation.kind + ":" + operation.id;
      nextKeys.push(key);
      const row =
        hudRefs!.combatOperationRows[key] || createCombatOperationRow(operation.kind);
      const incoming = operation.direction === "incoming";
      const outgoing = operation.direction === "outgoing";
      const neutral = Boolean(operation.neutral);
      const retreating = Boolean(operation.retreating);
      const playerId = String(operation.player_id);
      const name = neutral
        ? SOW_t("hud.land")
        : operation.name || SOW_t("hud.player_name");
      const troops = Math.max(0, Number(operation.troops) || 0);
      let details =
        operation.kind === "attack" && incoming
          ? SOW_t("hud.attack_incoming", {
              count: formatNameplateTroops(troops),
            })
          : SOW_t(
              operation.kind === "fleet"
                ? "hud.map_action_fleet"
                : "hud.map_action_attack",
            );
      let detailsEta = "";
      if (operation.kind === "fleet" && outgoing) {
        details = SOW_t(
          retreating ? "hud.returning_transport" : "hud.map_action_fleet",
        );
        const etaSeconds = Number(operation.eta_seconds);
        if (operation.eta_seconds != null && Number.isFinite(etaSeconds)) {
          detailsEta = SOW_t("hud.transport_eta", {
            seconds: String(Math.max(1, Math.ceil(etaSeconds))),
          });
        }
      }
      const presentationKey =
        (incoming ? 1 : 0) |
        (outgoing ? 2 : 0) |
        (retreating ? 4 : 0) |
        (neutral ? 8 : 0);
      if (row.presentationKey !== presentationKey) {
        row.element.classList.toggle("is-incoming", incoming);
        row.element.classList.toggle("is-outgoing", outgoing);
        row.element.classList.toggle("is-retreating", retreating);
        row.element.classList.toggle("is-neutral", neutral);
        row.presentationKey = presentationKey;
      }
      renderAvatarIdentity(
        row.portrait,
        row.emblem,
        operation.avatar && typeof operation.avatar === "object"
          ? operation.avatar
          : { kind: "fallback" },
      );
      if (row.name.textContent !== name) row.name.textContent = name;
      if (row.detailsLabel.textContent !== details)
        row.detailsLabel.textContent = details;
      const detailsSeparatorText = detailsEta === "" ? "" : " · ";
      if (row.detailsSeparator.textContent !== detailsSeparatorText)
        row.detailsSeparator.textContent = detailsSeparatorText;
      const hideEta = detailsEta === "";
      if (row.detailsSeparator.hidden !== hideEta)
        row.detailsSeparator.hidden = hideEta;
      if (row.detailsEta.textContent !== detailsEta)
        row.detailsEta.textContent = detailsEta;
      if (row.detailsEta.hidden !== hideEta) row.detailsEta.hidden = hideEta;
      const troopText = formatNameplateTroops(troops);
      if (row.troops.textContent !== troopText)
        row.troops.textContent = troopText;
      const canFocus =
        operation.focus_x != null &&
        operation.focus_y != null &&
        Number.isFinite(Number(operation.focus_x)) &&
        Number.isFinite(Number(operation.focus_y));
      const canCancel = outgoing && operation.kind === "attack" && !retreating;
      const canCounter = incoming && !retreating;
      const canRecall = outgoing && operation.kind === "fleet" && !retreating;
      const canScuttle = outgoing && operation.kind === "fleet";
      const pending = canCounter && pendingCounterAttacks[playerId] != null;
      const actionKey = [
        playerId,
        canFocus,
        canCancel,
        canCounter,
        canRecall,
        canScuttle,
        pending,
      ].join(":");
      if (row.actionKey !== actionKey) {
        row.actions.replaceChildren();
        row.focusButton = null;
        row.counterButton = null;
        if (canFocus) {
          row.focusButton = operationAction(
              "focus_world",
              "home",
              SOW_t("hud.center_camera"),
              operation,
            );
          row.actions.appendChild(row.focusButton);
        }
        if (canCounter) {
          const counterOperation = Object.assign({}, operation, {
            incoming_troops: incomingTotals[playerId],
          });
          const counterButton = operationAction(
            "counter_attack",
            "ring_attack",
            SOW_t("hud.map_action_attack"),
            counterOperation,
          );
          counterButton.disabled = pending;
          row.counterButton = counterButton;
          row.actions.appendChild(counterButton);
        }
        if (canCancel) {
          const cancelLabel = SOW_t("endgame.cancel");
          row.actions.appendChild(
            operationAction("cancel_attack", "retreat", cancelLabel, operation),
          );
        }
        if (canRecall) {
          row.actions.appendChild(
            operationAction(
              "recall_fleet",
              "retreat",
              SOW_t("hud.recall_transport"),
              operation,
            ),
          );
        }
        if (canScuttle) {
          row.actions.appendChild(
            operationAction(
              "scuttle_fleet",
              "death",
              SOW_t("hud.destroy_transport"),
              operation,
            ),
          );
        }
        row.actionKey = actionKey;
      }
      if (row.focusButton) {
        const focusX = String(operation.focus_x);
        const focusY = String(operation.focus_y);
        const fleetId = operation.focus_fleet_id ??
          (operation.kind === "fleet" && outgoing ? operation.id : null);
        const fleetIdValue = fleetId == null ? "" : String(fleetId);
        if (row.focusButton.dataset.focusX !== focusX)
          row.focusButton.dataset.focusX = focusX;
        if (row.focusButton.dataset.focusY !== focusY)
          row.focusButton.dataset.focusY = focusY;
        if (row.focusButton.dataset.fleetId !== fleetIdValue)
          row.focusButton.dataset.fleetId = fleetIdValue;
      }
      if (row.counterButton) {
        const incomingTroops = String(incomingTotals[playerId] || 0);
        if (row.counterButton.dataset.incomingTroops !== incomingTroops)
          row.counterButton.dataset.incomingTroops = incomingTroops;
      }
      nextRows[key] = row;
    });

    const orderKey = nextKeys.join("\u001e");
    if (orderKey !== hudRefs.combatOperationsOrderKey) {
      const fragment = document.createDocumentFragment();
      nextKeys.forEach(function (key) {
        fragment.appendChild(nextRows[key].element);
      });
      hudRefs.operationRows.replaceChildren(fragment);
      hudRefs.combatOperationsOrderKey = orderKey;
    }
    hudRefs.combatOperationRows = nextRows;
    const hideOperations = nextKeys.length === 0;
    if (hudRefs.operations.hidden !== hideOperations)
      hudRefs.operations.hidden = hideOperations;
  }

  function fitHoverNameToAvailableWidth(): void {
    const nameElement = hudRefs?.hoverName;
    const headerElement = nameElement?.parentElement;
    if (!nameElement || !headerElement) return;

    const fitKey = [
      nameElement.textContent || "",
      headerElement.clientWidth,
      window.innerWidth,
      window.innerHeight,
      hudRefs?.hoverBadges?.textContent || "",
      hudRefs?.hoverEra?.textContent || "",
    ].join("\u001f");
    if (nameElement.dataset.fitKey === fitKey) return;

    nameElement.style.removeProperty("font-size");
    const availableWidth = nameElement.clientWidth;
    if (availableWidth <= 0) return;

    const naturalWidth = nameElement.scrollWidth;
    const baseFontSize = Number.parseFloat(
      window.getComputedStyle(nameElement).fontSize,
    );
    if (naturalWidth > availableWidth && baseFontSize > 0) {
      const fittedFontSize = Math.max(
        14,
        (baseFontSize * availableWidth * 0.98) / naturalWidth,
      );
      nameElement.style.fontSize = `${fittedFontSize}px`;
    }
    nameElement.dataset.fitKey = fitKey;
  }

  function renderHoverCard(
    hov: NonNullable<MenuHudPayload["hovered"]> | null,
  ): void {
    if (!hudRefs || !hudRefs.hoverCard) return;
    const card = hudRefs.hoverCard;
    if (!supportsDesktopHoverTooltip() || isPortraitViewport()) {
      card.classList.remove("is-mobile-summary");
      card.classList.add("hidden");
      card.setAttribute("aria-hidden", "true");
      hideMobileEntitySummary();
      return;
    }
    card.classList.remove("is-mobile-summary");
    if (!hov) {
      card.classList.add("hidden");
      card.setAttribute("aria-hidden", "true");
      return;
    }

    card.classList.remove("hidden");
    if (hov.color) {
      card.style.setProperty("--hover-nation-color", hov.color);
    } else {
      card.style.removeProperty("--hover-nation-color");
    }
    renderAvatarIdentity(
      hudRefs.hoverAvatar,
      hudRefs.hoverEmblem,
      leaderboardPlayerAvatar(hov),
    );

    if (hudRefs.hoverName) {
      const name = hov.name || SOW_t("hud.territory");
      hudRefs.hoverName.textContent = name;
      hudRefs.hoverName.title = name;
    }

    if (hudRefs.hoverBadges) {
      const badges: string[] = [];
      if (hov.is_me) {
        badges.push(statusIcon("you", "sow-hud__inline-icon"));
      } else if (hov.is_allied) {
        badges.push(statusIcon("allied", "sow-hud__inline-icon"));
      }
      if (hov.traitor) {
        badges.push(statusIcon("traitor", "sow-hud__inline-icon"));
      }
      if (hov.disconnected) {
        badges.push(statusIcon("disconnected", "sow-hud__inline-icon"));
      }
      if (hov.team) {
        const teamName = String(hov.team);
        badges.push(
          '<span class="sow-hud__hover-team-pill" title="' +
            esc(teamName) +
            '">' +
            hudIcon("shield", "sow-hud__inline-icon") +
            "<b>" +
            esc(teamName) +
            "</b></span>",
        );
      }
      hudRefs.hoverBadges.innerHTML = badges.join("");
      hudRefs.hoverBadges.hidden = badges.length === 0;
    }

    if (hudRefs.hoverEra) {
      if (typeof hov.era_index === "number" && hov.era_index >= 0) {
        const currentEraName = eraName(
          hov.era_index,
          window.SOW_LOCALE || "en",
        );
        hudRefs.hoverEra.innerHTML =
          '<span class="sow-hud__hover-era-pill" title="' +
          esc(currentEraName) +
          '" data-era="' +
          esc(hov.era_key || "") +
          '">' +
          hudIcon("upgrade", "sow-hud__inline-icon") +
          "<b>" +
          esc(currentEraName) +
          "</b></span>";
        hudRefs.hoverEra.hidden = false;
      } else {
        hudRefs.hoverEra.innerHTML = "";
        hudRefs.hoverEra.hidden = true;
      }
    }
    fitHoverNameToAvailableWidth();

    if (hudRefs.hoverPct) {
      hudRefs.hoverPct.textContent =
        Math.round((hov.territory_pct || 0) * 100) + "%";
    }
    if (hudRefs.hoverTroops) {
      hudRefs.hoverTroops.textContent = formatCompactHudMetric(
        Math.floor(hov.troops || 0),
      );
    }
    const troopRate = Number(hov.troops_per_second);
    hudRefs.hoverTroopRate.hidden = !Number.isFinite(troopRate);
    if (Number.isFinite(troopRate)) {
      hudRefs.hoverTroopRate.textContent =
        (troopRate > 0 ? "+" : "") +
        formatCompactHudMetric(troopRate) +
        "/s";
    }
    if (hudRefs.hoverGold) {
      hudRefs.hoverGold.textContent = formatHudMetric(
        Math.floor(hov.gold || 0),
      );
    }
    const goldRate = Number(hov.gold_per_second);
    hudRefs.hoverGoldRate.hidden = !Number.isFinite(goldRate);
    if (Number.isFinite(goldRate)) {
      hudRefs.hoverGoldRate.textContent =
        (goldRate > 0 ? "+" : "") +
        formatCompactHudMetric(goldRate) +
        "/s";
    }
    const kills = Math.floor(hov.kills || 0);
    if (hudRefs.hoverKillsWrap && hudRefs.hoverKills) {
      hudRefs.hoverKillsWrap.hidden = kills <= 0;
      if (kills > 0) {
        hudRefs.hoverKills.textContent = formatHudMetric(kills);
      }
    }

    if (hudRefs.hoverBlds) {
      const buildingLevels: Array<[number, HudBuildingLodKey, string, string]> = [
        [
          hov.city_levels ?? hov.cities ?? 0,
          "city",
          buildingTierTitle("City", 1),
          "City",
        ],
        [
          hov.farm_levels ?? hov.farms ?? 0,
          "farm",
          buildingTierTitle("Farm", 1),
          "Farm",
        ],
        [
          hov.factory_levels ?? hov.factories ?? 0,
          "factory",
          buildingTierTitle("Factory", 1),
          "Factory",
        ],
        [
          hov.trading_post_levels ?? hov.trading_posts ?? 0,
          "trading_post",
          buildingTierTitle("TradingPost", 1),
          "TradingPost",
        ],
        [
          hov.port_levels ?? hov.ports ?? 0,
          "port",
          buildingTierTitle("Port", 1),
          "Port",
        ],
        [
          hov.tower_levels ?? hov.towers ?? 0,
          "tower",
          buildingTierTitle("Tower", 1),
          "Tower",
        ],
        [
          hov.sam_levels ?? hov.sams ?? 0,
          "sam",
          buildingTierTitle("Tower", 6),
          "SAM",
        ],
        [
          hov.military_camp_levels ?? hov.military_camps ?? 0,
          "military_camp",
          buildingTierTitle("MilitaryCamp", 1),
          "MilitaryCamp",
        ],
        [
          hov.missile_silo_levels ?? hov.missile_silos ?? 0,
          "missile_silo",
          buildingTierTitle("MilitaryCamp", 6),
          "MissileSilo",
        ],
      ];
      const bldsKey =
        (window.SOW_LOCALE || "en") +
        "|" +
        buildingLevels
          .filter(([levels]) => levels > 0)
          .map(([levels, building]) =>
            String(building) +
            ":" + String(levels) +
            ":" + String(hov.building_art_levels?.[building] || 1),
          )
          .join(",");
      if (hudRefs.hoverBlds.dataset.bldsKey !== bldsKey) {
        hudRefs.hoverBlds.dataset.bldsKey = bldsKey;
        const pills: string[] = [];
        for (const [levels, building, title, artKind] of buildingLevels) {
          if (levels <= 0) continue;
          const artLevel = Math.max(
            1,
            Math.floor(Number(hov.building_art_levels?.[building]) || 1),
          );
          pills.push(
            '<span class="sow-hud__hover-bld" title="' +
              esc(title + " ×" + levels) +
              '">' +
              buildingIcon(
                artKind,
                artLevel,
                "sow-hud__building-icon sow-hud__hover-building-icon",
              ) +
              "<b>×" +
              levels +
              "</b></span>",
          );
        }
        hudRefs.hoverBlds.style.setProperty(
          "--hover-building-columns",
          String(Math.max(1, Math.min(5, pills.length))),
        );
        hudRefs.hoverBlds.style.setProperty(
          "--hover-building-count",
          String(Math.max(1, pills.length)),
        );
        hudRefs.hoverBlds.hidden = pills.length === 0;
        hudRefs.hoverBlds.innerHTML = pills.join("");
      }
    }

    if (hudRefs.hoverBuildingPreview) {
      const preview = hov.building_preview;
      const locale = window.SOW_LOCALE || "en";
      const copy = buildingPageText(locale);
      const targetLevel = Math.max(1, Math.floor(Number(preview?.level) || 1));
      const currentLevel = Math.max(
        0,
        Math.floor(Number(preview?.current_level) || 0),
      );
      const tier = preview
        ? buildingLine(preview.kind, locale)[targetLevel - 1]
        : null;
      const metrics = preview?.metrics || [];
      const previewKey =
        preview && tier && metrics.length > 0
          ? [
              locale,
              preview.kind,
              currentLevel,
              targetLevel,
              preview.is_upgrade ? 1 : 0,
              metrics
                .map((m) =>
                  [m.icon, m.stat_key || "", m.label || "", m.gain || ""].join(":"),
                )
                .join("|"),
            ].join(";")
          : "";
      if (hudRefs.hoverBuildingPreview.dataset.previewKey !== previewKey) {
        hudRefs.hoverBuildingPreview.dataset.previewKey = previewKey;
        if (!previewKey || !preview || !tier) {
          hudRefs.hoverBuildingPreview.hidden = true;
          hudRefs.hoverBuildingPreview.innerHTML = "";
        } else {
          const heading = preview.is_upgrade
            ? "N" + currentLevel + " → N" + targetLevel
            : "N" + targetLevel;
          const metricHtml = metrics
            .map(function (metric) {
              const name = resolveBuildingStatName(metric, copy);
              const val = formatBuildingStatValue(metric.label, metric.stat_key);
              const gain = formatBuildingStatGain(
                metric.gain,
                preview.is_upgrade ? targetLevel : undefined,
                metric.stat_key,
              );
              if (!name || (!val && !gain)) return "";
              const valueHtml = val ? "<b>" + esc(val) + "</b>" : "";
              const gainHtml = gain
                ? '<em class="sow-hud__hover-building-stat-gain">' +
                  esc(gain) +
                  "</em>"
                : "";
              return (
                '<span class="sow-hud__hover-building-stat" aria-label="' +
                esc(name + ": " + (val || gain || "")) +
                '" title="' +
                esc(name) +
                '">' +
                statusIcon(metric.icon, "sow-hud__hover-building-stat-icon") +
                '<span class="sow-hud__hover-building-stat-copy">' +
                (valueHtml || gainHtml) +
                '<span class="sow-hud__hover-building-stat-detail"><small>' +
                esc(name) +
                "</small>" +
                (val ? gainHtml : "") +
                "</span></span></span>"
              );
            })
            .join("");
          hudRefs.hoverBuildingPreview.innerHTML = metricHtml
            ? '<div class="sow-hud__hover-building-heading">' +
              buildingIcon(preview.kind, targetLevel, "sow-hud__building-icon sow-hud__hover-preview-sprite") +
              '<span><b class="sow-hud__hover-building-level">' +
              esc(heading) +
              '</b><strong>' +
              esc(tier.name) +
              '</strong><small>' +
              esc(tier.era) +
              "</small></span></div>" +
              '<div class="sow-hud__hover-building-stats">' +
              metricHtml +
              "</div>"
            : "";
          hudRefs.hoverBuildingPreview.hidden = !metricHtml;
        }
      }
    }

    positionHoverCard(card);
  }

  function renderDiagnostics(
    fps: unknown,
    ping: unknown,
    visible: boolean,
  ): void {
    if (!hudRefs) return;
    if (hudRefs.diagnostics && hudRefs.diagnostics.hidden === visible) {
      hudRefs.diagnostics.hidden = !visible;
    }
    if (hudRefs.fps) {
      if (hudRefs.fps.hidden === visible) hudRefs.fps.hidden = !visible;
      if (visible) {
        const numericFps = typeof fps === "number" ? fps : Number(fps);
        const hasFps =
          fps !== null && Number.isFinite(numericFps) && numericFps > 0;
        const fpsText = SOW_t("hud.fps", { fps: hasFps ? numericFps : "--" });
        if (hudRefs.fps.textContent !== fpsText)
          hudRefs.fps.textContent = fpsText;
      }
    }
    if (hudRefs.ping) {
      const numericPing = typeof ping === "number" ? ping : Number(ping);
      const hasPing = visible && ping !== null && Number.isFinite(numericPing);
      if (hudRefs.ping.hidden === hasPing) hudRefs.ping.hidden = !hasPing;
      if (hasPing) {
        const pingText = Math.floor(numericPing) + "ms";
        if (hudRefs.ping.textContent !== pingText)
          hudRefs.ping.textContent = pingText;
      }
    }
  }

  // The curtain closes over the match (.is-leaving) before the menu replaces it.
  function leaveMatch(layer: HTMLElement): void {
    if (leaveTimer) return;
    layer.classList.add("is-leaving");
    layer.inert = true;
    leaveTimer = window.setTimeout(
      function () {
        send("return_to_menu");
        // If the match is somehow still here, give the panel back.
        leaveTimer = window.setTimeout(settleLeave, 4000);
      },
      isHudMotionReduced() ? 0 : 280,
    );
  }

  function settleLeave(): void {
    window.clearTimeout(leaveTimer);
    leaveTimer = 0;
    [hudRefs?.surrender, hudRefs?.endgame].forEach(function (layer) {
      if (!layer?.classList.contains("is-leaving")) return;
      layer.classList.remove("is-leaving");
      layer.inert = false;
    });
  }

  function renderHud(forceNotifications = false): void {
    const hudPerfStart = profilerActive() ? performance.now() : 0;
    let hudSubMs = 0;
    if (!hudRoot) return;
    if (!hudState || hudState.phase !== "Playing" || !hudState.hud) {
      closeLeaderboard();
      hudRoot.hidden = true;
      settleLeave();
      surrenderModalOpen = false;
      wasSurrenderModalOpen = false;
      wasEndgameOpen = false;
      endgameRollupCancel?.();
      if (hudRefs) {
        // Off screen they settle at once, so the next match does not open on their exit.
        closeLayer(hudRefs.surrender);
        closeLayer(hudRefs.endgame);
      }
      if (hudDevLayer) hudDevLayer.hidden = true;
      clearCompactHudDensity();
      activeHudPanel = null;
      betrayalOpen = false;
      emoteTextKey = "";
      devSidebarOpen = false;

      hudRoot.dataset.overlayOpen = "false";
      eraView?.render(null);
      hudRoot.dataset.notificationsVisible = "false";
      hudRoot.dataset.requestToastsVisible = "false";
      hudRoot.dataset.pinRequestToasts = "false";
      allianceOfferToastPinned = false;
      allianceOfferOverlayCleared = false;
      if (hudRefs && hudRefs.mapMenu) hudRefs.mapMenu.classList.add("hidden");
      leaderboardRows = Object.create(null);
      leaderboardTeamRows = Object.create(null);
      lastLeaderboardTeams = [];
      leaderboardOpenedAtMs = 0;
      leaderboardSyncRetryAtMs = 0;
      inboxFilter = "all";
      latestInboxRequests = [];
      inboxDataVersion = 0;
      pendingFreshInbox = false;
      requestToastStateVersion = 0;
      requestToastRenderKey = "";
      lastRequestToastsVisible = null;
      lastRequestToastsStackCount = -1;
      lastAllianceInboxCount = -1;
      requestCountdowns.clear();
      resetRequestToastDeck(requestToastDeck);
      clearLeavingRequestToasts();
      stopRequestTimers();
      if (hudRefs) {
        hudRefs.inboxRequests = Object.create(null);
        hudRefs.inboxRequestKeys = [];
        hudRefs.inboxRenderKey = "";
        if (hudRefs.inboxBulk) hudRefs.inboxBulk.hidden = true;
        if (hudRefs.inboxRows) hudRefs.inboxRows.replaceChildren();
        hudRefs.requestToastCards = [];
        if (hudRefs.requestToastStack)
          hudRefs.requestToastStack.replaceChildren();
        if (hudRefs.requestToasts) hudRefs.requestToasts.hidden = true;
        if (hudRefs.requestToastMore) hudRefs.requestToastMore.hidden = true;
      }
      if (hudRefs && hudRefs.rows) hudRefs.rows.replaceChildren();
      if (notificationTimer) window.clearTimeout(notificationTimer);
      notificationTimer = null;
      if (typeof bellRingTimer !== "undefined" && bellRingTimer) {
        if (typeof clearTimeout === "function") clearTimeout(bellRingTimer);
        bellRingTimer = null;
      }
      if (typeof lastInboxCount !== "undefined") {
        lastInboxCount = -1;
      }
      if (hudRefs && hudRefs.inboxButton && hudRefs.inboxButton.classList) {
        if (typeof hudRefs.inboxButton.classList.remove === "function") {
          hudRefs.inboxButton.classList.remove("is-ringing");
        } else if (typeof hudRefs.inboxButton.classList.toggle === "function") {
          hudRefs.inboxButton.classList.toggle("is-ringing", false);
        }
      }
      activeNotifications = [];
      renderCombatOperations([]);
      pendingCounterAttacks = Object.create(null);
      clearAllNotificationCards();
      notificationCursor = 0;
      mapFeedbackCursor = 0;
      clearMapFeedback();
      return;
    }
    const needsScreenMeasure = !hudInitialized || hudRoot.hidden;
    ensureHudDom();
    if (!hudInitialized || !hudRefs) return;
    hudRoot.hidden = false;
    const hudScreen = needsScreenMeasure
      ? measureHudScreen()
      : cachedHudScreen();
    syncCompactHudDensity(hudScreen);

    const hud = hudState.hud;
    const settings = hudState.settings || DEFAULT_HUD_SETTINGS;
    const settingsOpen = activeHudPanel === "settings";
    const inboxOpen = activeHudPanel === "inbox";
    const leaderboardOpen = activeHudPanel === "leaderboard";
    if (leaderboardOpen) leaderboardPanelOpen = true;
    else closeLeaderboard();
    hudRoot.classList.toggle(
      "is-reduced-motion",
      Boolean(hudState.settings && hudState.settings.reduced_motion),
    );
    let eraClosingPanels = false;
    eraView ||= createEraView(hudRoot, send, function () {
      if (eraClosingPanels) return;
      eraClosingPanels = true;
      try {
        const previousPanel = activeHudPanel;
        const hadOpen = previousPanel !== null || devSidebarOpen;
        if (previousPanel !== null) {
          setHudPanel(null);
        }
        if (previousPanel !== "building" && hudState?.hud?.map_menu?.open) {
          send("close_map_context_menu");
        }
        if (devSidebarOpen) {
          devSidebarOpen = false;
          send("toggle_dev_sidebar");
        }
        // setHudPanel(null) closes the building sheet when it held the slot;
        // the extra check above also clears radial/untracked map menus.
        if (hadOpen) renderHud();
      } finally {
        eraClosingPanels = false;
      }
    });
    if (profilerActive()) {
      const tEra0 = performance.now();
      eraView.render(hud.era);
      const dtEra = performance.now() - tEra0;
      hudSubMs += dtEra;
      recordJsMetric("hud_era_view", dtEra);
    } else {
      eraView.render(hud.era);
    }
    const explicitSkin =
      hudState.selected_skin !== undefined
        ? typeof hudState.selected_skin === "string"
          ? hudState.selected_skin.trim()
          : ""
        : null;
    const activeSkin =
      explicitSkin !== null
        ? explicitSkin
        : (typeof document !== "undefined" &&
            document.documentElement &&
            document.documentElement.dataset.sowSkin) ||
          "";
    if (activeSkin) {
      if (hudRoot.dataset.skin !== activeSkin) hudRoot.dataset.skin = activeSkin;
      if (hudDevLayer && hudDevLayer.dataset.skin !== activeSkin)
        hudDevLayer.dataset.skin = activeSkin;
      if (
        typeof document !== "undefined" &&
        document.documentElement &&
        document.documentElement.dataset.sowSkin !== activeSkin
      ) {
        document.documentElement.dataset.sowSkin = activeSkin;
      }
    } else {
      if (hudRoot.dataset.skin) delete hudRoot.dataset.skin;
      if (hudDevLayer && hudDevLayer.dataset.skin) delete hudDevLayer.dataset.skin;
      if (
        explicitSkin !== null &&
        typeof document !== "undefined" &&
        document.documentElement &&
        document.documentElement.dataset.sowSkin
      ) {
        delete document.documentElement.dataset.sowSkin;
      }
    }
    const devTools = hud.dev_tools;
    const showDevTools =
      settings.show_dev_tools_available && settings.show_dev_tools;
    const diagnosticsVisible = settings.show_fps_ping === true;
    renderDiagnostics(hud.fps, hud.ping, diagnosticsVisible);
    if (hudRefs!.devBtn) {
      hudRefs!.devBtn.classList.toggle("hidden", !showDevTools);
      hudRefs!.devBtn.hidden = !showDevTools;
    }
    if (hudDevLayer) hudDevLayer.hidden = !showDevTools && !devSidebarOpen;
    if (showDevTools && !devOverridesRestored) {
      restoreDevOverridesIfNeeded({
        open: devTools.open === true,
        config: devTools.config,
        schema: devTools.schema || [],
        groups: devTools.groups || [],
        perf: devTools.perf,
        preview: devTools.preview,
      });
    }
    if (devSidebarOpen) {
      if (devTools.schema && hudRefs!.devSidebar) {
        if (profilerActive()) {
          const t0 = performance.now();
          renderDevControls(devTools);
          const dt = performance.now() - t0;
          hudSubMs += dt;
          recordJsMetric("hud_dev_tools", dt);
        } else {
          renderDevControls(devTools);
        }
      }
      const devConfig = devTools.config || {};
      if (hudRefs!.devSidebar) {
        hudRefs!.devSidebar
          .querySelectorAll<HTMLInputElement>("[data-dev]")
          .forEach(function (input) {
            if (document.activeElement === input) return;
            const field = input.dataset.dev;
            if (!field) return;
            const value = devConfig[field];
            if (value == null) return;
            const control = input.closest<HTMLElement>("[data-dev-control]");
            if (!control) return;
            const decimals = Number(control.dataset.devDecimals) || 0;
            if (control.dataset.devKind === "bool")
              input.checked = Boolean(value);
            else if (input.type === "radio")
              input.checked = Number(input.value) === Number(value);
            else if (
              control.dataset.devKind === "color" ||
              control.dataset.devKind === "vector"
            ) {
              if (
                input.hasAttribute("data-dev-channel") &&
                Array.isArray(value)
              ) {
                const part = value[Number(input.dataset.devChannel)];
                if (part === undefined) return;
                input.value =
                  input.type === "range"
                    ? String(part)
                    : devFormat(part, decimals);
                devReadout(input, decimals);
              }
            } else {
              const numericValue =
                typeof value === "number" ? value : Number(value);
              input.value =
                input.type === "range"
                  ? String(numericValue)
                  : devFormat(numericValue, decimals);
            }
          });
        hudRefs!.devSidebar
          .querySelectorAll<HTMLInputElement>("[data-dev-picker]")
          .forEach(function (picker) {
            const field = picker.dataset.devPicker;
            if (!field) return;
            const value = devConfig[field];
            if (Array.isArray(value) && document.activeElement !== picker)
              picker.value = devColorHex(value, picker.dataset.devLinear === "1");
          });
      }
    }
    const gold = Math.floor(hud.gold || 0);
    const goldRate = Number(hud.gold_rate) || 0;
    const troops = Math.floor(hud.troops || 0);
    const maxTroops = Math.floor(hud.max_troops || 0);
    const prod = Math.floor(hud.troop_rate || 0);
    const currentRatio = Number.isFinite(hud.attack_ratio)
      ? hud.attack_ratio
      : DEFAULT_ATTACK_RATIO;
    const spawnSecs = hud.spawn_timer_secs;
    const isDeploying = spawnSecs != null && spawnSecs > 0;
    let hasBuildingItems = false;
    let anyNuclearUnlocked = false;
    let nuclearVisibilityChanged = false;

    const goldText = formatHudMetric(gold);
    if (hudRefs!.plateGold && hudRefs!.plateGold.dataset.val !== goldText) {
      hudRefs!.plateGold.textContent = goldText;
      hudRefs!.plateGold.dataset.val = goldText;
    }
    const heroIncome = Number(hud.hero_income_rate) || 0;
    const goldRateText = formatHudRate(goldRate);
    if (hudRefs!.plateGoldRate) {
      hudRefs!.plateGoldRate.classList.toggle("is-hero-active", heroIncome > 0);
      const rateKey =
        heroIncome > 0
          ? `${hud.player_leader}:${heroIncome.toFixed(1)}`
          : "base";
      if (hudRefs!.plateGoldRate.dataset.sowTooltipKey !== rateKey) {
        hudRefs!.plateGoldRate.dataset.sowTooltipKey = rateKey;
        SOWTooltip.set(
          hudRefs!.plateGoldRate,
          heroIncome > 0
            ? {
                title: SOW_t("hud.gold_net_rate"),
                eyebrow: SOW_t(
                  "site.leader_" + hud.player_leader + "_ability",
                  {},
                ),
                text: "+" + formatHudRate(heroIncome),
                tone: "gold",
              }
            : { text: SOW_t("hud.gold_net_rate"), tone: "gold" },
        );
      }
    }
    if (
      hudRefs!.plateGoldRate &&
      hudRefs!.plateGoldRate.textContent !== goldRateText
    ) {
      hudRefs!.plateGoldRate.textContent = goldRateText;
    }
    if (hudRefs!.plateGoldRate)
      hudRefs!.plateGoldRate.classList.toggle("is-negative", goldRate < 0);
    if (hudRefs!.plateGoldWrap)
      hudRefs!.plateGoldWrap.classList.toggle("is-in-debt", gold < 0);
    const troopRateText = formatHudRate(prod);
    if (
      hudRefs!.plateTroopRate &&
      hudRefs!.plateTroopRate.textContent !== troopRateText
    ) {
      hudRefs!.plateTroopRate.textContent = troopRateText;
    }

    const playerPlateHidden = Boolean(hud.is_spectating);
    if (hudRefs!.nameplate) {
      if (hudRefs!.nameplate.hidden !== playerPlateHidden)
        hudRefs!.nameplate.hidden = playerPlateHidden;
      if (!playerPlateHidden) {
        const plateSlug = hud.player_art_slug || "null";
        const plateSrc = asset(
          avatarPortraitPath(plateSlug, hud.player_avatar_expression),
        );
        const platePlayerName = String(hud.player_name || "");
        if (hudRefs!.plateAvatar)
          setAvatarPortrait(
            hudRefs!.plateAvatar,
            plateSrc,
            hud.player_avatar_transition,
            Boolean(hudState.settings && hudState.settings.reduced_motion),
            asset(
              avatarPortraitPath(
                plateSlug,
                hud.player_avatar_transition
                  ? hud.player_avatar_transition.to
                  : hud.player_avatar_expression,
              ),
            ),
          );
        if (
          hudRefs!.plateName &&
          hudRefs!.plateName.textContent !== platePlayerName
        ) {
          hudRefs!.plateName.textContent = platePlayerName;
        }
        const plateText =
          formatNameplateTroops(troops) +
          " / " +
          formatNameplateTroops(maxTroops);
        if (
          hudRefs!.plateTroops &&
          hudRefs!.plateTroops.textContent !== plateText
        ) {
          hudRefs!.plateTroops.textContent = plateText;
        }
        const plateFillPct =
          maxTroops > 0
            ? Math.min(100, Math.max(0, (troops / maxTroops) * 100))
            : 0;
        const plateFill = (plateFillPct / 100).toFixed(3);
        if (hudRefs!.plateFill && hudRefs!.plateFill.dataset.fill !== plateFill) {
          hudRefs!.plateFill.dataset.fill = plateFill;
          hudRefs!.plateFill.style.setProperty("--sow-fill", plateFill);
        }
      }
    }

    if (hudRefs!.inboxCount) {
      const currentInboxCount = Number(hud.inbox_count || 0);
      if (lastInboxCount !== currentInboxCount) {
        hudRefs!.inboxCount.textContent = String(currentInboxCount);
        hudRefs!.inboxCount.hidden = !currentInboxCount;
        lastInboxCount = currentInboxCount;
      }
      const currentAllianceCount =
        hud.alliance_inbox_count != null
          ? Number(hud.alliance_inbox_count)
          : currentInboxCount;
      if (
        lastAllianceInboxCount >= 0 &&
        currentAllianceCount > lastAllianceInboxCount &&
        typeof triggerBellAnimation === "function"
      ) {
        triggerBellAnimation();
      }
      lastAllianceInboxCount = currentAllianceCount;
    }

    // Hover Card
    renderHoverCard(hud.hovered || null);

    // Left Rail Slider
    if (hudRefs!.slider && document.activeElement !== hudRefs!.slider) {
      hudRefs!.slider.value = String(Math.round(currentRatio * 100));
    }
    const displayRatio =
      hudRefs!.slider && document.activeElement === hudRefs!.slider
        ? Number(hudRefs!.slider.value) / 100
        : currentRatio;
    updateArmyAllocation(hud.troops, displayRatio);

    // Bottom Dock: Phase Transformation
    hudRoot.dataset.deploying = String(isDeploying);
    if (hudRefs!.deployBtn) {
      const hasSpawned = Boolean(hud.has_spawned);
      const spawnDuration =
        Number.isFinite(hud.spawn_duration_secs) &&
        Number(hud.spawn_duration_secs) > 0
          ? Number(hud.spawn_duration_secs)
          : 15;
      const urgency =
        !isDeploying || spawnSecs > 5
          ? "normal"
          : spawnSecs <= 3
            ? "critical"
            : "warning";
      hudRefs!.deployBtn.hidden = !isDeploying;
      hudRefs!.deployBtn.classList.toggle("hidden", !isDeploying);
      hudRefs!.deployBtn.style.display = isDeploying ? "grid" : "none";
      hudRefs!.deployBtn.dataset.spawned = String(hasSpawned);
      hudRefs!.deployBtn.dataset.urgency = urgency;
      // Home works from the first moment of deploy: the team's gathering point
      // until the human has land, then the human.
      hudRefs!.deployBtn.dataset.command = "center_camera";
      hudRefs!.deployBtn.setAttribute("role", "button");
      hudRefs!.deployBtn.setAttribute("tabindex", "0");
      const centerLabel = SOW_t("hud.center_camera");
      hudRefs!.deployBtn.setAttribute("aria-label", centerLabel);
      SOWTooltip.set(hudRefs!.deployBtn, centerLabel);
      if (hudRefs!.deployStatus) {
        hudRefs!.deployStatus.hidden = !hasSpawned;
      }
      const locate =
        isDeploying && !hasSpawned
          ? deployLocateTarget(hud.deploy_locate)
          : null;
      const locateBtn = hudRefs!.deployLocate;
      locateBtn.hidden = !locate;
      if (locate) {
        const label = SOW_t(locate.labelKey);
        const labelEl = locateBtn.querySelector(".sow-hud__deploy-locate-label");
        if (labelEl && labelEl.textContent !== label) {
          labelEl.textContent = label;
          // Portrait shows the icon alone; the name stays in aria and the tooltip.
          locateBtn.setAttribute("aria-label", label);
          SOWTooltip.set(locateBtn, label);
        }
        locateBtn.toggleAttribute("disabled", !locate.enabled);
        locateBtn.dataset.command = locate.command;
        locateBtn.dataset.team = locate.team ?? "";
        locateBtn.dataset.playerId = String(locate.playerId ?? "");
      } else {
        delete locateBtn.dataset.command;
      }
      if (isDeploying && hudRefs!.deployTimer) {
        const timerText = spawnSecs.toFixed(1) + "s";
        if (hudRefs!.deployTimer.textContent !== timerText) {
          hudRefs!.deployTimer.textContent = timerText;
        }
      }
      if (hudRefs!.deployFill) {
        const ratio = isDeploying
          ? Math.max(0, Math.min(1, spawnSecs / spawnDuration)).toFixed(4)
          : "0";
        if (hudRefs!.deployFill.dataset.barRatio !== ratio) {
          hudRefs!.deployFill.dataset.barRatio = ratio;
          hudRefs!.deployFill.style.setProperty("--sow-bar-ratio", ratio);
        }
      }
    }
    if (hudRefs!.buildingsStrip) {
      const selectedBuilding = hud.selected_building;
      const buildingCosts = hud.building_costs || {};
      const buildUnlocks = campaignUnlocks(hud);
      hudRefs!.buildingButtons.forEach(function (button) {
        const kind = button.dataset.kind || "";
        const index = ["City", "Tower", "TradingPost", "Port", "MilitaryCamp", "SAM", "MissileSilo", "Farm", "Factory"].indexOf(kind);
        const level = hud.building_levels?.[index] ?? 1;
        if (button.dataset.foundationLevel !== String(level)) {
          button.dataset.foundationLevel = String(level);
          const icon = button.querySelector(".sow-hud__building-icon");
          if (icon) icon.outerHTML = buildingIcon(kind, Math.max(1, level));
        }
        const available = campaignAllowsBuilding(buildUnlocks, kind, Math.max(1, level));
        button.hidden = !available;
        button.style.display = available ? "" : "none";
        const costKind = kind.toLowerCase() === "militarycamp"
          ? "military_camp"
          : kind.toLowerCase() === "tradingpost"
            ? "trading_post"
            : kind.toLowerCase();
        const cost = Number(buildingCosts[costKind]);
        setTileCost(button, cost);
        const hasCost = Number.isFinite(cost) && cost > 0;
        const affordable = !hasCost || gold >= cost;
        const selected = selectedBuilding === kind;
        button.disabled = false;
        const disabled = level === 0 || (!affordable && !selected);
        const reason = level === 0 ? SOW_t("hud.industrial_city_required") : mapActionReason(
          { disabled: !affordable, cost: cost },
          gold,
        );
        button.setAttribute("aria-disabled", String(Boolean(reason)));
        button.classList.toggle("is-unaffordable", disabled);
        button.classList.toggle("is-short-gold", !affordable && !selected);
        button.classList.toggle("active", selected);
        button.setAttribute("aria-pressed", String(selected));
        const costText = hasCost ? formatHudMetric(Math.ceil(cost)) + "g" : "";
        const label = buildingTierTitle(kind, level);
        const accessibleLabel = reason
          ? label + ". " + reason
          : costText
            ? label + " " + costText
            : label;
        if (button.dataset.sowTooltipKey !== accessibleLabel) {
          button.dataset.sowTooltipKey = accessibleLabel;
          button.setAttribute("aria-label", accessibleLabel);
          SOWTooltip.set(button, {
            title: label,
            text: reason || costText || undefined,
            tone: reason ? "danger" : "gold",
            actions: wikiTooltipActions("buildings#" + kind.toLowerCase()),
          });
        }
      });
      hasBuildingItems = hudRefs!.buildingButtons.some(function (button) {
        return !button.hidden;
      });
      hudRefs!.buildingsStrip.style.display =
        !isDeploying && hasBuildingItems ? "flex" : "none";
    }
    const nuclearStrip = document.getElementById("sow-hud-nuclear-strip");
    if (nuclearStrip) {
      const visibleTiers = visibleNuclearIndices(hud.nuclear_unlocked, isDeploying);
      anyNuclearUnlocked = visibleTiers.length > 0;
      const prevNuclearDisplay = nuclearStrip.style.display;
      const nextNuclearDisplay = anyNuclearUnlocked ? "flex" : "none";
      if (prevNuclearDisplay !== nextNuclearDisplay) {
        nuclearVisibilityChanged = true;
      }
      nuclearStrip.style.display = nextNuclearDisplay;
      nuclearStrip.querySelectorAll<HTMLButtonElement>("button").forEach(function (button) {
        const tierIdx = Number(button.dataset.nuclearIndex);
        const tierUnlocked = visibleTiers.indexOf(tierIdx) >= 0;
        if (button.hidden !== !tierUnlocked) {
          button.hidden = !tierUnlocked;
          nuclearVisibilityChanged = true;
        }
        button.style.display = tierUnlocked ? "" : "none";
        if (!tierUnlocked) return;
        const cost = Number(hud.nuclear_prices?.[tierIdx]);
        setTileCost(button, cost);
        const hasReadyNuke = Boolean(hud.fleet_panel?.nuke_available);
        const hasNuclearCity = Boolean(hud.fleet_panel?.nuke_city_ready);
        const affordable = Number.isFinite(cost) && gold >= cost;
        const reason = !hasNuclearCity
          ? SOW_t(campaignUnlocks(hud) ? "hud.nuke_requires_city" : "hud.industrial_city_required")
          : !hasReadyNuke
            ? SOW_t("hud.nuke_no_charges")
            : affordable
              ? ""
              : SOW_t("hud.not_enough_gold", {
                  cost: formatHudMetric(Math.ceil(cost)),
                  available: formatHudMetric(Math.floor(gold)),
                });
        const label = SOW_t("hud.nuclear_" + String(button.dataset.kind).toLowerCase());
        const costText = Number.isFinite(cost) && cost > 0
          ? formatHudMetric(Math.ceil(cost)) + "g"
          : "";
        const accessibleLabel = reason
          ? label + ". " + reason
          : costText
            ? label + " " + costText
            : label;
        button.disabled = false;
        button.classList.toggle("is-unaffordable", Boolean(reason));
        button.classList.toggle("is-short-gold", !affordable);
        button.classList.toggle("active", hud.selected_nuke === button.dataset.kind);
        button.setAttribute("aria-pressed", String(hud.selected_nuke === button.dataset.kind));
        button.setAttribute("aria-disabled", "false");
        if (button.dataset.sowTooltipKey !== accessibleLabel) {
          button.dataset.sowTooltipKey = accessibleLabel;
          button.setAttribute("aria-label", accessibleLabel);
          SOWTooltip.set(button, {
            title: label,
            text: reason || costText || undefined,
            tone: reason ? "danger" : "gold",
            actions: wikiTooltipActions(button.dataset.kind === "MIRV" ? "bombs#mirv" : "bombs#blast"),
          });
        }
      });
    }
    // A request decision is answered from the inbox, so the tutorial opens it once and the
    // player keeps control of it after that (guide focus "requests").
    const requestDecisionFocus = hud.tutorial?.facts?.guide_focus === "requests";
    hudRoot?.classList.toggle("is-guiding-request", requestDecisionFocus);
    if (requestDecisionFocus && !requestDecisionInboxOpened) {
      requestDecisionInboxOpened = true;
      if (inboxFilter !== "all") inboxFilter = "all";
      if (activeHudPanel !== "inbox") setHudPanel("inbox");
    } else if (!requestDecisionFocus && requestDecisionInboxOpened) {
      requestDecisionInboxOpened = false;
      if (activeHudPanel === "inbox") setHudPanel(null);
    }
    const nextAllianceOfferPinned =
      hud.tutorial?.facts?.guide_focus === "alliance_offer";
    if (nextAllianceOfferPinned !== allianceOfferToastPinned) {
      allianceOfferToastPinned = nextAllianceOfferPinned;
      requestToastStateVersion++;
    }
    if (nextAllianceOfferPinned && !allianceOfferOverlayCleared) {
      allianceOfferOverlayCleared = true;
      if (inboxFilter !== "all") inboxFilter = "all";
      if (activeHudPanel !== null && activeHudPanel !== "inbox") {
        setHudPanel(null);
      }
      if (hud.map_menu?.open) send("close_map_context_menu");
    } else if (!nextAllianceOfferPinned) {
      allianceOfferOverlayCleared = false;
    }
    if (hudRoot) {
      hudRoot.dataset.pinRequestToasts = String(
        allianceOfferToastPinned && activeHudPanel !== "inbox",
      );
    }
    const fleetControlEl = document.getElementById("sow-hud-fleet-control");
    if (fleetControlEl) {
      const fc = !isDeploying ? hud.fleet_control : null;
      const fleetSelected = Boolean(fc && fc.selected_count > 0);
      // Fleet is a payload-derived sheet: it holds the panel slot while warships
      // are selected and no other sheet is open. Moving it into a sheet never
      // clears the selection; it only yields the slot to another panel.
      // While the tutorial guides Move/Patrol the sheet must stay reachable, so it takes
      // the slot back instead of leaving the order buttons hidden behind another panel.
      const fleetGuideFocus = hud.tutorial?.facts?.guide_focus;
      if (
        fleetSelected &&
        activeHudPanel !== "fleet" &&
        (fleetGuideFocus === "fleet" || fleetGuideFocus === "fleet_move")
      ) {
        setHudPanel("fleet");
      }
      if (fleetSelected && activeHudPanel === null) activeHudPanel = "fleet";
      else if (!fleetSelected && activeHudPanel === "fleet") activeHudPanel = null;
      const fleetVisible =
        fleetSelected && (activeHudPanel === null || activeHudPanel === "fleet");
      fleetControlEl.classList.toggle("hidden", !fleetVisible);
      if (fc && fc.selected_count > 0) {
        const countEl = fleetControlEl.querySelector<HTMLElement>("[data-fleet-count]");
        const countText = "×" + fc.selected_count;
        if (countEl && countEl.textContent !== countText) countEl.textContent = countText;
        const modeEl = fleetControlEl.querySelector<HTMLElement>("[data-fleet-mode]");
        const modeText = SOW_t("hud.fleet_mode_" + fc.mode);
        if (modeEl && modeEl.textContent !== modeText) modeEl.textContent = modeText;
        const moveBtn = fleetControlEl.querySelector<HTMLButtonElement>('[data-fleet-order="move"]');
        const patrolBtn = fleetControlEl.querySelector<HTMLButtonElement>('[data-fleet-order="patrol"]');
        if (moveBtn) moveBtn.classList.toggle("active", Boolean(fc.move_targeting));
        if (patrolBtn) patrolBtn.classList.toggle("active", !fc.move_targeting && fc.mode === "patrolling");
        const hintEl = fleetControlEl.querySelector<HTMLElement>("[data-fleet-hint]");
        if (hintEl) hintEl.classList.toggle("hidden", !fc.move_targeting);
      }
    }
    syncEmoteTexts(hud);
    if (hudRefs!.devSidebar) {
      hudRefs!.devSidebar.classList.toggle(
        "hidden",
        !showDevTools || !devSidebarOpen,
      );
    }
    if (hudRefs!.devBtn) {
      hudRefs!.devBtn.classList.toggle("active", devSidebarOpen);
    }

    if (hudRefs!.settings) {
      hudRefs!.settings.classList.toggle("hidden", !settingsOpen);
      if (settingsOpen && hudState.settings) {
        const settings = hudState.settings;
        const muteInput = hudRefs!.settings.querySelector<HTMLInputElement>(
          '[data-hud-setting="mute_all"]',
        );
        const musicInput = hudRefs!.settings.querySelector<HTMLInputElement>(
          '[data-hud-setting="music_volume"]',
        );
        const sfxInput = hudRefs!.settings.querySelector<HTMLInputElement>(
          '[data-hud-setting="sfx_volume"]',
        );
        const motionInput = hudRefs!.settings.querySelector<HTMLInputElement>(
          '[data-hud-setting="reduced_motion"]',
        );
        const freeZoomInput = hudRefs!.settings.querySelector<HTMLInputElement>(
          '[data-hud-setting="free_zoom_out"]',
        );
        const fpsPingInput = hudRefs!.settings.querySelector<HTMLInputElement>(
          '[data-hud-setting="show_fps_ping"]',
        );
        const devToolsInput = hudRefs!.settings.querySelector<HTMLInputElement>(
          '[data-hud-setting="show_dev_tools"]',
        );
        if (muteInput && document.activeElement !== muteInput)
          muteInput.checked = !settings.mute_all;
        for (const [sliderInput, rawVal, valSelector] of [
          [musicInput, settings.music_volume, "#sow-hud-music-value"],
          [sfxInput, settings.sfx_volume, "#sow-hud-sfx-value"],
        ] as const) {
          if (
            sliderInput &&
            document.activeElement !== sliderInput &&
            activeHudAudioSlider !== sliderInput &&
            !sliderInput.matches(":active")
          ) {
            const vol = rawVal == null ? 0.8 : rawVal;
            sliderInput.value = String(vol);
            const pct = Math.round(Math.max(0, Math.min(1, Number(vol))) * 100);
            sliderInput.style.setProperty("--sow-slider-fill", pct + "%");
            sliderInput.style.setProperty("--sow-music-fill", pct + "%");
            const valEl =
              hudRefs!.settings.querySelector<HTMLElement>(valSelector);
            if (valEl) valEl.textContent = pct + "%";
          }
        }
        if (motionInput && document.activeElement !== motionInput)
          motionInput.checked = Boolean(settings.reduced_motion);
        if (freeZoomInput && document.activeElement !== freeZoomInput)
          freeZoomInput.checked = Boolean(settings.free_zoom_out);
        const graphicsQuality = hudRefs!.settings.querySelector<HTMLInputElement>("[data-setting='graphics_quality']");
        const resolvedQuality = resolveGraphicsQuality(settings);
        syncGpuPerfTierFromGraphicsQuality(resolvedQuality);
        // The dropdown's hidden input holds the value; syncDropdownScope redraws
        // its label. Skip while the user is working inside that dropdown.
        if (
          graphicsQuality &&
          graphicsQuality.value !== resolvedQuality &&
          !graphicsQuality.closest("[data-control-dropdown]")?.contains(document.activeElement)
        ) {
          graphicsQuality.value = resolvedQuality;
          syncDropdownScope(hudRefs!.settings, hudDropdownOpenKey);
        }
        const graphicsHint = hudRefs!.settings.querySelector<HTMLElement>("[data-setting-hint='graphics_quality']");
        if (graphicsHint) graphicsHint.hidden = !settings.graphics_textures_pending;
        const autoPlace = hudRefs!.settings.querySelector<HTMLInputElement>("[data-setting='auto_place_districts']");
        if (autoPlace) autoPlace.checked = settings.auto_place_districts !== false;
        const clockInput = hudRefs!.settings.querySelector<HTMLInputElement>('[data-hud-setting="show_match_clock"]');
        if (clockInput) clockInput.checked = settings.show_match_clock === true;
        const hapticsInput = hudRefs!.settings.querySelector<HTMLInputElement>('[data-hud-setting="haptics"]');
        if (hapticsInput && document.activeElement !== hapticsInput)
          hapticsInput.checked = settings.haptics !== false;
        if (fpsPingInput && document.activeElement !== fpsPingInput)
          fpsPingInput.checked = settings.show_fps_ping === true;
        if (devToolsInput && document.activeElement !== devToolsInput)
          devToolsInput.checked = Boolean(settings.show_dev_tools);
      }
    }

    if (pendingFreshInbox && Array.isArray(hud.inbox)) {
      pendingFreshInbox = false;
      latestInboxRequests = hud.inbox;
      inboxDataVersion++;
      requestToastStateVersion++;
      syncRequestCountdowns(latestInboxRequests, requestCountdowns, Date.now());
    } else if (
      Number(hud.inbox_count || 0) === 0 &&
      latestInboxRequests.length > 0
    ) {
      latestInboxRequests = [];
      requestCountdowns.clear();
      inboxDataVersion++;
      requestToastStateVersion++;
    }

    if (hudRefs!.inbox) {
      const inboxWasHidden = hudRefs!.inbox.classList.contains("hidden");
      hudRefs!.inbox.classList.toggle("hidden", !inboxOpen);
      if (inboxOpen) {
        if (hudRefs!.inboxButton && hudRefs!.inboxButton.classList) {
          if (typeof hudRefs!.inboxButton.classList.remove === "function") {
            hudRefs!.inboxButton.classList.remove("is-ringing");
          } else if (
            typeof hudRefs!.inboxButton.classList.toggle === "function"
          ) {
            hudRefs!.inboxButton.classList.toggle("is-ringing", false);
          }
        }
        if (typeof bellRingTimer !== "undefined" && bellRingTimer) {
          if (typeof clearTimeout === "function") clearTimeout(bellRingTimer);
          bellRingTimer = null;
        }
        renderInbox(latestInboxRequests);
        if (inboxWasHidden && hudRefs!.inboxClose) hudRefs!.inboxClose.focus();
      } else if (
        !inboxWasHidden &&
        hudRefs!.inbox.contains(document.activeElement) &&
        hudRefs!.inboxButton
      ) {
        hudRefs!.inboxButton.focus();
      }
    }
    if (profilerActive()) {
      const t0 = performance.now();
      renderRequestToasts(latestInboxRequests, inboxOpen);
      const dt = performance.now() - t0;
      hudSubMs += dt;
      recordJsMetric("hud_request_toasts", dt);
    } else {
      renderRequestToasts(latestInboxRequests, inboxOpen);
    }
    if (hudRefs!.transfer) {
      const transferWasHidden = hudRefs!.transfer.classList.contains("hidden");
      hudRefs!.transfer.classList.toggle("hidden", !hud.transfer);
      if (hud.transfer) {
        hudRefs!.transfer.dataset.targetId = String(hud.transfer.target_id);
        // The self-click panel speaks to every ally, so it names them all and hides one ally's stock.
        const allAllies = Number(hud.transfer.all_allies) || 0;
        const targetName =
          allAllies > 0
            ? SOW_t("hud.transfer_all_allies", { count: String(allAllies) })
            : hud.transfer.target_name;
        hudRefs!.transfer.dataset.allAllies = String(allAllies > 0);
        renderPlayerIdentity(
          hudRefs!.transferIdentity,
          targetName,
          hud.transfer.target_avatar,
        );
        hudRefs!.transferTarget.setAttribute(
          "aria-label",
          SOW_t("hud.target_player", {
            name: targetName || SOW_t("hud.player_name"),
          }),
        );
        const transferLive = hud.transfer;
        hudRefs!.transferStockTroops.textContent = formatNameplateTroops(
          transferLive.target_troops,
        );
        hudRefs!.transferStockMaxTroops.textContent = formatNameplateTroops(
          transferLive.target_max_troops,
        );
        hudRefs!.transferStockGold.textContent = formatNameplateTroops(
          transferLive.target_gold,
        );
        const modeKey =
          String(transferLive.mode || "") + ":" + String(allAllies > 0);
        const reseed =
          transferWasHidden ||
          hudRefs!.transfer.dataset.seededTarget !==
            String(transferLive.target_id) ||
          hudRefs!.transfer.dataset.seededMode !== modeKey;
        if (reseed) {
          delete transferFlips.troops;
          delete transferFlips.gold;
        }
        (["troops", "gold"] as const).forEach(function (resource) {
          const toggle =
            resource === "troops"
              ? hudRefs!.transferDirTroops
              : hudRefs!.transferDirGold;
          const asks =
            transferRowSide(resource, transferLive, hud) === "request";
          toggle.textContent = SOW_t(
            asks ? "hud.transfer_want" : "hud.transfer_give",
          );
          toggle.classList.toggle("is-want", asks);
        });
        const kind = transferKind(transferLive, hud);
        hudRefs!.transfer.dataset.transferKind = kind;
        hudRefs!.transferTitle.textContent =
          allAllies > 0 && kind === "request"
            ? SOW_t("hud.map_action_request_allies")
            : kind === "send"
              ? tWithFallback(
                  "hud.send_resources_title",
                  undefined,
                  SOW_t("hud.send"),
                )
              : kind === "request"
                ? tWithFallback(
                    "hud.request_resources_title",
                    undefined,
                    SOW_t("hud.request"),
                  )
                : tWithFallback(
                    "hud.trade_offer_title",
                    undefined,
                    SOW_t("hud.trade"),
                  );
        if (reseed) {
          hudRefs!.transfer.dataset.seededTarget = String(
            transferLive.target_id,
          );
          hudRefs!.transfer.dataset.seededMode = modeKey;
          (["troops", "gold"] as const).forEach(function (resource) {
            const input =
              resource === "troops"
                ? hudRefs!.transferTroops
                : hudRefs!.transferGold;
            const asks =
              transferRowSide(resource, transferLive, hud) === "request";
            transferFollowsMax[resource] = asks;
            if (asks) {
              input.value = String(
                transferPresetAmount(resource, "max", transferLive, hud),
              );
            } else {
              const cap = transferCaps("send", transferLive, hud)[resource];
              const preset = transferPresetAmount(
                resource,
                "25",
                transferLive,
                hud,
              );
              input.value = String(cap > 0 ? Math.max(1, preset) : 0);
            }
          });
        }
        // The open ASK panel receives a fresh HUD snapshot every simulation tick;
        // updating here keeps the default max live without a separate polling loop.
        syncTransferAmountLimits(transferLive, hud);
        // The panel carries one action, the one the rows add up to; the others are hidden, not greyed out.
        const ctas = [
          [hudRefs!.transferSend, "send"],
          [hudRefs!.transferRequest, "request"],
          [hudRefs!.transferTrade, "trade"],
        ] as const;
        ctas.forEach(function (entry) {
          entry[0].hidden = entry[1] !== kind;
          entry[0].disabled =
            transferBlockReason(entry[1], transferLive, hud) !== null;
          entry[0].classList.toggle("is-primary", entry[1] === kind);
        });
        // Only the CTA in focus can explain a block; a hidden one's reason must not show.
        const hint = transferBlockReason(kind, transferLive, hud);
        hudRefs!.transferHint.textContent = hint ?? "";
        hudRefs!.transferHint.hidden = hint === null;
        if (transferWasHidden) {
          const activeElement = document.activeElement;
          hudRefs!.transferReturnFocus =
            activeElement instanceof HTMLElement ? activeElement : null;
          hudRefs!.transferClose.focus({ preventScroll: true });
        }
      } else if (
        !transferWasHidden &&
        hudRefs!.transfer.contains(document.activeElement)
      ) {
        restoreHudFocus(hudRefs!.transferReturnFocus);
      }
    }
    if (hudRefs!.betrayal) {
      const betrayalWasHidden = !layerOpen(hudRefs!.betrayal);
      const betrayal = hud.betrayal;
      betrayalOpen = Boolean(betrayal);
      if (betrayalOpen) openLayer(hudRefs!.betrayal);
      else closeLayer(hudRefs!.betrayal);
      if (betrayal) {
        hudRefs!.betrayalTitle.textContent = SOW_t(
          betrayal.is_teammate ? "hud.betray_teammate" : "hud.break_alliance",
        );
        hudRefs!.betrayalCopy.textContent = SOW_t(
          betrayal.is_teammate
            ? "hud.betray_teammate_body"
            : "hud.break_alliance_body",
        );
        hudRefs!.betrayalCancel.textContent = SOW_t(
          betrayal.is_teammate ? "endgame.cancel" : "hud.keep_alliance",
        );
        hudRefs!.betrayalConfirmLabel.textContent = SOW_t("hud.betray");
        renderPlayerIdentity(
          hudRefs!.betrayalIdentity,
          betrayal.ally_name,
          betrayal.ally_avatar,
        );
        if (betrayalWasHidden) {
          const activeElement = document.activeElement;
          hudRefs!.betrayalReturnFocus =
            activeElement instanceof HTMLElement ? activeElement : null;
          hudRefs!.betrayalCancel.focus({ preventScroll: true });
        }
      } else if (
        !betrayalWasHidden &&
        hudRefs!.betrayal.contains(document.activeElement)
      ) {
        restoreHudFocus(hudRefs!.betrayalReturnFocus);
      }
    }

    if (profilerActive()) {
      const tNotif0 = performance.now();
      renderNotifications(hud.notifications, forceNotifications, hudScreen);
      const dtNotif = performance.now() - tNotif0;
      hudSubMs += dtNotif;
      recordJsMetric("hud_notifications", dtNotif);

      const tOps0 = performance.now();
      renderCombatOperations(hud.operations);
      const dtOps = performance.now() - tOps0;
      hudSubMs += dtOps;
      recordJsMetric("hud_combat_ops", dtOps);

      recordHudCounts(
        activeNotifications.length,
        hudRefs?.requestToastCards?.length || 0,
      );
    } else {
      renderNotifications(hud.notifications, forceNotifications, hudScreen);
      renderCombatOperations(hud.operations);
    }
    renderMapFeedback(hud.map_feedback);

    const matchClock = document.getElementById("sow-hud-match-clock")!;
    const seconds = hud.match_clock_seconds;
    matchClock.hidden = typeof seconds !== "number";
    if (typeof seconds === "number") {
      const time = String(Math.floor(seconds / 60)).padStart(2, "0") + ":" + String(seconds % 60).padStart(2, "0");
      if (matchClock.textContent !== time) matchClock.textContent = time;
    }

    // Leaderboard
    if (hudRefs!.leaderboard) {
      hudRefs!.leaderboard.classList.toggle("hidden", !leaderboardOpen);
    }
    if (leaderboardOpen) {
      if (
        hudRefs!.lbSearch &&
        hudRefs!.lbSearch.value !== leaderboardFilterQuery
      ) {
        hudRefs!.lbSearch.value = leaderboardFilterQuery;
      }
      if (hud.leaderboard_open === false) {
        const now = Date.now();
        if (
          now - leaderboardOpenedAtMs >= 350 &&
          now - leaderboardSyncRetryAtMs >= 1000
        ) {
          leaderboardSyncRetryAtMs = now;
          sendLeaderboardView();
          send("toggle_leaderboard", { open: true });
        }
      } else if (hud.leaderboard_open === true) {
        leaderboardSyncRetryAtMs = 0;
      }
    }

    const isOver = Boolean(hud.match_over);
    if (isOver && surrenderModalOpen) {
      surrenderModalOpen = false;
    }

    // Surrender Modal
    if (hudRefs!.surrender) {
      const finalizeSurrenderClose = () => {
        hudRefs?.surrender.classList.add("hidden");
        hudRefs?.surrenderCard.classList.remove("is-ffa-exit");
        if (hudRefs?.surrenderCard) delete hudRefs.surrenderCard.dataset.ffaTier;
        hudRefs?.surrenderPlaceWrap.classList.add("hidden");
        hudRefs?.surrenderPlaceWrap.classList.remove("is-place-shifted");
        lastSurrenderExitPlace = 0;
        lastSurrenderExitTotal = 0;
      };
      if (surrenderModalOpen) {
        openLayer(hudRefs!.surrender);
        const tutorialActive = Boolean(hud.tutorial && hud.tutorial.active);
        const surrenderLeader = leaderById(
          (hud && hud.player_leader) || (hudState && hudState.selected_leader),
        );
        const ffaExit = resolveFfaExitView(hud, tutorialActive, SOW_t);
        if (hudRefs!.surrenderTitle)
          hudRefs!.surrenderTitle.textContent = tutorialActive
            ? SOW_t("endgame.leave_tutorial")
            : SOW_t("endgame.leave");
        hudRefs!.surrenderCard.classList.toggle("is-ffa-exit", ffaExit.active);
        if (ffaExit.active) {
          hudRefs!.surrenderCard.dataset.ffaTier = ffaExit.tier;
          hudRefs!.surrenderPlaceWrap.classList.remove("hidden");
          hudRefs!.surrenderPlaceWrap.dataset.live = String(ffaExit.live);
          hudRefs!.surrenderPlaceLabel.textContent = ffaExit.badgeText;
          hudRefs!.surrenderPlace.textContent = ffaExit.placeText;
          hudRefs!.surrenderNote.hidden = !ffaExit.noteText;
          hudRefs!.surrenderNote.textContent = ffaExit.noteText;
          const shifted =
            wasSurrenderModalOpen &&
            (lastSurrenderExitPlace !== ffaExit.place ||
              lastSurrenderExitTotal !== ffaExit.total);
          if (shifted && !isHudMotionReduced()) {
            window.clearTimeout(surrenderShiftTimer);
            const placeWrap = hudRefs!.surrenderPlaceWrap;
            placeWrap.classList.remove("is-place-shifted");
            window.requestAnimationFrame(function () {
              if (!surrenderModalOpen || placeWrap.classList.contains("hidden"))
                return;
              placeWrap.classList.add("is-place-shifted");
            });
            surrenderShiftTimer = window.setTimeout(function () {
              surrenderShiftTimer = 0;
              hudRefs?.surrenderPlaceWrap.classList.remove("is-place-shifted");
            }, 600);
          }
          lastSurrenderExitPlace = ffaExit.place;
          lastSurrenderExitTotal = ffaExit.total;
        } else {
          delete hudRefs!.surrenderCard.dataset.ffaTier;
          hudRefs!.surrenderPlaceWrap.classList.add("hidden");
          hudRefs!.surrenderPlaceWrap.classList.remove("is-place-shifted");
          delete hudRefs!.surrenderPlaceWrap.dataset.live;
          hudRefs!.surrenderPlaceLabel.textContent = "";
          hudRefs!.surrenderPlace.textContent = "";
          hudRefs!.surrenderNote.hidden = true;
          hudRefs!.surrenderNote.textContent = "";
          lastSurrenderExitPlace = 0;
          lastSurrenderExitTotal = 0;
        }
        hudRefs!.surrenderStats?.classList.toggle("hidden", tutorialActive);
        if (!tutorialActive)
          renderEndgameStats(
            hudRefs!.surrenderStatValues,
            hud.player_endgame_stats,
          );
        if (hudRefs!.surrenderPortrait) {
          setAvatarImage(
            hudRefs!.surrenderPortrait,
            asset(
              "gameplay/avatars/" + (hud.player_art_slug || "null") + ".webp",
            ),
          );
          hudRefs!.surrenderPortrait.alt =
            surrenderLeader.name || SOW_t("hud.leader_avatar");
        }
        if (hudRefs!.surrenderCancel)
          hudRefs!.surrenderCancel.textContent = SOW_t("endgame.cancel");
        if (hudRefs!.surrenderActionLabel)
          hudRefs!.surrenderActionLabel.textContent = ffaExit.actionLabel;
      } else if (wasSurrenderModalOpen) {
        window.clearTimeout(surrenderShiftTimer);
        surrenderShiftTimer = 0;
        closeLayer(hudRefs!.surrender, finalizeSurrenderClose);
      }
      wasSurrenderModalOpen = surrenderModalOpen;
    }

    // Endgame Screen
    const isWinner = Boolean(hud.is_winner);
    if (hudRefs!.endgame) {
      const endgameJustOpened = isOver && !wasEndgameOpen;
      if (endgameJustOpened) hideMatchAnalytics();
      if (isOver) {
        // The staged entrance (rays, shockwave, crest) holds its last frame.
        openLayer(hudRefs!.endgame, true);
      } else if (wasEndgameOpen) {
        endgameRollupCancel?.();
        endgameRollupCancel = null;
        closeLayer(hudRefs!.endgame);
      }
      wasEndgameOpen = isOver;
      if (isOver) {
        showMatchAnalyticsFromHud(hud);
        const ffaMode = Boolean(hud.ffa_placement_mode);
        const place = Number(hud.player_placement || 0);
        const total = Number(hud.total_contenders || 0);
        const result = isWinner
          ? "victory"
          : ffaMode
            ? place >= 2 && place <= 4
              ? "podium"
              : "placement"
            : "defeat";
        const stats = hud.player_endgame_stats || {};
        if (hudRefs!.endgameCard) hudRefs!.endgameCard.dataset.result = result;
        // Jest only: invite friends with this match's result (sdk/jest_portals.ts).
        document
          .getElementById("sow-hud-endgame-share")
          ?.classList.toggle(
            "hidden",
            typeof window.SOW_jestShareResult !== "function" ||
              result === "defeat",
          );
        if (hudRefs!.endgameBanner)
          hudRefs!.endgameBanner.textContent = isWinner
            ? SOW_t("hud.victory")
            : ffaMode
              ? place > 0 && total > 0
                ? SOW_t("hud.ffa_place_banner", { place, total })
                : SOW_t("endgame.match_result")
              : SOW_t("hud.defeat");
        const activeLeader = hud.player_leader
          ? leaderById(hud.player_leader)
          : null;
        const heroArtSlug = String(hud.player_art_slug || "");
        const heroArtKey = /^[a-z0-9_]+$/.test(heroArtSlug)
          ? heroArtSlug
          : "";
        if (hudRefs!.endgameCard.dataset.heroArt !== heroArtKey) {
          hudRefs!.endgameCard.dataset.heroArt = heroArtKey;
          hudRefs!.endgameCard.style.setProperty(
            "--sow-endgame-hero-landscape",
            heroArtKey
              ? 'url("' + leaderArtUrl(heroArtKey, "desktop") + '")'
              : "none",
          );
          hudRefs!.endgameCard.style.setProperty(
            "--sow-endgame-hero-portrait",
            heroArtKey
              ? 'url("' + leaderArtUrl(heroArtKey, "mobile") + '")'
              : "none",
          );
        }
        if (hudRefs!.endgamePortrait) {
          setAvatarImage(
            hudRefs!.endgamePortrait,
            asset(
              "gameplay/avatars/" + (hud.player_art_slug || "null") + ".webp",
            ),
          );
          hudRefs!.endgamePortrait.alt =
            activeLeader?.name || SOW_t("hud.leader_avatar");
        }
        const reason = document.getElementById("sow-hud-endgame-reason")!;
        const winner = hud.winning_team
          ? teamDisplayName(hud.winning_team)
          : hud.winner_name || SOW_t("hud.victory");
        if (ffaMode && !isWinner) {
          reason.hidden = false;
          reason.textContent =
            result === "podium"
              ? SOW_t("endgame.reason_ffa_podium", { place, total })
              : hud.endgame_reason === "eliminated"
                ? SOW_t("endgame.reason_ffa_eliminated")
                : SOW_t("endgame.reason_ffa_finished", { winner });
        } else if (ffaMode && isWinner && place === 1 && total > 0 && hud.endgame_reason !== "territory") {
          reason.hidden = false;
          reason.textContent = SOW_t("lobbies.ranked_ffa_result", { place: 1, total });
        } else {
          reason.hidden = typeof hud.endgame_reason !== "string";
          if (!reason.hidden) {
            reason.textContent = SOW_t("endgame.reason_" + hud.endgame_reason, {
              winner,
              percent: 75,
            });
          }
        }
        if (endgameJustOpened && !Boolean(hudState?.settings?.reduced_motion)) {
          startEndgameStatRollup(hudRefs!.endgameStatValues, stats);
        } else if (!endgameRollupActive) {
          renderEndgameStats(hudRefs!.endgameStatValues, stats);
        }
        if (hudRefs!.endgameObserve)
          hudRefs!.endgameObserve.classList.toggle(
            "hidden",
            !hud.can_continue_observing,
          );
      }
    }
    const mapMenuOpen = renderMapMenu(hud.map_menu);
    renderPlacementPanel(hud.building_placement);
    const openBuilding = mapMenuOpen && hud.map_menu?.view === "building_details"
      ? hud.map_menu.building
      : null;
    // The building card is payload-driven: when Rust closes it, release the
    // panel slot without sending another close command.
    if (!openBuilding && activeHudPanel === "building") activeHudPanel = null;
    renderWorldBuildingCelebrations(hud.building_celebrations);
    const panelStates: Record<string, boolean> = {
      toggle_leaderboard: leaderboardOpen,
      toggle_inbox: inboxOpen,
      toggle_settings: settingsOpen,
      toggle_dev_sidebar: devSidebarOpen,
    };
    hudRefs!.panelButtons.forEach(function (button) {
      const command = button.dataset.command;
      const expanded = Boolean(command && panelStates[command]);
      button.classList.toggle("active", expanded);
      const value = String(expanded);
      if (button.getAttribute("aria-expanded") !== value)
        button.setAttribute("aria-expanded", value);
    });
    hudRoot.dataset.overlayOpen = String(
      Boolean(
        leaderboardOpen ||
        inboxOpen ||
        hud.transfer ||
        betrayalOpen ||
        surrenderModalOpen ||
        isOver ||
        devSidebarOpen ||
        settingsOpen ||
        activeHudPanel === "fleet" ||
        mapMenuOpen,
      ),
    );
    const dockHidden = !(isDeploying || hasBuildingItems || anyNuclearUnlocked);
    if (
      (hudRefs!.dock && hudRefs!.dock.hidden !== dockHidden) ||
      nuclearVisibilityChanged
    ) {
      if (hudRefs!.dock) hudRefs!.dock.hidden = dockHidden;
      syncCompactHudBounds(hudScreen);
    }
    if (hudPerfStart > 0) {
      recordJsMetric(
        "hud_dom_core",
        Math.max(0, performance.now() - hudPerfStart - hudSubMs),
      );
    }
  }

  if (hudRoot) {
    let zoomHold: { button: HTMLButtonElement; repeat: number } | null = null;
    function stopZoomHold() {
      const hold = zoomHold;
      if (!hold) return;
      window.clearInterval(hold.repeat);
      hold.button.classList.remove("is-holding", "is-zoom-limited");
      zoomHold = null;
    }
    function zoomAtLimit(command: string): boolean {
      const zoom = hudState && hudState.hud && hudState.hud.camera_zoom_state;
      if (!zoom || !Number.isFinite(Number(zoom.current))) return false;
      return command === "zoom_out"
        ? Number(zoom.current) <= Number(zoom.floor) + 0.02
        : Number(zoom.current) >= Number(zoom.ceiling) - 0.02;
    }
    document.addEventListener("pointerdown", function (event) {
      if (!hudRefs) return;
      const target = event.target;
      if (!(target instanceof Element)) return;
      if (
        hudRefs.settings &&
        !hudRefs.settings.classList.contains("hidden") &&
        !hudRefs.settings.contains(target) &&
        !target.closest('[data-command="toggle_settings"]') &&
        !target.closest(".sow-control-dropdown__menu")
      ) {
        setHudPanel(null);
        renderHud();
      }
      if (
        activeHudPanel === "inbox" &&
        hudRefs.inbox &&
        !hudRefs.inbox.classList.contains("hidden") &&
        !hudRefs.inbox.contains(target) &&
        !target.closest('[data-command="toggle_inbox"]')
      ) {
        setHudPanel(null);
        renderHud();
      }
      if (
        activeHudPanel === "building" &&
        hudRefs.mapMenu &&
        hudRefs.mapMenu.classList.contains("is-building-card") &&
        !hudRefs.mapMenu.classList.contains("hidden") &&
        !hudRefs.mapMenu.contains(target)
      ) {
        setHudPanel(null);
        renderHud();
      }
      if (
        !allianceOfferToastPinned &&
        hudRefs.requestToasts &&
        !hudRefs.requestToasts.hidden &&
        !hudRefs.requestToasts.contains(target) &&
        !target.closest('[data-command="toggle_inbox"]')
      ) {
        for (const card of hudRefs.requestToastCards) {
          pendingToastExitModes.set(card.requestKey, "dismiss");
        }
        if (dismissAllRequestToasts(requestToastDeck)) {
          requestToastStateVersion++;
          renderRequestToasts(latestInboxRequests, activeHudPanel === "inbox");
        }
      }
    });
    hudRoot.addEventListener("pointerdown", function (event) {
      const target = event.target;
      if (!(target instanceof Element)) return;
      const button = target.closest(
        '[data-command="zoom_in"], [data-command="zoom_out"]',
      );
      if (
        !(button instanceof HTMLButtonElement) ||
        button.disabled ||
        event.button !== 0
      )
        return;
      stopZoomHold();
      event.preventDefault();
      event.stopPropagation();
      const command = button.dataset.command;
      if (!command) return;
      button.classList.add("is-holding");
      send(command);
      const hold = { button: button, repeat: 0 };
      zoomHold = hold;
      hold.repeat = window.setInterval(function () {
        if (zoomHold !== hold) return;
        if (zoomAtLimit(command)) {
          window.clearInterval(hold.repeat);
          button.classList.add("is-zoom-limited");
          return;
        }
        send(command);
      }, 180);
    });
    ["pointerup", "pointercancel", "blur"].forEach(function (type) {
      window.addEventListener(type, stopZoomHold, { passive: true });
    });
    hudRoot.addEventListener(
      "pointerdown",
      function (event) {
        const target = event.target;
        if (
          hudDropdownOpenKey &&
          target instanceof Element &&
          !target.closest("[data-control-dropdown]")
        )
          setHudDropdownOpen(null);
      },
      true,
    );
    hudRoot.addEventListener(
      "scroll",
      function () {
        if (hudDropdownOpenKey) syncDropdownScope(hudRoot, hudDropdownOpenKey);
      },
      true,
    );
    window.addEventListener("resize", function () {
      if (hudDropdownOpenKey) syncDropdownScope(hudRoot, hudDropdownOpenKey);
    });
    function handleHudClick(event: MouseEvent): void {
      const target = event.target;
      if (!(target instanceof Element)) return;
      const analyticsExport = target.closest<HTMLButtonElement>(
        "[data-match-analytics-export]",
      );
      if (analyticsExport) {
        event.preventDefault();
        event.stopPropagation();
        const format = analyticsExport.dataset.matchAnalyticsExport;
        if (format === "json" || format === "csv")
          downloadMatchAnalytics(format);
        return;
      }
      const analyticsToggle = target.closest<HTMLButtonElement>(
        "#sow-hud-match-analytics-toggle",
      );
      if (analyticsToggle) {
        event.preventDefault();
        event.stopPropagation();
        const panel = document.getElementById("sow-hud-match-analytics-panel");
        if (panel) {
          panel.hidden = !panel.hidden;
          analyticsToggle.setAttribute("aria-expanded", String(!panel.hidden));
          panel
            .closest(".sow-hud__endgame-card")
            ?.classList.toggle("has-match-analytics", !panel.hidden);
        }
        return;
      }
      const emoteChoice = target.closest<HTMLElement>("[data-emote-kind]");
      if (emoteChoice) {
        const emoteKind = emoteChoice.dataset.emoteKind;
        if (!emoteKind || (emoteChoice as HTMLButtonElement).disabled) return;
        event.preventDefault();
        event.stopPropagation();
        const cooldown = emoteCooldownSeconds();
        if (cooldown > 0 || emoteChoice.getAttribute("aria-disabled") === "true") {
          send("close_map_context_menu");
          return;
        }
        if (
          send("express_emote", {
            session: Number(hudRefs!.mapMenu!.dataset.session),
            tile_idx: Number(hudRefs!.mapMenu!.dataset.tileIdx),
            kind: emoteKind,
          })
        ) {
          localEmoteSendsInCycle = Math.min(
            LOCAL_EMOTE_CYCLE_SIZE,
            localEmoteSendsInCycle + 1,
          );
          localEmoteLocked =
            localEmoteSendsInCycle >= LOCAL_EMOTE_CYCLE_SIZE;
          localEmoteCooldownUntil =
            performance.now() + (localEmoteLocked ? 10_000 : 1_000);
        }
        send("close_map_context_menu");
        return;
      }
      const placementBtn = target.closest<HTMLButtonElement>(
        "[data-placement-action], [data-placement-nudge]",
      );
      if (placementBtn) {
        event.preventDefault();
        event.stopPropagation();
        if (placementBtn.disabled) return;
        const action = placementBtn.dataset.placementAction;
        const nudge = placementBtn.dataset.placementNudge;
        if (action === "confirm") {
          send("confirm_building_placement");
        } else if (action === "cancel") {
          send("clear_placement");
        } else if (nudge) {
          send("nudge_placement", { direction: nudge });
        }
        document.getElementById("blade")?.focus({ preventScroll: true });
        return;
      }
      const productionBtn = target.closest<HTMLButtonElement>("[data-production-kind]");
      if (productionBtn) {
        event.preventDefault();
        event.stopPropagation();
        const kind = productionBtn.dataset.productionKind;
        const buildingId = Number(productionBtn.dataset.buildingId);
        if (kind && Number.isSafeInteger(buildingId) && buildingId > 0) {
          send("building_production", { building_id: buildingId, kind });
        }
        return;
      }
      const productionMaxBtn = target.closest<HTMLButtonElement>("[data-production-max]");
      if (productionMaxBtn) {
        event.preventDefault();
        event.stopPropagation();
        const kind = productionMaxBtn.dataset.productionMax;
        const buildingId = Number(productionMaxBtn.dataset.buildingId);
        if (kind && Number.isSafeInteger(buildingId) && buildingId > 0) {
          send("building_production_max", { building_id: buildingId, kind });
        }
        return;
      }
      const cancelQueueBtn = target.closest<HTMLButtonElement>("[data-cancel-warship-index]");
      if (cancelQueueBtn) {
        event.preventDefault();
        event.stopPropagation();
        const index = Number(cancelQueueBtn.dataset.cancelWarshipIndex);
        const buildingId = Number(cancelQueueBtn.dataset.buildingId);
        if (Number.isSafeInteger(index) && index >= 0 && Number.isSafeInteger(buildingId) && buildingId > 0) {
          send("cancel_warship_queue", { building_id: buildingId, index });
        }
        return;
      }
      const fleetOrderBtn = target.closest<HTMLButtonElement>("[data-fleet-order]");
      if (fleetOrderBtn) {
        event.preventDefault();
        event.stopPropagation();
        const order = fleetOrderBtn.dataset.fleetOrder;
        if (order === "move") {
          send("warship_order_move");
        } else if (order === "patrol") {
          send("warship_order_patrol");
        } else if (order === "clear") {
          send("warship_clear_selection");
        }
        return;
      }
      const districtBtn = target.closest<HTMLButtonElement>("[data-select-district]");
      if (districtBtn) {
        event.preventDefault();
        event.stopPropagation();
        if (districtBtn.disabled) return;
        const kind = districtBtn.dataset.selectDistrict;
        const cityId = Number(districtBtn.dataset.cityId);
        if (kind && Number.isSafeInteger(cityId) && cityId > 0) {
          send("select_district", { kind, city_id: cityId });
        }
        return;
      }
      const districtUpgradeBtn = target.closest<HTMLButtonElement>("[data-upgrade-building]");
      if (districtUpgradeBtn) {
        event.preventDefault();
        event.stopPropagation();
        if (districtUpgradeBtn.disabled) return;
        const buildingId = Number(districtUpgradeBtn.dataset.upgradeBuilding);
        if (Number.isSafeInteger(buildingId) && buildingId > 0) {
          districtUpgradeBtn.disabled = true;
          districtUpgradeBtn.classList.add("is-locked");
          districtUpgradeBtn.setAttribute("aria-disabled", "true");
          send("upgrade_building", { building_id: buildingId });
        }
        return;
      }
      const districtMaxBtn = target.closest<HTMLButtonElement>("[data-upgrade-building-max]");
      if (districtMaxBtn) {
        event.preventDefault();
        event.stopPropagation();
        if (districtMaxBtn.disabled) return;
        const buildingId = Number(districtMaxBtn.dataset.upgradeBuildingMax);
        if (Number.isSafeInteger(buildingId) && buildingId > 0) {
          districtMaxBtn.disabled = true;
          districtMaxBtn.classList.add("is-locked");
          districtMaxBtn.setAttribute("aria-disabled", "true");
          send("upgrade_building_max", { building_id: buildingId });
        }
        return;
      }
      const upgradeAllBtn = target.closest<HTMLButtonElement>("[data-upgrade-city-all-max]");
      if (upgradeAllBtn) {
        event.preventDefault();
        event.stopPropagation();
        if (upgradeAllBtn.disabled) return;
        const cityId = Number(upgradeAllBtn.dataset.upgradeCityAllMax);
        if (Number.isSafeInteger(cityId) && cityId > 0) {
          upgradeAllBtn.disabled = true;
          upgradeAllBtn.classList.add("is-locked");
          upgradeAllBtn.setAttribute("aria-disabled", "true");
          send("upgrade_city_all_max", { city_id: cityId });
        }
        return;
      }
      const upgradeAllGlobalBtn = target.closest<HTMLButtonElement>(
        "[data-upgrade-all-max-global]",
      );
      if (upgradeAllGlobalBtn) {
        event.preventDefault();
        event.stopPropagation();
        if (upgradeAllGlobalBtn.disabled) return;
        upgradeAllGlobalBtn.disabled = true;
        upgradeAllGlobalBtn.classList.add("is-locked");
        upgradeAllGlobalBtn.setAttribute("aria-disabled", "true");
        send("upgrade_all_max_global");
        return;
      }
      const mapButton = target.closest<HTMLButtonElement>("[data-map-action]");
      const mapGroup = target.closest<HTMLElement>("[data-map-group]");
      const mapBack = target.closest<HTMLButtonElement>("[data-map-back]");
      if (mapButton || mapGroup || mapBack) {
        event.preventDefault();
        event.stopPropagation();
        const mapMenu = hudRefs && hudRefs.mapMenu;
        if (!mapMenu) return;
        if (mapBack) {
          const fromGroup = mapMenuView;
          mapMenuView = "root";
          if (fromGroup === "build") {
            playUiCue(AudioCue.BuildingModeEnter, BuildingModeSubtype.Exit);
          }
          renderMapMenu(hudState && hudState.hud && hudState.hud.map_menu);
          const groupSlot = mapMenu.querySelector<HTMLElement>(
            '[data-map-group="' + fromGroup + '"]',
          );
          if (groupSlot) groupSlot.focus({ preventScroll: true });
        } else if (mapGroup) {
          mapMenuView =
            mapGroup.dataset.mapGroup === "emote" ? "emote" : "build";
          if (mapMenuView === "build") {
            playUiCue(AudioCue.BuildingModeEnter, BuildingModeSubtype.Enter);
          }
          renderMapMenu(hudState && hudState.hud && hudState.hud.map_menu);
          const firstChoice = mapMenu.querySelector<HTMLButtonElement>(
            ".sow-hud__ring-slot:not(:disabled)",
          );
          if (firstChoice) firstChoice.focus({ preventScroll: true });
        } else if (mapButton) {
          if (mapButton.disabled) return;
          // Hold-to-confirm actions only fire from a completed hold.
          if (mapButton.dataset.ringHold === "true" && !ring.holdConfirmed)
            return;
          const action = mapButton.dataset.mapAction;
          if (!action) return;
          if (action === "upgrade_structure" || action === "upgrade_structure_max") {
            mapButton.disabled = true;
            mapButton.classList.add("is-locked");
            mapButton.setAttribute("aria-disabled", "true");
          }
          send("map_menu_action", {
            session: Number(mapMenu.dataset.session),
            tile_idx: Number(mapMenu.dataset.tileIdx),
            action,
          });
        }
        return;
      }
      const dropdownButton = target.closest<HTMLButtonElement>(
        '[data-command="toggle_dropdown"], [data-command="select_dropdown"]',
      );
      if (dropdownButton && hudRoot && hudRoot.contains(dropdownButton)) {
        event.preventDefault();
        event.stopPropagation();
        const key = dropdownButton.dataset.dropdownKey;
        if (!key) return;
        if (dropdownButton.dataset.command === "toggle_dropdown") {
          setHudDropdownOpen(hudDropdownOpenKey === key ? null : key);
        } else {
          const value = dropdownButton.dataset.dropdownOptionValue;
          if (value != null) selectHudDropdownOption(key, value);
        }
        return;
      }
      const btn = target.closest<HTMLElement>("[data-command]");
      if (!btn) {
        if (!allianceOfferToastPinned && target.closest(".sow-hud__request-toast")) {
          const front = requestToastDeck.entries[0];
          if (front) pendingToastExitModes.set(front.key, "dismiss");
          if (dismissFrontRequestToast(requestToastDeck)) {
            requestToastStateVersion++;
            renderRequestToasts(
              latestInboxRequests,
              activeHudPanel === "inbox",
            );
          }
        }
        return;
      }
      const cmd = btn.dataset.command;
      if (!cmd) return;
      if (cmd === "zoom_in" || cmd === "zoom_out") {
        if (event.detail === 0) send(cmd);
        return;
      }
      if (cmd === "toggle_dev_sidebar") {
        setHudPanel(null);
        devSidebarOpen = !devSidebarOpen;
        if (devSidebarOpen && eraView) eraView.closePanels();
        // setHudPanel(null) already closes the building sheet when it held the
        // slot; no separate map-menu exclusion is needed here.
        send("toggle_dev_sidebar");
        renderHud();
      } else if (cmd === "toggle_leaderboard") {
        setHudPanel("leaderboard");
        renderHud();
      } else if (cmd === "toggle_inbox") {
        setHudPanel("inbox");
        renderHud();
      } else if (cmd === "toggle_settings") {
        setHudPanel("settings");
        renderHud();
      } else if (cmd === "dev_save_settings") {
        downloadDevSettings();
      } else if (cmd === "dev_copy_settings") {
        copyDevSettings(btn);
      } else if (cmd === "reset_dev_config") {
        removeDevOverride({
          section: btn.dataset.devSection || null,
          field: btn.dataset.devField || null,
        });
        send("reset_dev_config", {
          section: btn.dataset.devSection || null,
          field: btn.dataset.devField || null,
        });
      } else if (cmd === "dev_step") {
        if (event.detail === 0 && btn instanceof HTMLButtonElement)
          devStepOnce(btn);
      } else if (cmd === "dev_tab") {
        devTab = btn.dataset.devTab || "";
        try {
          window.localStorage.setItem("sow_dev_tab", devTab);
        } catch {
          /* storage unavailable */
        }
        const devSearch =
          hudRefs!.devSidebar!.querySelector<HTMLInputElement>(
            "[data-dev-search]",
          );
        if (devSearch) devSearch.value = "";
        renderDevControls(
          (hudState && hudState.hud && hudState.hud.dev_tools) || {},
        );
        const devBody =
          hudRefs!.devSidebar.querySelector<HTMLElement>(".sow-hud__dev-body");
        if (devBody) devBody.scrollTop = 0;
      } else if (cmd === "dev_menu") {
        const devMenu =
          hudRefs!.devSidebar!.querySelector<HTMLElement>("#sow-hud-dev-menu");
        if (devMenu) setDevMenu(devMenu.hasAttribute("hidden"));
      } else if (cmd === "dev_preview") {
        send("set_dev_vfx_preview", { target: Number(btn.dataset.devTarget) });
        send("replay_dev_vfx_preview");
      } else if (cmd === "dev_reset_all") {
        if (devResetTimer) {
          setDevMenu(false);
          removeDevOverride({});
          send("reset_dev_config", { section: null, field: null });
        } else {
          btn.textContent = "Tap again to reset all";
          devResetTimer = window.setTimeout(disarmDevReset, 3000);
        }
      } else if (cmd === "dev_perf") {
        const group = btn.dataset.devPerf;
        if (group)
          send("dev_vfx_group", { group, on: btn.dataset.state === "off" });
      } else if (cmd === "dev_vfx_all") {
        setDevMenu(false);
        send("dev_vfx_all", { on: btn.dataset.on === "1" });
      } else if (cmd === "open_transfer") {
        setHudPanel(null);
        send("open_transfer", {
          target_player_id: Number(btn.dataset.playerId),
        });
        renderHud();
      } else if (cmd === "close_transfer") {
        send("close_transfer");
      } else if (cmd === "set_transfer_amount") {
        const live = hudState && hudState.hud;
        const offer = live && live.transfer;
        const troops = btn.dataset.resource === "troops";
        const input =
          hudRefs && (troops ? hudRefs.transferTroops : hudRefs.transferGold);
        if (live && offer && input) {
          const resource = troops ? "troops" : "gold";
          const side = transferRowSide(resource, offer, live);
          const percent = btn.dataset.percent || "0";
          transferFollowsMax[resource] =
            percent === "max" && side === "request";
          input.value = String(
            transferPresetAmount(
              resource,
              percent,
              offer,
              live,
            ),
          );
          syncTransferAmountLimits(offer, live);
        }
      } else if (cmd === "flip_transfer_row") {
        const live = hudState && hudState.hud;
        const offer = live && live.transfer;
        const resource = btn.dataset.resource === "gold" ? "gold" : "troops";
        if (live && offer && hudRefs) {
          transferFlips[resource] = !transferFlips[resource];
          const side = transferRowSide(resource, offer, live);
          transferFollowsMax[resource] = side === "request";
          (resource === "gold"
            ? hudRefs.transferGold
            : hudRefs.transferTroops
          ).value = String(
            transferPresetAmount(
              resource,
              side === "request" ? "max" : "25",
              offer,
              live,
            ),
          );
          renderHud();
        }
      } else if (
        cmd === "send_resources" ||
        cmd === "request_resources" ||
        cmd === "offer_trade"
      ) {
        const kind =
          cmd === "send_resources"
            ? "send"
            : cmd === "request_resources"
              ? "request"
              : "trade";
        const live = hudState && hudState.hud;
        const offer = live && live.transfer;
        const targetId =
          hudRefs && hudRefs.transfer
            ? Number(hudRefs.transfer.dataset.targetId)
            : 0;
        // Poka-yoke: each row sends only what its side can move, so nothing is clipped silently.
        if (
          live &&
          offer &&
          hudRefs &&
          targetId > 0 &&
          transferBlockReason(kind, offer, live) === null
        ) {
          const give = { gold: 0, troops: 0 };
          const ask = { gold: 0, troops: 0 };
          (["troops", "gold"] as const).forEach(function (resource) {
            const side =
              kind === "trade" ? transferRowSide(resource, offer, live) : kind;
            const input =
              resource === "gold"
                ? hudRefs!.transferGold
                : hudRefs!.transferTroops;
            const caps = transferCaps(side, offer, live);
            const cap = caps[resource];
            input.max = String(cap);
            const selected =
              transferFollowsMax[resource] && side === "request"
                ? cap
                : wholeAmount(Number(input.value));
            const amount = Math.min(
              selected,
              cap,
            );
            input.value = String(amount);
            (side === "send" ? give : ask)[resource] = amount;
          });
          const gives = give.gold > 0 || give.troops > 0;
          const asks = ask.gold > 0 || ask.troops > 0;
          if (asks) {
            transferRequestReadyAt[targetId] =
              Date.now() + TRANSFER_REQUEST_COOLDOWN_MS;
            // The wasm pushes state only when it changes, so re-render when the lock lifts.
            window.setTimeout(renderHud, TRANSFER_REQUEST_COOLDOWN_MS);
          }
          // A row left at zero turns a trade back into a plain Send or Request.
          if (offer.all_allies) {
            if (asks)
              send("offer_to_allies", {
                gold: ask.gold,
                troops: ask.troops,
                pay_gold: give.gold,
                pay_troops: give.troops,
              });
          } else if (gives && asks)
            send("offer_trade", {
              target_player_id: targetId,
              gold: ask.gold,
              troops: ask.troops,
              pay_gold: give.gold,
              pay_troops: give.troops,
            });
          else if (gives)
            send("send_resources", {
              target_player_id: targetId,
              gold: give.gold,
              troops: give.troops,
            });
          else if (asks)
            send("request_resources", {
              target_player_id: targetId,
              gold: ask.gold,
              troops: ask.troops,
            });
          if (gives || asks) renderHud();
        }
      } else if (
        cmd === "accept_alliance" ||
        cmd === "reject_alliance" ||
        cmd === "accept_resource_request" ||
        cmd === "reject_resource_request" ||
        cmd === "accept_help_call" ||
        cmd === "reject_help_call"
      ) {
        const requesterId = Number(btn.dataset.playerId);
        const cardEl = btn.closest<HTMLElement>("[data-request-key]");
        const key = cardEl ? cardEl.dataset.requestKey : undefined;
        const fromToast = Boolean(btn.closest(".sow-hud__request-toast"));
        if (requesterId > 0) send(cmd, { target_player_id: requesterId });
        if (key) {
          pendingToastExitModes.set(
            key,
            cmd.indexOf("accept_") === 0 ? "accept" : "dismiss",
          );
          if (dismissRequestToastByKey(requestToastDeck, key)) {
            requestToastStateVersion++;
          }
        }
        if (fromToast) {
          renderRequestToasts(latestInboxRequests, activeHudPanel === "inbox");
        } else if (
          activeHudPanel === "inbox" &&
          latestInboxRequests.filter(isValidInboxRequest).length <= 1
        ) {
          setHudPanel(null);
          renderHud();
        }
      } else if (cmd === "filter_inbox") {
        const nextFilter = btn.dataset.inboxFilter as
          | InboxCategoryFilter
          | undefined;
        if (
          nextFilter === "all" ||
          nextFilter === "alliance" ||
          nextFilter === "aid"
        ) {
          inboxFilter = nextFilter;
          renderInbox(latestInboxRequests);
        }
      } else if (
        cmd === "accept_all_inbox" ||
        cmd === "reject_all_inbox" ||
        cmd === "accept_all_alliances" ||
        cmd === "reject_all_alliances"
      ) {
        const isAcceptAll =
          cmd === "accept_all_inbox" || cmd === "accept_all_alliances";
        const bulkFilter: InboxCategoryFilter =
          cmd === "accept_all_alliances" || cmd === "reject_all_alliances"
            ? "alliance"
            : inboxFilter;
        const exitMode: RequestToastExitMode = isAcceptAll
          ? "accept"
          : "dismiss";
        let hasRemainingOutsideFilter = false;
        const seenBulkKeys = new Set<string>();
        latestInboxRequests.forEach(function (request) {
          if (!isValidInboxRequest(request)) return;
          const key = requestKey(request);
          if (seenBulkKeys.has(key)) return;
          seenBulkKeys.add(key);
          if (!matchesInboxFilter(request, bulkFilter)) {
            hasRemainingOutsideFilter = true;
            return;
          }
          const rendered = hudRefs && hudRefs.inboxRequests[key];
          if (
            isAcceptAll &&
            (!request.active || (rendered && rendered.accept.disabled))
          ) {
            return;
          }
          send(inboxRequestIntent(request, isAcceptAll), {
            target_player_id: request.requester_id,
          });
          pendingToastExitModes.set(key, exitMode);
          if (dismissRequestToastByKey(requestToastDeck, key)) {
            requestToastStateVersion++;
          }
        });
        if (!hasRemainingOutsideFilter && activeHudPanel === "inbox") {
          setHudPanel(null);
          renderHud();
        } else {
          renderRequestToasts(latestInboxRequests, activeHudPanel === "inbox");
        }
      } else if (cmd === "open_inbox_from_toast") {
        clearLeavingRequestToasts();
        if (dismissAllRequestToasts(requestToastDeck)) {
          requestToastStateVersion++;
        }
        setHudPanel("inbox");
        renderHud();
      } else if (cmd === "cancel_betrayal") {
        betrayalOpen = false;
        pendingCounterAttacks = Object.create(null);
        send("cancel_betrayal");
        renderHud();
      } else if (cmd === "confirm_betrayal") {
        betrayalOpen = false;
        send("confirm_betrayal");
        renderHud();
      } else if (
        cmd === "cancel_attack" ||
        cmd === "recall_fleet" ||
        cmd === "scuttle_fleet"
      ) {
        const isAttack = cmd === "cancel_attack";
        const id = Number(
          isAttack ? btn.dataset.attackId : btn.dataset.fleetId,
        );
        if (id > 0 && btn instanceof HTMLButtonElement)
          btn.disabled = send(
            cmd,
            isAttack ? { attack_id: id } : { fleet_id: id },
          );
      } else if (cmd === "counter_attack") {
        const counterTarget = Number(btn.dataset.playerId);
        const incomingTotal = Number(btn.dataset.incomingTroops);
        if (
          counterTarget > 0 &&
          incomingTotal > 0 &&
          pendingCounterAttacks[counterTarget] == null
        ) {
          pendingCounterAttacks[counterTarget] = incomingTotal;
          if (hudRefs && hudRefs.operationRows) {
            hudRefs.operationRows
              .querySelectorAll<HTMLButtonElement>(
                '[data-command="counter_attack"]',
              )
              .forEach(function (button) {
                if (Number(button.dataset.playerId) === counterTarget)
                  button.disabled = true;
              });
          }
          if (!send("counter_attack", { target_player_id: counterTarget })) {
            delete pendingCounterAttacks[counterTarget];
            if (hudRefs && hudRefs.operationRows) {
              hudRefs.operationRows
                .querySelectorAll<HTMLButtonElement>(
                  '[data-command="counter_attack"]',
                )
                .forEach(function (button) {
                  if (Number(button.dataset.playerId) === counterTarget)
                    button.disabled = false;
                });
            }
          }
        }
      } else if (cmd === "focus_world") {
        const focusX = Number(btn.dataset.focusX);
        const focusY = Number(btn.dataset.focusY);
        if (Number.isFinite(focusX) && Number.isFinite(focusY)) {
          const fleetId = Number(btn.dataset.fleetId);
          send("focus_world", {
            x: focusX,
            y: focusY,
            ...(btn.dataset.requireOwnedFleet === "true"
              ? { require_owned_fleet: true }
              : {}),
            ...(Number.isSafeInteger(fleetId) && fleetId > 0
              ? { fleet_id: fleetId }
              : {}),
          });
        }
      } else if (cmd === "prompt_surrender") {
        if (hudState?.hud?.is_spectating) {
          send("return_to_menu");
          return;
        }
        send("request_endgame_stats");
        surrenderModalOpen = true;
        renderHud();
      } else if (cmd === "close_surrender_modal") {
        send("clear_endgame_stats");
        surrenderModalOpen = false;
        renderHud();
      } else if (cmd === "confirm_surrender") {
        leaveMatch(hudRefs!.surrender);
      } else if (cmd === "zoom_in") {
        send("zoom_in");
      } else if (cmd === "zoom_out") {
        send("zoom_out");
      } else if (cmd === "center_camera") {
        send("center_camera");
      } else if (cmd === "focus_player") {
        const playerId = btn.dataset.playerId;
        if (!playerId) return;
        const pid = parseInt(playerId, 10);
        // Same point as the attack's row in the operations list; the attacker once it is over.
        const front = btn.closest("[data-attack-front]")
          ? hudState?.hud?.operations?.find(function (operation) {
              return (
                operation.direction === "incoming" &&
                String(operation.player_id) === playerId &&
                operation.focus_x != null
              );
            })
          : undefined;
        if (front) {
          send("focus_world", { x: front.focus_x, y: front.focus_y });
        } else if (!isNaN(pid)) {
          send("focus_player", { player_id: pid });
        }
      } else if (cmd === "locate_team") {
        const team = btn.dataset.team;
        if (team) send("locate_team", { team });
      } else if (cmd === "spawn_troops") {
        send("spawn_troops");
      } else if (cmd === "select_building") {
        const kind = btn.dataset.kind;
        if (kind) {
          send("select_building", { kind });
          document.getElementById("blade")?.focus({ preventScroll: true });
        }
      } else if (cmd === "select_nuke") {
        send("select_nuke", { kind: btn.dataset.kind || "AtomBomb" });
      } else if (cmd === "close_map_context_menu") {
        if (activeHudPanel === "building") setHudPanel(null);
        else send("close_map_context_menu");
      } else if (cmd === "select_next_city") {
        send("select_next_city", { reverse: false });
      } else if (cmd === "confirm_endgame_leave") {
        leaveMatch(hudRefs!.endgame);
      } else if (cmd === "continue_observing") {
        send("continue_observing");
      }
    }
    // Middle-click on in-game entity buttons opens the corresponding panel
    // (preventDefault stops the browser autoscroll). No new context menu.
    function handleHudAuxClick(event: MouseEvent): void {
      if (event.button !== 1) return;
      const target = event.target;
      if (!(target instanceof Element) || !hudRoot) return;
      const fleetBtn = target.closest("[data-fleet-order]");
      if (fleetBtn && hudRoot.contains(fleetBtn)) {
        event.preventDefault();
        if (activeHudPanel !== "fleet") setHudPanel("fleet");
        renderHud();
        return;
      }
      const buildingBtn = target.closest('[data-command="select_building"]');
      if (buildingBtn && hudRoot.contains(buildingBtn)) {
        event.preventDefault();
        // Existing building-panel opening route (selects an owned city and
        // opens its building sheet).
        send("select_next_city", { reverse: false });
        return;
      }
    }
    installSurfaceHoverPressAudio(hudRoot);
    hudRoot.addEventListener("click", handleHudClick);
    hudRoot.addEventListener("auxclick", handleHudAuxClick);
    hudDevLayer!.addEventListener("click", handleHudClick);
    bindRingInput();
    hudInitialized = true;
  }

  function handleHudStateUpdate(raw: string, parsed: HudStateEnvelope): void {
    if (typeof raw !== "string" || raw === lastHudRaw) return;
    lastHudRaw = raw;
    const previousHud =
      hudState && hudState.phase === "Playing" ? hudState.hud : null;
    hudState = parsed;
    if (hudState.phase === "Playing") {
      if (!previousHud) emoteTextKey = "";
      hudState.hud = hudState.hud || previousHud;
      if (hudState.hud && Array.isArray(hudState.hud.inbox)) {
        pendingFreshInbox = true;
      } else if (
        hudState.hud &&
        previousHud &&
        Array.isArray(previousHud.inbox) &&
        (Number(hudState.hud.inbox_count || 0) > 0 || activeHudPanel === "inbox")
      ) {
        hudState.hud.inbox = previousHud.inbox;
      }
      // Hover arrives on its own channel (SOW_hover_card_update), so keep the last one.
      if (hudState.hud && previousHud)
        hudState.hud.hovered = previousHud.hovered;
      // The tutorial pointer arrives on its own channel (SOW_tutorial_pointer_update), so keep the last one.
      if (
        hudState.hud &&
        hudState.hud.tutorial &&
        previousHud &&
        previousHud.tutorial
      )
        hudState.hud.tutorial.pointer = previousHud.tutorial.pointer;
      if (
        hudState.hud &&
        hudState.hud.dev_tools &&
        typeof hudState.hud.dev_tools.open === "boolean"
      ) {
        const nextDevOpen = hudState.hud.dev_tools.open;
        if (nextDevOpen && !devSidebarOpen && activeHudPanel !== null) {
          activeHudPanel = null;
        }
        devSidebarOpen = nextDevOpen;
      }
    }
    renderHud();
    // A building card hides the robot on compact screens. Dismiss it once
    // when the Automator lesson starts, leaving later panel choices alone.
    if (
      activeHudPanel === "building" &&
      hudState.hud?.tutorial?.facts?.guide_focus === "automator" &&
      previousHud?.tutorial?.facts?.guide_focus !== "automator"
    ) {
      setHudPanel(null);
    }
    if (typeof window.SOW_tutorial_state_update === "function") {
      window.SOW_tutorial_state_update(hudState);
    }
  }

  let lastParsedRaw = "";
  let lastParsedEnvelope: HudStateEnvelope | null = null;
  window.SOW_onStateUpdate = function (raw) {
    if (typeof raw !== "string") return;
    const prof = profilerActive();
    let parsed: HudStateEnvelope;
    if (raw === lastParsedRaw && lastParsedEnvelope !== null) {
      parsed = lastParsedEnvelope;
    } else {
      const tParse0 = prof ? performance.now() : 0;
      try {
        parsed = JSON.parse(raw) as HudStateEnvelope;
      } catch (error) {
        console.warn("[WEB STATE] invalid state:", error);
        return;
      }
      if (prof) recordJsMetric("state_json_parse", performance.now() - tParse0);
      lastParsedRaw = raw;
      lastParsedEnvelope = parsed;
    }
    if (typeof window.SOW_menu_state_update === "function") {
      const tMenu0 = prof ? performance.now() : 0;
      window.SOW_menu_state_update(raw, parsed);
      if (prof) recordJsMetric("state_menu_shell", performance.now() - tMenu0);
    }
    const tHud0 = prof ? performance.now() : 0;
    handleHudStateUpdate(raw, parsed);
    if (prof) recordJsMetric("state_hud_handle", performance.now() - tHud0);
  };

  window.SOW_diagnostics_update = function (fps, ping) {
    if (!hudState || hudState.phase !== "Playing" || !hudState.hud) return;
    const t0 = profilerActive() ? performance.now() : 0;
    hudState.hud.fps = fps;
    hudState.hud.ping = ping;
    const settings = hudState.settings || DEFAULT_HUD_SETTINGS;
    renderDiagnostics(fps, ping, settings.show_fps_ping === true);
    if (t0 > 0) recordJsMetric("diagnostics", performance.now() - t0);
  };

  window.SOW_hover_card_update = function (raw) {
    if (!hudState || hudState.phase !== "Playing" || !hudState.hud) return;
    const t0 = profilerActive() ? performance.now() : 0;
    const hovered = JSON.parse(raw);
    hudState.hud.hovered = hovered;
    renderHoverCard(hovered);
    if (typeof window.SOW_tutorial_state_update === "function") {
      window.SOW_tutorial_state_update(hudState);
    }
    if (t0 > 0) recordJsMetric("hover_card", performance.now() - t0);
  };

  window.SOW_leaderboard_update = function (raw) {
    if (!hudState || hudState.phase !== "Playing" || activeHudPanel !== "leaderboard") return;
    const t0 = profilerActive() ? performance.now() : 0;
    updateLeaderboard(JSON.parse(raw) as HudLeaderboard);
    if (t0 > 0) recordJsMetric("hud_leaderboard", performance.now() - t0);
  };

  // The placement controls, radial menu, and tracked tutorial movers follow the map every frame.
  window.SOW_world_anchor_update = function (raw) {
    if (!hudState || hudState.phase !== "Playing" || !hudState.hud || !hudRefs) return;
    const anchors = JSON.parse(raw) as {
      placement: Pick<HudBuildingPlacement, "anchor_x" | "anchor_y" | "arrows"> | null;
      ring: { x: number; y: number } | null;
      tutorial_movers?: {
        active_nuke?: unknown;
        warship?: unknown;
        active_boat?: unknown;
      } | null;
    };
    let notifyTutorialMover = false;
    const placement = hudState.hud.building_placement;
    if (anchors.placement && placement) {
      const prevLeft = hudRefs.placementPanel.style.left;
      const prevTop = hudRefs.placementPanel.style.top;
      const prevX = Number(placement.anchor_x);
      const prevY = Number(placement.anchor_y);
      Object.assign(placement, anchors.placement);
      if (!placement.pending) {
        positionPlacementOverlay(hudRefs.placementOverlay, placement);
        const nextX = Number(placement.anchor_x);
        const nextY = Number(placement.anchor_y);
        if (
          hudRefs.placementPanel.style.left !== prevLeft ||
          hudRefs.placementPanel.style.top !== prevTop ||
          !Number.isFinite(prevX) ||
          !Number.isFinite(prevY) ||
          Math.abs(nextX - prevX) > 0.5 ||
          Math.abs(nextY - prevY) > 0.5
        ) {
          notifyTutorialMover = true;
        }
      }
    }
    const mapMenu = hudState.hud.map_menu;
    if (anchors.ring && ring.session && mapMenu) {
      Object.assign(mapMenu, anchors.ring);
      positionRing(hudRefs.mapMenu, mapMenu);
    }
    if (anchors.tutorial_movers && hudState.hud.tutorial) {
      const movers = anchors.tutorial_movers;
      if (movers.active_nuke !== undefined) hudState.hud.tutorial.active_nuke = movers.active_nuke;
      if (movers.warship !== undefined) hudState.hud.tutorial.warship = movers.warship;
      if (movers.active_boat !== undefined) hudState.hud.tutorial.active_boat = movers.active_boat;
      notifyTutorialMover = true;
    }
    if (notifyTutorialMover && typeof window.SOW_tutorial_mover_update === "function") {
      window.SOW_tutorial_mover_update();
    }
  };

  window.SOW_tutorial_pointer_update = function (raw) {
    if (
      !hudState ||
      hudState.phase !== "Playing" ||
      !hudState.hud ||
      !hudState.hud.tutorial
    )
      return;
    hudState.hud.tutorial.pointer = JSON.parse(raw);
    if (typeof window.SOW_tutorial_state_update === "function") {
      window.SOW_tutorial_state_update(hudState);
    }
  };

  if (
    window.SOW_I18N_READY &&
    typeof window.SOW_I18N_READY.then === "function"
  ) {
    window.SOW_I18N_READY.then(function () {
      emoteTextKey = "";
      heroEmoteTextsKey = "";
      syncEmoteTexts(hudState && hudState.hud);
    });
  }
  document.addEventListener(
    "keydown",
    function (event) {
      if (!hudInitialized || hudRoot?.hidden || !hudRefs) return;
      if (
        betrayalOpen ||
        (activeHudPanel !== null && activeHudPanel !== "building")
      ) {
        return;
      }
      if (
        (hudRefs.surrender && !hudRefs.surrender.classList.contains("hidden")) ||
        (hudRefs.endgame && !hudRefs.endgame.classList.contains("hidden"))
      ) {
        return;
      }
      if (!hudRefs.transfer || hudRefs.transfer.classList.contains("hidden")) {
        if (hudState?.phase !== "Playing") {
          return;
        }
        if (
          event.target instanceof Element &&
          event.target.closest(
            "input, textarea, select, [contenteditable]:not([contenteditable='false']), [role='slider'], [role='dialog'], [role='alertdialog']",
          )
        ) {
          return;
        }
        if (event.code === "Space" && !event.ctrlKey && !event.metaKey && !event.altKey) {
          // Space is Home. It clicks the HUD button, so the tutorial counts it too.
          const home = Array.from(
            hudRoot?.querySelectorAll<HTMLElement>('[data-command="center_camera"]') ?? [],
          ).find((node) => node.getClientRects().length && !node.matches(":disabled"));
          if (home) {
            event.preventDefault();
            event.stopPropagation();
            if (!event.repeat) home.click();
          }
          return;
        }
        const hudAction = resolveBuildingHudHotkey(event);
        if (hudAction === "next_city" || hudAction === "prev_city") {
          event.preventDefault();
          event.stopPropagation();
          if (event.repeat) return;
          send("select_next_city", { reverse: hudAction === "prev_city" });
          return;
        }
        if (hudAction === "upgrade_next" || hudAction === "upgrade_max") {
          const plusOneSelector =
            "#sow-hud-map-menu:not(.hidden) .sow-hud__building-upgrade-btn:not(.is-max-offer)";
          const cityPlusOneSelector =
            '#sow-hud-map-menu:not(.hidden) .sow-hud__city-district-upgrade-btn[aria-keyshortcuts="+"]';
          // Max is the priority; when only one level is affordable the +1 button is the max.
          const selectors =
            hudAction === "upgrade_max"
              ? [
                  "#sow-hud-map-menu:not(.hidden) .sow-hud__building-upgrade-btn.is-max-offer",
                  plusOneSelector,
                ]
              : [plusOneSelector, cityPlusOneSelector];
          const upgradeBtn = selectors
            .flatMap(function (selector) {
              return Array.from(
                hudRoot?.querySelectorAll<HTMLButtonElement>(selector) ?? [],
              );
            })
            .find(function (btn) {
              return (
                !btn.hidden && !btn.disabled && btn.getClientRects().length
              );
            });
          if (upgradeBtn) {
            event.preventDefault();
            event.stopPropagation();
            if (event.repeat) return;
            upgradeBtn.click();
            return;
          }
        }
        const hotkey = /^(?:Digit|Numpad)([0-9])$/.exec(event.code)?.[1];
        if (
          !hotkey ||
          event.defaultPrevented ||
          event.isComposing ||
          event.ctrlKey ||
          event.metaKey ||
          event.altKey ||
          event.shiftKey
        ) {
          return;
        }
        const districtButton = hudRoot?.querySelector<HTMLButtonElement>(
          '.sow-hud__city-district-btn[aria-keyshortcuts="' + hotkey + '"]',
        );
        if (
          districtButton &&
          !districtButton.hidden &&
          !districtButton.disabled &&
          districtButton.getClientRects().length
        ) {
          event.preventDefault();
          event.stopPropagation();
          if (event.repeat) return;
          districtButton.click();
          return;
        }
        const activePlacement = hudState?.hud?.building_placement;
        const districtHotkeys = [
          "Farm",
          "Factory",
          "TradingPost",
          "Port",
          "Tower",
          "MilitaryCamp",
        ];
        const districtIndex = Number(hotkey) - 1;
        if (
          activePlacement &&
          !activePlacement.pending &&
          activePlacement.city_id != null &&
          districtIndex >= 0 &&
          districtIndex < districtHotkeys.length
        ) {
          event.preventDefault();
          event.stopPropagation();
          if (event.repeat) return;
          send("select_district", {
            kind: districtHotkeys[districtIndex],
            city_id: Number(activePlacement.city_id),
          });
          return;
        }
        const targetButton = hudRoot?.querySelector<HTMLButtonElement>(
          '.sow-hud__dock-actions button[aria-keyshortcuts="' + hotkey + '"]',
        );
        if (
          !targetButton ||
          targetButton.hidden ||
          targetButton.disabled ||
          !targetButton.getClientRects().length
        ) {
          return;
        }
        event.preventDefault();
        event.stopPropagation();
        if (event.repeat) return;
        targetButton.click();
        return;
      }
      const action = resolveTransferHotkey(event);
      if (!action) return;
      if (action === "close") {
        event.preventDefault();
        event.stopPropagation();
        send("close_transfer");
        return;
      }
      const live = hudState && hudState.hud;
      const offer = live && live.transfer;
      if (!live || !offer) return;
      event.preventDefault();
      event.stopPropagation();
      if (action === "set_max") {
        const target = resolveTransferMaxTarget(
          document.activeElement === hudRefs.transferTroops,
          document.activeElement === hudRefs.transferGold,
        );
        const resources: TransferResource[] =
          target === "both" ? ["troops", "gold"] : [target];
        resources.forEach(function (resource) {
          const input =
            resource === "troops"
              ? hudRefs!.transferTroops
              : hudRefs!.transferGold;
          input.value = String(transferPresetAmount(resource, "max", offer, live));
        });
        return;
      }
      const kind = transferKind(offer, live);
      const cta =
        kind === "send"
          ? hudRefs.transferSend
          : kind === "request"
            ? hudRefs.transferRequest
            : hudRefs.transferTrade;
      if (
        !cta.disabled &&
        (wholeAmount(Number(hudRefs.transferTroops.value)) > 0 ||
          wholeAmount(Number(hudRefs.transferGold.value)) > 0)
      ) {
        cta.click();
      }
    },
    true,
  );
  if (hudRoot)
    hudRoot.addEventListener("keydown", function (event) {
      if (handleHudDropdownKeydown(event)) return;
      if (
        (event.key === "Enter" || event.key === " ") &&
        event.target instanceof HTMLElement &&
        event.target.tagName !== "INPUT" &&
        event.target.tagName !== "TEXTAREA"
      ) {
        const roleButton = event.target.closest<HTMLElement>(
          '[role="button"][data-command]',
        );
        if (roleButton && roleButton.tagName !== "BUTTON") {
          event.preventDefault();
          roleButton.click();
          return;
        }
      }
      if (
        hudRefs &&
        hudRefs.betrayal &&
        !hudRefs.betrayal.classList.contains("hidden")
      ) {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          pendingCounterAttacks = Object.create(null);
          send("cancel_betrayal");
          return;
        }
        if (event.key === "Tab") {
          const buttons = Array.from(
            hudRefs.betrayal.querySelectorAll<HTMLButtonElement>(
              "button:not(:disabled)",
            ),
          );
          const index = buttons.findIndex(
            (button) => button === document.activeElement,
          );
          if (
            buttons.length &&
            (index < 0 ||
              (event.shiftKey && index === 0) ||
              (!event.shiftKey && index === buttons.length - 1))
          ) {
            event.preventDefault();
            (event.shiftKey ? buttons[buttons.length - 1] : buttons[0]).focus({
              preventScroll: true,
            });
          }
          return;
        }
      }
      if (
        event.key === "Escape" &&
        hudRefs &&
        hudRefs.placementOverlay &&
        !hudRefs.placementOverlay.classList.contains("hidden")
      ) {
        event.preventDefault();
        event.stopPropagation();
        send("clear_placement");
        return;
      }
      if (event.key === "Escape" && activeHudPanel === "leaderboard") {
        if (
          document.activeElement === hudRefs?.lbSearch &&
          hudRefs?.lbSearch.value
        ) {
          hudRefs.lbSearch.value = "";
          leaderboardFilterQuery = "";
          resetLeaderboardView();
          event.preventDefault();
          event.stopPropagation();
          return;
        }
        event.preventDefault();
        event.stopPropagation();
        setHudPanel(null);
        renderHud();
        return;
      }
      if (event.key === "Escape" && activeHudPanel === "inbox") {
        event.preventDefault();
        event.stopPropagation();
        setHudPanel(null);
        renderHud();
        return;
      }
      if (event.key === "Escape" && activeHudPanel === "building") {
        event.preventDefault();
        event.stopPropagation();
        setHudPanel(null);
        renderHud();
        return;
      }
      const target = event.target;
      const menu = hudRefs && hudRefs.mapMenu;
      if (
        !menu ||
        menu.classList.contains("hidden") ||
        !menu.contains(event.target as Node)
      )
        return;
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        const back = menu.querySelector<HTMLButtonElement>("[data-map-back]");
        if (back) back.click();
        else send("close_map_context_menu");
      } else if (
        ["ArrowDown", "ArrowUp", "ArrowLeft", "ArrowRight"].indexOf(
          event.key,
        ) >= 0
      ) {
        // Arrows walk the ring clockwise/counter-clockwise, skipping blocked slots.
        const choices = Array.from(
          menu.querySelectorAll<HTMLButtonElement>(
            ".sow-hud__ring-slot:not(:disabled)",
          ),
        );
        if (!choices.length) return;
        event.preventDefault();
        event.stopPropagation();
        const direction =
          event.key === "ArrowUp" || event.key === "ArrowLeft" ? -1 : 1;
        let index = choices.findIndex(
          (choice) => choice === document.activeElement,
        );
        if (index < 0) index = direction > 0 ? -1 : 0;
        choices[(index + direction + choices.length) % choices.length].focus({
          preventScroll: true,
        });
      } else if (
        (event.key === "Enter" || event.key === " ") &&
        target instanceof HTMLElement &&
        target.dataset.ringHold === "true"
      ) {
        event.preventDefault();
        if (!event.repeat) ringHoldStart(menu, Number(target.dataset.slot));
      }
    });
  if (hudRoot)
    hudRoot.addEventListener("keyup", function (event) {
      const menu = openRingMenu();
      const target = event.target;
      if (
        !menu ||
        (event.key !== "Enter" && event.key !== " ") ||
        !(target instanceof HTMLElement) ||
        target.dataset.ringHold !== "true"
      )
        return;
      event.preventDefault();
      ringActivate(menu, Number(target.dataset.slot));
    });
  if (hudRoot)
    hudRoot.addEventListener("focusin", function (event) {
      const menu = openRingMenu();
      const target = event.target;
      if (
        menu &&
        target instanceof HTMLElement &&
        menu.contains(target) &&
        target.dataset.slot != null
      )
        setRingHot(menu, Number(target.dataset.slot));
    });

  if (window.SOW_INITIAL_LOADER_READY === true)
    activateDeferredBuildingAtlases();
  else
    window.addEventListener(
      "sow:loader-ready",
      activateDeferredBuildingAtlases,
      { once: true },
    );

  window.addEventListener("sow:locale-change", function () {
    emoteTextKey = "";
    if (!hudState) return;
    const active = document.activeElement;
    const transferDraft =
      hudRefs &&
      hudRefs.transfer &&
      !hudRefs.transfer.classList.contains("hidden")
        ? {
            target: hudRefs.transfer.dataset.targetId,
            gold: hudRefs.transferGold!.value,
            troops: hudRefs.transferTroops!.value,
            flips: { troops: transferFlips.troops, gold: transferFlips.gold },
            focus: hudRefs.transfer.contains(active) ? active!.id : null,
            returnFocus: hudRefs.transferReturnFocus,
          }
        : null;
    const betrayalFocus =
      hudRefs && hudRefs.betrayal && hudRefs.betrayal.contains(active)
        ? active!.id
        : null;
    const betrayalReturnFocus = hudRefs && hudRefs.betrayalReturnFocus;
    const languageFocus =
      active instanceof HTMLElement &&
      Boolean(
        hudRefs?.settings?.contains(active) &&
        active.closest("[data-dropdown-key='hud-settings-language']"),
      );
    hudDropdownOpenKey = null;
    hudInitialized = false;
    hudRefs = null;
    activeCelebrations.clear();
    cancelLeaderboardWork();
    leaderboardRows = Object.create(null);
    leaderboardTeamRows = Object.create(null);
    cachedIntegerLocale = "";
    cachedIntegerFormatter = null;
    inboxDataVersion++;
    requestToastStateVersion++;
    requestToastRenderKey = "";
    lastRequestToastsVisible = null;
    lastRequestToastsStackCount = -1;
    clearLeavingRequestToasts();
    if (hudRoot) hudRoot.replaceChildren();
    if (hudDevLayer && hudDevLayer.parentNode) {
      const freshDevLayer = hudDevLayer.cloneNode(false) as HTMLElement;
      hudDevLayer.parentNode.replaceChild(freshDevLayer, hudDevLayer);
      hudDevLayer = freshDevLayer;
    }
    renderHud(true);
    if (activeHudPanel === "leaderboard") resetLeaderboardView();
    const refreshedRefs = hudRefs as HudRefs | null;
    if (
      transferDraft &&
      refreshedRefs &&
      refreshedRefs.transfer.dataset.targetId === transferDraft.target
    ) {
      transferFlips.troops = transferDraft.flips.troops;
      transferFlips.gold = transferDraft.flips.gold;
      renderHud();
      refreshedRefs.transferGold.value = transferDraft.gold;
      refreshedRefs.transferTroops.value = transferDraft.troops;
      refreshedRefs.transferReturnFocus = transferDraft.returnFocus;
      if (transferDraft.focus)
        restoreHudFocus(document.getElementById(transferDraft.focus));
    }
    if (betrayalFocus && refreshedRefs) {
      refreshedRefs.betrayalReturnFocus = betrayalReturnFocus;
      restoreHudFocus(document.getElementById(betrayalFocus));
    }
    if (languageFocus && refreshedRefs) {
      refreshedRefs.settings
        .querySelector<HTMLElement>(
          "[data-dropdown-key='hud-settings-language'] [data-role='dropdown-trigger']",
        )
        ?.focus({ preventScroll: true });
    }
  });

  window.addEventListener("resize", updateHudSafeArea);
  updateHudSafeArea();
  if (hudRoot) hudRoot.hidden = true;
  if (hudDevLayer) hudDevLayer.hidden = true;
  window.SOW_getDevSettingsExport = getDevSettingsExport;
  if (typeof window.SOW_MENU_STATE === "string")
    window.SOW_onStateUpdate(window.SOW_MENU_STATE);
})();
