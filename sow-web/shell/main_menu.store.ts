// Web and Android checkout, purchase delivery and catalog synchronization.
import { MenuSfx } from "./audio/index.ts";
import { esc, menuUi, root, selfCreds, send } from "./main_menu.core.ts";
import {
    beginPurchaseSuccessReveal,
    dismissPurchaseModal as dismissShopModal,
    renderPurchaseModal as renderShopModal,
    renderStoreTabs,
    resolvePurchaseModal as resolveShopModal,
    storeLeaderById,
    storeSkinById,
    trackStoreEvent,
} from "./main_menu.shop.ts";
export {
    canDismissPurchaseModal,
    openLeaderPurchase,
    openOfferPurchase,
    openSkinPurchase,
    renderLeaderPurchase,
    renderSkinPickerModal,
    renderSkinsButton,
    STORE_TAB_ORDER,
    type StoreTab,
} from "./main_menu.shop.ts";
import type { PurchaseIntent } from "./main_menu.core.ts";
import { profileApi } from "./main_menu.profile.ts";
import {
    animateProgressionTo,
    flyRewardCard,
    playRewardImpact,
    progressionFromState,
    pulseRewardCounter,
    reducedRewardMotion,
    render,
    rewardAnimationToken,
    syncMenuStateView,
    writeProgression,
} from "./main_menu.shell.ts";
import { planStoreBurstStagger } from "./main_menu.motion.ts";
import type { MenuStore } from "./main_menu.state.ts";
import { renderFeedback } from "./main_menu.surfaces.ts";

// Store state, rendering, catalog, and purchase actions.
let loadedRotationPeriod = -1;

function storeAuth() {
    const creds = selfCreds();
    const headers: Record<string, string> = {
        "Content-Type": "application/json",
        Accept: "application/json",
    };
    let token = null;
    const identity = window.SOW_PLATFORM_IDENTITY;
    if (identity && identity.token) token = identity.token;
    if (!token) {
        try {
            token = window.localStorage.getItem("sow_session_token");
        } catch {}
    }
    if (token) {
        headers["X-Platform-Auth"] = token;
        headers["X-Platform-Provider"] = identity && identity.provider ? identity.provider : "sow";
    }
    return { available: !!creds || !!token, headers: headers, authSecret: creds ? creds.auth_secret : "" };
}

export function isAndroidTwa() {
    const referrer = String(document.referrer || "");
    if (/^android-app:\/\/com\.shadowsofwar(?:\/|$)/i.test(referrer)) return true;
    try {
        return (
            new URLSearchParams(window.location.search).get("sow_platform") === "android" &&
            /Android/i.test(navigator.userAgent || "")
        );
    } catch {
        return false;
    }
}

// A real-money purchase waiting for delivery, saved per account in localStorage.
interface ExternalPurchaseAttempt {
    account_id: string;
    product_id: string;
    kind: "bundle" | "leader" | "skin";
    item_id: string;
    gems: number;
    base_gems: number;
    started_at: number;
    deadline_at: number;
    provider_complete: boolean;
    delivery_id: string;
    timed_out: boolean;
    dismissed: boolean;
}

const EXTERNAL_PURCHASE_POLL_MS = 3000;
const EXTERNAL_PURCHASE_WAIT_MS = 120000;
let externalPurchaseAttempt: ExternalPurchaseAttempt | null = null;
let externalPurchasePollTimer: number | null = null;
let externalPurchasePollInFlight = false;
let externalPurchaseRevealTimer: number | null = null;
let bundleFlightToken: HTMLElement | null = null;

function storeBundleByProductId(productId: string | undefined) {
    return (
        ((menuUi.state && menuUi.state.store && menuUi.state.store.gem_bundles) || []).find(
            function (bundle) {
                return String(bundle.product_id) === String(productId);
            },
        ) || null
    );
}

function externalPurchaseStorageKey(accountId: string) {
    return "sow_pending_store_purchase_v1:" + accountId;
}

