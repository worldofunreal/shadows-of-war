// Jest-only menu surface. It overrides the shared shell's account and store
// views so the Jest artifact stays external-link safe. Registration goes
// through the Jest platform popup (window.SOW_jestLogin); there is no
// first-party auth UI here. The shop sells gem packs through Jest checkout
// (window.SOW_jestStore in sdk/jest_portals.ts); heroes and skins are then
// unlocked with gems or crowns as everywhere else.

import { renderHudIcon } from "./sow-icons.ts";
import { MenuSfx } from "./audio/index.ts";
import { renderStorePage, type StoreTab } from "./main_menu.shop.ts";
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
    renderWikiSettingRow,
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
    completeExternalPurchase,
    currentExternalPurchaseAttempt,
    isAndroidTwa,
    renderAuthModal,
    requestAuthOtp,
    resetAuthFlow,
    resumeExternalPurchaseDelivery,
    verifyAuthOtp,
} from "./main_menu.portal-stubs.ts";

export {
    canDismissPurchaseModal,
    dismissPurchaseModal,
    openLeaderPurchase,
    openOfferPurchase,
    openSkinPurchase,
    renderLeaderPurchase,
    renderPurchaseModal,
    renderSkinPickerModal,
    renderSkinPreviewModal,
    renderSkinsButton,
    resolvePurchaseModal,
    STORE_TAB_ORDER,
} from "./main_menu.shop.ts";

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
    outcome: "granted" | "cancel" | "error" | null;
    recovered: boolean;
} = { packs: [], loading: false, loaded: false, retryAt: 0, buying: "", outcome: null, recovered: false };

let receiptTimer: number | undefined;

function refreshShop() {
    menuUi.lastRenderKey = "";
    render();
}

// The shell calls this often; it fetches once per session and retries on failure.
// Registered Jest players keep their Jest username in game. The server
// validates the name; a rejected one is not retried this session.
let jestNameSynced = "";
function syncJestDisplayName() {
    const identity = window.SOW_PLATFORM_IDENTITY;
    const name = identity && identity.registered ? String(identity.username || "").trim() : "";
    const state = menuUi.state;
    if (!name || name === jestNameSynced || !state || !state.profile_ready || !state.player_name) return;
    jestNameSynced = name;
    if (name !== state.player_name) send("save_display_name", { name: name });
}

const jestRotation = { period: -1, loading: false, retryAt: 0 };
// The server owns the weekly free heroes: fetched on start and again when the week turns.
function syncFreeRotation() {
    const store = window.SOW_jestStore;
    const expected = Number(menuUi.state?.store?.rotation_period) || 0;
    if (!store || !menuUi.state || jestRotation.loading || jestRotation.period >= expected ||
        Date.now() < jestRotation.retryAt) return;
    jestRotation.loading = true;
    store
        .loadRotation()
        .then(function (rotation) {
            if (rotation.rotation_period < expected || rotation.free_leaders.length !== 8)
                throw new Error("stale or invalid hero rotation");
            send("sync_free_rotation", rotation);
            jestRotation.period = rotation.rotation_period;
        })
        .catch(function (error) {
            jestRotation.retryAt = Date.now() + 5000;
            console.warn("[jest shop] hero rotation unavailable", error);
        })
        .finally(function () {
            jestRotation.loading = false;
        });
}

