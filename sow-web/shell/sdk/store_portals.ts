/**
 * CrazyGames / Poki portal hooks. No-op when SDKs are absent (self-hosted).
 */
(function () {
    function crazyGameApi() {
        return window.CrazyGames && window.CrazyGames.SDK && window.CrazyGames.SDK.game;
    }

    function isLocalDevHost() {
        const h = window.location.hostname || "";
        return h === "localhost" || h === "127.0.0.1" || h === "[::1]";
    }

    // CrazyGames sitelock: crazygames.* TLDs and subdomains (see docs.crazygames.com/resources/sitelock).
    function isValidCrazyGamesDomain(hostname) {
        hostname = hostname || "";
        if (/^dev-crazygames\.com$/i.test(hostname)) {
            return true;
        }
        if (/\.game-files\.crazygames\.com$/i.test(hostname)) {
            return true;
        }
        const parts = hostname.split(".");
        const idx = parts.indexOf("crazygames");
        return idx !== -1 && idx >= parts.length - 3;
    }

    function isCrazyGamesHost() {
        if (isValidCrazyGamesDomain(window.location.hostname)) {
            return true;
        }
        const ref = document.referrer || "";
        return /crazygames/i.test(ref);
    }

    function enforceCrazyGamesSitelock() {
        if (window.SOW_PORTAL !== "crazygames") {
            return;
        }
        if (isValidCrazyGamesDomain(window.location.hostname) || isLocalDevHost()) {
            return;
        }
        document.body.innerHTML =
            '<div style="display:flex;align-items:center;justify-content:center;height:100vh;margin:0;font-family:sans-serif;background:#101018;color:#fff;text-align:center;padding:24px;">Available only on CrazyGames</div>';
        throw new Error("CrazyGames sitelock: unauthorized host");
    }

    function isSiteEmbed() {
        return window.SOW_PORTAL === "site";
    }

    function isPortalEmbed() {
        return (
            window.SOW_PORTAL === "crazygames" ||
            window.SOW_PORTAL === "poki" ||
            window.SOW_PORTAL === "site" ||
            isOnCrazyGames() ||
            isOnPoki()
        );
    }

    function isOnCrazyGames() {
        if (isSiteEmbed()) {
            return false;
        }
        if (window.SOW_PORTAL === "crazygames") {
            return true;
        }
        if (isCrazyGamesHost()) {
            return true;
        }
        try {
            if (window.self !== window.top) {
                return (window.top.location.hostname || "").includes("crazygames");
            }
            return false;
        } catch {
            if (document.referrer && document.referrer.includes("crazygames")) {
                return true;
            }
            return window.self !== window.top;
        }
    }

    function crazyGamesSdkReady() {
        const sdk = window.CrazyGames && window.CrazyGames.SDK;
        if (!sdk) {
            return false;
        }
        const env = sdk.environment;
        return env === "local" || env === "crazygames";
    }

    function isOnPoki() {
        if (isSiteEmbed()) {
            return false;
        }
        if (window.SOW_PORTAL === "poki") {
            return true;
        }
        const h = window.location.hostname || "";
        if (/poki\.com$/i.test(h) || /poki-gdn\.com$/i.test(h) || /poki\.io$/i.test(h)) {
            return true;
        }
        const ref = document.referrer || "";
        return /poki\.com/i.test(ref) || /poki-gdn\.com/i.test(ref);
    }

    // Procedural SFX and UI cues play through Web Audio in TypeScript; page media
    // elements alone do not cover them.
    function syncWasmAudio() {
        if (window.SOW_audio && typeof window.SOW_audio.syncPortalMute === "function") {
            try {
                window.SOW_audio.syncPortalMute();
            } catch (e) {}
        }
    }

    function portalAdPause() {
        window.SOW_adPlaying = true;
        syncWasmAudio();
        document.querySelectorAll("audio,video").forEach(function (el) {
            el.dataset.sowWasPaused = el.paused ? "1" : "0";
            el.pause();
            el.muted = true;
        });
    }

    function portalAdResume() {
        window.SOW_adPlaying = false;
        syncWasmAudio();
        document.querySelectorAll("audio,video").forEach(function (el) {
            el.muted = !!window.SOW_PORTAL_MUTE_AUDIO;
            if (el.dataset.sowWasPaused !== "1") {
                el.play().catch(function () {});
            }
            delete el.dataset.sowWasPaused;
        });
    }

    function parseInviteLobbyId(inviteParams) {
        if (!inviteParams || typeof inviteParams !== "object") {
            return null;
        }
        const raw = inviteParams.lobbyId;
        if (raw === undefined || raw === null || raw === "") {
            return null;
        }
        const id = parseInt(String(raw), 10);
        return isNaN(id) ? null : id;
    }

    function queueInviteLobbyId(lobbyId) {
        if (lobbyId !== null && lobbyId !== undefined) {
            try {
                const existing = window.SOW_PENDING_INVITE_LOBBY_ID;
                if (existing !== null && existing !== undefined && Number(existing) === Number(lobbyId)) {
                    console.warn("store_portals: skipping duplicate pending invite", lobbyId);
                    return;
                }
            } catch (e) {
                console.warn("store_portals: error reading existing pending invite", e);
            }            window.SOW_PENDING_INVITE_LOBBY_ID = lobbyId;
        }
    }

    function installJoinRoomListener() {
        if (!crazyGamesSdkReady()) {
            return;
        }
        const game = crazyGameApi();
        if (!game || !game.addJoinRoomListener) {
            return;
        }
        game.addJoinRoomListener(function (inviteParams) {
            const lobbyId = parseInviteLobbyId(inviteParams);
            if (lobbyId !== null) {                queueInviteLobbyId(lobbyId);
            }
        });
    }

    function triggerHappytime() {
        if (!crazyGamesSdkReady()) {
            return;
        }
        const game = crazyGameApi();
        if (game && game.happytime) {
            try {
                game.happytime();
            } catch (e) {
                console.warn("CrazyGames happytime trigger failed:", e);
            }
        }
    }

    function installInviteLinkHappytime() {
        if (!crazyGamesSdkReady()) {
            return;
        }
        const game = crazyGameApi();
        if (!game || !game.inviteLink) {
            return;
        }
        const origInviteLink = game.inviteLink.bind(game);
        game.inviteLink = function (params) {
            const link = origInviteLink(params);
            triggerHappytime();
            return link;
        };
    }

    function applyGameSettings(settings) {
        if (!settings) {
            return;
        }
        window.SOW_PORTAL_MUTE_AUDIO = !!settings.muteAudio;
        if (settings.muteAudio) {
            window.SOW_portalMuteGameAudio();
        } else {
            window.SOW_portalUnmuteGameAudio();
        }
        window.SOW_DISABLE_CHAT = !!settings.disableChat;
    }

    const SOW_PROGRESS_KEY = "sow_player_progress";

    window.SOW_PLATFORM_IDENTITY = null;
    window.SOW_PENDING_INVITE_LOBBY_ID = null;
    window.SOW_HOST_PRIVATE_PENDING = false;
    window.SOW_PORTAL_MUTE_AUDIO = false;
    window.SOW_DISABLE_CHAT = false;

    function isAndroidTwa() {
        const referrer = String(document.referrer || "");
        if (/^android-app:\/\/com\.shadowsofwar(?:\/|$)/i.test(referrer)) {
            return true;
        }
        try {
            return (
                new URLSearchParams(window.location.search).get("sow_platform") === "android" &&
                /Android/i.test(navigator.userAgent || "")
            );
        } catch {
            return false;
        }
    }

    window.SOW_isAndroidTwa = isAndroidTwa;

    const ANDROID_MODE_KEY = "sow_playgames_mode";
    const ANDROID_ANONYMOUS_MODE = "anonymous";
    const ANDROID_PENDING_KEY = "sow_playgames_pending";
    let androidPurchasePort = null;
    let androidPurchaseProducts = null;
    let androidBridgeCapabilities = [];
    let androidAuthAttempt = 0;
    let androidLoaderReady = false;
    let androidSilentAuthTimer = 0;

    function androidBridgeMessage(message) {
        if (!message) return;
        if (message.type === "playgames_auth_result") {
            if (message.status === "unavailable" || message.status === "error") {
                const pending = androidPending();
                if (pending && pending.indexOf("auto:") === 0) {
                    continueAnonymouslyAfterSilentAuth();
                }
            }
            window.dispatchEvent(new CustomEvent("sow:android-playgames-auth-result", { detail: message }));
            return;
        }
        if (message.type === "purchase_result") {
            window.dispatchEvent(new CustomEvent("sow:android-purchase-result", { detail: message }));
        }
    }

    function continueAnonymouslyAfterSilentAuth() {
        const pending = androidPending();
        if (!pending || pending.indexOf("auto:") !== 0) return;
        if (androidSilentAuthTimer) {
            clearTimeout(androidSilentAuthTimer);
            androidSilentAuthTimer = 0;
        }
        androidAuthAttempt += 1;
        androidPending(null);
        try {
            sessionStorage.removeItem("sow_playgames_identity");
        } catch {}
        const params = new URLSearchParams(window.location.search);
        clearAndroidAuthParam(params, "sow_playgames_rendezvous");
        window.SOW_PLATFORM_IDENTITY = null;
        emitAuthStateChange();
    }

    function postAndroidBridgeMessage(message) {
        if (!androidPurchasePort) return false;
        try {
            androidPurchasePort.postMessage(JSON.stringify(message));
            return true;
        } catch {
            return false;
        }
    }

    function requestAndroidSilentAuth() {
        const pending = androidPending();
        if (!androidLoaderReady || !pending || pending.indexOf("auto:") !== 0 || !androidPurchasePort) return false;
        const rendezvousId = pending.slice("auto:".length);
        if (
            !postAndroidBridgeMessage({
                type: "playgames_silent_auth",
                rendezvous_id: rendezvousId,
            })
        ) {
            if (!androidSilentAuthTimer) {
                androidSilentAuthTimer = setTimeout(function () {
                    androidSilentAuthTimer = 0;
                    continueAnonymouslyAfterSilentAuth();
                }, 5000);
            }
            return false;
        }
        if (androidSilentAuthTimer) {
            clearTimeout(androidSilentAuthTimer);
            androidSilentAuthTimer = 0;
        }
        resumeAndroidAuth();
        return true;
    }

    window.addEventListener("message", function (event) {
        if (!isAndroidTwa() || event.origin !== "https://shadowsofwar.io") return;
        let ready;
        try {
            ready = JSON.parse(String(event.data || ""));
            if (ready.type !== "sow_bridge_ready") return;
        } catch {
            return;
        }
        const port = event.ports && event.ports[0];
        if (!port) return;
        androidPurchasePort = port;
        androidPurchaseProducts = Array.isArray(ready.products) ? ready.products : null;
        androidBridgeCapabilities = Array.isArray(ready.capabilities) ? ready.capabilities : [];
        window.dispatchEvent(new CustomEvent("sow:android-purchase-bridge-ready"));
        requestAndroidSilentAuth();
        port.onmessage = function (messageEvent) {
            try {
                androidBridgeMessage(JSON.parse(String(messageEvent.data || "")));
            } catch {}
        };
        if (typeof port.start === "function") port.start();
        port.postMessage(JSON.stringify({ type: "sow_bridge_ack" }));
    });

    window.SOW_isAndroidPurchaseBridgeReady = function () {
        return isAndroidTwa() && !!androidPurchasePort;
    };

    window.SOW_androidOssLicensesAvailable = function () {
        return (
            window.SOW_isAndroidPurchaseBridgeReady() &&
            androidBridgeCapabilities.indexOf("open_source_licenses") !== -1
        );
    };

    window.SOW_openAndroidOssLicenses = function () {
        return (
            window.SOW_androidOssLicensesAvailable() &&
            postAndroidBridgeMessage({ type: "open_source_licenses" })
        );
    };

    window.SOW_openAndroidExternalLink = function (url) {
        if (
            !window.SOW_isAndroidPurchaseBridgeReady() ||
            androidBridgeCapabilities.indexOf("open_external_link") === -1
        )
            return false;
        try {
            const parsed = new URL(String(url || ""));
            if (
                parsed.protocol !== "https:" ||
                ["shadowsofwar.io", "discord.gg", "t.me", "github.com"].indexOf(parsed.hostname) === -1
            )
                return false;
            return postAndroidBridgeMessage({ type: "open_external_link", url: parsed.href });
        } catch {
            return false;
        }
    };

    window.SOW_androidPurchaseSupports = function (productId) {
        return (
            window.SOW_isAndroidPurchaseBridgeReady() &&
            Array.isArray(androidPurchaseProducts) &&
            androidPurchaseProducts.indexOf(productId) !== -1
        );
    };

    window.SOW_requestAndroidPurchase = function (productId, accountId) {
        if (
            !window.SOW_isAndroidPurchaseBridgeReady() ||
            !productId ||
            !accountId ||
            (androidPurchaseProducts && androidPurchaseProducts.indexOf(productId) === -1)
        ) {
            return null;
        }
        let requestId;
        try {
            requestId =
                window.crypto && typeof window.crypto.randomUUID === "function"
                    ? window.crypto.randomUUID()
                    : "purchase-" + Date.now() + "-" + Math.random().toString(36).slice(2);
        } catch {
            requestId = "purchase-" + Date.now();
        }
        if (
            !postAndroidBridgeMessage({
                type: "purchase",
                request_id: requestId,
                product_id: productId,
                app_user_id: accountId,
            })
        )
            return null;
        return requestId;
    };

    window.SOW_requestAndroidRestore = function (accountId) {
        if (!window.SOW_isAndroidPurchaseBridgeReady() || !accountId) return null;
        let requestId;
        try {
            requestId =
                window.crypto && typeof window.crypto.randomUUID === "function"
                    ? window.crypto.randomUUID()
                    : "restore-" + Date.now() + "-" + Math.random().toString(36).slice(2);
        } catch {
            requestId = "restore-" + Date.now();
        }
        if (
            !postAndroidBridgeMessage({
                type: "restore",
                request_id: requestId,
                app_user_id: accountId,
            })
        )
            return null;
        return requestId;
    };

    function androidStorage(mode) {
        try {
            if (!arguments.length) return window.localStorage.getItem(ANDROID_MODE_KEY);
            if (mode) window.localStorage.setItem(ANDROID_MODE_KEY, mode);
            else window.localStorage.removeItem(ANDROID_MODE_KEY);
        } catch {}
        return null;
    }

    function androidPending(value) {
        try {
            if (!arguments.length) return sessionStorage.getItem(ANDROID_PENDING_KEY);
            if (value) sessionStorage.setItem(ANDROID_PENDING_KEY, value);
            else sessionStorage.removeItem(ANDROID_PENDING_KEY);
        } catch {}
        return null;
    }

    window.SOW_openAndroidPlayGames = function (section) {
        if (!isAndroidTwa()) {
            return false;
        }
        const allowed = { achievements: true, leaderboards: true };
        if (!allowed[section]) {
            return false;
        }
        window.location.href = "sow://playgames/" + section;
        return true;
    };

    function androidIdentityFromResponse(serverIdentity) {
        if (
            !serverIdentity ||
            serverIdentity.provider !== "playgames" ||
            !serverIdentity.external_id ||
            !serverIdentity.token
        ) {
            throw new Error("Play Games identity response is invalid");
        }
        return {
            provider: "playgames",
            externalId: serverIdentity.external_id,
            displayName: serverIdentity.display_name || "Player",
            avatarUrl: serverIdentity.avatar_url || null,
            token: serverIdentity.token,
        };
    }

    window.SOW_isAndroidPlayGamesAuthenticated = function () {
        const identity = window.SOW_PLATFORM_IDENTITY;
        return !!(
            isAndroidTwa() &&
            identity &&
            identity.provider === "playgames" &&
            identity.externalId &&
            identity.token
        );
    };

    // Full account from sowAuth.getMe(), in memory only. The SDK saves a public card
    // with linked identities blanked, so the saved card cannot show them.
    let identityAccount = null;
    let identityAccountToken = "";

    function readIdentitySession() {
        try {
            let token = window.localStorage.getItem("sow_session_token") || "";
            const raw = window.localStorage.getItem("sow_user_data") || "";
            const user = raw ? JSON.parse(raw) : null;
            let accountId = user && user.account_id;
            if (
                !accountId &&
                window.SOW_PLATFORM_IDENTITY &&
                window.SOW_PLATFORM_IDENTITY.provider === "sow"
            ) {
                accountId = window.SOW_PLATFORM_IDENTITY.externalId || "";
                token = window.SOW_PLATFORM_IDENTITY.token || token;
            }
            return { token: token, accountId: accountId || "", user: user };
        } catch {
            return { token: "", accountId: "", user: null };
        }
    }

    window.SOW_getIdentitySession = function () {
        const session = readIdentitySession();
        if (
            window.SOW_isSowProductionHost() &&
            window.SOW_IDENTITY_SESSION_STATUS !== "ready"
        ) {
            return { token: "", accountId: "", user: session.user };
        }
        if (identityAccount && session.token === identityAccountToken) session.user = identityAccount;
        return session;
    };

    window.SOW_getAuthState = function () {
        const identity = window.SOW_PLATFORM_IDENTITY;
        if (isAndroidTwa()) {
            const playGamesLinked = window.SOW_isAndroidPlayGamesAuthenticated();
            return {
                platform: "twa",
                provider: playGamesLinked ? "playgames" : null,
                authenticated: playGamesLinked,
                linked: playGamesLinked,
                linkedProviders: playGamesLinked ? ["playgames"] : [],
                canSignOut: playGamesLinked,
                pending: !!androidPending(),
            };
        }
        const session = window.SOW_getIdentitySession();
        const linkedProviders =
            session.user && Array.isArray(session.user.linked_identities)
                ? session.user.linked_identities
                      .map(function (entry) {
                          const provider = entry && entry.provider ? String(entry.provider).toLowerCase() : "";
                          return provider === "sow" || provider === "anonymous" || provider === "bot" ? "" : provider;
                      })
                      .filter(Boolean)
                : [];
        const platformLinked = !!(
            identity &&
            identity.provider &&
            identity.provider !== "sow" &&
            identity.provider !== "anonymous" &&
            identity.externalId &&
            identity.token
        );
        const linked = linkedProviders.length > 0 || platformLinked;
        return {
            platform: "web",
            provider: platformLinked
                ? identity.provider
                : linkedProviders.length
                  ? "sow"
                  : session.token && session.accountId
                    ? "anonymous"
                    : null,
            authenticated: !!(session.token && session.accountId) || platformLinked,
            linked: linked,
            linkedProviders: linkedProviders,
            canSignOut: linkedProviders.length > 0 && !platformLinked,
            pending: false,
        };
    };

    function clearAndroidAuthParam(params, key) {
        params.delete(key);
        const cleanUrl =
            window.location.pathname +
            (params.toString() ? "?" + params.toString() : "") +
            window.location.hash;
        window.history.replaceState({}, document.title, cleanUrl);
    }

    async function pollAndroidPlayGames(base, rendezvousId, timeoutMs) {
        const deadline = Date.now() + (Number(timeoutMs) || 5000);
        while (Date.now() < deadline) {
            try {
                const response = await fetch(
                    base + "/auth/playgames/poll?rendezvous_id=" + encodeURIComponent(rendezvousId),
                    {
                        headers: { Accept: "application/json" },
                    },
                );
                if (response.status === 204) {
                    await new Promise(function (resolve) {
                        setTimeout(resolve, Math.min(100, Math.max(1, deadline - Date.now())));
                    });
                    continue;
                }
                if (response.status !== 200) {
                    return null;
                }
                return androidIdentityFromResponse(await response.json());
            } catch {
                return null;
            }
        }
        return null;
    }

    window.SOW_prepareAndroidAuthState = function () {
        if (!isAndroidTwa()) {
            return;
        }

        const params = new URLSearchParams(window.location.search);
        const rendezvousId = params.get("sow_playgames_rendezvous");
        const anonymousMode = params.get("sow_playgames_mode") === ANDROID_ANONYMOUS_MODE;
        // The native preference is authoritative; older web builds also persisted failed silent attempts here.
        if (anonymousMode) androidStorage(ANDROID_ANONYMOUS_MODE);
        else if (androidStorage() === ANDROID_ANONYMOUS_MODE) androidStorage("");
        let saved = null;
        try {
            saved = sessionStorage.getItem("sow_playgames_identity");
        } catch {}

        if (anonymousMode) {
            try {
                sessionStorage.removeItem("sow_playgames_identity");
            } catch {}
            window.SOW_PLATFORM_IDENTITY = null;
            clearAndroidAuthParam(params, "sow_playgames_mode");            return;
        }

        if (saved) {
            try {
                const cachedIdentity = JSON.parse(saved);
                if (
                    cachedIdentity &&
                    cachedIdentity.provider === "playgames" &&
                    cachedIdentity.externalId &&
                    cachedIdentity.token
                ) {
                    window.SOW_PLATFORM_IDENTITY = cachedIdentity;
                    return;
                }
            } catch {}
        }

        // The native side waits for the loader-ready bridge message before it
        // checks Play Games. Keep the rendezvous until that handoff completes.
        if (rendezvousId) {
            window.SOW_PLATFORM_IDENTITY = null;
            return;
        }

        window.SOW_PLATFORM_IDENTITY = null;    };

    let androidAuthResumeBusy = false;
    async function resumeAndroidAuth() {
        if (!isAndroidTwa() || androidAuthResumeBusy) return;
        const pending = androidPending();
        if (!pending) return;
        const attempt = ++androidAuthAttempt;
        androidAuthResumeBusy = true;
        try {
            if (pending.indexOf("signin:") === 0 || pending.indexOf("auto:") === 0) {
                const rendezvousId = pending.slice(pending.indexOf(":") + 1);
                const base = String(window.SOW_DATABASE_URL || "/api").replace(/\/$/, "");
                const identity = await pollAndroidPlayGames(
                    base,
                    rendezvousId,
                    pending.indexOf("auto:") === 0 ? 5000 : 30000,
                );
                if (attempt !== androidAuthAttempt) return;
                androidPending(null);
                if (pending.indexOf("auto:") === 0) {
                    const params = new URLSearchParams(window.location.search);
                    clearAndroidAuthParam(params, "sow_playgames_rendezvous");
                }
                if (identity) {
                    window.SOW_PLATFORM_IDENTITY = identity;
                    try {
                        sessionStorage.setItem("sow_playgames_identity", JSON.stringify(identity));
                    } catch {}
                    androidStorage("");
                    emitAuthStateChange();
                } else {
                    emitAuthStateChange();
                }
            } else if (pending === "signout") {
                androidPending(null);
                window.location.reload();
            }
        } finally {
            androidAuthResumeBusy = false;
        }
    }

    window.SOW_signInAndroidPlayGames = function () {
        if (!isAndroidTwa() || window.SOW_isAndroidPlayGamesAuthenticated()) return false;
        let rendezvousId;
        try {
            rendezvousId = crypto.randomUUID().replace(/-/g, "");
        } catch {
            rendezvousId = String(Date.now()) + String(Math.random()).slice(2);
        }
        androidStorage("");
        androidPending("signin:" + rendezvousId);
        window.location.href = "sow://playgames/signin?rendezvous_id=" + encodeURIComponent(rendezvousId);
        return true;
    };

    window.SOW_startAndroidPlayGamesAutoAuth = function () {
        if (!isAndroidTwa() || androidStorage() === ANDROID_ANONYMOUS_MODE) return false;
        androidLoaderReady = true;
        const rendezvousId = new URLSearchParams(window.location.search).get("sow_playgames_rendezvous");
        if (!rendezvousId) return false;
        const pending = androidPending();
        if (pending) {
            if (pending.indexOf("auto:") === 0 && pending.slice("auto:".length) === rendezvousId) {
                requestAndroidSilentAuth();
                return true;
            }
            if (pending.indexOf("auto:") === 0) androidPending(null);
            else return false;
        }
        androidPending("auto:" + rendezvousId);
        requestAndroidSilentAuth();
        return true;
    };

    window.SOW_signOutAndroidPlayGames = function () {
        if (!isAndroidTwa()) return false;
        androidStorage(ANDROID_ANONYMOUS_MODE);
        try {
            sessionStorage.removeItem("sow_playgames_identity");
        } catch {}
        window.SOW_PLATFORM_IDENTITY = null;
        emitAuthStateChange();
        androidPending("signout");
        window.location.href = "sow://playgames/signout";
        // The native screen closes at once, so the page may never see itself hidden and resume.
        window.setTimeout(function () {
            androidPending(null);
            window.location.reload();
        }, 1000);
        return true;
    };

    document.addEventListener("visibilitychange", function () {
        if (document.visibilityState === "visible") resumeAndroidAuth();
    });
    window.addEventListener("pageshow", resumeAndroidAuth);

    function refreshPortalFlags() {
        const portal = isPortalEmbed();
        const site = isSiteEmbed();
        const crazy = isOnCrazyGames();
        const poki = isOnPoki();
        window.SOW_RUNTIME = {
            portal_embed: portal,
            site_embed: site,
            crazygames: crazy,
            poki: poki,
        };
        window.SOW_isSiteEmbed = site;
        window.SOW_isPortalEmbed = portal;
        window.SOW_isOnCrazyGames = crazy;
        window.SOW_isOnPoki = poki;
        if (portal && "serviceWorker" in navigator) {
            navigator.serviceWorker.getRegistrations().then(function (regs) {
                regs.forEach(function (r) {
                    r.unregister();
                });
            });
        }
    }
    window.SOW_refreshPortalFlags = refreshPortalFlags;
    refreshPortalFlags();
    window.SOW_PORTAL_PROGRESS_JSON = null;
    window.SOW_portalAdPause = portalAdPause;
    window.SOW_portalAdResume = portalAdResume;

    window.SOW_portalMuteGameAudio = function () {
        syncWasmAudio();
        document.querySelectorAll("audio,video").forEach(function (el) {
            el.muted = true;
        });
    };

    window.SOW_portalUnmuteGameAudio = function () {
        syncWasmAudio();
        if (window.SOW_PORTAL_MUTE_AUDIO || window.SOW_adPlaying) {
            return;
        }
        document.querySelectorAll("audio,video").forEach(function (el) {
            el.muted = false;
        });
    };

    window.SOW_portalUpdateRoom = function (jsonStr) {
        if (!crazyGamesSdkReady()) {
            return;
        }
        const game = crazyGameApi();
        if (!game || !game.updateRoom) {
            return;
        }
        try {
            const payload = JSON.parse(jsonStr);
            game.updateRoom(payload);
            // Link invites are CrazyGames' own UI: keep their invite button in sync with
            // room joinability. In-game we only surface the room code.
            if (payload.isJoinable && game.showInviteButton && payload.inviteParams) {
                game.showInviteButton(payload.inviteParams);
            } else if (!payload.isJoinable && game.hideInviteButton) {
                game.hideInviteButton();
            }
        } catch (e) {
            console.warn("SOW_portalUpdateRoom parse failed:", e);
        }
    };

    window.SOW_portalLeftRoom = function () {
        if (!crazyGamesSdkReady()) {
            return;
        }
        const game = crazyGameApi();
        if (game && game.leftRoom) {
            game.leftRoom();
        }
        if (game && game.hideInviteButton) {
            game.hideInviteButton();
        }
    };

    window.SOW_portalClearHostPrivatePending = function () {        window.SOW_HOST_PRIVATE_PENDING = false;
    };

    window.SOW_portalClearPendingInvite = function () {        window.SOW_PENDING_INVITE_LOBBY_ID = null;
    };

    function loadPortalProgressFromSdk() {
        window.SOW_PORTAL_PROGRESS_JSON = null;
        if (!isOnCrazyGames() || !crazyGamesSdkReady()) {
            return;
        }
        const data = window.CrazyGames.SDK.data;
        if (!data || !data.getItem) {
            return;
        }
        try {
            const raw = data.getItem(SOW_PROGRESS_KEY);
            if (raw) {
                window.SOW_PORTAL_PROGRESS_JSON = raw;
            }
        } catch (e) {
            console.warn("CrazyGames data.getItem failed:", e);
        }
    }

    window.SOW_portalSaveProgress = function (jsonStr) {
        if (!isOnCrazyGames() || !crazyGamesSdkReady()) {
            return;
        }
        const data = window.CrazyGames.SDK.data;
        if (!data || !data.setItem) {
            return;
        }
        try {
            data.setItem(SOW_PROGRESS_KEY, jsonStr);
        } catch (e) {
            console.warn("SOW_portalSaveProgress failed:", e);
        }
    };

    window.SOW_AUTH_CHANGED = false;
    window.SOW_IDENTITY_SESSION_STATUS = "pending";
    let identityAnonymousPromise = null;
    let identitySdkPromise = null;
    let identityRetryTimer = null;
    let identityRetryDelay = 1000;
    let identityRecoveryGeneration = 0;
    let identityProfileRefreshAttempted = false;

    window.addEventListener("identity:session-state-change", function (event) {
        const status = (event as CustomEvent<{ status?: string }>).detail?.status;
        if (
            typeof status !== "string" ||
            !["refreshing", "retrying", "ready", "reauthentication_required"].includes(status)
        ) return;
        window.SOW_IDENTITY_SESSION_STATUS = status;
        if (status === "ready") {
            identityRetryDelay = 1000;
        }
        if (status === "ready" || status === "reauthentication_required" || status === "refreshing") {
            if (identityRetryTimer) clearTimeout(identityRetryTimer);
            identityRetryTimer = null;
        }
        emitAuthStateChange(status === "ready");
    });

    function isSowIdentityHost() {
        const host = String(window.location.hostname || "").toLowerCase();
        return (
            host === "shadowsofwar.io" ||
            host === "www.shadowsofwar.io" ||
            host === "ptr.shadowsofwar.io" ||
            host === "localhost" ||
            host === "127.0.0.1" ||
            host === "[::1]"
        );
    }

    window.SOW_isSowProductionHost = function () {
        const host = String(window.location.hostname || "").toLowerCase();
        return (
            window.location.protocol === "https:" &&
            (host === "shadowsofwar.io" || host === "www.shadowsofwar.io" || host === "ptr.shadowsofwar.io") &&
            !isAndroidTwa() &&
            !isPortalEmbed()
        );
    };

    function loadIdentitySdk() {
        if (window.sowAuth && typeof window.sowAuth.ensureSession === "function") {
            return Promise.resolve(window.sowAuth);
        }
        if (!identitySdkPromise) {
            const sdkUrl = new URL("/identity-auth.js", window.location.origin);
            sdkUrl.searchParams.set("v", window.SOW_LOCALE_VERSION || window.SOW_BUILD_TS || "0");
            identitySdkPromise = import(sdkUrl.href).then(function () {
                const auth = window.sowAuth;
                if (!auth || typeof auth.ensureSession !== "function") {
                    throw new Error("SOW identity SDK is unavailable.");
                }

                return auth;
            }).catch(function (error) {
                identitySdkPromise = null;
                throw error;
            });
        }
        return identitySdkPromise;
    }

    function scheduleIdentitySessionRetry() {
        if (identityRetryTimer || window.SOW_IDENTITY_SESSION_STATUS === "reauthentication_required") return;
        const delay = identityRetryDelay;
        identityRetryDelay = Math.min(identityRetryDelay * 2, 30000);
        identityRetryTimer = setTimeout(function () {
            identityRetryTimer = null;
            window.SOW_ensureIdentityAnonymousSession().catch(function () {});
        }, delay);
    }

    function failIdentitySession(error) {
        const status = Number(error && error.status || 0);
        window.SOW_IDENTITY_SESSION_STATUS = status === 401 || status === 403
            ? "reauthentication_required"
            : "retrying";
        if (status === 401 || status === 403) {
            try {
                window.localStorage.removeItem("sow_session_token");
                window.localStorage.removeItem("sow_refresh_token");
            } catch {}
        }
        if (window.SOW_IDENTITY_SESSION_STATUS === "retrying" && !(error && error.sessionRetryScheduled)) {
            scheduleIdentitySessionRetry();
        }
        emitAuthStateChange(false);
        throw error;
    }

    function saveIdentitySession(data) {
        if (!data || !data.session_token || !data.account) {
            throw new Error("Identity service returned an incomplete anonymous session.");
        }
        if (!window.sowAuth || typeof window.sowAuth.setSession !== "function") {
            throw new Error("The local sign-in client is unavailable.");
        }
        window.sowAuth.setSession(data.session_token, data.account, data.refresh_token, data.expires_at);
        window.SOW_IDENTITY_SESSION_STATUS = "ready";
        return readIdentitySession();
    }

    window.SOW_ensureIdentityAnonymousSession = function () {
        const existing = readIdentitySession();
        if (!isSowIdentityHost() || isAndroidTwa() || isPortalEmbed()) {
            return Promise.resolve(existing);
        }
        if (identityAnonymousPromise) return identityAnonymousPromise;
        const generation = ++identityRecoveryGeneration;
        window.SOW_IDENTITY_SESSION_STATUS = "restoring";
        const recovery = loadIdentitySdk()
            .then(async function (auth) {
                if (existing.token && existing.accountId) {
                    if (!existing.user) {
                        const error = new Error("Saved SOW identity account data is unreadable.");
                        error.status = 401;
                        throw error;
                    }
                    await auth.ensureSession(identityProfileRefreshAttempted);
                } else {
                    await auth.startAnonymous();
                    await auth.ensureSession();
                }
                if (generation !== identityRecoveryGeneration) return readIdentitySession();
                if (window.SOW_IDENTITY_SESSION_STATUS !== "ready") {
                    window.SOW_IDENTITY_SESSION_STATUS = "ready";
                    emitAuthStateChange();
                }
                identityRetryDelay = 1000;
                if (identityRetryTimer) clearTimeout(identityRetryTimer);
                identityRetryTimer = null;
                return readIdentitySession();
            })
            .catch(function (error) {
                if (generation !== identityRecoveryGeneration) return readIdentitySession();
                return failIdentitySession(error);
            })
            .finally(function () {
                if (identityAnonymousPromise === recovery) identityAnonymousPromise = null;
            });
        identityAnonymousPromise = recovery;
        return recovery;
    };

    window.SOW_refreshIdentitySession = function () {
        if (identityAnonymousPromise) {
            identityProfileRefreshAttempted = true;
            return identityAnonymousPromise;
        }
        if (identityProfileRefreshAttempted) {
            const error = new Error("SOW identity rejected the profile retry; sign in again.");
            error.status = 401;
            if (window.SOW_IDENTITY_SESSION_STATUS !== "reauthentication_required") {
                window.SOW_IDENTITY_SESSION_STATUS = "reauthentication_required";
                emitAuthStateChange(false);
            }
            return Promise.reject(error);
        }
        identityProfileRefreshAttempted = true;
        const generation = ++identityRecoveryGeneration;
        window.SOW_IDENTITY_SESSION_STATUS = "restoring";
        const recovery = loadIdentitySdk()
            .then(function (auth) { return auth.ensureSession(true); })
            .then(function () {
                if (generation !== identityRecoveryGeneration) return readIdentitySession();
                if (window.SOW_IDENTITY_SESSION_STATUS !== "ready") {
                    window.SOW_IDENTITY_SESSION_STATUS = "ready";
                    emitAuthStateChange();
                }
                identityRetryDelay = 1000;
                if (identityRetryTimer) clearTimeout(identityRetryTimer);
                identityRetryTimer = null;
                return readIdentitySession();
            })
            .catch(function (error) {
                if (generation !== identityRecoveryGeneration) return readIdentitySession();
                return failIdentitySession(error);
            })
            .finally(function () {
                if (identityAnonymousPromise === recovery) identityAnonymousPromise = null;
            });
        identityAnonymousPromise = recovery;
        return recovery;
    };

    window.SOW_retryIdentityProfile = function () {
        window.SOW_refreshIdentitySession().catch(function () {});
    };

    window.SOW_identityProfileLoadSucceeded = function () {
        identityProfileRefreshAttempted = false;
    };

    window.SOW_acceptIdentitySession = function (data) {
        const current = readIdentitySession();
        const nextAccountId = String(data && data.account && data.account.account_id || "");
        if (
            current.accountId && nextAccountId && current.accountId !== nextAccountId &&
            !window.confirm("This sign-in belongs to a different SOW identity account. Switch accounts? Your current account's progress stays with that account.")
        ) {
            return false;
        }
        saveIdentitySession(data);
        identityProfileRefreshAttempted = false;
        identityRecoveryGeneration += 1;
        identityAnonymousPromise = null;
        if (identityRetryTimer) clearTimeout(identityRetryTimer);
        identityRetryTimer = null;
        identityRetryDelay = 1000;
        return true;
    };

    function refreshIdentityAccount() {
        const token = readIdentitySession().token;
        if (
            !token ||
            token === identityAccountToken ||
            window.SOW_IDENTITY_SESSION_STATUS !== "ready" ||
            !window.sowAuth ||
            typeof window.sowAuth.getMe !== "function"
        ) {
            return;
        }
        identityAccountToken = token;
        identityAccount = null;
        window.sowAuth.getMe().then(function (account) {
            if (identityAccountToken !== token) return;
            if (!account) {
                identityAccountToken = "";
                return;
            }
            identityAccount = account;
            emitAuthStateChange();
        }).catch(function () {
            console.warn("Account details are temporarily unavailable.");
        });
    }

    function emitAuthStateChange(refreshProfile = true) {
        if (refreshProfile) window.SOW_AUTH_CHANGED = true;
        refreshIdentityAccount();
        try {
            window.dispatchEvent(
                new CustomEvent("identity:auth-state-change", {
                    detail: typeof window.SOW_getAuthState === "function" ? window.SOW_getAuthState() : null,
                }),
            );
        } catch {}
    }

    window.SOW_portalClearAuthChanged = function () {
        window.SOW_AUTH_CHANGED = false;
    };

    async function crazyGamesIdentityFromUser(user) {
        if (!user || !user.username) {
            return null;
        }
        let token = null;
        try {
            if (window.CrazyGames.SDK.user.getUserToken) {
                // One signing key for every call: the SDK caches the token per key.
                token = await window.CrazyGames.SDK.user.getUserToken({ signingKeyType: "IN_GAME_AUTH" });
            }
        } catch (e) {
            console.warn("CrazyGames getUserToken failed:", e);
        }
        return {
            provider: "crazygames",
            displayName: user.username,
            externalId: user.userId || user.id || null,
            avatarUrl: user.profilePictureUrl || null,
            token: token,
        };
    }

    function oauthBase64Url(bytes) {
        let binary = "";
        for (let i = 0; i < bytes.length; i += 1) binary += String.fromCharCode(bytes[i]);
        return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
    }

    function oauthStatePayload(value) {
        return oauthBase64Url(new TextEncoder().encode(JSON.stringify(value)));
    }

    function oauthNonce() {
        const bytes = new Uint8Array(24);
        window.crypto.getRandomValues(bytes);
        return oauthBase64Url(bytes);
    }

    async function oauthPkcePair() {
        const verifierBytes = new Uint8Array(32);
        window.crypto.getRandomValues(verifierBytes);
        const verifier = oauthBase64Url(verifierBytes);
        const digest = await window.crypto.subtle.digest("SHA-256", new TextEncoder().encode(verifier));
        return { verifier: verifier, challenge: oauthBase64Url(new Uint8Array(digest)) };
    }

    let identityOAuthConfigPromise = null;

    function loadIdentityOAuthConfig() {
        if (identityOAuthConfigPromise) return identityOAuthConfigPromise;
        identityOAuthConfigPromise = fetch("/api/auth/oauth/config", {
            headers: { Accept: "application/json" },
        }).then(function (response) {
            return response
                .json()
                .catch(function () {
                    return {};
                })
                .then(function (data) {
                    if (!response.ok || !data.hub_callback || !Array.isArray(data.game_callbacks)) {
                        throw new Error("OAuth callback configuration is unavailable.");
                    }
                    return data;
                });
        });
        return identityOAuthConfigPromise;
    }

    async function sowOAuthRedirectUri() {
        const host = String(window.location.hostname || "").toLowerCase();
        const direct = window.location.origin + "/auth/callback";
        if (host === "localhost" || host === "127.0.0.1" || host === "[::1]") {
            return direct;
        }
        const config = await loadIdentityOAuthConfig();
        if (config.game_callbacks.indexOf(direct) === -1) {
            throw new Error("SOW OAuth callback is not registered for this production host.");
        }
        return direct;
    }

    window.SOW_startIdentityOAuth = async function (provider) {
        const allowed = { google: true, discord: true, twitter: true, meta: true };
        provider = allowed[provider] ? provider : "google";
        try {
            const returnTo = window.location.href.split("#")[0];
            const callbackUri = await sowOAuthRedirectUri();
            const session = window.SOW_getIdentitySession();
            const nonce = oauthNonce();
            const pkce = provider === "twitter" ? await oauthPkcePair() : null;
            const stateObj = {
                returnTo: returnTo,
                provider: provider,
                nonce: nonce,
            };
            const statePayload = oauthStatePayload(stateObj);
            try {
                sessionStorage.setItem("sow_oauth_provider", provider);
            } catch {}
            try {
                sessionStorage.setItem(
                    "sow_oauth_transaction",
                    JSON.stringify({
                        nonce: nonce,
                        provider: provider,
                        accountId: session.accountId || "",
                        redirectUri: callbackUri,
                        codeVerifier: pkce ? pkce.verifier : null,
                    }),
                );
            } catch {}
            const params = new URLSearchParams({ redirect_uri: callbackUri, state: statePayload });
            if (pkce) {
                params.set("code_challenge", pkce.challenge);
                params.set("code_challenge_method", "S256");
            }
            const targetUrl =
                "/api/auth/oauth/login/" +
                encodeURIComponent(provider) +
                "?" +
                params.toString();
            const width = 500;
            const height = 650;
            const left = Math.max(0, Math.round((window.screenX || 0) + ((window.outerWidth || 1000) - width) / 2));
            const top = Math.max(0, Math.round((window.screenY || 0) + ((window.outerHeight || 800) - height) / 2));
            const popup = window.open(
                targetUrl,
                "sow_oauth_popup",
                `width=${width},height=${height},left=${left},top=${top},status=no,toolbar=no,menubar=no`
            );
            if (!popup || popup.closed) {
                window.location.href = targetUrl;
            }
            return true;
        } catch (e) {
            console.warn("IDENTITY login redirect failed:", e);
            try {
                window.dispatchEvent(
                    new CustomEvent("identity:auth-error", {
                        detail: { message: e && e.message ? e.message : "Sign-in is unavailable right now." },
                    }),
                );
            } catch {}
            return false;
        }
    };

    window.SOW_portalShowAuthPrompt = async function () {
        if (isAndroidTwa()) {
            window.SOW_signInAndroidPlayGames();
            return;
        }
        if (crazyGamesSdkReady() && window.CrazyGames.SDK.user && window.CrazyGames.SDK.user.showAuthPrompt) {
            try {
                const user = await window.CrazyGames.SDK.user.showAuthPrompt();
                const identity = await crazyGamesIdentityFromUser(user);
                if (identity) {
                    window.SOW_PLATFORM_IDENTITY = identity;
                    emitAuthStateChange();                }
            } catch (e) {
                console.warn("Auth prompt failed or cancelled:", e);
            }
            return;
        }
        window.SOW_startIdentityOAuth(window.SOW_IDENTITY_PROVIDER || "google");
    };

    window.SOW_signOutIdentity = function () {
        if (isAndroidTwa()) return window.SOW_signOutAndroidPlayGames();
        identityRecoveryGeneration += 1;
        identityAnonymousPromise = null;
        if (identityRetryTimer) clearTimeout(identityRetryTimer);
        identityRetryTimer = null;
        if (window.sowAuth && typeof window.sowAuth.logout === "function") {
            window.sowAuth.logout();
        } else {
            const session = readIdentitySession();
            const refreshToken = window.localStorage.getItem("sow_refresh_token");
            if (session.token || refreshToken) {
                fetch("/api/auth/logout", {
                    method: "POST",
                    keepalive: true,
                    headers: {
                        "Content-Type": "application/json",
                        ...(session.token ? { Authorization: "Bearer " + session.token } : {}),
                    },
                    body: JSON.stringify({ refresh_token: refreshToken }),
                }).catch(function () {});
            }
            try {
                window.localStorage.removeItem("sow_session_token");
                window.localStorage.removeItem("sow_user_data");
                window.localStorage.removeItem("sow_refresh_token");
            } catch {}
        }
        window.SOW_IDENTITY_SESSION_STATUS = "signed_out";
        identityProfileRefreshAttempted = false;
        if (window.SOW_PLATFORM_IDENTITY && window.SOW_PLATFORM_IDENTITY.provider === "sow") {
            window.SOW_PLATFORM_IDENTITY = null;
        }
        emitAuthStateChange();
        window.location.reload();
        return true;
    };

    window.SOW_portalSignOut = function () {
        if (isAndroidTwa()) {
            window.SOW_signOutAndroidPlayGames();
        } else {
            window.SOW_signOutIdentity();
        }
    };

    window.addEventListener("message", function (event) {
        if (event.origin !== window.location.origin) return;
        if (event.data && event.data.type === "sow:oauth-success" && event.data.session) {
            window.SOW_acceptIdentitySession(event.data.session);
        }
    });

    // Block list cache for conduct enforcement (profiles/search filtering).
    // Loaded at boot when an anonymous identity exists; refreshed on report.
    window.SOW_BLOCKED_IDS = [];
    function sowLoadBlocks() {
        try {
            const accountId = window.localStorage.getItem("sow_account_id");
            const secret = window.localStorage.getItem("sow_account_secret");
            if (!accountId || !secret) return;
            const base = String(window.SOW_DATABASE_URL || "/api").replace(/\/$/, "");
            fetch(base + "/profile/anonymous/blocks", {
                method: "POST",
                headers: { "Content-Type": "application/json", Accept: "application/json" },
                body: JSON.stringify({ account_id: accountId, auth_secret: secret }),
            })
                .then(function (res) {
                    if (!res.ok) throw new Error("blocks unavailable");
                    return res.json();
                })
                .then(function (data) {
                    window.SOW_BLOCKED_IDS = Array.isArray(data.blocked_ids) ? data.blocked_ids : [];
                })
                .catch(function (e) {
                    console.warn("Block list load failed:", e);
                });
        } catch (e) {
            console.warn("Block list load failed:", e);
        }
    }

    window.SOW_isBlockedId = function (id) {
        if (!id) return false;
        return (window.SOW_BLOCKED_IDS || []).indexOf(String(id)) !== -1;
    };

    try {
        if (document.readyState === "loading") {
            document.addEventListener("DOMContentLoaded", sowLoadBlocks);
        } else {
            sowLoadBlocks();
        }
    } catch {}

    window.SOW_LINK_PROMPT_RESPONSE = null;
    window.SOW_portalShowAccountLinkPrompt = async function () {
        if (
            !crazyGamesSdkReady() ||
            !window.CrazyGames.SDK.user ||
            !window.CrazyGames.SDK.user.showAccountLinkPrompt
        ) {
            return;
        }
        try {
            const res = await window.CrazyGames.SDK.user.showAccountLinkPrompt();
            window.SOW_LINK_PROMPT_RESPONSE = res.response; // "yes" or "no"
        } catch (e) {
            console.warn("Account link prompt failed:", e);
            window.SOW_LINK_PROMPT_RESPONSE = "error";
        }
    };

    window.SOW_portalClearAccountLinkPrompt = function () {
        window.SOW_LINK_PROMPT_RESPONSE = null;
    };

    window.SOW_portalConsumeBootIntent = function () {
        window.SOW_PENDING_INVITE_LOBBY_ID = null;
        window.SOW_HOST_PRIVATE_PENDING = false;
        if (!crazyGamesSdkReady()) {
            return;
        }
        const game = crazyGameApi();
        if (!game) {
            return;
        }
        const coldInvite = parseInviteLobbyId(game.inviteParams);
        if (coldInvite !== null) {            queueInviteLobbyId(coldInvite);
            return;
        }
        if (game.isInstantMultiplayer) {            window.SOW_HOST_PRIVATE_PENDING = true;
        }
    };

    window.SOW_initPortalSdk = async function () {
        if (!isOnCrazyGames()) {
            return;
        }
        if (!(window.CrazyGames && window.CrazyGames.SDK && window.CrazyGames.SDK.init)) {
            console.warn("CrazyGames SDK script not loaded");
            return;
        }
        try {
            await window.CrazyGames.SDK.init();
            refreshPortalFlags();

            if (crazyGamesSdkReady() && window.CrazyGames.SDK.user) {
                try {
                    if (window.CrazyGames.SDK.user.isUserAccountAvailable) {
                        const user = await window.CrazyGames.SDK.user.getUser();
                        const identity = await crazyGamesIdentityFromUser(user);
                        if (identity) {
                            window.SOW_PLATFORM_IDENTITY = identity;
                            emitAuthStateChange();                        }
                    }
                    if (window.CrazyGames.SDK.user.addAuthListener) {
                        window.CrazyGames.SDK.user.addAuthListener(async function (u) {
                            const identity = await crazyGamesIdentityFromUser(u);
                            if (identity) {
                                window.SOW_PLATFORM_IDENTITY = identity;
                                emitAuthStateChange();                            }
                        });
                    }
                } catch (e) {
                    console.warn("CrazyGames getUser failed:", e);
                }
            }

            if (crazyGamesSdkReady() && window.CrazyGames.SDK.ad && window.CrazyGames.SDK.ad.hasAdblock) {
                try {
                    window.SOW_hasAdblock = await window.CrazyGames.SDK.ad.hasAdblock();                } catch (e) {
                    console.warn("CrazyGames hasAdblock failed:", e);
                }
            }

            if (crazyGamesSdkReady()) {
                const game = crazyGameApi();
                if (game && game.settings) {
                    applyGameSettings(game.settings);
                }
                if (game && game.addSettingsChangeListener) {
                    game.addSettingsChangeListener(applyGameSettings);
                }
                installJoinRoomListener();
                installInviteLinkHappytime();
                window.SOW_portalConsumeBootIntent();
                loadPortalProgressFromSdk();
            }
        } catch (e) {
            console.warn("CrazyGames SDK init failed:", e);
        }
    };

    // CrazyGames expects gameplayStart/gameplayStop in strict pairs. Boot and
    // menu routes call stop without a match; those calls must not reach the
    // SDK or request a midgame ad before the player has played.
    let cgGameplayActive = false;

    window.SOW_portalGameplayStart = function (isRetry) {
        if (isSiteEmbed() || window.SOW_adPlaying || cgGameplayActive) {
            return;
        }
        // Off-portal (site or standalone embed): no CrazyGames machinery.
        if (!isOnCrazyGames()) {
            return;
        }
        if (!crazyGamesSdkReady()) {
            if (!isRetry) {
                requestAnimationFrame(function () {
                    window.SOW_portalGameplayStart(true);
                });
            } else {
                console.warn("CrazyGames SDK still not ready on gameplayStart retry.");
            }
            return;
        }
        const game = crazyGameApi();
        if (game) {
            cgGameplayActive = true;
            if (game.gameplayStart) {
                game.gameplayStart();
            } else if (game.play) {
                game.play();
            }
        }
    };

    function portalAdsEnabled() {
        return window.SOW_ENABLE_PORTAL_ADS === true;
    }

    // Set once CrazyGames reports that this session serves no ads (Basic
    // Launch, ad blocker). Rewarded buttons then disappear instead of staying
    // clickable without effect.
    let cgAdsUnavailable = false;

    // Rewarded offers turn on by themselves once CrazyGames has actually
    // played an ad (Full Launch). During Basic Launch every request answers
    // adsDisabled, so the offer never shows a button without effect.
    const CG_ADS_SERVED_KEY = "sow_cg_ads_served";
    let cgAdsServed = false;
    try {
        cgAdsServed = window.localStorage.getItem(CG_ADS_SERVED_KEY) === "1";
    } catch (_) {}

    function noteAdServed() {
        cgAdsServed = true;
        try {
            window.localStorage.setItem(CG_ADS_SERVED_KEY, "1");
        } catch (_) {}
    }

    function noteAdError(error) {
        const code = error && typeof error === "object" ? String(error.code || "") : String(error || "");
        if (code === "adsDisabled" || code === "adblock") {
            cgAdsUnavailable = true;
        }
        if (code === "adsDisabled") {
            cgAdsServed = false;
            try {
                window.localStorage.removeItem(CG_ADS_SERVED_KEY);
            } catch (_) {}
        }
    }

    function requestCrazyGamesMidgameAd() {
        if (!portalAdsEnabled() || cgAdsUnavailable || !crazyGamesSdkReady() || window.SOW_adPlaying) {
            return;
        }
        const ad = window.CrazyGames.SDK.ad;
        if (!ad || !ad.requestAd) {
            return;
        }
        const callbacks = {
            adStarted: function () {
                noteAdServed();
                portalAdPause();
            },
            adFinished: function () {
                portalAdResume();
            },
            adError: function (error) {
                noteAdError(error);
                console.warn("CrazyGames midgame ad error:", error);
                portalAdResume();
            },
        };
        try {
            ad.requestAd("midgame", callbacks);
        } catch (e) {
            console.warn("CrazyGames requestAd failed:", e);
        }
    }

    function rewardedAdsEnabled() {
        return (
            isOnCrazyGames() &&
            portalAdsEnabled() &&
            cgAdsServed &&
            !cgAdsUnavailable &&
            window.SOW_hasAdblock !== true &&
            crazyGamesSdkReady() &&
            !!(window.CrazyGames.SDK.ad && window.CrazyGames.SDK.ad.requestAd)
        );
    }

    window.SOW_portalRewardedAvailable = function () {
        return rewardedAdsEnabled() && !window.SOW_adPlaying;
    };

    // Resolves true only after CrazyGames reports adFinished.
    window.SOW_portalRewardedBreak = function () {
        if (!window.SOW_portalRewardedAvailable()) {
            return Promise.resolve(false);
        }
        return new Promise(function (resolve) {
            let settled = false;
            const settle = function (value) {
                if (settled) {
                    return;
                }
                settled = true;
                portalAdResume();
                resolve(value);
            };
            try {
                window.CrazyGames.SDK.ad.requestAd("rewarded", {
                    adStarted: function () {
                        portalAdPause();
                    },
                    adFinished: function () {
                        settle(true);
                    },
                    adError: function (error) {
                        noteAdError(error);
                        console.warn("CrazyGames rewarded ad error:", error);
                        settle(false);
                    },
                });
            } catch (e) {
                console.warn("CrazyGames rewarded requestAd failed:", e);
                settle(false);
            }
        });
    };

    // A CrazyGames midgame ad belongs between levels or stages, so only a match that
    // ended on its own requests one. Leaving early never does.
    window.SOW_portalGameplayStop = function (reason?: string) {
        if (!cgGameplayActive) {
            return;
        }
        cgGameplayActive = false;
        if (crazyGamesSdkReady()) {
            const game = crazyGameApi();
            if (game) {
                if (game.gameplayStop) {
                    game.gameplayStop();
                } else if (game.pause) {
                    game.pause();
                }
            }
            if (reason === "match_ended") {
                requestCrazyGamesMidgameAd();
            }
        }
    };

    window.SOW_portalLoadStart = function () {
        if (isSiteEmbed()) {
            return;
        }
        if (typeof PokiSDK !== "undefined" && PokiSDK.loadStart) {
            PokiSDK.loadStart();
        }
        if (!crazyGamesSdkReady()) {
            return;
        }
        const game = crazyGameApi();
        if (!game) {
            return;
        }
        if (game.loadingStart) {
            game.loadingStart();
        } else if (game.sdkGameLoadingStart) {
            game.sdkGameLoadingStart();
        }
    };

    window.SOW_portalLoadStop = function () {
        if (typeof PokiSDK !== "undefined" && PokiSDK.loadStop) {
            PokiSDK.loadStop();
        }
        if (!crazyGamesSdkReady()) {
            return;
        }
        const game = crazyGameApi();
        if (!game) {
            return;
        }
        if (game.loadingStop) {
            game.loadingStop();
        } else if (game.sdkGameLoadingStop) {
            game.sdkGameLoadingStop();
        }
    };

    window.SOW_portalHappytime = function () {
        triggerHappytime();
    };

    document.addEventListener(
        "keydown",
        function (e) {
            if (isSiteEmbed() || !document.fullscreenElement) {
                return;
            }
            if ((e.ctrlKey || e.metaKey) && (e.key === "w" || e.key === "W")) {
                e.preventDefault();
            }
        },
        true,
    );

    // CrazyGames common fixes: block page scroll and browser context menu outside the canvas.
    window.addEventListener(
        "wheel",
        function (e) {
            // The menu and HUD own their internal scrolling (Store, Profile, Dev Tools, Rankings, etc.).
            // Only suppress wheel scrolling while the fullscreen game surface is active.
            if (
                e.target &&
                e.target.closest &&
                e.target.closest("#sow-menu, #sow-hud, #sow-hud-dev-layer, .sow-hud__sheet")
            ) {
                return;
            }
            e.preventDefault();
        },
        { passive: false },
    );

    document.addEventListener("contextmenu", function (e) {
        if (e.target && e.target.id === "blade") {
            return;
        }
        e.preventDefault();
    });

    document.addEventListener(
        "keydown",
        function (e) {
            if (e.key !== "ArrowUp" && e.key !== "ArrowDown" && e.key !== " ") {
                return;
            }
            const tag = e.target && e.target.tagName;
            if (tag === "INPUT" || tag === "TEXTAREA" || (e.target && e.target.isContentEditable)) {
                return;
            }
            e.preventDefault();
        },
        true,
    );

    enforceCrazyGamesSitelock();
})();