function clearExternalPurchasePoll() {
    if (externalPurchasePollTimer !== null) window.clearTimeout(externalPurchasePollTimer);
    externalPurchasePollTimer = null;
    externalPurchasePollInFlight = false;
}

function saveExternalPurchaseAttempt() {
    if (!externalPurchaseAttempt) return;
    try {
        window.localStorage.setItem(
            externalPurchaseStorageKey(externalPurchaseAttempt.account_id),
            JSON.stringify(externalPurchaseAttempt),
        );
    } catch {}
}

export function currentExternalPurchaseAttempt() {
    if (!menuUi.state || !menuUi.state.account_id) return null;
    if (externalPurchaseAttempt && externalPurchaseAttempt.account_id === menuUi.state.account_id)
        return externalPurchaseAttempt;
    clearExternalPurchasePoll();
    externalPurchaseAttempt = null;
    try {
        const saved = JSON.parse(
            window.localStorage.getItem(externalPurchaseStorageKey(menuUi.state.account_id)) || "null",
        );
        if (
            saved &&
            saved.account_id === menuUi.state.account_id &&
            saved.product_id &&
            (saved.kind === "bundle" || saved.kind === "leader" || saved.kind === "skin")
        ) {
            externalPurchaseAttempt = saved;
        }
    } catch {}
    return externalPurchaseAttempt;
}

function clearExternalPurchaseAttempt() {
    const attempt = currentExternalPurchaseAttempt();
    clearExternalPurchasePoll();
    if (attempt) {
        try {
            window.localStorage.removeItem(externalPurchaseStorageKey(attempt.account_id));
        } catch {}
    }
    externalPurchaseAttempt = null;
}

function externalPurchaseDetails(
    productId: string,
): { kind: ExternalPurchaseAttempt["kind"]; itemId: string; gems: number } | null {
    const bundle = storeBundleByProductId(productId);
    if (bundle) return { kind: "bundle", itemId: bundle.id, gems: Number(bundle.gems) || 0 };
    const intent: Partial<PurchaseIntent> = menuUi.purchaseIntent || {};
    if (intent.productId !== productId) return null;
    if (intent.leaderId) return { kind: "leader", itemId: intent.leaderId, gems: 0 };
    if (intent.skinId) return { kind: "skin", itemId: intent.skinId, gems: 0 };
    return null;
}

function beginExternalPurchaseAttempt(productId: string) {
    if (!menuUi.state || !menuUi.state.account_id) return null;
    const details = externalPurchaseDetails(productId);
    if (!details) return null;
    externalPurchaseAttempt = {
        account_id: menuUi.state.account_id,
        product_id: productId,
        kind: details.kind,
        item_id: details.itemId,
        gems: details.gems,
        base_gems: Math.max(0, Number(menuUi.state.gems) || 0),
        started_at: Date.now(),
        deadline_at: Date.now() + EXTERNAL_PURCHASE_WAIT_MS,
        provider_complete: false,
        delivery_id: "",
        timed_out: false,
        dismissed: false,
    };
    saveExternalPurchaseAttempt();
    return externalPurchaseAttempt;
}

function requestExternalPurchaseProfile(attempt: ExternalPurchaseAttempt) {
    if (!attempt || !menuUi.state || menuUi.state.account_id !== attempt.account_id) return;
    send("refresh_profile");
}

function profileHasExternalPurchase(attempt: ExternalPurchaseAttempt) {
    if (!attempt || !menuUi.state || menuUi.state.account_id !== attempt.account_id) return false;
    if (attempt.kind === "bundle") return Number(menuUi.state.gems) > Number(attempt.base_gems || 0);
    if (attempt.kind === "leader") {
        const leader = storeLeaderById(attempt.item_id);
        return !!leader && !!leader.owned;
    }
    const skin = storeSkinById(attempt.item_id);
    return !!skin && !!skin.owned;
}

