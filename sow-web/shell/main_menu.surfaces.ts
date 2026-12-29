// Default render surfaces. Portal builds (Poki, Jest) replace this module with
// main_menu.poki.ts or main_menu.jest.ts, which export the same names.

import { renderHudIcon } from "./sow-icons.ts";
import {
    MAIN_NAV_ITEMS,
    asset,
    esc,
    localizedText,
    menuIcon,
    menuUi,
    portalOffersSignIn,
    renderLobbyBrowserButton,
    renderQuickMatchButton,
    renderMainNavMarkup,
} from "./main_menu.core.ts";
import { renderPublicPanel } from "./main_menu.lobbies.ts";
import { render, renderSettingsPrivacySection } from "./main_menu.shell.ts";
import {
    renderAdvisorTipsSettingRow,
    renderWikiSettingRow,
    renderHapticsSettingRow,
    renderMatchClockSettingRow,
    renderAutoPlaceDistrictsSettingRow,
    renderGraphicsQualitySettingRow,
    renderLocaleSettingRow,
    renderSkinSettingRow,
    resolveGraphicsQuality,
    renderMusicSpectrum,
    renderSfxVolumeSettingRow,
} from "./main_menu.settings.ts";
import { isAndroidTwa } from "./main_menu.store.ts";
import { renderDirectiveCard } from "./main_menu.missions.ts";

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

export function renderFeedback() {
    const error = menuUi.state!.error
        ? "<div class='sow-menu__status sow-menu__status--error'>" +
          esc(localizedText(menuUi.state!.error)) +
          "</div>"
        : "";
    const notice = menuUi.state!.notice
        ? "<div class='sow-menu__status sow-menu__status--notice'>" +
          esc(
              SOW_t(
                  {
                      host_left: "menu.host_left",
                      kicked: "menu.removed_from_lobby",
                      banned: "menu.banned_from_lobby",
                  }[menuUi.state!.notice] || "menu.join_failed",
              ),
          ) +
          "</div>"
        : "";
    return error + notice;
}

// Public site pages. Portal embeds name production; web builds, PTR included, use the host they run on.
function publicSiteUrl(path: string) {
    const portal = window.SOW_PORTAL;
    const production = portal === "crazygames" || portal === "poki" || portal === "jest";
    return (production ? "https://shadowsofwar.io" : window.location.origin) + path;
}

function renderSiteLink(path: string, key: string, className?: string) {
    const crazyGames = window.SOW_PORTAL === "crazygames";
    const href = crazyGames ? "https://shadowsofwar.io" + path : path;
    const classAttr = className ? " class='" + esc(className) + "'" : "";
    const targetAttr = crazyGames ? " target='_blank' rel='noopener noreferrer'" : "";
    return "<a" + classAttr + " href='" + esc(href) + "'" + targetAttr + ">" + esc(SOW_t(key)) + "</a>";
}

export function renderMenuAttribution() {
    return "<span class='sow-menu__attribution'>© OpenFront and Contributors</span>";
}

function renderSettingsLink(
    url: string | null | undefined,
    key: string,
    className?: string,
    socialIcon?: "discord" | "telegram" | "github",
) {
    if (!url) return "";
    const content =
        (socialIcon
            ? "<img class='sow-menu__settings-social-icon' src='" +
              esc(asset("site/media/" + socialIcon + ".svg")) +
              "' alt='' aria-hidden='true'>"
            : "") + esc(SOW_t(key));
    if (isAndroidTwa()) {
        return (
            "<button class='sow-menu__settings-link" +
            (className ? " " + esc(className) : "") +
            "' type='button' data-command='open_android_external_link' data-url='" +
            esc(url) +
            "'>" +
            content +
            "</button>"
        );
    }
    return (
        "<a class='sow-menu__settings-link" +
        (className ? " " + esc(className) : "") +
        "' href='" +
        esc(url) +
        "' target='_blank' rel='noopener noreferrer'>" +
        content +
        "</a>"
    );
}

export function renderCommunityLinks(className: string) {
    return (
        renderSettingsLink("https://discord.gg/4mBM6zJyG", "menu.discord", className, "discord") +
        renderSettingsLink("https://t.me/shadowsofwario", "menu.telegram", className, "telegram")
    );
}

