// Jest-only menu surface. It overrides the shared shell's account and store
// views so the Jest artifact stays external-link safe. Registration goes
// through the Jest platform popup (window.SOW_jestLogin); there is no
// first-party auth UI here. The shop sells gem packs through Jest checkout
// (window.SOW_jestStore in sdk/jest_portals.ts); heroes and skins are then
// unlocked with gems or crowns as everywhere else.

import { MenuSfx } from "./audio/index.ts";
import {
    MAIN_NAV_ITEMS,
    asset,
    currencyAsset,
    esc,
    localizedText,
    menuIcon,
    menuUi,
    renderLobbyBrowserButton,
    renderQuickMatchButton,
    renderMainNavMarkup,
    send,
} from "./main_menu.core.ts";
import { renderPublicPanel } from "./main_menu.lobbies.ts";
import { renderDirectiveCard } from "./main_menu.missions.ts";
import { render, renderSettingsPrivacySection } from "./main_menu.shell.ts";
import {
    renderAdvisorTipsSettingRow,
    renderMatchClockSettingRow,
    renderAutoPlaceDistrictsSettingRow,
    renderHapticsSettingRow,
    renderLocaleSettingRow,
    renderMusicSpectrum,
    renderSfxVolumeSettingRow,
} from "./main_menu.settings.ts";

export {
    abandonExternalPurchaseAttempt,
    beginStorePurchase,
    beginStoreRestore,
    canDismissPurchaseModal,
    completeExternalPurchase,
    currentExternalPurchaseAttempt,
    dismissPurchaseModal,
    isAndroidTwa,
    openLeaderPurchase,
    openOfferPurchase,
    openSkinPurchase,
    renderAuthModal,
    renderLeaderPurchase,
    renderPurchaseModal,
    renderSkinPickerModal,
    renderSkinsButton,
    requestAuthOtp,
    resetAuthFlow,
    resolvePurchaseModal,
    resumeExternalPurchaseDelivery,
    verifyAuthOtp,
} from "./main_menu.portal-stubs.ts";

export function renderFeedback() {
    const error =
        menuUi.state && menuUi.state.error
            ? "<div class='sow-menu__status sow-menu__status--error'>" +
              esc(localizedText(menuUi.state.error)) +
              "</div>"
            : "";
    const noticeKey =
        menuUi.state && menuUi.state.notice
            ? {
                  host_left: "menu.host_left",
                  kicked: "menu.removed_from_lobby",
                  banned: "menu.banned_from_lobby",
              }[menuUi.state.notice] || "menu.join_failed"
            : "";
    const notice = noticeKey
        ? "<div class='sow-menu__status sow-menu__status--notice'>" + esc(SOW_t(noticeKey)) + "</div>"
        : "";
    return error + notice;
}

export function renderCommandPanel() {
    return (
        "" +
        "<section class='sow-menu__command sow-home__panel'>" +
        "<div class='sow-menu__home-public'>" +
        renderPublicPanel("home") +
        "</div>" +
        "<div class='sow-home__directive'>" +
        renderDirectiveCard() +
        "</div>" +
        "<div class='sow-menu__home-actions'>" +
        "<div class='sow-home__secondary-modes'>" +
        "<button class='sow-menu__secondary sow-home__mode-btn sow-home__campaign-btn' type='button' data-command='start_campaign_episode' data-episode-id='deploy_ffa'>" +
        "<span class='sow-home__mode-icon' aria-hidden='true'>" +
        menuIcon("attack") +
        "</span>" +
        "<span class='sow-home__mode-label'>" +
        esc(SOW_t("lobbies.tutorial") || "Tutorial") +
        "</span>" +
        "</button>" +
        renderLobbyBrowserButton() +
        "</div>" +
        renderFeedback() +
        "</div>" +
        "</section>" +
        "<div class='sow-home__ranked-dock'>" +
        renderQuickMatchButton() +
        "</div>"
    );
}

export function renderMainNav(active: string | null | undefined) {
    return renderMainNavMarkup(active, MAIN_NAV_ITEMS);
}

type JestGemPack = {
    product_id: string;
    gems: number;
    bonus_percent: number;
    asset_path: string;
    price_label: string;
};

const jestShop: {
    packs: JestGemPack[];
    loading: boolean;
    loaded: boolean;
    retryAt: number;
    buying: string;
    error: boolean;
    recovered: boolean;
} = { packs: [], loading: false, loaded: false, retryAt: 0, buying: "", error: false, recovered: false };

function refreshShop() {
    menuUi.lastRenderKey = "";
    render();
}