function purchaseIntentForAttempt(attempt: ExternalPurchaseAttempt): PurchaseIntent | null {
    if (!attempt) return null;
    if (attempt.kind === "leader")
        return { type: "leader", leaderId: attempt.item_id, productId: attempt.product_id };
    if (attempt.kind === "skin")
        return { type: "skin", skinId: attempt.item_id, productId: attempt.product_id };
    return { type: "bundle", productId: attempt.product_id };
}

function showExternalPurchaseProcessing(attempt: ExternalPurchaseAttempt) {
    if (!attempt || attempt.dismissed || !attempt.provider_complete) return;
    menuUi.purchaseIntent = purchaseIntentForAttempt(attempt);
    menuUi.purchaseModal = {
        type: attempt.kind === "bundle" ? "bundle" : "product",
        productId: attempt.product_id,
        leaderId: attempt.kind === "leader" ? attempt.item_id : "",
        skinId: attempt.kind === "skin" ? attempt.item_id : "",
        bundleId: attempt.kind === "bundle" ? attempt.item_id : "",
        phase: "processing",
        submitted: true,
        timedOut: !!attempt.timed_out,
    };
}

// One row of POST /store/purchases (sow-data PurchaseRecord); only the fields read here.
interface StorePurchaseRecord {
    id: string;
    product_id: string;
    status: string;
    updated_at: number;
}

function purchaseHistory(): Promise<StorePurchaseRecord[]> {
    const auth = storeAuth();
    if (!auth.available || !menuUi.state || !menuUi.state.account_id)
        return Promise.reject(new Error("store unavailable"));
    return fetch(profileApi("/store/purchases"), {
        method: "POST",
        headers: auth.headers,
        body: JSON.stringify({ account_id: menuUi.state.account_id, auth_secret: auth.authSecret }),
    }).then(function (response) {
        if (!response.ok) throw new Error("purchase history unavailable");
        return response.json();
    });
}

function deliveredPurchaseRecord(records: StorePurchaseRecord[], attempt: ExternalPurchaseAttempt) {
    const startedAt = Number(attempt && attempt.started_at) || 0;
    return (
        (Array.isArray(records) ? records : []).find(function (record) {
            return (
                record &&
                record.status === "granted" &&
                record.product_id === attempt.product_id &&
                Number(record.updated_at || 0) * 1000 >= startedAt - 1000
            );
        }) || null
    );
}

function scheduleExternalPurchasePoll(delay?: number) {
    const attempt = currentExternalPurchaseAttempt();
    if (!attempt || externalPurchasePollTimer !== null || attempt.timed_out) return;
    externalPurchasePollTimer = window.setTimeout(
        function () {
            externalPurchasePollTimer = null;
            pollExternalPurchaseDelivery();
        },
        delay == null ? EXTERNAL_PURCHASE_POLL_MS : delay,
    );
}

function timeOutExternalPurchase(attempt: ExternalPurchaseAttempt) {
    if (!attempt || attempt.timed_out) return;
    attempt.timed_out = true;
    saveExternalPurchaseAttempt();
    clearExternalPurchasePoll();
    if (attempt.provider_complete && !attempt.dismissed) {
        showExternalPurchaseProcessing(attempt);
        render();
    }
}

function pollExternalPurchaseDelivery() {
    const attempt = currentExternalPurchaseAttempt();
    if (
        !attempt ||
        externalPurchasePollInFlight ||
        !menuUi.state ||
        menuUi.state.account_id !== attempt.account_id
    )
        return;
    if (Date.now() >= Number(attempt.deadline_at || 0)) {
        timeOutExternalPurchase(attempt);
        return;
    }
    externalPurchasePollInFlight = true;
    purchaseHistory()
        .then(function (records) {
            const delivered = deliveredPurchaseRecord(records, attempt);
            if (delivered) {
                attempt.delivery_id = delivered.id;
                attempt.provider_complete = true;
                attempt.dismissed = false;
                saveExternalPurchaseAttempt();
                showExternalPurchaseProcessing(attempt);
                requestExternalPurchaseProfile(attempt);
                render();
            }
        })
        .catch(function () {})
        .finally(function () {
            externalPurchasePollInFlight = false;
            const latest = currentExternalPurchaseAttempt();
            if (!latest || latest !== attempt) return;
            if (Date.now() >= Number(latest.deadline_at || 0)) timeOutExternalPurchase(latest);
            else scheduleExternalPurchasePoll();
        });
}