function renderSettingsLinks() {
    const sourceUrl = typeof window.SOW_SOURCE_URL === "string" ? window.SOW_SOURCE_URL : "";
    const licenseUrl = sourceUrl ? sourceUrl.replace("/tree/", "/blob/") + "/LICENSE" : "";
    const androidOssLicenses =
        isAndroidTwa() &&
        typeof window.SOW_androidOssLicensesAvailable === "function" &&
        window.SOW_androidOssLicensesAvailable()
            ? "<button class='sow-menu__settings-link' type='button' data-command='open_android_oss_licenses'>" +
              esc(SOW_t("menu.third_party_licenses")) +
              "</button>"
            : "";
    const socialButtons =
        "<div class='sow-menu__settings-social-row'>" +
        renderCommunityLinks("sow-menu__settings-link--social social-icon-link") +
        renderSettingsLink(
            sourceUrl,
            "menu.source_code",
            "sow-menu__source-link sow-menu__settings-link--social social-icon-link",
            "github",
        ) +
        "</div>";
    const textLinks =
        "<div class='sow-menu__settings-links-grid'>" +
        renderSettingsLink(publicSiteUrl("/#faq"), "site.faq") +
        renderSettingsLink(publicSiteUrl("/support/"), "menu.support") +
        renderSettingsLink(publicSiteUrl("/terms/"), "menu.terms") +
        renderSettingsLink(publicSiteUrl("/privacy/"), "menu.privacy") +
        renderSettingsLink(publicSiteUrl("/cookies/"), "menu.cookies") +
        renderSettingsLink(licenseUrl, "menu.license", "sow-menu__license-link") +
        androidOssLicenses +
        "</div>";
    return socialButtons + textLinks;
}