// The shell calls this often; it fetches once per session and retries on failure.
export function loadStoreCatalog() {
    const store = window.SOW_jestStore;
    if (!store || !store.available()) return;
    if (!jestShop.recovered && menuUi.state && menuUi.state.account_id) {
        jestShop.recovered = true;
        store.recover().then(function (delivered) {
            if (delivered > 0) send("refresh_profile");
        });
    }
    if (jestShop.loaded || jestShop.loading || Date.now() < jestShop.retryAt) return;
    jestShop.loading = true;
    store
        .loadCatalog()
        .then(function (packs) {
            jestShop.packs = packs;
            jestShop.loaded = true;
        })
        .catch(function (error) {
            jestShop.retryAt = Date.now() + 5000;
            console.warn("[jest shop] catalog unavailable", error);
        })
        .finally(function () {
            jestShop.loading = false;
            if (menuUi.storeOpen) refreshShop();
        });
}

function renderGemPack(pack: JestGemPack) {
    const busy = jestShop.buying !== "";
    return (
        "<article class='sow-store__gem-pack'>" +
        "<img class='sow-store__gem-pack-art' src='" +
        esc(asset(pack.asset_path)) +
        "' alt='' aria-hidden='true'>" +
        "<strong class='sow-store__gem-pack-amount'><img class='sow-store__currency-icon' src='" +
        esc(currencyAsset("gem")) +
        "' alt='' aria-hidden='true'> " +
        esc(SOW_t("store.gems_count", { amount: pack.gems })) +
        "</strong>" +
        (pack.bonus_percent > 0
            ? "<span class='sow-store__gem-pack-bonus'>+" + esc(pack.bonus_percent) + "%</span>"
            : "") +
        "<button class='sow-store__buy sow-store__buy--primary' type='button' data-command='jest_buy_gems' data-product-id='" +
        esc(pack.product_id) +
        "'" +
        (busy ? " disabled" : "") +
        ">" +
        esc(pack.price_label || SOW_t("store.buy")) +
        "</button></article>"
    );
}

export function renderStore() {
    const packs = jestShop.packs;
    const status = jestShop.error
        ? "<div class='sow-menu__status sow-menu__status--error'>" + esc(SOW_t("store.store_unavailable")) + "</div>"
        : "";
    const body = packs.length
        ? "<div class='sow-store__gem-packs'>" + packs.map(renderGemPack).join("") + "</div>"
        : jestShop.loaded
          ? "<p class='sow-store__empty'>" + esc(SOW_t("store.store_unavailable")) + "</p>"
          : "";
    return (
        "<main class='sow-menu__main sow-menu__main--store' data-screen-panel='store'><section class='sow-menu__store-slot' data-store-slot aria-label='" +
        esc(SOW_t("store.shop")) +
        "'>" +
        renderFeedback() +
        status +
        "<section class='sow-store__section'><h2>" +
        esc(SOW_t("store.gems")) +
        "</h2>" +
        body +
        "</section></section></main>"
    );
}

document.addEventListener("click", function (event) {
    const target =
        event.target instanceof Element ? event.target.closest("[data-command='jest_buy_gems']") : null;
    const store = window.SOW_jestStore;
    if (!target || !store || jestShop.buying) return;
    event.preventDefault();
    const sku = target.getAttribute("data-product-id") || "";
    jestShop.buying = sku;
    jestShop.error = false;
    refreshShop();
    store.buy(sku).then(function (outcome) {
        jestShop.buying = "";
        if (outcome === "granted") {
            MenuSfx.purchaseConfirm();
            send("refresh_profile");
        } else if (outcome === "error") {
            jestShop.error = true;
            MenuSfx.purchaseDenied();
        }
        refreshShop();
    });
});

function renderAccountControl() {
    const identity = window.SOW_PLATFORM_IDENTITY;
    const registered = identity?.provider === "jest" && identity.registered === true;
    const accountName = registered ? identity?.displayName || "Player" : SOW_t("menu.anonymous");
    return (
        "<div class='sow-menu__settings-account " +
        (registered ? "is-registered" : "is-guest") +
        "'><span class='sow-menu__account-dot' aria-hidden='true'></span><strong class='sow-menu__account-value'>" +
        esc(accountName) +
        "</strong></div>" +
        (registered
            ? ""
            : "<button class='sow-menu__secondary sow-menu__settings-signin' type='button' data-command='jest_login'>" +
              esc(SOW_t("menu.sign_in")) +
              "</button>")
    );
}