function beginBundlePurchasePresentation(attempt: ExternalPurchaseAttempt) {
    if (!attempt || !menuUi.state || !profileHasExternalPurchase(attempt)) return;
    clearExternalPurchaseAttempt();
    trackStoreEvent("store_purchase_complete", "gem_pack", attempt.product_id, "usd");
    menuUi.purchaseIntent = null;
    menuUi.purchaseModal = {
        type: "bundle",
        productId: attempt.product_id,
        bundleId: attempt.item_id,
        gems: attempt.gems,
        phase: "success",
        submitted: false,
        gemBaseline: Math.max(0, Number(attempt.base_gems) || 0),
        gemPresented: false,
        gemFlightStarted: false,
    };
    render();
    if (externalPurchaseRevealTimer !== null) window.clearTimeout(externalPurchaseRevealTimer);
    externalPurchaseRevealTimer = window.setTimeout(function () {
        externalPurchaseRevealTimer = null;
        if (
            !menuUi.purchaseModal ||
            menuUi.purchaseModal.type !== "bundle" ||
            menuUi.purchaseModal.phase !== "success" ||
            menuUi.purchaseModal.gemFlightStarted
        )
            return;
        menuUi.purchaseModal.gemFlightStarted = true;
        const finalValues = progressionFromState();
        const startValues = Object.assign({}, finalValues, { gems: menuUi.purchaseModal.gemBaseline });
        writeProgression(startValues);
        if (reducedRewardMotion()) {
            menuUi.purchaseModal.gemPresented = true;
            writeProgression(finalValues);
            return;
        }
        const token = root.querySelector<HTMLElement>(".sow-purchase-modal__bundle-token");
        const animationToken = rewardAnimationToken;
        if (!token) {
            menuUi.purchaseModal.gemPresented = true;
            animateProgressionTo(finalValues, 640, animationToken).then(function () {
                pulseRewardCounter("[data-progression-gems-value]", false);
            });
            return;
        }
        flyBundleToken(token, animationToken).then(function (arrived) {
            if (!arrived || !menuUi.purchaseModal || menuUi.purchaseModal.type !== "bundle") return;
            playRewardImpact("[data-progression-gems-value]", "gems", 1);
            animateProgressionTo(finalValues, 460, animationToken).then(function (shown) {
                if (!shown || !menuUi.purchaseModal || menuUi.purchaseModal.type !== "bundle") return;
                menuUi.purchaseModal.gemPresented = true;
                pulseRewardCounter("[data-progression-gems-value]", false);
            });
        });
    }, 240);
}

function settleBundlePurchasePresentation() {
    if (externalPurchaseRevealTimer !== null) window.clearTimeout(externalPurchaseRevealTimer);
    externalPurchaseRevealTimer = null;
    if (bundleFlightToken) {
        if (typeof bundleFlightToken.getAnimations === "function")
            bundleFlightToken.getAnimations().forEach(function (animation) {
                animation.cancel();
            });
        bundleFlightToken.remove();
        bundleFlightToken = null;
    }
    if (menuUi.purchaseModal && menuUi.purchaseModal.type === "bundle")
        menuUi.purchaseModal.gemPresented = true;
    if (menuUi.state) writeProgression(progressionFromState());
}