export function renderMainNav(active: string | null | undefined) {
    return renderMainNavMarkup(active, MAIN_NAV_ITEMS);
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
    const linksSvg =
        "<svg class='sow-menu__settings-sec-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71'/><path d='M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71'/></svg>";
    const musicSvg =
        "<svg class='sow-menu__settings-row-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><polygon points='11 5 6 9 2 9 2 15 6 15 11 19 11 5'/><path d='M15.54 8.46a5 5 0 0 1 0 7.07'/><path d='M19.07 4.93a10 10 0 0 1 0 14.14'/></svg>";
    const zoomSvg =
        "<svg class='sow-menu__settings-row-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><polyline points='15 3 21 3 21 9'/><polyline points='9 21 3 21 3 15'/><line x1='21' y1='3' x2='14' y2='10'/><line x1='3' y1='21' x2='10' y2='14'/></svg>";
    const fpsSvg =
        "<svg class='sow-menu__settings-row-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><polyline points='22 12 18 12 15 21 9 3 6 12 2 12'/></svg>";
    const devSvg =
        "<svg class='sow-menu__settings-row-icon' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><polyline points='16 18 22 12 16 6'/><polyline points='8 6 2 12 8 18'/></svg>";
    const versionStamp =
        "<div class='sow-menu__settings-version' role='note'><span class='sow-menu__settings-version-value'>" +
        esc(window.SOW_BUILD_VERSION || "") +
        "</span></div>";
    const auth =
        typeof window.SOW_getAuthState === "function"
            ? window.SOW_getAuthState()
            : { platform: isAndroidTwa() ? "twa" : "web", linked: false, pending: false };
    const session =
        typeof window.SOW_getIdentitySession === "function" ? window.SOW_getIdentitySession() : authSession();
    const accountEmail =
        session && session.user && session.user.email ? String(session.user.email).trim() : "";
    const providers = (auth.linkedProviders || []).map(function (provider) {
        return String(provider).replace(/_/g, " ").toUpperCase();
    });
    const providerLabel =
        auth.platform === "twa"
            ? SOW_t("menu.google_play_games")
            : auth.provider === "crazygames"
              ? "CRAZYGAMES"
              : providers.join(" · ") ||
                (auth.provider ? String(auth.provider).replace(/_/g, " ").toUpperCase() : "");
    const accountDetail = auth.linked
        ? accountEmail || providerLabel || SOW_t("menu.anonymous")
        : SOW_t("menu.anonymous");
    const accountStatusClass = auth.pending ? "is-pending" : auth.linked ? "is-linked" : "is-guest";
    const accountControl = auth.pending
        ? "<div class='sow-menu__settings-account sow-menu__settings-account--pending " +
          accountStatusClass +
          "'><span class='sow-menu__account-dot' aria-hidden='true'></span><strong class='sow-menu__account-pending'>" +
          esc(SOW_t("menu.connecting")) +
          "</strong></div>"
        : "<div class='sow-menu__settings-account " +
          accountStatusClass +
          "'><span class='sow-menu__account-dot' aria-hidden='true'></span><strong class='sow-menu__account-value'>" +
          esc(accountDetail) +
          "</strong></div>";
    const showSignIn =
        portalOffersSignIn() &&
        !auth.pending &&
        (!auth.linked || window.SOW_IDENTITY_SESSION_STATUS === "reauthentication_required");
    const signInControl = showSignIn
        ? "<button class='sow-menu__secondary sow-menu__settings-signin' type='button' data-command='sign_in'>" +
          esc(SOW_t("menu.sign_in")) +
          "</button>"
        : "";
    let signOutControl = "";
    if (auth.canSignOut) {
        signOutControl = menuUi.signOutConfirmOpen
            ? "<section class='sow-menu__settings-confirm' role='alertdialog' aria-label='" +
              esc(SOW_t("menu.sign_out")) +
              "'>" +
              "<strong>" +
              esc(SOW_t("menu.sign_out")) +
              "?</strong>" +
              "<div class='sow-menu__settings-confirm-actions'>" +
              "<button class='sow-menu__secondary' type='button' data-command='cancel_sign_out'>" +
              esc(SOW_t("lobbies.cancel")) +
              "</button>" +
              "<button class='sow-menu__danger' type='button' data-command='confirm_sign_out'>" +
              esc(SOW_t("menu.sign_out")) +
              "</button>" +
              "</div>" +
              "</section>"
            : "<button class='sow-menu__danger sow-menu__settings-signout' type='button' data-command='sign_out'>" +
              esc(SOW_t("menu.sign_out")) +
              "</button>";
    }
    const inlineAccountAction = !menuUi.signOutConfirmOpen ? signInControl || signOutControl : "";
    const confirmSignOutBlock =
        menuUi.signOutConfirmOpen && signOutControl
            ? "<div class='sow-menu__settings-actions'>" + signOutControl + "</div>"
            : "";
    return (
        "" +
        "<div class='sow-menu__overlay' data-menu-overlay='settings'>" +
        "<section class='sow-menu__modal sow-menu__settings-modal'>" +
        "<div class='sow-menu__modal-head'>" +
        "<div class='sow-menu__settings-title-group'>" +
        "<span class='sow-menu__settings-head-badge' aria-hidden='true'>" +
        gearSvg +
        "</span>" +
        "<h2>" +
        esc(SOW_t("menu.settings")) +
        "</h2>" +
        "</div>" +
        "<button class='sow-menu__icon-button sow-menu__settings-close' type='button' data-command='toggle_settings' aria-label='" +
        esc(SOW_t("menu.close")) +
        "'>" + renderHudIcon("close", "sow-close-icon") + "</button>" +
        "</div>" +
        "<div class='sow-menu__settings-body'>" +
        "<div class='sow-menu__settings-col sow-menu__settings-col--primary'>" +
        "<section class='sow-menu__settings-section sow-menu__settings-section--preferences'><h3>" +
        slidersSvg +
        "<span>" +
        esc(SOW_t("menu.settings_preferences")) +
        "</span></h3><div class='sow-menu__settings-controls'>" +
        "<label class='sow-hud__setting-row sow-hud__setting-row--slider'>" +
        "<div class='sow-menu__slider-label'><span class='sow-menu__settings-row-label'>" +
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
        "%;' data-setting='music_volume'>" +
        "</label>" +
        renderSfxVolumeSettingRow() +
        renderLocaleSettingRow() +
        renderAdvisorTipsSettingRow() +
        renderWikiSettingRow() +
        renderMatchClockSettingRow() +
        renderHapticsSettingRow() +
        renderAutoPlaceDistrictsSettingRow(settings.auto_place_districts !== false) +
        renderGraphicsQualitySettingRow(resolveGraphicsQuality(settings), Boolean(settings.graphics_textures_pending), "settings-graphics") +
        renderSkinSettingRow() +
        "<label class='sow-hud__setting-row sow-menu__settings-switch-row'>" +
        "<span class='sow-menu__settings-row-label'>" +
        zoomSvg +
        "<span>" +
        esc(SOW_t("menu.free_zoom_out")) +
        "</span></span>" +
        "<input class='sow-hud__switch' type='checkbox' role='switch' name='free_zoom_out' data-setting='free_zoom_out'" +
        (settings.free_zoom_out ? " checked" : "") +
        ">" +
        "</label>" +
        "<label class='sow-hud__setting-row sow-menu__settings-switch-row'>" +
        "<span class='sow-menu__settings-row-label'>" +
        fpsSvg +
        "<span>" +
        esc(SOW_t("menu.show_fps_ping")) +
        "</span></span>" +
        "<input class='sow-hud__switch' type='checkbox' role='switch' name='show_fps_ping' data-setting='show_fps_ping'" +
        (settings.show_fps_ping === true ? " checked" : "") +
        ">" +
        "</label>" +
        (settings.show_dev_tools_available
            ? "<label class='sow-hud__setting-row sow-menu__settings-switch-row'>" +
              "<span class='sow-menu__settings-row-label'>" +
              devSvg +
              "<span>" +
              esc(SOW_t("menu.show_dev_tools")) +
              "</span></span>" +
              "<input class='sow-hud__switch' type='checkbox' role='switch' name='show_dev_tools' data-setting='show_dev_tools'" +
              (settings.show_dev_tools ? " checked" : "") +
              ">" +
              "</label>"
            : "") +
        "</div></section>" +
        "</div>" +
        "<div class='sow-menu__settings-col sow-menu__settings-col--secondary'>" +
        "<section class='sow-menu__settings-section sow-menu__settings-section--account'><h3>" +
        userSvg +
        "<span>" +
        esc(SOW_t("menu.account")) +
        "</span></h3>" +
        "<div class='sow-menu__settings-account-deck'>" +
        accountControl +
        inlineAccountAction +
        "</div>" +
        confirmSignOutBlock +
        "</section>" +
        "<section class='sow-menu__settings-section sow-menu__settings-section--links'><h3>" +
        linksSvg +
        "<span>" +
        esc(SOW_t("menu.game_links")) +
        "</span></h3><nav class='sow-menu__settings-links' aria-label='" +
        esc(SOW_t("menu.game_links")) +
        "'>" +
        renderSettingsLinks() +
        "</nav>" +
        renderSettingsPrivacySection("") +
        "</section>" +
        "</div>" +
        "</div>" +
        versionStamp +
        "</section>" +
        "</div>"
    );
}

