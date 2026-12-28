import type { CampaignApi, CampaignViewApi } from "./campaign/types.ts";
import type { SowTooltipSpec } from "./sow-tooltip.ts";
import type { SowAudioPublicApi } from "./audio/types.ts";

type DropdownOption = { value: string | number; label: string; shortLabel?: string };
type DropdownConfig = {
    key: string;
    name?: string;
    value?: string | number;
    options?: DropdownOption[];
    className?: string;
    label?: string;
    setting?: string;
    icon?: string;
};

declare global {
    const SOW_t: (key: string, values?: Record<string, unknown>) => string;
    const SOW_renderDropdown: (config: DropdownConfig) => string;

    interface SowAuthState {
        linked?: boolean;
        pending?: boolean;
        linkedProviders?: string[];
        platform?: string;
        provider?: string;
        canSignOut?: boolean;
    }

    interface SowPlatformIdentity {
        provider?: string;
        displayName?: string;
        /** Platform username when the player has one (Jest), unlike displayName's fallback. */
        username?: string | null;
        externalId?: string;
        registered?: boolean;
        avatarUrl?: string | null;
        token?: string | null;
    }

    interface SowBuildingArt {
        atlas: string;
        cell_size: number;
        atlas_width: number;
        atlas_height: number;
        sprites: Record<string, Record<string, { x: number; y: number; width?: number }>>;
    }

    interface Window {
        [key: `SOW_${string}`]: unknown;
        [key: `SOW${string}`]: unknown;
        SOWCampaign: CampaignApi;
        SOWCampaignView: CampaignViewApi;
        /** Jest share-to-chat for the endgame card (sdk/jest_portals.ts); Jest build only. */
        SOW_jestShareResult?: (button: HTMLElement) => void;
        /** Jest login popup for guests (sdk/jest_portals.ts); Jest build only. */
        SOW_jestLogin?: (source?: string) => Promise<boolean>;
        /** Save-progress funnel hooks (main_menu.save-progress.ts). */
        SOW_saveProgressMoment?: (event: { name: string; props: { [key: string]: unknown } | null }) => void;
        SOW_saveProgressHoldsGuides?: () => boolean;
        /** Jest gem shop bridge (sdk/jest_portals.ts); absent outside the Jest build. */
        SOW_jestStore?: {
            available: () => boolean;
            loadRotation: () => Promise<{ rotation_period: number; free_leaders: string[] }>;
            loadCatalog: () => Promise<
                { product_id: string; gems: number; bonus_percent: number; asset_path: string; price_label: string }[]
            >;
            buy: (sku: string) => Promise<"granted" | "cancel" | "error">;
            recover: () => Promise<number>;
        };
        SOWTooltip?: {
            init: () => void;
            register: (
                id: string,
                resolver: SowTooltipSpec | string | ((anchor: HTMLElement) => SowTooltipSpec | string | null | undefined),
            ) => void;
            set: (el: Element | null | undefined, spec: SowTooltipSpec | string | null | undefined) => void;
            clear: (el: Element | null | undefined) => void;
            show: (trigger: HTMLElement, explicitSpec?: SowTooltipSpec | string) => void;
            hide: (immediate?: boolean) => void;
        };
        SOW_getAuthState?: () => SowAuthState;
        SOW_hudIcon: (name: string, cls?: string) => string;
        SOW_loadAvatarBitmap?: (path: string, size: number) => Promise<ImageBitmap>;
        SOW_loadTextAtlases: () => Promise<void>;
        SOW_TUTORIAL_FAST_BOOT?: boolean;
        SOW_TUTORIAL_INTRO_CONTINUED?: boolean;
        SOW_TUTORIAL_RENDERER_UPGRADE_READY?: boolean;
        SOW_INITIAL_LOADER_READY?: boolean;
        SOW_loadArabicFont: () => Promise<void>;
        SOW_ARABIC_FONT?: ArrayBuffer;
        SOW_TEXT_ATLASES?: { text: ImageBitmap; buildings: ImageBitmap; badges: ImageBitmap };
        SOW_leaderArtUrl: (slug: string, variant?: string) => string;
        SOW_prepareLeaderArt: (slug: string, priority?: string, menuBackdrop?: boolean) => Promise<boolean>;
        SOW_warmLeaderArt: (slugs: string[]) => void;
        SOW_showHeroLoader: (slug: string) => Promise<void>;
        SOW_releaseHeroLoader: () => void;
        SOW_menu_flow: { canGuide(): boolean };
        SOW_menu_guide: {
            readonly active: boolean;
            update(state: unknown, facts?: unknown): void;
            pause(): void;
        };
        SOW_PLATFORM_IDENTITY: SowPlatformIdentity | null;
        SOW_BUILDING_ART: SowBuildingArt;
        /** Engine numbers for the game wiki; the same table the website prints. */
        SOW_GAME_CODEX: import("./sow-buildings-view.ts").GameCodex;
        SOW_BLOCKED_IDS?: string[];
        SOW_onStateUpdate: (state: unknown) => void;
        // eslint-disable-next-line @typescript-eslint/no-explicit-any
        SOW_menu_state_update?: (raw: string, parsed: any) => void;
        SOW_diagnostics_update: (fps: number | null, ping: number | null) => void;
        SOW_hover_card_update: (raw: string) => void;
        SOW_tutorial_pointer_update: (raw: string) => void;
        SOW_tutorial_mover_update?: () => void;
        SOW_world_anchor_update: (raw: string) => void;
        SOW_leaderboard_update: (raw: string) => void;
        /** Static emote data, set once by the engine before the first match HUD. */
        SOW_EMOTE_CATALOG?: {
            emotes: {
                kind: string;
                expression: string;
                menu_key: string;
                bubble_key: string;
                notice_key: string;
                fallback: string;
            }[];
            hero_voices: Record<string, string>;
            hero_custom_ids: string[];
        };
        SOW_perf_report?: () => string;
        SOW_perf_capture?: (enabled: boolean) => void;
        SOW_perf_reset?: () => void;
        SOW_profiler?: {
            open: () => void;
            close: () => void;
            toggle: () => boolean;
            isActive: () => boolean;
            startRecording: () => void;
            stopRecording: () => void;
            reset: () => void;
            snapshot: () => Record<string, unknown>;
            copyReport: () => Promise<string>;
            downloadReport: () => void;
        };
        SOW_t: (key: string, values?: Record<string, unknown>) => string;
        SOW_assetUrl: (url: string) => string;
        SOW_menu_command: (message: string) => void;
        SOW_trackExperienceEvent: (payload: unknown) => void;
        SOW_isAndroidTwa: () => boolean;
        SOW_hasText: (key: string) => boolean;
        SOW_getLocale: () => string;
        SOW_getLocaleLabel: (locale: string) => string;
        SOW_getSupportedLocales: () => string[];
        SOW_setLocale: (locale: string) => Promise<unknown>;
        SOW_tutorial_exit_context: (episodeId: string) => unknown;
        SOW_pokiMeasure: (category: string, what?: string, action?: string) => void;
        SOW_portalCaptureExperienceEvent: (event: unknown) => void;
        SOW_portalBeforeMatch?: (proceed: () => void) => void;
        SOW_portalRewardedAvailable?: () => boolean;
        SOW_portalRewardedBreak?: () => Promise<boolean>;
        CrazyGames?: { SDK?: { game?: { happytime?: () => void } } };
        SOW_audio?: SowAudioPublicApi;
        SOW_sfxFlush?: (batch: Float32Array) => void;
        SOW_analyticsTrack: (name: string, props?: unknown) => void;
        SOW_LOCALE: string;
        SOW_LOCALE_DEFAULT: string;
        SOW_SITE_LOCALE?: string;
        SOW_LOCALE_CATALOG_VERSION: number;
        SOW_LOCALE_CODES: string[];
        SOW_LOCALE_BASE: string;
        SOW_LOCALE_BEFORE_PAINT: boolean;
        SOW_LOCALE_VERSION: string;
        SOW_ASSET_TS: Record<string, string>;
        SOW_BUILD_TS: string;
        SOW_BUILD_VERSION: string;
        SOW_ASSETS_URL: string;
        /** CrazyGames only: avatars and ability icons packed into sheets; cells are [sheet, x, y, side]. Elsewhere sprites are loose files. */
        SOW_SPRITE_ATLAS?: {
            sheets: { path: string; width: number; height: number }[];
            cells: Record<string, [number, number, number, number]>;
        };
        SOW_BOOT_UI_BASE: string;
        SOW_PORTAL: string;
        SOW_portalForgetProgress?: () => Promise<void>;
        SOW_SOURCE_URL: string;
        SOW_MENU_STATE: unknown;
        SOW_I18N_READY: Promise<unknown>;
    }

    interface HTMLElement {
        _shell?: HTMLElement | null;
        _shellWasInert?: boolean;
        _restoreFocus?: HTMLElement | null;
    }

    interface Event {
        detail: unknown;
    }
}

export {};