function flyBundleToken(token: HTMLElement, animationToken: number) {
    const rect = token.getBoundingClientRect();
    const targetEl = root.querySelector<HTMLElement>("[data-progression-gems-value]");
    const toRect = targetEl ? targetEl.getBoundingClientRect() : null;
    const delays = planStoreBurstStagger(3, 55);
    const flights = delays.map(function (delayMs, idx) {
        const flyer = token.cloneNode(true) as HTMLElement;
        flyer.className += " sow-purchase-modal__bundle-flyer";
        flyer.style.cssText =
            "position:fixed;z-index:30;left:" +
            (rect.left + (idx - 1) * 6) +
            "px;top:" +
            (rect.top + (idx - 1) * 4) +
            "px;width:" +
            rect.width +
            "px;height:" +
            rect.height +
            "px;margin:0;pointer-events:none;";
        document.body.appendChild(flyer);
        if (idx === 0) bundleFlightToken = flyer;
        return new Promise<boolean>(function (resolve) {
            const launch = function () {
                flyRewardCard(
                    { card: flyer, stage: { selector: "[data-progression-gems-value]" } },
                    animationToken,
                    { duration: 360, fromRect: rect, toRect },
                ).then(function (arrived) {
                    if (bundleFlightToken === flyer) bundleFlightToken = null;
                    flyer.remove();
                    resolve(arrived);
                });
            };
            if (delayMs <= 0) launch();
            else window.setTimeout(launch, delayMs);
        });
    });
    return flights[0].then(function (firstArrived) {
        void Promise.all(flights);
        return firstArrived;
    });
}

export function dismissPurchaseModal() {
    if (menuUi.purchaseModal && menuUi.purchaseModal.type === "bundle") settleBundlePurchasePresentation();
    if (menuUi.purchaseModal && menuUi.purchaseModal.phase === "processing") {
        const attempt = currentExternalPurchaseAttempt();
        if (attempt && attempt.timed_out) {
            attempt.dismissed = true;
            saveExternalPurchaseAttempt();
        }
    }
    dismissShopModal();
}

export function abandonExternalPurchaseAttempt(productId: string | undefined) {
    const attempt = currentExternalPurchaseAttempt();
    if (productId && (!attempt || attempt.product_id !== productId)) return;
    clearExternalPurchaseAttempt();
}

export function completeExternalPurchase(productId: string) {
    if (
        menuUi.purchaseModal &&
        menuUi.purchaseModal.productId === productId &&
        (menuUi.purchaseModal.phase === "spending" || menuUi.purchaseModal.phase === "success")
    )
        return;
    let attempt = currentExternalPurchaseAttempt();
    if (!attempt || attempt.product_id !== productId) attempt = beginExternalPurchaseAttempt(productId);
    if (!attempt) return;
    attempt.provider_complete = true;
    attempt.dismissed = false;
    attempt.timed_out = false;
    attempt.deadline_at = Date.now() + EXTERNAL_PURCHASE_WAIT_MS;
    saveExternalPurchaseAttempt();
    showExternalPurchaseProcessing(attempt);
    requestExternalPurchaseProfile(attempt);
    render();
    pollExternalPurchaseDelivery();
}

export function resumeExternalPurchaseDelivery(fromReturn: boolean) {
    const attempt = currentExternalPurchaseAttempt();
    if (!attempt) return;
    if (fromReturn && attempt.timed_out) {
        attempt.timed_out = false;
        attempt.dismissed = false;
        attempt.deadline_at = Date.now() + EXTERNAL_PURCHASE_WAIT_MS;
        saveExternalPurchaseAttempt();
    }
    if (attempt.delivery_id && profileHasExternalPurchase(attempt)) {
        if (attempt.kind === "bundle") beginBundlePurchasePresentation(attempt);
        else {
            showExternalPurchaseProcessing(attempt);
            resolvePurchaseModal();
        }
        return;
    }
    if ((attempt.provider_complete || attempt.delivery_id) && !attempt.dismissed)
        showExternalPurchaseProcessing(attempt);
    scheduleExternalPurchasePoll(0);
}

export function renderPurchaseModal() {
    const modal = menuUi.purchaseModal;
    const bundle = modal?.type === "bundle" ? storeBundleByProductId(modal.productId) : null;
    return renderShopModal(bundle && !bundle.asset_path
        ? { ...bundle, asset_path: "gameplay/store/gem_bundles/" + bundle.id + ".webp" }
        : bundle);
}