export function surfaceSettingsRenderKey(deleteBusy: boolean, deleteError: string): string {
    const s = menuUi.state?.settings;
    const auth = typeof window.SOW_getAuthState === "function" ? window.SOW_getAuthState() || {} : {};
    const session = typeof window.SOW_getIdentitySession === "function" ? window.SOW_getIdentitySession() : authSession();
    const accountEmail =
        session && session.user && (session.user as { email?: string }).email
            ? String((session.user as { email?: string }).email).trim()
            : "";
    return JSON.stringify([
        s?.music_volume == null ? 0.4 : s?.music_volume,
        s?.sfx_volume == null ? 0.6 : s?.sfx_volume,
        Boolean(s?.free_zoom_out),
        resolveGraphicsQuality(s),
        Boolean(s?.graphics_textures_pending),
        s?.terrain_relief !== false,
        s?.auto_place_districts !== false,
        Boolean(s?.show_fps_ping),
        Boolean(s?.show_match_clock),
        s?.haptics !== false,
        Boolean(s?.show_dev_tools),
        Boolean(s?.show_dev_tools_available),
        Boolean(menuUi.state?.menu_tips_disabled),
        menuUi.state?.selected_skin || "",
        (menuUi.state?.store?.skins || []).filter((skin) => skin.owned).map((skin) => skin.id),
        Boolean(menuUi.signOutConfirmOpen),
        Boolean(menuUi.deleteArmed),
        deleteBusy,
        deleteError,
        auth.linked,
        auth.pending,
        auth.platform,
        auth.provider,
        auth.canSignOut,
        auth.linkedProviders,
        accountEmail,
        typeof window.SOW_getLocale === "function" ? window.SOW_getLocale() : "",
        portalOffersSignIn(),
        window.SOW_IDENTITY_SESSION_STATUS,
    ]);
}

