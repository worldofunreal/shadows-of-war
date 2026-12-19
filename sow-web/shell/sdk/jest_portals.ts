// Minimal Jest runtime bridge. This file is copied to the Jest artifact as
// sdk/store_portals.js; it intentionally contains no account, store,
// CrazyGames, or Poki integration. Jest has no ads: this bridge never
// pauses for commercial breaks and never calls gameplayStart/Stop style ad
// hooks.
(function () {
    "use strict";

    let sdkInitPromise = null;
    let loadingFinished = false;
    let sdkReady = false;
    let entrySource = null;
    let firstMilestonePending = false;
    let firstMilestoneMarked = false;
    const progressKey = "sow_player_progress";
    const tutorialCheckpointKey = "sow_tutorial_checkpoint";
    const loginKey = tutorialCheckpointKey + ":login";
    // The guest who last played on this device, for logins started by Jest's own prompts.
    const guestKey = tutorialCheckpointKey + ":guest";
    // Only an explicit login may move a guest's data to a different player.
    let activePlayerId = null;
    let keepExistingProfile = false;
    let keepExistingCheckpoint = false;
    const ENTRY_SOURCE_TYPES = [
        "explore",
        "home",
        "profile",
        "chat",
        "notification",
        "jest_ad",
        "external_ad",
        "referral",
        "direct",
        "unknown",
    ];
    const SOURCE_ATTRIBUTED_EVENTS = new Set([
        "boot_start",
        "tutorial_start",
        "tutorial_step",
        "matchmaking_joined",
        "matchmaking_cancelled",
        "lobby_joined",
        "lobby_join_failed",
        "match_loading_start",
        "match_exit",
        "campaign_episode_complete",
        "match_started_client",
        "match_ended_client",
    ]);
    const FIRST_MILESTONE_EVENTS = new Set([
        "tutorial_start",
        "campaign_episode_complete",
        "match_started_client",
        "match_ended_client",
    ]);

    // D1-D7 re-engagement sequence (launch checklist: at least one per day
    // once the user is registered). Stable identifiers make re-scheduling
    // idempotent: scheduling the same identifier replaces the old one. Copy
    // points at mechanics that resolve on return (daily missions reset each
    // UTC day, weekly free heroes, crowns toward heroes); Fund rule: <= 100
    // chars and an approved image (assetReference) on every notification.
    // Approved image from the Jest console image library (Manage images).
    // Must stay an approved image reference in the game image library.
    const NOTIFICATION_ASSET_REFERENCE = "sow-splash-mobile";
    const REENGAGE = [
        {
            id: "sow_reengage_d0",
            days: 0,
            body: "Your next battle is ready. Claim new territory before your rivals do.",
            cta: "Play now",
        },
        {
            id: "sow_reengage_d1",
            days: 1,
            body: "New daily missions are live. Win crowns and gems in today's battles.",
            cta: "Play now",
        },
        {
            id: "sow_reengage_d2",
            days: 2,
            body: "Earn crowns every match and unlock a new hero for your next battle.",
            cta: "Play now",
        },
        {
            id: "sow_reengage_d3",
            days: 3,
            body: "Fresh daily missions are waiting, with crowns toward your next hero.",
            cta: "Play now",
        },
        {
            id: "sow_reengage_d4",
            days: 4,
            body: "This week's free heroes are ready. Take one into battle today.",
            cta: "Play now",
        },
        {
            id: "sow_reengage_d5",
            days: 5,
            body: "New daily missions are live. Finish one and claim your rewards.",
            cta: "Play now",
        },
        {
            id: "sow_reengage_d6",
            days: 6,
            body: "Win a match today and level up your favorite hero.",
            cta: "Play now",
        },
        {
            id: "sow_reengage_d7",
            days: 7,
            body: "Daily missions reset today. Crowns and gems are waiting to be earned.",
            cta: "Play now",
        },
    ];

    function jestSdk() {
        return window.JestSDK || null;
    }

    function safeLocalGet(key) {
        try {
            return window.localStorage.getItem(key);
        } catch {
            return null;
        }
    }

    function safeLocalSet(key, value) {
        try {
            window.localStorage.setItem(key, value);
            return true;
        } catch {}
        return false;
    }

    function safeLocalRemove(key) {
        try {
            window.localStorage.removeItem(key);
        } catch {}
    }

    function progressKeyFor(playerId) {
        return progressKey + ":jest:" + encodeURIComponent(playerId);
    }

    function checkpointKeyFor(playerId) {
        return tutorialCheckpointKey + ":jest:" + encodeURIComponent(playerId);
    }

    function platformGet(key) {
        const sdk = jestSdk();
        if (!sdkReady || !sdk || !sdk.data || typeof sdk.data.get !== "function") return null;
        try {
            const value = sdk.data.get(key);
            return typeof value === "string" && value ? value : null;
        } catch {
            return null;
        }
    }

    function platformSet(key, value) {
        const sdk = jestSdk();
        if (!sdkReady || !sdk || !sdk.data || typeof sdk.data.set !== "function") return;
        try {
            sdk.data.set(key, value);
        } catch (error) {
            console.warn("Jest user data write failed:", error);
        }
    }

    function loadPlayerProgress() {
        const player = currentPlayer();
        if (!player || typeof player.playerId !== "string" || !player.playerId) {
            window.SOW_PORTAL_PROGRESS_JSON = null;
            return;
        }
        const key = progressKeyFor(player.playerId);
        // Jest user data follows the player across devices; localStorage is
        // the fallback when the SDK store is unavailable or empty.
        activePlayerId = player.playerId;
        const progress = platformProgress() || safeLocalGet(key);
        window.SOW_PORTAL_PROGRESS_JSON = progress;
    }

    function platformProgress() {
        return platformGet(progressKey);
    }

    function savePlatformProgress(json) {
        if (!json) return;
        platformSet(progressKey, json);
    }

    function checkpointTime(raw) {
        try {
            const entry = JSON.parse(raw);
            if (entry?.episode_id === "deploy_ffa" && (entry.version ?? 1) === 1 &&
                typeof entry.leader_id === "string" && Array.isArray(entry.learned) &&
                Number.isFinite(entry.updated_at)) return entry.updated_at;
        } catch {}
        return -1;
    }

    window.SOW_loadTutorialCheckpoint = function () {
        const id = currentPlayer()?.playerId;
        if (!id || id !== activePlayerId) return null;
        const remote = platformGet(tutorialCheckpointKey);
        const local = safeLocalGet(checkpointKeyFor(id));
        const remoteTime = checkpointTime(remote), localTime = checkpointTime(local);
        if (remoteTime < 0 && localTime < 0) return null;
        if (localTime > remoteTime) {
            platformSet(tutorialCheckpointKey, local);
            return local;
        }
        if (local !== remote) safeLocalSet(checkpointKeyFor(id), remote);
        return remote;
    };

    window.SOW_saveTutorialCheckpoint = function (json) {
        const id = currentPlayer()?.playerId;
        if (!id || id !== activePlayerId || keepExistingCheckpoint || checkpointTime(json) < 0) return;
        safeLocalSet(checkpointKeyFor(id), json);
        platformSet(tutorialCheckpointKey, json);
        noteGuest();
    };

    function noteGuest() {
        const player = currentPlayer();
        if (!player?.playerId || player.registered !== false) return;
        const token = Array.from(window.crypto.getRandomValues(new Uint32Array(4))).join("-");
        safeLocalSet(guestKey, JSON.stringify({ token, started: Date.now(), guest: player.playerId }));
    }

    // Jest's timed login prompts finish over SMS and reopen the app without our token
    // (Jest #12: "Logged in mid tutorial, had to entirely restart"). A guest who played
    // here minutes ago and returns registered as another player is that same person.
    function resumePlatformLogin() {
        const player = currentPlayer();
        let recent = null;
        try { recent = JSON.parse(safeLocalGet(guestKey)); } catch {}
        if (!player?.registered || !player.playerId || !recent?.guest || !recent.token) return;
        safeLocalRemove(guestKey);
        if (recent.guest === player.playerId) return; // a new registration keeps the guest's id
        safeLocalSet(loginKey, JSON.stringify(recent));
        resumeLogin(recent.token);
    }

    window.SOW_clearTutorialCheckpoint = function () {
        const id = currentPlayer()?.playerId;
        if (!id || id !== activePlayerId || keepExistingCheckpoint) return;
        safeLocalRemove(checkpointKeyFor(id));
        platformSet(tutorialCheckpointKey, "");
    };

    // Jest can return to this page or start a new one. Carry only a one-use
    // correlation token through the platform, never a profile or account secret.
    function resumeLogin(token, previous) {
        const player = currentPlayer();
        let pending = previous;
        if (!pending) {
            try { pending = JSON.parse(safeLocalGet(loginKey)); } catch {}
        }
        if (!token || !pending || pending.token !== token || !player?.registered || !player.playerId) return;
        safeLocalRemove(loginKey);
        safeLocalRemove(guestKey);
        if (Date.now() - pending.started > 15 * 60 * 1000) return;
        const id = player.playerId;
        const guest = pending.guest;
        const progress = safeLocalGet(progressKeyFor(guest)) || pending.progress;
        const checkpoint = safeLocalGet(checkpointKeyFor(guest)) || pending.checkpoint;
        activePlayerId = id;
        const existing = platformProgress() || safeLocalGet(progressKeyFor(id));
        const saved = window.SOW_loadTutorialCheckpoint();
        // On a live return the engine still has the guest's profile in memory.
        // Don't let its next autosave replace a different registered profile.
        keepExistingProfile = Boolean(previous && existing && existing !== progress && id !== guest);
        keepExistingCheckpoint = Boolean(previous && saved && saved !== checkpoint && id !== guest);
        if (!existing && progress) window.SOW_portalSaveProgress(progress);
        if (!saved && checkpoint) window.SOW_saveTutorialCheckpoint(checkpoint);
        if (existing) window.SOW_PORTAL_PROGRESS_JSON = existing;
        if (guest !== id && checkpoint && (saved === checkpoint || !saved) &&
            safeLocalGet(checkpointKeyFor(id)) === checkpoint) {
            safeLocalRemove(checkpointKeyFor(guest));
        }
    }

    function currentPlayer() {
        const sdk = jestSdk();
        if (!sdk || typeof sdk.getPlayer !== "function") return null;
        try {
            return sdk.getPlayer() || null;
        } catch {
            return null;
        }
    }

    function scheduleReengagement() {
        const sdk = jestSdk();
        if (!sdk || !sdk.notifications || typeof sdk.notifications.scheduleNotification !== "function")
            return;
        const player = currentPlayer();
        // The platform discards guest notifications; only registered users qualify.
        if (!player || !player.registered) return;
        REENGAGE.forEach(function (item) {
            try {
                sdk.notifications.scheduleNotification({
                    body: item.body,
                    ctaText: item.cta,
                    identifier: item.id,
                    priority: "medium",
                    scheduledInDays: item.days,
                    entryPayload: { source: item.id },
                    ...(NOTIFICATION_ASSET_REFERENCE ? { assetReference: NOTIFICATION_ASSET_REFERENCE } : {}),
                });
            } catch {}
        });
    }

    function refreshEntrySource() {
        const sdk = jestSdk();
        if (!sdk || typeof sdk.getEntrySource !== "function") return;
        try {
            const source = sdk.getEntrySource();
            entrySource = source && ENTRY_SOURCE_TYPES.includes(source.type) ? source.type : "unknown";
        } catch {
            entrySource = "unknown";
        }
    }

    function markFirstMilestone() {
        firstMilestonePending = true;
        if (firstMilestoneMarked || !sdkReady) return;
        const sdk = jestSdk();
        if (!sdk || typeof sdk.markFirstMilestone !== "function") return;
        try {
            sdk.markFirstMilestone();
            firstMilestoneMarked = true;
            firstMilestonePending = false;
        } catch (error) {
            console.warn("Jest first milestone could not be marked:", error);
        }
    }

    function refreshPortalFlags() {
        window.SOW_RUNTIME = {
            portal_embed: true,
            site_embed: false,
            crazygames: false,
            poki: false,
            jest: true,
        };
        window.SOW_isSiteEmbed = false;
        window.SOW_isPortalEmbed = function () {
            return true;
        };
        window.SOW_isOnCrazyGames = function () {
            return false;
        };
        window.SOW_isOnPoki = function () {
            return false;
        };
        window.SOW_isOnJest = function () {
            return true;
        };
        window.SOW_DISABLE_CHAT = true;
        window.SOW_PORTAL_PROGRESS_JSON = null;
        syncPlatformIdentity();
    }

    function syncPlatformIdentity() {
        const player = currentPlayer();
        if (player && player.playerId) {
            window.SOW_PLATFORM_IDENTITY = {
                provider: "jest",
                displayName: player.username || "Player",
                username: player.username || null,
                externalId: player.playerId,
                registered: player.registered === true,
                avatarUrl: player.avatarUrl || null,
                token: null,
            };
        } else {
            window.SOW_PLATFORM_IDENTITY = null;
        }
    }

    function syncEngineAudio() {
        if (window.SOW_audio && typeof window.SOW_audio.syncPortalMute === "function") {
            try {
                window.SOW_audio.syncPortalMute();
            } catch {}
        }
    }

    function muteGameAudio() {
        window.SOW_PORTAL_MUTE_AUDIO = true;
        syncEngineAudio();
        document.querySelectorAll("audio,video").forEach(function (el) {
            el.muted = true;
        });
    }

    function unmuteGameAudio() {
        window.SOW_PORTAL_MUTE_AUDIO = false;
        syncEngineAudio();
        if (window.SOW_adPlaying) return;
        document.querySelectorAll("audio,video").forEach(function (el) {
            el.muted = false;
        });
    }

    window.SOW_REFRESH_JEST_FLAGS = refreshPortalFlags;
    window.SOW_refreshPortalFlags = refreshPortalFlags;
    window.SOW_PORTAL_PROGRESS_JSON = null;
    window.SOW_PLATFORM_IDENTITY = null;
    window.SOW_AUTH_CHANGED = false;
    window.SOW_PENDING_INVITE_LOBBY_ID = null;
    window.SOW_HOST_PRIVATE_PENDING = false;
    window.SOW_PORTAL_MUTE_AUDIO = false;
    window.SOW_adPlaying = false;
    window.SOW_DISABLE_CHAT = true;
    window.SOW_BLOCKED_IDS = [];

    window.SOW_isAndroidTwa = function () {
        return false;
    };

    window.SOW_portalMuteGameAudio = muteGameAudio;
    window.SOW_portalUnmuteGameAudio = unmuteGameAudio;
    // No ads on Jest: pause/resume exist only so shared callers stay safe.
    window.SOW_portalAdPause = function () {};
    window.SOW_portalAdResume = function () {};
    window.SOW_portalConsumeBootIntent = function () {};
    window.SOW_portalClearPendingInvite = function () {
        window.SOW_PENDING_INVITE_LOBBY_ID = null;
    };
    window.SOW_portalClearHostPrivatePending = function () {
        window.SOW_HOST_PRIVATE_PENDING = false;
    };
    window.SOW_portalUpdateRoom = function () {};
    window.SOW_portalLeftRoom = function () {};
    window.SOW_portalHappytime = function () {};
    window.SOW_portalSaveProgress = function (json) {
        const player = currentPlayer();
        if (keepExistingProfile || !player?.playerId || player.playerId !== activePlayerId) return;
        window.SOW_PORTAL_PROGRESS_JSON = String(json || "");
        if (player && typeof player.playerId === "string" && player.playerId) {
            safeLocalSet(progressKeyFor(player.playerId), window.SOW_PORTAL_PROGRESS_JSON);
        }
        savePlatformProgress(window.SOW_PORTAL_PROGRESS_JSON);
    };
    window.SOW_portalClearAuthChanged = function () {
        window.SOW_AUTH_CHANGED = false;
    };

    function menuIdleOnHome() {
        if (!document.querySelector("[data-screen-panel='home']")) return false;
        return !document.querySelector(
            "[data-menu-overlay], [data-celebration-continue], [data-celebration-title], [data-reward-double]",
        );
    }

    // Registration is asked by the menu's save-progress card
    // (main_menu.save-progress.ts); this only refreshes the D1-D7 schedule.
    function noteRegistrationMoment(name) {
        // Same identifiers replace the old schedule, so D1-D7 restart from the latest match.
        if (name === "campaign_episode_complete" || name === "match_ended_client") scheduleReengagement();
    }

    // Registration entry point for the menu (settings save-progress button).
    // Uses the platform default popup; resolves immediately when registered.
    window.SOW_jestLogin = function (source) {
        const sdk = jestSdk();
        if (!sdk || typeof sdk.login !== "function") return Promise.resolve();
        const player = currentPlayer();
        if (!sdkReady || !player || player.registered !== false) return Promise.resolve();
        const token = Array.from(window.crypto.getRandomValues(new Uint32Array(4))).join("-");
        const pending = { token, started: Date.now(), guest: player.playerId };
        safeLocalSet(loginKey, JSON.stringify(pending));
        const snapshot = {
            ...pending,
            progress: window.SOW_PORTAL_PROGRESS_JSON,
            checkpoint: window.SOW_loadTutorialCheckpoint(),
        };
        const done = function () {
            const player = currentPlayer();
            syncPlatformIdentity();
            if (!player?.registered) {
                safeLocalRemove(loginKey);
                return;
            }
            signedPlayer = null;
            signedPlayerAt = 0;
            resumeLogin(token, snapshot);
            window.SOW_AUTH_CHANGED = true;
            try {
                if (typeof window.dispatchEvent === "function" && typeof window.Event === "function") {
                    window.dispatchEvent(new window.Event("sow:platform-identity-changed"));
                }
            } catch {}
            scheduleReengagement();
        };
        try {
            return Promise.resolve(
                sdk.login({ entryPayload: { tutorialLogin: token, source: typeof source === "string" ? source : "settings_save_progress" } }),
            ).then(
                done,
                done,
            );
        } catch {
            return Promise.resolve();
        }
    };

    // Gem shop. Jest owns checkout; our server verifies the signed payloads,
    // grants gems to the player's anonymous account, and only then do we
    // completePurchase. Incomplete purchases are retried on every start.
    const SIGNED_PLAYER_MAX_AGE_MS = 60 * 60 * 1000;
    let signedPlayer = null;
    let signedPlayerAt = 0;
    let recoveringPurchases = null;

    function storeApi(path) {
        return String(window.SOW_DATABASE_URL || "/api").replace(/\/$/, "") + path;
    }

    function anonymousCreds() {
        const id = safeLocalGet("sow_account_id");
        const secret = safeLocalGet("sow_account_secret");
        return id && secret ? { account_id: id, auth_secret: secret } : null;
    }

    async function playerSigned() {
        const sdk = jestSdk();
        if (!sdkReady || !sdk || typeof sdk.getPlayerSigned !== "function") return null;
        if (signedPlayer && Date.now() - signedPlayerAt < SIGNED_PLAYER_MAX_AGE_MS) return signedPlayer;
        const result = await sdk.getPlayerSigned();
        signedPlayer = result && typeof result.playerSigned === "string" ? result.playerSigned : null;
        signedPlayerAt = Date.now();
        return signedPlayer;
    }

    // Returns the purchase tokens the server granted (now or before).
    async function deliverPurchases(signedPayload) {
        const creds = anonymousCreds();
        const token = await playerSigned();
        if (!creds || !token) throw new Error("store identity unavailable");
        const response = await fetch(storeApi("/store/jest/purchases"), {
            method: "POST",
            headers: {
                "Content-Type": "application/json",
                Accept: "application/json",
                "X-Platform-Auth": token,
            },
            body: JSON.stringify({
                account_id: creds.account_id,
                auth_secret: creds.auth_secret,
                purchase_signed: signedPayload,
            }),
        });
        if (!response.ok) throw new Error("purchase delivery failed: " + response.status);
        const body = await response.json();
        return Array.isArray(body && body.purchase_tokens) ? body.purchase_tokens : [];
    }

    async function completeDelivered(tokens) {
        const sdk = jestSdk();
        for (const purchaseToken of tokens) {
            try {
                await sdk.payments.completePurchase({ purchaseToken: purchaseToken });
            } catch (error) {
                console.warn("Jest completePurchase failed; it will be retried:", error);
            }
        }
    }

    function paymentsReady() {
        const sdk = jestSdk();
        return !!(sdkReady && sdk && sdk.payments && typeof sdk.payments.beginPurchase === "function");
    }

    function recoverPurchases() {
        if (recoveringPurchases) return recoveringPurchases;
        const sdk = jestSdk();
        if (!paymentsReady() || typeof sdk.payments.getIncompletePurchases !== "function")
            return Promise.resolve(0);
        recoveringPurchases = (async function () {
            let delivered = 0;
            for (let page = 0; page < 10; page += 1) {
                const result = await sdk.payments.getIncompletePurchases();
                const purchases = (result && result.purchases) || [];
                // Without the account yet, the menu retries once it exists.
                if (!purchases.length || !result.purchasesSigned || !anonymousCreds()) break;
                const tokens = await deliverPurchases(result.purchasesSigned);
                await completeDelivered(tokens);
                delivered += tokens.length;
                if (!result.hasMore || !tokens.length) break;
            }
            return delivered;
        })()
            .catch(function (error) {
                console.warn("Jest purchase recovery failed:", error);
                return 0;
            })
            .finally(function () {
                recoveringPurchases = null;
            });
        return recoveringPurchases;
    }

    window.SOW_jestStore = {
        available: paymentsReady,
        // Server ladder filtered to the SKUs live in the Jest console.
        loadCatalog: async function () {
            if (!paymentsReady()) return [];
            const sdk = jestSdk();
            const [catalog, products] = await Promise.all([
                fetch(storeApi("/store/catalog?portal=jest"), { headers: { Accept: "application/json" } }).then(
                    function (response) {
                        if (!response.ok) throw new Error("catalog unavailable");
                        return response.json();
                    },
                ),
                sdk.payments.getProducts(),
            ]);
            const live = new Map(
                (Array.isArray(products) ? products : []).map(function (product) {
                    return [product && product.sku, product];
                }),
            );
            return ((catalog && catalog.gem_bundles) || [])
                .filter(function (bundle) {
                    return live.has(bundle.product_id);
                })
                .map(function (bundle) {
                    const product = live.get(bundle.product_id);
                    let priceLabel = "";
                    try {
                        priceLabel = new Intl.NumberFormat(undefined, {
                            style: "currency",
                            currency: product.currency || "USD",
                        }).format(Number(product.price));
                    } catch {
                        priceLabel = String(product.price);
                    }
                    return Object.assign({}, bundle, { price_label: priceLabel });
                });
        },
        // Resolves "granted", "cancel" or "error".
        buy: async function (sku) {
            if (!paymentsReady() || !anonymousCreds()) return "error";
            const sdk = jestSdk();
            let result;
            try {
                result = await sdk.payments.beginPurchase({ productSku: sku });
            } catch (error) {
                console.warn("Jest beginPurchase failed:", error);
                return "error";
            }
            if (!result || result.result === "cancel") return "cancel";
            if (result.result !== "success" || !result.purchaseSigned) return "error";
            try {
                const tokens = await deliverPurchases(result.purchaseSigned);
                await completeDelivered(tokens);
                return tokens.length ? "granted" : "error";
            } catch (error) {
                // Left incomplete on Jest's side; recoverPurchases retries it.
                console.warn("Jest purchase delivery failed; will retry on next start:", error);
                return "error";
            }
        },
        recover: recoverPurchases,
    };

    // Screenshots and result sharing. The game draws to a GPU canvas whose
    // buffer is discarded once a frame is presented, so it is read from inside
    // the next animation frame, after the renderer's own callback. Menus are
    // DOM over that canvas; when it has nothing to show, the splash art stands in.
    const SHARE_MAX_EDGE = 960;
    // Jest caps shared images at 2 MB; base64 adds a third.
    const SHARE_MAX_DATA_URL = 2600000;

    function gameCanvas() {
        let best = null;
        let bestArea = 0;
        document.querySelectorAll("canvas").forEach(function (canvas) {
            const area = canvas.width * canvas.height;
            if (area > bestArea) {
                best = canvas;
                bestArea = area;
            }
        });
        return best;
    }

    function scaledCanvas(width, height, maxEdge) {
        const scale = Math.min(1, maxEdge / Math.max(width, height));
        const out = document.createElement("canvas");
        out.width = Math.max(1, Math.round(width * scale));
        out.height = Math.max(1, Math.round(height * scale));
        return out;
    }

    function looksBlank(ctx, width, height) {
        try {
            const data = ctx.getImageData(0, 0, width, height).data;
            const step = 4 * Math.max(1, Math.floor(data.length / 4 / 256));
            let lit = 0;
            let samples = 0;
            for (let i = 0; i < data.length; i += step) {
                samples += 1;
                if (data[i + 3] > 8 && data[i] + data[i + 1] + data[i + 2] > 24) lit += 1;
            }
            return lit < samples * 0.05;
        } catch {
            return true;
        }
    }

    async function captureGameFrame() {
        const source = gameCanvas();
        if (!source || !source.width || !source.height) return null;
        await new Promise(function (resolve) {
            window.requestAnimationFrame(function () {
                resolve(null);
            });
        });
        const out = scaledCanvas(source.width, source.height, SHARE_MAX_EDGE);
        const ctx = out.getContext("2d");
        if (!ctx) return null;
        try {
            ctx.drawImage(source, 0, 0, out.width, out.height);
        } catch {
            return null;
        }
        return looksBlank(ctx, out.width, out.height) ? null : out;
    }

    async function splashArt() {
        const name = window.innerHeight > window.innerWidth ? "sow-splash-mobile" : "sow-splash-desktop";
        const img = await new Promise(function (resolve) {
            const image = new Image();
            image.onload = function () {
                resolve(image);
            };
            image.onerror = function () {
                resolve(null);
            };
            image.src = "./assets/shell/loader/" + name + ".webp";
        });
        if (!img || !img.naturalWidth) return null;
        const out = scaledCanvas(img.naturalWidth, img.naturalHeight, SHARE_MAX_EDGE);
        const ctx = out.getContext("2d");
        if (!ctx) return null;
        ctx.drawImage(img, 0, 0, out.width, out.height);
        return out;
    }

    function toPng(canvas) {
        let current = canvas;
        for (let attempt = 0; attempt < 3; attempt += 1) {
            const url = current.toDataURL("image/png");
            if (url.length <= SHARE_MAX_DATA_URL) return url;
            const smaller = scaledCanvas(
                current.width,
                current.height,
                Math.round(Math.max(current.width, current.height) * 0.7),
            );
            const ctx = smaller.getContext("2d");
            if (!ctx) return null;
            ctx.drawImage(current, 0, 0, smaller.width, smaller.height);
            current = smaller;
        }
        return null;
    }

    async function captureScreenshot() {
        try {
            const canvas = (await captureGameFrame()) || (await splashArt());
            return canvas ? toPng(canvas) : null;
        } catch (error) {
            console.warn("Jest screenshot failed:", error);
            return null;
        }
    }

    // Endgame card image: the map behind the result, with the banner on top.
    async function resultImage() {
        const canvas = (await captureGameFrame()) || (await splashArt());
        if (!canvas) return null;
        const ctx = canvas.getContext("2d");
        const banner = document.getElementById("sow-hud-endgame-banner");
        const title = banner && banner.textContent ? banner.textContent.trim() : "";
        if (ctx && title) {
            const width = canvas.width;
            const height = canvas.height;
            const band = Math.round(height * 0.24);
            const shade = ctx.createLinearGradient(0, height - band, 0, height);
            shade.addColorStop(0, "rgba(0,0,0,0)");
            shade.addColorStop(1, "rgba(0,0,0,0.8)");
            ctx.fillStyle = shade;
            ctx.fillRect(0, height - band, width, band);
            const family = window.getComputedStyle(banner).fontFamily || "serif";
            const unit = Math.min(width, height);
            ctx.textAlign = "center";
            ctx.fillStyle = "#f3d27a";
            ctx.font = "700 " + Math.round(unit * 0.09) + "px " + family;
            ctx.fillText(title, width / 2, height - band * 0.42, width * 0.9);
            ctx.fillStyle = "#ffffff";
            ctx.font = "600 " + Math.round(unit * 0.04) + "px " + family;
            ctx.fillText("Shadows of War", width / 2, height - band * 0.14, width * 0.9);
        }
        return toPng(canvas);
    }

    let sharingResult = false;
    function enableResultSharing(sdk) {
        const referral = sdk.referrals && typeof sdk.referrals.shareReferralLink === "function";
        const social = sdk.social && typeof sdk.social.shareImage === "function";
        if (!referral && !social) return;
        window.SOW_jestShareResult = async function (button) {
            if (sharingResult) return;
            sharingResult = true;
            if (button) button.disabled = true;
            try {
                const image = await resultImage();
                // Referral link: the friend lands in the game and the invite counts once they register.
                const result = referral
                    ? await sdk.referrals.shareReferralLink(
                          Object.assign(
                              {
                                  reference: "match_result",
                                  entryPayload: { source: "share_result" },
                                  shareTitle: "Shadows of War",
                                  shareText: "Join me in Shadows of War and conquer the map together.",
                              },
                              image ? { shareImage: image } : {},
                          ),
                      )
                    : await sdk.social.shareImage(
                          Object.assign({ entryPayload: { source: "share_result" } }, image ? { image: image } : {}),
                      );
                window.SOW_portalCaptureExperienceEvent({
                    name: "share_result",
                    props: { posted_to_chat: !!(result && result.canceled === false) },
                });
            } catch (error) {
                console.warn("Jest share failed:", error);
            } finally {
                sharingResult = false;
                if (button) button.disabled = false;
            }
        };
    }

    document.addEventListener(
        "click",
        function (event) {
            const button =
                event.target instanceof Element ? event.target.closest("[data-jest-share-result]") : null;
            if (button && typeof window.SOW_jestShareResult === "function") window.SOW_jestShareResult(button);
        },
        true,
    );

    // Notification taps carry entryPayload.source = the notification id;
    // open the screen its copy promises once the player is idle on Home.
    const ENTRY_DESTINATIONS = {
        sow_reengage_d1: "[data-command='open_missions']",
        sow_reengage_d3: "[data-command='open_missions']",
        sow_reengage_d5: "[data-command='open_missions']",
        sow_reengage_d7: "[data-command='open_missions']",
        sow_reengage_d2: "[data-nav-screen='heroes']",
        sow_reengage_d4: "[data-nav-screen='heroes']",
    };

    function routeEntryPayload(sdk) {
        if (typeof sdk.getEntryPayload !== "function") return;
        let payload = null;
        try {
            payload = sdk.getEntryPayload();
        } catch {
            return;
        }
        const source = payload && typeof payload.source === "string" ? payload.source : "";
        const selector = Object.prototype.hasOwnProperty.call(ENTRY_DESTINATIONS, source)
            ? ENTRY_DESTINATIONS[source]
            : "";
        if (!selector) return;
        let checks = 0;
        let idle = 0;
        const timer = window.setInterval(function () {
            checks += 1;
            idle = menuIdleOnHome() ? idle + 1 : 0;
            if (idle >= 2) {
                window.clearInterval(timer);
                // Absent when the screen is still locked (missions open at Lv 3).
                const target = document.querySelector(selector);
                if (target instanceof HTMLElement) target.click();
            } else if (checks >= 60) {
                window.clearInterval(timer);
            }
        }, 1000);
    }

    window.SOW_initPortalSdk = async function () {
        if (sdkInitPromise) return sdkInitPromise;
        refreshPortalFlags();
        const sdk = jestSdk();
        if (!sdk || typeof sdk.init !== "function") {
            console.warn("Jest SDK unavailable; continuing anonymously");
            sdkInitPromise = Promise.resolve();
            return sdkInitPromise;
        }
        sdkInitPromise = Promise.resolve()
            .then(function () {
                return sdk.init();
            })
            .then(function () {
                sdkReady = true;
                // Jest haptics: navigator.vibrate contract, also ticks on iPhone (iOS 18+, taps only).
                if (
                    sdk.haptics &&
                    typeof sdk.haptics.vibrate === "function" &&
                    (typeof sdk.haptics.getCapability !== "function" || sdk.haptics.getCapability() !== "none")
                ) {
                    window.SOW_portalVibrate = function (pattern) {
                        try {
                            return sdk.haptics.vibrate(pattern) === true;
                        } catch {
                            return false;
                        }
                    };
                }
                if (sdk.lifecycle) {
                    try {
                        if (typeof sdk.lifecycle.onHide === "function") sdk.lifecycle.onHide(muteGameAudio);
                        if (typeof sdk.lifecycle.onShow === "function") sdk.lifecycle.onShow(unmuteGameAudio);
                        if (typeof sdk.lifecycle.onExitRequested === "function") {
                            sdk.lifecycle.onExitRequested(function () {
                                window.dispatchEvent(new Event("sow:portal-exit-requested"));
                            });
                        }
                    } catch {}
                }
                syncPlatformIdentity();
                let loginToken;
                try { loginToken = sdk.getEntryPayload?.()?.tutorialLogin; } catch {}
                if (loginToken) resumeLogin(loginToken);
                else resumePlatformLogin();
                loadPlayerProgress();
                noteGuest();
                // Guest progress lives in Jest user data from the first session on.
                if (window.SOW_PORTAL_PROGRESS_JSON) savePlatformProgress(window.SOW_PORTAL_PROGRESS_JSON);
                if (sdk.data && typeof sdk.data.set === "function") {
                    try {
                        sdk.data.set("sow_last_session_at", Date.now());
                    } catch {}
                }
                refreshEntrySource();
                scheduleReengagement();
                if (firstMilestonePending) markFirstMilestone();
                if (sdk.social && typeof sdk.social.setScreenshotProvider === "function") {
                    try {
                        sdk.social.setScreenshotProvider(captureScreenshot);
                    } catch {}
                }
                enableResultSharing(sdk);
                recoverPurchases();
                // Our backend owns progress and purchases: fetch the signed player up front.
                playerSigned().catch(function (error) {
                    console.warn("Jest signed player unavailable:", error);
                });
                routeEntryPayload(sdk);
            })
            .catch(function (error) {
                console.warn("Jest SDK init failed; continuing anonymously:", error);
            });
        return sdkInitPromise;
    };

    window.SOW_portalGameLoadingFinished = function () {
        if (loadingFinished) return;
        loadingFinished = true;
        const sdk = jestSdk();
        if (sdk && typeof sdk.markGameLoaded === "function") {
            try {
                sdk.markGameLoaded();
            } catch {}
        }
    };

    window.SOW_portalCaptureExperienceEvent = function (event) {
        const sdk = jestSdk();
        if (!sdk || typeof sdk.captureEvent !== "function" || !event || typeof event.name !== "string")
            return;
        const props = Object.assign({}, event.props || {});
        const completedTutorialStep =
            event.name === "tutorial_step" && event.props && event.props.action === "complete";
        if ((SOURCE_ATTRIBUTED_EVENTS.has(event.name) || completedTutorialStep) && entrySource) {
            props.entry_source = entrySource;
        }
        noteRegistrationMoment(event.name);
        if (completedTutorialStep) {
            markFirstMilestone();
        } else if (FIRST_MILESTONE_EVENTS.has(event.name)) {
            markFirstMilestone();
        }
        try {
            sdk.captureEvent(event.name, Object.keys(props).length ? props : undefined);
        } catch (error) {
            console.warn("Jest analytics event could not be captured:", error);
        }
    };

    // The Rust client calls these on match boundaries; Jest has no ad-gated
    // gameplay hooks, so they stay no-ops (progress persists separately).
    window.SOW_portalGameplayStart = function () {};
    window.SOW_portalGameplayStop = function () {};

    window.SOW_portalLoadStart = function () {};
    window.SOW_portalLoadStop = window.SOW_portalGameLoadingFinished;

    refreshPortalFlags();
})();