export function resolvePurchaseModal() {
    if (!menuUi.purchaseModal?.submitted || !menuUi.purchaseIntent) return;
    if (menuUi.purchaseModal.type === "bundle") {
        const bundleAttempt = currentExternalPurchaseAttempt();
        if (bundleAttempt && bundleAttempt.delivery_id && profileHasExternalPurchase(bundleAttempt)) {
            beginBundlePurchasePresentation(bundleAttempt);
        }
        return;
    }
    if (menuUi.purchaseModal.type === "product") {
        const attempt = currentExternalPurchaseAttempt();
        if (!attempt || !attempt.delivery_id || !profileHasExternalPurchase(attempt)) return;
        clearExternalPurchaseAttempt();
        menuUi.purchaseModal.phase = "spending";
        menuUi.purchaseModal.submitted = false;
        menuUi.purchaseIntent = null;
        if (menuUi.state) menuUi.state.error = null;
        beginPurchaseSuccessReveal();
        return;
    }
    resolveShopModal();
}

export function renderStore() {
    const restoreAction =
        isAndroidTwa() &&
        menuUi.state!.account_id &&
        typeof window.SOW_requestAndroidRestore === "function" &&
        typeof window.SOW_isAndroidPurchaseBridgeReady === "function" &&
        window.SOW_isAndroidPurchaseBridgeReady()
            ? "<button class='sow-store__link' type='button' data-command='restore_purchases'>" +
              esc(SOW_t("store.restore_purchases")) +
              "</button>"
            : "";
    const bodyHtml = renderStoreTabs();

    return (
        "<main class='sow-menu__main sow-menu__main--store' data-screen-panel='store'><section class='sow-menu__store-slot' data-store-slot aria-label='" +
        esc(SOW_t("store.shop")) +
        "'>" +
        restoreAction +
        renderFeedback() +
        bodyHtml +
        "</section></main>"
    );
}

export function beginStorePurchase(productId: string | undefined) {
    if (!productId || menuUi.storeCheckoutBusy) return false;
    trackStoreEvent("store_buy_tap", "gem_pack", productId, "usd");
    if (!beginExternalPurchaseAttempt(productId)) return false;
    if (isAndroidTwa()) {
        if (!menuUi.state!.account_id || typeof window.SOW_requestAndroidPurchase !== "function") {
            abandonExternalPurchaseAttempt(productId);
            menuUi.state!.error = SOW_t("store.store_unavailable");
            MenuSfx.purchaseDenied();
            render();
            return false;
        }
        menuUi.storeCheckoutBusy = true;
        const requestId = window.SOW_requestAndroidPurchase(productId, menuUi.state!.account_id);
        if (!requestId) {
            menuUi.storeCheckoutBusy = false;
            abandonExternalPurchaseAttempt(productId);
            menuUi.state!.error = SOW_t("store.android_checkout_unavailable");
            MenuSfx.purchaseDenied();
            render();
        } else {
            menuUi.storeCheckoutRequestId = requestId;
            MenuSfx.purchaseConfirm();
            trackStoreEvent("store_checkout_open", "gem_pack", productId, "usd");
            render();
        }
        return !!requestId;
    }
    // Only the Android app sells gem packs; there is no web checkout.
    abandonExternalPurchaseAttempt(productId);
    menuUi.state!.error = SOW_t("store.store_unavailable");
    MenuSfx.purchaseDenied();
    render();
    return false;
}

export function beginStoreRestore() {
    if (
        !isAndroidTwa() ||
        menuUi.storeCheckoutBusy ||
        !menuUi.state!.account_id ||
        typeof window.SOW_requestAndroidRestore !== "function"
    )
        return;
    menuUi.storeCheckoutBusy = true;
    const requestId = window.SOW_requestAndroidRestore(menuUi.state!.account_id);
    if (!requestId) {
        menuUi.storeCheckoutBusy = false;
        menuUi.state!.error = SOW_t("store.android_restore_unavailable");
        MenuSfx.purchaseDenied();
    } else {
        menuUi.storeCheckoutRequestId = requestId;
        MenuSfx.purchaseConfirm();
    }
    render();
}