function authApi(path: string) {
    return path;
}

interface IdentitySession {
    token: string;
    accountId: string;
    user: unknown;
}

function authSession(): IdentitySession {
    if (typeof window.SOW_getIdentitySession === "function") return window.SOW_getIdentitySession();
    try {
        const token = window.localStorage.getItem("sow_session_token") || "";
        const user = JSON.parse(window.localStorage.getItem("sow_user_data") || "null");
        if (
            typeof window.SOW_isSowProductionHost === "function" &&
            window.SOW_isSowProductionHost() &&
            window.SOW_IDENTITY_SESSION_STATUS !== "ready"
        ) {
            return { token: "", accountId: "", user: user };
        }
        return { token: token, accountId: (user && user.account_id) || "", user: user };
    } catch {
        return { token: "", accountId: "", user: null };
    }
}

function authHeaders() {
    const headers: Record<string, string> = {
        "Content-Type": "application/json",
        Accept: "application/json",
    };
    const session = authSession();
    if (session.token) headers.Authorization = "Bearer " + session.token;
    return headers;
}

function ensureAuthSession(): Promise<IdentitySession> {
    return Promise.resolve(authSession());
}

function authIcon(provider: string) {
    if (provider === "google")
        return "<svg viewBox='0 0 24 24' aria-hidden='true'><path fill='#4285F4' d='M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92c-.26 1.37-1.04 2.53-2.21 3.31v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.09z'/><path fill='#34A853' d='M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z'/><path fill='#FBBC05' d='M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.06H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.94l2.85-2.22z'/><path fill='#EA4335' d='M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.06l3.66 2.84C6.71 7.3 9.14 5.38 12 5.38z'/></svg>";
    if (provider === "discord")
        return "<svg viewBox='0 0 24 24' aria-hidden='true'><path fill='currentColor' d='M20.3 4.37a19.8 19.8 0 0 0-4.88-1.52.08.08 0 0 0-.08.04c-.21.38-.45.87-.61 1.25a18.27 18.27 0 0 0-5.49 0c-.17-.38-.41-.87-.62-1.25a.08.08 0 0 0-.08-.04A19.74 19.74 0 0 0 3.68 4.37a.07.07 0 0 0-.03.03C.53 9.05-.32 13.58.1 18.06a.08.08 0 0 0 .03.06 19.9 19.9 0 0 0 5.99 3.03.08.08 0 0 0 .08-.03c.46-.63.87-1.3 1.23-1.99a.08.08 0 0 0-.04-.11 12.3 12.3 0 0 1-1.87-.89.08.08 0 0 1-.01-.13 10.2 10.2 0 0 0 .37-.29.07.07 0 0 1 .08-.01c3.93 1.79 8.18 1.79 12.06 0a.07.07 0 0 1 .08.01c.12.1.25.2.37.29a.08.08 0 0 1-.01.13c-.59.35-1.21.65-1.87.89a.08.08 0 0 0-.04.11c.36.7.77 1.36 1.23 1.99a.08.08 0 0 0 .08.03 19.84 19.84 0 0 0 6-3.03.08.08 0 0 0 .03-.05c.5-5.18-.84-9.67-3.55-13.66a.06.06 0 0 0-.03-.03zM8.02 15.33c-1.18 0-2.16-1.09-2.16-2.42s.96-2.42 2.16-2.42 2.18 1.1 2.16 2.42-.96 2.42-2.16 2.42zm7.98 0c-1.18 0-2.16-1.09-2.16-2.42s.96-2.42 2.16-2.42 2.18 1.1 2.16 2.42-.95 2.42-2.16 2.42z'/></svg>";
    if (provider === "twitter")
        return "<svg viewBox='0 0 24 24' aria-hidden='true'><path fill='currentColor' d='M18.24 2.25h3.31l-7.23 8.26 8.5 11.24h-6.66l-5.21-6.82-5.97 6.82H1.68l7.73-8.84L1.25 2.25h6.82l4.71 6.23 5.46-6.23zm-1.16 17.52h1.83L7.08 4.13H5.12l11.96 15.64z'/></svg>";
    return "<svg viewBox='0 0 24 24' aria-hidden='true'><path fill='currentColor' d='M24 12.07a12 12 0 1 0-13.88 11.86v-8.38H7.08v-3.48h3.04V9.43c0-3.01 1.79-4.67 4.53-4.67 1.31 0 2.69.24 2.69.24v2.95h-1.51c-1.49 0-1.96.93-1.96 1.88v2.25h3.33l-.53 3.47h-2.8v8.38A12 12 0 0 0 24 12.07z'/></svg>";
}