export function renderSettings() {
    const settings = menuUi.state!.settings || {};
    const vol = settings.music_volume == null ? 0.4 : settings.music_volume;
    const volPct = Math.round(vol * 100);
    const gearSvg =
        menuIcon("options", "sow-menu__settings-head-icon");
    const slidersSvg =
        "<svg class='sow-menu__settings-sec-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><line x1='4' y1='21' x2='4' y2='14'/><line x1='4' y1='10' x2='4' y2='3'/><line x1='12' y1='21' x2='12' y2='12'/><line x1='12' y1='8' x2='12' y2='3'/><line x1='20' y1='21' x2='20' y2='16'/><line x1='20' y1='12' x2='20' y2='3'/><line x1='2' y1='14' x2='6' y2='14'/><line x1='10' y1='8' x2='14' y2='8'/><line x1='18' y1='16' x2='22' y2='16'/></svg>";
    const userSvg =
        "<svg class='sow-menu__settings-sec-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2'/><circle cx='12' cy='7' r='4'/></svg>";
    const musicSvg =
        "<svg class='sow-menu__settings-row-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><polygon points='11 5 6 9 2 9 2 15 6 15 11 19 11 5'/><path d='M15.54 8.46a5 5 0 0 1 0 7.07'/><path d='M19.07 4.93a10 10 0 0 1 0 14.14'/></svg>";
    return (
        "" +
        "<div class='sow-menu__overlay' data-menu-overlay='settings'>" +
        "<section class='sow-menu__modal sow-menu__settings-modal'>" +
        "<div class='sow-menu__modal-head'><div class='sow-menu__settings-title-group'><span class='sow-menu__settings-head-badge' aria-hidden='true'>" +
        gearSvg +
        "</span><h2>" +
        esc(SOW_t("menu.settings")) +
        "</h2></div><button class='sow-menu__icon-button sow-menu__settings-close' type='button' data-command='toggle_settings' aria-label='" +
        esc(SOW_t("menu.close")) +
        "'>×</button></div>" +
        "<div class='sow-menu__settings-body'>" +
        "<div class='sow-menu__settings-col sow-menu__settings-col--primary'>" +
        "<section class='sow-menu__settings-section sow-menu__settings-section--preferences'><h3>" +
        slidersSvg +
        "<span>" +
        esc(SOW_t("menu.settings_preferences")) +
        "</span></h3><div class='sow-menu__settings-controls'>" +
        "<label class='sow-hud__setting-row sow-hud__setting-row--slider'><div class='sow-menu__slider-label'><span class='sow-menu__settings-row-label'>" +
        musicSvg +
        "<span>" +
        esc(SOW_t("menu.music_volume")) +
        "</span></span><b data-val-for='music_vol'>" +
        volPct +
        "%</b></div>" +
        renderMusicSpectrum() +
        "<input type='range' name='music_volume' min='0' max='1' step='0.01' value='" +
        esc(vol) +
        "' style='--sow-slider-fill: " +
        volPct +
        "%; --sow-music-fill: " +
        volPct +
        "%;' data-setting='music_volume'></label>" +
        renderSfxVolumeSettingRow() +
        renderHapticsSettingRow() +
        renderLocaleSettingRow() +
        renderAdvisorTipsSettingRow() +
        renderMatchClockSettingRow() +
        renderAutoPlaceDistrictsSettingRow(settings.auto_place_districts !== false) +
        "</div></section>" +
        "</div>" +
        "<div class='sow-menu__settings-col sow-menu__settings-col--secondary'>" +
        "<section class='sow-menu__settings-section sow-menu__settings-section--account'><h3>" +
        userSvg +
        "<span>" +
        esc(SOW_t("menu.account")) +
        "</span></h3><div class='sow-menu__settings-account-deck'>" +
        renderAccountControl() +
        "</div></section>" +
        renderSettingsPrivacySection("") +
        "</div>" +
        "</div>" +
        "</section>" +
        "</div>"
    );
}

export function renderMenuAttribution() {
    return "<span class='sow-menu__attribution'>© OpenFront and Contributors</span>";
}

document.addEventListener("click", function (event) {
    const target =
        event.target instanceof Element ? event.target.closest("[data-command='jest_login']") : null;
    if (!target) return;
    event.preventDefault();
    if (typeof window.SOW_jestLogin === "function") {
        window.SOW_jestLogin();
    }
});

window.addEventListener("sow:platform-identity-changed", function () {
    const accountDeck = document.querySelector(".sow-menu__settings-account-deck");
    if (accountDeck) accountDeck.innerHTML = renderAccountControl();
});

export function surfaceSettingsRenderKey(_deleteBusy: boolean, _deleteError: string): string {
    const s = menuUi.state?.settings;
    return JSON.stringify([
        s?.music_volume == null ? 0.4 : s?.music_volume,
        s?.sfx_volume == null ? 0.6 : s?.sfx_volume,
        Boolean(s?.free_zoom_out),
        s?.graphics_quality || (s?.terrain_relief === false ? "low" : "medium"),
        Boolean(s?.graphics_textures_pending),
        s?.terrain_relief !== false,
        s?.auto_place_districts !== false,
        Boolean(s?.show_fps_ping),
        Boolean(s?.show_match_clock),
        s?.haptics !== false,
        Boolean(s?.show_dev_tools),
        Boolean(s?.show_dev_tools_available),
        Boolean(menuUi.state?.menu_tips_disabled),
        typeof window.SOW_getLocale === "function" ? window.SOW_getLocale() : "",
    ]);
}