export function loadStoreCatalog() {
    const state = menuUi.state;
    const now = Date.now();
    if (!state || menuUi.storeCatalogLoading || now < menuUi.storeCatalogRetryAt) return;
    const expectedPeriod = Number(state.store && state.store.rotation_period) || 0;
    const nowSecs = now / 1000;
    const offersExpired = (Array.isArray(state.store && state.store.offers) ? state.store.offers! : []).some(
        function (offer) {
            return Number(offer.ends_at) <= nowSecs;
        },
    );
    const bundlesExpired = (Array.isArray(state.store && state.store.bundles) ? state.store.bundles! : []).some(
        function (bundle) {
            return Number(bundle.ends_at) <= nowSecs;
        },
    );
    if (
        menuUi.storeCatalogLoaded && loadedRotationPeriod >= expectedPeriod && !offersExpired && !bundlesExpired
    )
        return;
    menuUi.storeCatalogLoading = true;
    fetch(profileApi("/store/catalog"), { headers: { Accept: "application/json" } })
        .then(function (response) {
            if (!response.ok) throw new Error("catalog unavailable");
            return response.json();
        })
        .then(function (catalog: MenuStore) {
            if (Number(catalog.rotation_period) < expectedPeriod || catalog.free_leaders.length !== 8)
                throw new Error("stale or invalid hero rotation");
            const current = menuUi.state!.store || {};
            const localLeaders = current.leaders || [];
            const localSkins = current.skins || [];
            catalog.leaders = (catalog.leaders || []).map(function (leader) {
                const local = localLeaders.find(function (item) {
                    return (
                        String(item.id)
                            .replace(/[^a-z0-9]/gi, "")
                            .toLowerCase() ===
                        String(leader.id)
                            .replace(/[^a-z0-9]/gi, "")
                            .toLowerCase()
                    );
                });
                const owned = local ? local.owned : leader.owned;
                return Object.assign({}, leader, {
                    owned: owned,
                    available: leader.permanently_free || leader.free_rotation || owned,
                });
            });
            catalog.skins = (catalog.skins || []).map(function (skin) {
                const local = localSkins.find(function (item) {
                    return item.id === skin.id;
                });
                return Object.assign({}, skin, local && { owned: local.owned });
            });
            menuUi.state!.store = Object.assign({}, current, catalog, {
                gems: current.gems == null ? 0 : current.gems,
                crowns: current.crowns == null ? 0 : current.crowns,
            });
            const offers = new Map(
                catalog.leaders.map(function (leader) {
                    return [
                        String(leader.id).replace(/[^a-z0-9]/gi, "").toLowerCase(),
                        leader,
                    ] as const;
                }),
            );
            menuUi.state!.leaders = menuUi.state!.leaders.map(function (leader) {
                const offer = offers.get(
                    String(leader.id).replace(/[^a-z0-9]/gi, "").toLowerCase(),
                );
                return offer
                    ? Object.assign({}, leader, {
                          free_rotation: offer.free_rotation,
                          permanently_free: offer.permanently_free,
                          owned: offer.owned,
                          available: offer.available,
                      })
                    : leader;
            });
            loadedRotationPeriod = Number(catalog.rotation_period);
            send("sync_free_rotation", {
                rotation_period: loadedRotationPeriod,
                free_leaders: catalog.free_leaders,
            });
            menuUi.storeCatalogLoaded = true;
        })
        .catch(function (error) {
            menuUi.storeCatalogLoaded = false;
            menuUi.storeCatalogRetryAt = Date.now() + 2000;
            console.warn("[store] catalog unavailable", error);
        })
        .finally(function () {
            menuUi.storeCatalogLoading = false;
            if (menuUi.storeCatalogLoaded && (menuUi.storeOpen || menuUi.heroesOpen)) {
                menuUi.lastRenderKey = "";
                syncMenuStateView();
            }
        });
}