export function loadStoreCatalog() {
    syncJestDisplayName();
    syncFreeRotation();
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
            jestShop.retryAt = 0;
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

function renderGemPacks(packs: JestGemPack[]) {
    const numbers = new Intl.NumberFormat(window.SOW_LOCALE);
    const cards = packs.map((pack, index) => {
        const amount = numbers.format(pack.gems);
        const price = pack.price_label || SOW_t("store.buy");
        const bonus = pack.bonus_percent > 0 ? SOW_t("store.bonus_percent", { amount: pack.bonus_percent }) : "";
        const pending = jestShop.buying === pack.product_id;
        const label = [
            pending ? SOW_t("store.loading_checkout") : SOW_t("store.buy"),
            SOW_t("store.gems_count", { amount }),
            bonus,
            pack.price_label,
        ].filter(Boolean).join(", ");
        return `<article class="sow-vault__pack" style="--tier:${index}">
            <div class="sow-vault__display" aria-hidden="true">
                <span class="sow-vault__halo"></span>
                <img src="${esc(asset(pack.asset_path))}" width="128" height="128" alt="">
                <span class="sow-vault__spark"></span>
            </div>
            <div class="sow-vault__details">
                <strong><img src="${esc(currencyAsset("gem"))}" alt="" width="28" height="28"><bdi>${esc(amount)}</bdi></strong>
                ${bonus ? `<span class="sow-vault__bonus" title="${esc(bonus)}"><bdi dir="ltr">+${esc(pack.bonus_percent)}%</bdi></span>` : ""}
            </div>
            <button class="sow-store__buy sow-store__buy--primary" type="button"
                data-jest-command="jest_buy_gems" data-product-id="${esc(pack.product_id)}"
                aria-label="${esc(label)}" aria-busy="${pending}"${jestShop.buying ? " disabled" : ""}>
                <bdi>${esc(price)}</bdi>
            </button>
        </article>`;
    });
    return `<div class="sow-vault__packs" style="--packs:${cards.length}">${cards.join("")}</div>`;
}

function renderCatalogStatus() {
    const waiting = jestShop.loading || (!jestShop.loaded && !jestShop.retryAt && window.SOW_jestStore?.available());
    if (waiting) return `<div class="sow-vault__message" role="status" aria-busy="true">${esc(SOW_t("menu.loading"))}</div>`;
    return `<div class="sow-vault__message" role="status">
        ${esc(SOW_t("store.offers_unavailable"))}
        <button type="button" class="sow-menu__secondary" data-jest-command="jest_reload_packs">${esc(SOW_t("menu.retry_connection"))}</button>
    </div>`;
}

// Small silhouettes stay distinct when the side dock leaves room only for the active label.
const tabIcons: Record<StoreTab, string> = {
    gems: "M3 9 7 4h10l4 5-9 11z M3 9h18 M12 20 8 9l4-5 4 5z",
    leaders: "M4 13V9a8 8 0 0 1 16 0v4l-2 8-4-3v-5l4-2 M6 11l4 2v5l-4 3z M12 2v6",
    skins: "M12 2 21 6v6q-1 6-9 10-8-4-9-10V6z M12 2v20 M3 6l9 7 9-7",
};

function renderShopIcon(tab: StoreTab) {
    return `<svg class="sow-vault__icon" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round"><path d="${tabIcons[tab]}"/></svg>`;
}

function renderGems() {
    const { packs, outcome } = jestShop;
    const receipt = outcome === "granted" ? SOW_t("menu.purchase_received")
        : outcome === "error" ? SOW_t("menu.purchase_failed") : "";
    return `<div class="sow-vault">
        <div role="status" class="sow-vault__receipt${outcome === "error" ? " is-error" : ""}">${esc(receipt)}</div>
        ${packs.length ? renderGemPacks(packs) : renderCatalogStatus()}
    </div>`;
}

export function renderStore() {
    return `<main class="sow-menu__main sow-menu__main--store sow-jest-shop" data-screen-panel="store">
        <section class="sow-menu__store-slot" data-store-slot aria-label="${esc(SOW_t("store.shop"))}">
            ${renderFeedback()}
            ${renderStorePage({ body: renderGems, icon: renderShopIcon })}
        </section>
    </main>`;
}

document.addEventListener("click", async function (event) {
    if (!(event.target instanceof Element)) return;
    const target = event.target.closest<HTMLButtonElement>("[data-jest-command='jest_buy_gems'], [data-jest-command='jest_reload_packs']");
    if (!target || target.disabled || jestShop.buying) return;
    event.preventDefault();
    if (target.dataset.jestCommand === "jest_reload_packs") {
        jestShop.loaded = false;
        jestShop.retryAt = 0;
        loadStoreCatalog();
        refreshShop();
        return;
    }
    const store = window.SOW_jestStore;
    const sku = target.dataset.productId;
    if (!store || !sku) return;
    window.clearTimeout(receiptTimer);
    jestShop.buying = sku;
    jestShop.outcome = null;
    refreshShop();
    try {
        jestShop.outcome = await store.buy(sku);
    } catch {
        jestShop.outcome = "error";
    }
    jestShop.buying = "";
    if (jestShop.outcome === "granted") {
        MenuSfx.purchaseConfirm();
        send("refresh_profile");
    } else if (jestShop.outcome === "error") {
        MenuSfx.purchaseDenied();
    }
    if (jestShop.outcome !== "cancel") {
        receiptTimer = window.setTimeout(() => {
            jestShop.outcome = null;
            if (menuUi.storeOpen) refreshShop();
        }, 4000);
    }
    if (menuUi.storeOpen) refreshShop();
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
            : "<button class='sow-menu__secondary sow-menu__settings-signin' type='button' data-jest-command='jest_login'>" +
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
        "'>" + renderHudIcon("close", "sow-close-icon") + "</button></div>" +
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
        renderWikiSettingRow() +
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
        "</div><button class='sow-menu__secondary' type='button' data-jest-share-result>" +
        esc(SOW_t("hud.share")) +
        "</button></section>" +
        renderSettingsPrivacySection("") +
        "</div>" +
        "</div>" +
        "</section>" +
        "</div>"
    );
}

/** Portal builds carry no community links. */
export function renderCommunityLinks(_className: string) {
    return "";
}

export function renderMenuAttribution() {
    return "<span class='sow-menu__attribution'>© OpenFront and Contributors</span>";
}

document.addEventListener("click", function (event) {
    const target =
        event.target instanceof Element ? event.target.closest("[data-jest-command='jest_login']") : null;
    if (!target) return;
    event.preventDefault();
    if (typeof window.SOW_jestLogin === "function") {
        window.SOW_jestLogin();
    }
});

window.addEventListener("sow:platform-identity-changed", function () {
    syncJestDisplayName();
    const accountDeck = document.querySelector(".sow-menu__settings-account-deck");
    if (accountDeck) accountDeck.innerHTML = renderAccountControl();
});

export function surfaceSettingsRenderKey(deleteBusy: boolean, deleteError: string): string {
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
        Boolean(menuUi.deleteArmed),
        deleteBusy,
        deleteError,
        typeof window.SOW_getLocale === "function" ? window.SOW_getLocale() : "",
    ]);
}