function renderAuthSocial() {
    return [
        ["google", "auth.google"],
        ["discord", "auth.discord_provider"],
        ["twitter", "auth.x_provider"],
        ["meta", "auth.meta"],
    ]
        .map(function (provider) {
            return (
                "<button class='sow-auth__provider' type='button' data-command='identity_provider' data-provider='" +
                provider[0] +
                "'><span class='sow-auth__provider-icon sow-auth__provider-icon--" +
                provider[0] +
                "'>" +
                authIcon(provider[0]) +
                "</span><span>" +
                esc(SOW_t("auth.continue_with", { provider: SOW_t(provider[1]) })) +
                "</span><i>↗</i></button>"
            );
        })
        .join("");
}

interface IdentityLoginData {
    session_token?: string;
    account?: unknown;
}

function finishIdentityLogin(data: IdentityLoginData) {
    if (!data || !data.session_token || !data.account) throw new Error(SOW_t("auth.identity_incomplete"));
    let accepted = false;
    try {
        if (typeof window.SOW_acceptIdentitySession !== "function") {
            throw new Error("SOW identity session handler is unavailable.");
        }
        accepted = window.SOW_acceptIdentitySession(data);
    } catch (error) {
        throw new Error(SOW_t("auth.account_save_failed"), { cause: error });
    }
    if (!accepted) throw new Error("Sign-in canceled. Your current SOW identity account is unchanged.");
    menuUi.authBusy = false;
    menuUi.authModalOpen = false;
    menuUi.authOtpSent = false;
    menuUi.authError = "";
    menuUi.authNotice = "";
    render();
}

function authJson(response: Response) {
    return response
        .json()
        .catch(function () {
            return {};
        })
        .then(function (data) {
            if (!response.ok) throw new Error(data.error || SOW_t("auth.sign_in_unavailable"));
            return data;
        });
}

export function requestAuthOtp() {
    if (menuUi.authBusy) return;
    const email = String(menuUi.authEmail || "").trim();
    if (!/^\S+@\S+\.\S+$/.test(email)) {
        menuUi.authError = SOW_t("auth.valid_email");
        menuUi.authNotice = "";
        render();
        return;
    }
    menuUi.authEmail = email;
    menuUi.authBusy = true;
    menuUi.authError = "";
    menuUi.authNotice = "";
    render();
    ensureAuthSession()
        .then(function (session) {
            return fetch(authApi("/api/auth/otp/request"), {
                method: "POST",
                headers: authHeaders(),
                body: JSON.stringify({
                    email: menuUi.authEmail,
                    account_id: session.accountId || null,
                    context: "shadows_of_war",
                    newsletter_opt_in: false,
                }),
            }).then(authJson);
        })
        .then(function (data) {
            menuUi.authOtpSent = true;
            menuUi.authBusy = false;
            menuUi.authNotice = data.message || SOW_t("auth.verification_sent");
            render();
        })
        .catch(function (error: unknown) {
            menuUi.authBusy = false;
            menuUi.authError =
                error instanceof Error && error.message ? error.message : SOW_t("auth.send_code_failed");
            render();
        });
}

export function verifyAuthOtp() {
    if (menuUi.authBusy) return;
    const code = String(menuUi.authCode || "").trim();
    if (!/^\d{6}$/.test(code)) {
        menuUi.authError = SOW_t("auth.six_digit_code");
        menuUi.authNotice = "";
        render();
        return;
    }
    menuUi.authBusy = true;
    menuUi.authError = "";
    menuUi.authNotice = "";
    render();
    ensureAuthSession()
        .then(function (session) {
            return fetch(authApi("/api/auth/otp/verify"), {
                method: "POST",
                headers: authHeaders(),
                body: JSON.stringify({
                    email: menuUi.authEmail,
                    code: code,
                    account_id: session.accountId || null,
                    context: "shadows_of_war",
                }),
            }).then(authJson);
        })
        .then(finishIdentityLogin)
        .catch(function (error: unknown) {
            menuUi.authBusy = false;
            menuUi.authError =
                error instanceof Error && error.message ? error.message : SOW_t("auth.invalid_code");
            render();
        });
}

export function resetAuthFlow() {
    menuUi.authEmail = "";
    menuUi.authCode = "";
    menuUi.authOtpSent = false;
    menuUi.authBusy = false;
    menuUi.authError = "";
    menuUi.authNotice = "";
}

export function renderAuthModal() {
    const emailPanel = menuUi.authOtpSent
        ? "<form class='sow-auth__form' data-auth-form='verify'><label>" +
          esc(SOW_t("auth.code_sent_to")) +
          " <strong>" +
          esc(menuUi.authEmail) +
          "</strong></label><input class='sow-auth__code' data-auth-field='code' inputmode='numeric' autocomplete='one-time-code' maxlength='6' value='" +
          esc(menuUi.authCode) +
          "' placeholder='000000' aria-label='" +
          esc(SOW_t("auth.verification_code")) +
          "' required><button class='sow-auth__submit sow-auth__submit--cyan' type='submit'" +
          (menuUi.authBusy ? " disabled" : "") +
          ">" +
          esc(menuUi.authBusy ? SOW_t("auth.checking") : SOW_t("auth.verify_code")) +
          "</button><div class='sow-auth__form-links'><button type='button' data-command='auth_change_email'>" +
          esc(SOW_t("auth.change_email")) +
          "</button><button type='button' data-command='auth_resend'" +
          (menuUi.authBusy ? " disabled" : "") +
          ">" +
          esc(SOW_t("auth.resend")) +
          "</button></div></form>"
        : "<form class='sow-auth__form' data-auth-form='request'><label for='sow-auth-email'>" +
          esc(SOW_t("auth.email_address")) +
          "</label><input id='sow-auth-email' class='sow-auth__input' data-auth-field='email' type='email' autocomplete='email' value='" +
          esc(menuUi.authEmail) +
          "' placeholder='" +
          esc(SOW_t("auth.email_placeholder")) +
          "' required><button class='sow-auth__submit' type='submit'" +
          (menuUi.authBusy ? " disabled" : "") +
          ">" +
          esc(menuUi.authBusy ? SOW_t("auth.sending") : SOW_t("auth.send_code")) +
          "</button></form>";
    const error = menuUi.authError
        ? "<div class='sow-auth__message sow-auth__message--error' role='alert'>" +
          esc(menuUi.authError) +
          "</div>"
        : "";
    const notice = menuUi.authNotice
        ? "<div class='sow-auth__message sow-auth__message--notice' role='status'>" +
          esc(menuUi.authNotice) +
          "</div>"
        : "";
    return (
        "<div class='sow-menu__overlay' data-menu-overlay='auth' data-auth-overlay><section class='sow-menu__modal sow-auth' role='dialog' aria-modal='true' aria-label='" +
        esc(SOW_t("auth.account")) +
        "'>" +
        "<div class='sow-auth__glow sow-auth__glow--cyan'></div><div class='sow-auth__head'><div class='sow-auth__logos'><img class='sow-auth__game-logo' src='/sow-long.webp' alt='" +
        esc(SOW_t("menu.brand")) +
        "'></div><button class='sow-menu__icon-button' type='button' data-command='close_auth' aria-label='" +
        esc(SOW_t("auth.close")) +
        "'><svg viewBox='0 0 24 24' width='18' height='18' fill='none' stroke='currentColor' stroke-width='2.4' stroke-linecap='round' aria-hidden='true'><line x1='18' y1='6' x2='6' y2='18'/><line x1='6' y1='6' x2='18' y2='18'/></svg></button></div>" +
        error +
        notice +
        "<div class='sow-auth__body'>" +
        emailPanel +
        (window.SOW_SOCIAL_SIGN_IN === false
            ? ""
            : "<div class='sow-auth__social-list'>" + renderAuthSocial() + "</div>") +
        "</div>" +
        renderSiteLink("/terms/", "auth.terms", "sow-auth__terms") +
        "</section></div>"
    );
}

export {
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
    renderLeaderPurchase,
    renderPurchaseModal,
    renderSkinPickerModal,
    renderSkinPreviewModal,
    renderSkinsButton,
    renderStore,
    resolvePurchaseModal,
    resumeExternalPurchaseDelivery,
    STORE_TAB_ORDER,
} from "./main_menu.store.ts";
