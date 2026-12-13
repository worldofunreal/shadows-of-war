import { renderSkinCard, renderSkinPicker, skinIconAttributes, skinName } from "./main_menu.skins.ts";
import { AudioCue, MenuSfx, playUiCue } from "./audio/index.ts";
import {
    asset,
    avatarImage,
    currencyAsset,
    esc,
    leaderArtUrl,
    leaderCivilization,
    leaderArtSlug,
    leaderById,
    leaderDisplayName,
    localizedText,
    menuUi,
    root,
    selfCreds,
    send,
    stageLeaderSelection,
} from "./main_menu.core.ts";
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
import type {
    MenuGemBundle,
    MenuLeader,
    MenuLeaderOffer,
    MenuSkinOffer,
    MenuStore,
    MenuStoreBundleOffer,
    MenuStoreOffer,
} from "./main_menu.state.ts";
import { renderFeedback } from "./main_menu.surfaces.ts";

// Store state, rendering, catalog, and purchase actions.
let loadedRotationPeriod = -1;

// Store funnel: store_open -> store_buy_tap -> store_checkout_open (real
// money only) -> store_purchase_complete. Taxonomy lives in
// experience_events.js and sow-data/src/events.rs.
function trackStoreEvent(name: string, kind: string, itemId: string | undefined, currency: string) {
    if (typeof window.SOW_trackExperienceEvent !== "function") return;
    window.SOW_trackExperienceEvent({
        name: name,
        props: { kind: kind, item_id: String(itemId || ""), currency: currency },
    });
}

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

function renderCurrencyAmount(amount: number, kind: "gem" | "crown", amountClass?: string) {
    const className = amountClass ? " class='" + esc(amountClass) + "'" : "";
    return (
        "<span" +
        className +
        ">" +
        esc(amount) +
        "</span> <img class='sow-store__currency-icon' src='" +
        esc(currencyAsset(kind)) +
        "' alt='' aria-hidden='true'>"
    );
}

function storeBalance(currency: "gems" | "crowns") {
    return Math.max(0, Number(menuUi.state && menuUi.state[currency]) || 0);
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
let purchaseSuccessTimer: number | null = null;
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

function beginPurchaseSuccessReveal() {
    if (!menuUi.purchaseModal || menuUi.purchaseModal.phase !== "spending") return;
    if (reducedRewardMotion()) {
        menuUi.purchaseModal.phase = "success";
        playUiCue(AudioCue.UiPurchaseSuccess);
        render();
        return;
    }
    if (purchaseSuccessTimer !== null) window.clearTimeout(purchaseSuccessTimer);
    purchaseSuccessTimer = window.setTimeout(function () {
        purchaseSuccessTimer = null;
        if (!menuUi.purchaseModal || menuUi.purchaseModal.phase !== "spending") return;
        menuUi.purchaseModal.phase = "success";
        playUiCue(AudioCue.UiPurchaseSuccess);
        render();
    }, 460);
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
    if (purchaseSuccessTimer !== null) window.clearTimeout(purchaseSuccessTimer);
    purchaseSuccessTimer = null;
    menuUi.purchaseModal = null;
    menuUi.purchaseIntent = null;
}

export function canDismissPurchaseModal() {
    return (
        !menuUi.purchaseModal || menuUi.purchaseModal.phase !== "processing" || menuUi.purchaseModal.timedOut
    );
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

function storeProductButton(productId: string, label: string) {
    return (
        "<button class='sow-store__buy sow-store__buy--primary' type='button' data-command='buy_product' data-product-id='" +
        esc(productId) +
        "'>" +
        esc(label || SOW_t("store.buy")) +
        "</button>"
    );
}

// Real-money gem packs are sold only through the Android app (Google Play).
function canRenderProductPurchase(productId: string) {
    return (
        isAndroidTwa() &&
        typeof window.SOW_androidPurchaseSupports === "function" &&
        window.SOW_androidPurchaseSupports(productId)
    );
}

function storeLeaderById(id: string | undefined) {
    const normalize = function (value: string | undefined) {
        return String(value || "")
            .replace(/[^a-z0-9]/gi, "")
            .toLowerCase();
    };
    const target = normalize(id);
    return (
        ((menuUi.state!.store && menuUi.state!.store.leaders) || []).find(function (leader) {
            return normalize(leader.id) === target;
        }) || null
    );
}

function storeSkinById(id: string) {
    return (
        ((menuUi.state!.store && menuUi.state!.store.skins) || []).find(function (skin) {
            return String(skin.id) === String(id);
        }) || null
    );
}

function storeOffers(): MenuStoreOffer[] {
    const offers = menuUi.state!.store && menuUi.state!.store.offers;
    if (!Array.isArray(offers)) return [];
    const now = Date.now() / 1000;
    return offers.filter(function (offer) {
        return Number(offer.ends_at) > now;
    });
}

function storeOfferById(id: string | undefined) {
    if (!id) return null;
    return (
        storeOffers().find(function (offer) {
            return offer.id === id;
        }) || null
    );
}

function storeBundleOffers(): MenuStoreBundleOffer[] {
    const bundles = menuUi.state!.store && menuUi.state!.store.bundles;
    if (!Array.isArray(bundles)) return [];
    const now = Date.now() / 1000;
    return bundles.filter(function (bundle) {
        return Number(bundle.ends_at) > now;
    });
}

function storeBundleOfferById(id: string | undefined): MenuStoreBundleOffer | null {
    if (!id) return null;
    return (
        storeBundleOffers().find(function (bundle) {
            return bundle.id === id;
        }) || null
    );
}

function discountedStoreAmount(base: number, percent: number, currency: "gems" | "crowns") {
    const step = currency === "gems" ? 5 : 25;
    const raw = Math.floor((base * (100 - percent)) / 100);
    return Math.min(base, Math.max(1, Math.floor(raw / step) * step));
}

function activeOfferForItem(
    kind: "leader" | "skin",
    itemId: string | undefined,
    currency: "gems" | "crowns",
): MenuStoreOffer | null {
    if (!itemId) return null;
    const norm = function (v: string) {
        return String(v || "")
            .replace(/[^a-z0-9]/gi, "")
            .toLowerCase();
    };
    const target = norm(itemId);
    return (
        storeOffers().find(function (offer) {
            return offer.kind === kind && offer.currency === currency && norm(offer.item_id) === target;
        }) || null
    );
}

interface BundleQuoteItem {
    id: string;
    name: string;
    art: string;
    owned: boolean;
    baseCrowns: number;
    baseGems: number;
}

function computeBundleQuote(bundle: MenuStoreBundleOffer) {
    const isSkin = bundle.kind === "skin";
    const items: BundleQuoteItem[] = [];
    let unownedCount = 0;
    let ownedCount = 0;
    let baseCrowns = 0;
    let baseGems = 0;

    for (const itemId of bundle.item_ids || []) {
        if (isSkin) {
            const skin = storeSkinById(itemId);
            if (!skin) continue;
            const owned = !!skin.owned;
            if (owned) ownedCount += 1;
            else {
                unownedCount += 1;
                baseCrowns += Number(skin.cost_crowns) || 0;
                baseGems += Number(skin.cost_gems) || 0;
            }
            items.push({
                id: skin.id,
                name: skinName(skin),
                art: asset(skin.asset_path),
                owned: owned,
                baseCrowns: Number(skin.cost_crowns) || 0,
                baseGems: Number(skin.cost_gems) || 0,
            });
        } else {
            const offer = storeLeaderById(itemId);
            if (!offer) continue;
            const leader = leaderById(offer.id);
            const owned = !!offer.owned || !!offer.permanently_free;
            if (owned) ownedCount += 1;
            else {
                unownedCount += 1;
                baseCrowns += Number(offer.cost_crowns) || 0;
                baseGems += Number(offer.cost_gems) || 0;
            }
            items.push({
                id: offer.id,
                name: leaderDisplayName(leader),
                art: avatarImage(offer.id),
                owned: owned,
                baseCrowns: Number(offer.cost_crowns) || 0,
                baseGems: Number(offer.cost_gems) || 0,
            });
        }
    }

    const allOwned = items.length > 0 && unownedCount === 0;
    const costCrowns =
        unownedCount > 0 ? discountedStoreAmount(baseCrowns, bundle.discount_percent, "crowns") : 0;
    const costGems =
        unownedCount > 0 ? discountedStoreAmount(baseGems, bundle.discount_percent, "gems") : 0;

    return {
        items,
        unownedCount,
        ownedCount,
        allOwned,
        baseCrowns,
        costCrowns,
        baseGems,
        costGems,
    };
}

function offerItemOwned(offer: MenuStoreOffer) {
    if (offer.kind === "skin") {
        const skin = storeSkinById(offer.item_id);
        return !skin || !!skin.owned;
    }
    const leader = storeLeaderById(offer.item_id);
    return !leader || !!leader.owned || !!leader.permanently_free;
}

// Remaining time as "2d 5h", "5h 12m" or "12m"; the catalog reloads at expiry.
function offerTimeLeft(endsAt: number) {
    const seconds = Math.max(0, Math.floor(Number(endsAt) - Date.now() / 1000));
    const days = Math.floor(seconds / 86400);
    const hours = Math.floor((seconds % 86400) / 3600);
    const minutes = Math.max(1, Math.floor((seconds % 3600) / 60));
    if (days > 0) return days + "d " + hours + "h";
    if (hours > 0) return hours + "h " + minutes + "m";
    return minutes + "m";
}

function renderLeaderCurrencyButton(offer: MenuLeaderOffer, currency: "gems" | "crowns") {
    const isGems = currency === "gems";
    const liveOffer = activeOfferForItem("leader", offer.id, currency);
    const baseCost = Math.max(0, Number(isGems ? offer.cost_gems : offer.cost_crowns) || 0);
    const cost = liveOffer ? Number(liveOffer.cost) : baseCost;
    const insufficient = storeBalance(currency) < cost;
    const disabled = insufficient || (menuUi.state && menuUi.state.store_busy) ? " disabled" : "";
    const amountClass = insufficient ? "sow-store__currency-amount--insufficient" : "";
    const strikeHtml = liveOffer
        ? "<s class='sow-store__list-price'>" + esc(baseCost) + "</s> "
        : "";
    return (
        "<button class='sow-store__buy" +
        (liveOffer ? " sow-store__buy--on-sale" : "") +
        (insufficient ? " sow-store__buy--insufficient" : "") +
        "' type='button' data-command='unlock_leader' data-currency='" +
        currency +
        "' data-leader-id='" +
        esc(offer.id) +
        "'" +
        disabled +
        ">" +
        strikeHtml +
        renderCurrencyAmount(cost, isGems ? "gem" : "crown", amountClass) +
        "</button>"
    );
}

export function renderLeaderPurchase(leader: MenuLeader) {
    const offer = storeLeaderById(leader.id);
    const leaderActions =
        !offer || offer.owned || offer.permanently_free
            ? ""
            : renderLeaderCurrencyButton(offer, "crowns") + renderLeaderCurrencyButton(offer, "gems");
    return leaderActions ? "<div class='sow-heroes__purchase-actions'>" + leaderActions + "</div>" : "";
}

export { renderSkinsButton } from "./main_menu.skins.ts";

export function renderSkinPickerModal() {
    return renderSkinPicker(renderStoreSkinPromo);
}

export function openLeaderPurchase(leaderId: string, currency: string, storeOffer?: MenuStoreOffer | null) {
    const offer = storeLeaderById(leaderId);
    const isGems = currency === "gems";
    const resolvedOffer =
        storeOffer || (offer ? activeOfferForItem("leader", offer.id, isGems ? "gems" : "crowns") : null);
    const cost = resolvedOffer
        ? resolvedOffer.cost
        : offer && (isGems ? offer.cost_gems : offer.cost_crowns);
    if (!offer || offer.owned || (menuUi.state && menuUi.state.store_busy)) return;
    if (storeBalance(isGems ? "gems" : "crowns") < Number(cost || 0)) {
        MenuSfx.purchaseDenied();
        return;
    }
    menuUi.state!.error = null;
    const offerId = resolvedOffer ? resolvedOffer.id : undefined;
    menuUi.purchaseIntent = { type: "leader", leaderId: offer.id, offerId: offerId };
    menuUi.purchaseModal = {
        type: "leader",
        leaderId: offer.id,
        currency: currency,
        offerId: offerId,
        phase: "confirm",
        submitted: false,
    };
    MenuSfx.purchaseOpen();
    trackStoreEvent("store_buy_tap", "leader", offer.id, isGems ? "gems" : "crowns");
    render();
}

export function openSkinPurchase(skinId: string, currency: string, storeOffer?: MenuStoreOffer | null) {
    const skin = storeSkinById(skinId);
    const isGems = currency !== "crowns";
    const resolvedOffer =
        storeOffer || (skin ? activeOfferForItem("skin", skin.id, isGems ? "gems" : "crowns") : null);
    const cost = resolvedOffer ? resolvedOffer.cost : skin && (isGems ? skin.cost_gems : skin.cost_crowns);
    if (!skin || skin.owned || (menuUi.state && menuUi.state.store_busy)) return;
    if (storeBalance(isGems ? "gems" : "crowns") < Number(cost || 0)) {
        MenuSfx.purchaseDenied();
        return;
    }
    menuUi.state!.error = null;
    const offerId = resolvedOffer ? resolvedOffer.id : undefined;
    menuUi.purchaseIntent = { type: "skin", skinId: skin.id, offerId: offerId };
    menuUi.purchaseModal = {
        type: "skin",
        skinId: skin.id,
        currency: isGems ? "gems" : "crowns",
        offerId: offerId,
        phase: "confirm",
        submitted: false,
    };
    MenuSfx.purchaseOpen();
    trackStoreEvent("store_buy_tap", "skin", skin.id, isGems ? "gems" : "crowns");
    render();
}

export function openOfferPurchase(offerId: string, currency?: string) {
    const bundleOffer = storeBundleOfferById(offerId);
    if (bundleOffer) {
        const quote = computeBundleQuote(bundleOffer);
        const isGems = currency === "gems";
        const cost = isGems ? quote.costGems : quote.costCrowns;
        if (quote.allOwned || (menuUi.state && menuUi.state.store_busy)) return;
        if (storeBalance(isGems ? "gems" : "crowns") < cost) {
            MenuSfx.purchaseDenied();
            return;
        }
        menuUi.state!.error = null;
        menuUi.purchaseIntent = {
            type: "store_bundle",
            bundleOfferId: bundleOffer.id,
        };
        menuUi.purchaseModal = {
            type: "store_bundle",
            bundleOfferId: bundleOffer.id,
            currency: isGems ? "gems" : "crowns",
            phase: "confirm",
            submitted: false,
        };
        MenuSfx.purchaseOpen();
        trackStoreEvent("store_buy_tap", "bundle", bundleOffer.id, isGems ? "gems" : "crowns");
        render();
        return;
    }
    const offer = storeOfferById(offerId);
    if (!offer || offerItemOwned(offer)) return;
    if (offer.kind === "skin") openSkinPurchase(offer.item_id, offer.currency, offer);
    else openLeaderPurchase(offer.item_id, offer.currency, offer);
}

function purchaseModalCost() {
    const modal = menuUi.purchaseModal!;
    if (modal.type === "store_bundle") {
        const bundle = storeBundleOfferById(modal.bundleOfferId);
        if (!bundle) return 0;
        const quote = computeBundleQuote(bundle);
        return modal.currency === "gems" ? quote.costGems : quote.costCrowns;
    }
    const offer = storeOfferById(modal.offerId);
    if (offer) return offer.cost;
    const isGems = modal.currency === "gems";
    if (modal.skinId) {
        const skin = storeSkinById(modal.skinId);
        return skin ? (isGems ? skin.cost_gems : skin.cost_crowns) : 0;
    }
    const leader = storeLeaderById(modal.leaderId);
    return leader ? (isGems ? leader.cost_gems : leader.cost_crowns) : 0;
}

function renderSkinCurrencyButton(skin: MenuSkinOffer, currency: "gems" | "crowns") {
    const isGems = currency === "gems";
    const liveOffer = activeOfferForItem("skin", skin.id, currency);
    const baseCost = Math.max(0, Number(isGems ? skin.cost_gems : skin.cost_crowns) || 0);
    const cost = liveOffer ? Number(liveOffer.cost) : baseCost;
    const insufficient = storeBalance(currency) < cost;
    const disabled = insufficient || (menuUi.state && menuUi.state.store_busy) ? " disabled" : "";
    const amountClass = insufficient ? "sow-store__currency-amount--insufficient" : "";
    const strikeHtml = liveOffer
        ? "<s class='sow-store__list-price'>" + esc(baseCost) + "</s> "
        : "";
    return (
        "<button class='sow-store__buy" +
        (liveOffer ? " sow-store__buy--on-sale" : "") +
        (insufficient ? " sow-store__buy--insufficient" : "") +
        "' type='button' data-command='open_skin_purchase' data-currency='" +
        currency +
        "' data-skin-id='" +
        esc(skin.id) +
        "'" +
        disabled +
        ">" +
        strikeHtml +
        renderCurrencyAmount(cost, isGems ? "gem" : "crown", amountClass) +
        "</button>"
    );
}

function renderStoreSkinPromo(skin: MenuSkinOffer) {
    const liveGemOffer = activeOfferForItem("skin", skin.id, "gems");
    const liveCrownOffer = activeOfferForItem("skin", skin.id, "crowns");
    const discountPct = liveGemOffer
        ? liveGemOffer.discount_percent
        : liveCrownOffer
          ? liveCrownOffer.discount_percent
          : 0;
    let action = "";
    if (!skin.owned && skin.cost_gems <= 0 && skin.cost_crowns <= 0) {
        const introReward = skin.id === "moon_rabbit";
        const achievementReward = skin.id === "imperial_vanguard";
        const introMission =
            introReward && menuUi.state?.first_run_onboarding_enabled !== false
                ? menuUi.state?.missions?.find(
                      (mission) => mission.id === "onboarding_0_moon_rabbit",
                  )
                : null;
        const missionReady = Boolean(introMission?.completed && !introMission.claimed);
        const command = missionReady
            ? "open_missions"
            : achievementReward
              ? "open_profile"
              : "open_campaign";
        const targetAttributes = missionReady
            ? ""
            : achievementReward
              ? " data-profile-tab='achievements'"
              : " data-saga-id='" +
                (introReward ? "deployment_practice" : "advanced_tactics") +
                "'" +
                (introReward ? " data-episode-id='deploy_ffa'" : "");
        action =
            "<div class='sow-store__buy-row'>" +
            "<button class='sow-store__buy' type='button' data-command='" + command + "'" +
            targetAttributes + ">" +
            esc(
                missionReady
                    ? SOW_t("missions.directive_view_all")
                    : achievementReward
                      ? SOW_t("profile.achievements")
                      : SOW_t(
                          introReward
                              ? "lobbies.campaign_deploy_ffa_title"
                              : "lobbies.campaign_advanced_tactics_title",
                      ),
            ) +
            "</button></div>";
    } else if (!skin.owned) {
        action =
            "<div class='sow-store__buy-row'>" +
            renderSkinCurrencyButton(skin, "gems") +
            (Number(skin.cost_crowns) > 0 ? renderSkinCurrencyButton(skin, "crowns") : "") +
            "</div>";
    }
    return renderSkinCard(skin, action, discountPct);
}

function renderBundleCurrencyButton(
    bundle: MenuStoreBundleOffer,
    currency: "crowns" | "gems",
    baseCost: number,
    cost: number,
) {
    const isGems = currency === "gems";
    const onSale = baseCost > cost;
    const insufficient = storeBalance(currency) < cost;
    const disabled = insufficient || (menuUi.state && menuUi.state.store_busy) ? " disabled" : "";
    const amountClass = insufficient ? "sow-store__currency-amount--insufficient" : "";
    const strikeHtml = onSale ? "<s class='sow-store__list-price'>" + esc(baseCost) + "</s> " : "";
    return (
        "<button class='sow-store__buy sow-store__bundle-buy" +
        (onSale ? " sow-store__buy--on-sale" : "") +
        (insufficient ? " sow-store__buy--insufficient" : "") +
        "' type='button' data-command='open_offer_purchase' data-offer-id='" +
        esc(bundle.id) +
        "' data-currency='" +
        currency +
        "'" +
        disabled +
        ">" +
        strikeHtml +
        renderCurrencyAmount(cost, isGems ? "gem" : "crown", amountClass) +
        "</button>"
    );
}

function storeBundleText(bundle: MenuStoreBundleOffer, field: "title" | "subtitle"): string {
    const themeKey = String(bundle.theme_key || "")
        .trim()
        .toLowerCase();
    if (themeKey) {
        const key = "store.bundle_" + themeKey + "_" + field;
        const translated = SOW_t(key);
        if (translated && translated !== key) return translated;
    }
    return bundle[field];
}

function renderStoreBundleOfferCard(bundle: MenuStoreBundleOffer) {
    const quote = computeBundleQuote(bundle);
    if (!quote.items.length) return "";
    const isSkin = bundle.kind === "skin";

    const portraitsHtml = quote.items
        .map(function (item) {
            return (
                "<span class='sow-store__bundle-portrait" +
                (isSkin ? " is-skin" : "") +
                (item.owned ? " is-owned" : "") +
                "'><img " +
                (isSkin ? skinIconAttributes(item.id, item.art) : "src='" + esc(item.art) + "'") +
                " alt='" +
                esc(item.name) +
                "' width='72' height='72' loading='lazy'>" +
                (item.owned ? "<i class='sow-store__bundle-owned-check'>✓</i>" : "") +
                "</span>"
            );
        })
        .join("");

    const rosterChipsHtml = quote.items
        .map(function (item) {
            if (isSkin) {
                return (
                    "<span class='sow-store__bundle-chip" +
                    (item.owned ? " is-owned" : "") +
                    "'>" +
                    (item.owned ? "✓ " : "") +
                    esc(item.name) +
                    "</span>"
                );
            }
            return (
                "<button type='button' class='sow-store__bundle-chip" +
                (item.owned ? " is-owned" : "") +
                "' data-command='open_hero_info' data-leader-id='" +
                esc(item.id) +
                "' data-hero-info-tab='overview'>" +
                (item.owned ? "✓ " : "") +
                esc(item.name) +
                "</button>"
            );
        })
        .join("");

    const proratedNote =
        quote.ownedCount > 0 && !quote.allOwned
            ? "<span class='sow-store__bundle-prorated'>✓ " +
              esc(quote.ownedCount + "/" + quote.items.length) +
              " " +
              esc(SOW_t("store.unlocked")) +
              "</span>"
            : "";

    const actionsHtml = quote.allOwned
        ? "<div class='sow-store__bundle-complete'><span class='sow-store__offer-state'>✓ " +
          esc(SOW_t("store.unlocked")) +
          "</span></div>"
        : "<div class='sow-store__buy-row sow-store__bundle-actions'>" +
          renderBundleCurrencyButton(bundle, "crowns", quote.baseCrowns, quote.costCrowns) +
          renderBundleCurrencyButton(bundle, "gems", quote.baseGems, quote.costGems) +
          "</div>";

    return (
        "<article class='sow-store__bundle-card is-theme-" +
        esc(bundle.theme_key) +
        (quote.allOwned ? " is-owned" : "") +
        "'>" +
        "<div class='sow-store__bundle-main'>" +
        "<div class='sow-store__bundle-top'>" +
        "<em class='sow-store__bundle-kicker'>" +
        esc(SOW_t(isSkin ? "store.skins" : "store.leaders")) +
        "</em>" +
        "<span class='sow-store__bundle-badges'>" +
        "<span class='sow-store__bundle-timer'>" +
        esc(offerTimeLeft(bundle.ends_at)) +
        "</span>" +
        "<b class='sow-store__bundle-discount'>-" +
        esc(bundle.discount_percent) +
        "%</b>" +
        "</span>" +
        "</div>" +
        "<div class='sow-store__bundle-visual'>" +
        "<div class='sow-store__bundle-portraits'>" +
        portraitsHtml +
        "</div>" +
        "<div class='sow-store__bundle-copy'>" +
        "<h3>" +
        esc(storeBundleText(bundle, "title")) +
        "</h3>" +
        "<p>" +
        esc(storeBundleText(bundle, "subtitle")) +
        "</p>" +
        proratedNote +
        "</div>" +
        "</div>" +
        "<div class='sow-store__bundle-chips'>" +
        rosterChipsHtml +
        "</div>" +
        "</div>" +
        "<div class='sow-store__bundle-rail'>" +
        actionsHtml +
        "</div>" +
        "</article>"
    );
}

function renderBundlesShowcaseSection(bundles: MenuStoreBundleOffer[]) {
    const cards = bundles.map(renderStoreBundleOfferCard).join("");
    if (!cards) return "";
    return (
        "<div class='sow-store__section-head sow-store__section-head--meta'><span>" +
        esc(SOW_t("store.ends_in", { time: offerTimeLeft(bundles[0].ends_at) })) +
        "</span></div>" +
        "<div class='sow-store__bundle-showcase'>" +
        cards +
        "</div>"
    );
}

function leaderOfferOnSale(offer: MenuLeaderOffer) {
    return activeOfferForItem("leader", offer.id, "gems") || activeOfferForItem("leader", offer.id, "crowns");
}

// Store leader card. The whole card opens the leader dossier (the inspect
// button stretches over it); the buy column sits above that layer and holds
// one row per currency the leader is actually sold for.
function renderStoreHero(offer: MenuLeaderOffer) {
    const leader = leaderById(offer.id);
    const sale = leaderOfferOnSale(offer);
    const discountPct = sale ? sale.discount_percent : 0;
    const rarity = leader && leader.rarity ? leader.rarity : "";
    const buyButtons =
        (Number(offer.cost_crowns) > 0 || activeOfferForItem("leader", offer.id, "crowns")
            ? renderLeaderCurrencyButton(offer, "crowns")
            : "") +
        (Number(offer.cost_gems) > 0 || activeOfferForItem("leader", offer.id, "gems")
            ? renderLeaderCurrencyButton(offer, "gems")
            : "");
    return (
        "<article class='sow-store__leader" +
        (discountPct > 0 ? " is-on-sale" : "") +
        "'" +
        (rarity ? " data-rarity='" + esc(rarity) + "'" : "") +
        ">" +
        "<button type='button' class='sow-store__leader-inspect' data-command='open_hero_info' data-leader-id='" +
        esc(offer.id) +
        "' data-hero-info-tab='overview'>" +
        "<span class='sow-store__leader-art'><img src='" +
        esc(avatarImage(offer.id)) +
        "' alt='' width='192' height='192' loading='lazy' decoding='async'></span>" +
        "<span class='sow-store__leader-copy'>" +
        (rarity
            ? "<em class='sow-store__leader-rarity'>" + esc(SOW_t("heroes.rarity_" + rarity)) + "</em>"
            : "") +
        "<strong class='sow-store__leader-name'>" +
        esc(leaderDisplayName(leader)) +
        "</strong><small class='sow-store__leader-civ'>" +
        esc(leaderCivilization(leader)) +
        "</small></span>" +
        "</button>" +
        (discountPct > 0 ? "<b class='sow-store__discount'>-" + esc(discountPct) + "%</b>" : "") +
        (buyButtons ? "<div class='sow-store__leader-buy'>" + buyButtons + "</div>" : "") +
        "</article>"
    );
}

function storeLockedLeaders(leaders: MenuLeaderOffer[]) {
    return leaders
        .filter(function (offer) {
            return !offer.owned && !offer.permanently_free && Number(offer.cost_crowns) > 0;
        })
        .sort(function (left, right) {
            const leftSale = leaderOfferOnSale(left) ? 0 : 1;
            const rightSale = leaderOfferOnSale(right) ? 0 : 1;
            if (leftSale !== rightSale) return leftSale - rightSale;
            return Number(left.cost_crowns) - Number(right.cost_crowns);
        });
}

function renderHeroSection(locked: MenuLeaderOffer[]) {
    return (
        "<div class='sow-store__section-head sow-store__section-head--meta'><button class='sow-store__link' type='button' data-command='main_nav' data-nav-screen='heroes'>" +
        esc(SOW_t("store.view_heroes")) +
        "</button></div><div class='sow-store__leader-grid'>" +
        locked.map(renderStoreHero).join("") +
        "</div>"
    );
}

function renderSkinsSection(skins: MenuSkinOffer[]) {
    const sorted = skins.slice().sort(function (left, right) {
        const leftOwned = left.owned ? 1 : 0;
        const rightOwned = right.owned ? 1 : 0;
        if (leftOwned !== rightOwned) return leftOwned - rightOwned;
        const leftSale =
            activeOfferForItem("skin", left.id, "gems") ||
            activeOfferForItem("skin", left.id, "crowns")
                ? 0
                : 1;
        const rightSale =
            activeOfferForItem("skin", right.id, "gems") ||
            activeOfferForItem("skin", right.id, "crowns")
                ? 0
                : 1;
        if (leftSale !== rightSale) return leftSale - rightSale;
        return Number(left.cost_gems || 0) - Number(right.cost_gems || 0);
    });
    return (
        "<div class='sow-store__skin-grid sow-store__skin-grid--patterns'>" +
        (sorted.map(renderStoreSkinPromo).join("") ||
            "<p class='sow-menu__empty'>" + esc(SOW_t("store.offers_unavailable")) + "</p>") +
        "</div>"
    );
}

export const STORE_TAB_ORDER = ["leaders", "skins", "bundles"] as const;
export type StoreTab = (typeof STORE_TAB_ORDER)[number];

// Only categories that have something to sell get a tab; skins always do
// (owned skins stay listed to equip). The remembered tab falls back to the
// first available one when its category is empty.
function storeTabs(leaders: MenuLeaderOffer[], skins: MenuSkinOffer[]) {
    const locked = storeLockedLeaders(leaders);
    const bundles = storeBundleOffers();
    const tabs: { id: StoreTab; label: string; count: number; body: () => string }[] = [];
    if (locked.length)
        tabs.push({
            id: "leaders",
            label: SOW_t("store.leaders"),
            count: locked.length,
            body: () => renderHeroSection(locked),
        });
    tabs.push({
        id: "skins",
        label: SOW_t("store.skins"),
        count: skins.filter((skin) => !skin.owned).length,
        body: () => renderSkinsSection(skins),
    });
    if (bundles.length)
        tabs.push({
            id: "bundles",
            label: SOW_t("store.weekly_bundles"),
            count: bundles.length,
            body: () => renderBundlesShowcaseSection(bundles),
        });
    return tabs;
}

function renderStoreTabs(leaders: MenuLeaderOffer[], skins: MenuSkinOffer[]) {
    const tabs = storeTabs(leaders, skins);
    const active = tabs.find((tab) => tab.id === menuUi.storeTab) || tabs[0];
    const bar = tabs
        .map(function (tab) {
            const selected = tab === active;
            return (
                "<button type='button' role='tab' id='sow-store-tab-" +
                tab.id +
                "' class='sow-store__tab" +
                (selected ? " is-active" : "") +
                "' aria-selected='" +
                selected +
                "' aria-controls='sow-store-tabpanel' tabindex='" +
                (selected ? "0" : "-1") +
                "' data-command='switch_store_tab' data-store-tab='" +
                tab.id +
                "'><span class='sow-store__tab-label'>" +
                esc(tab.label) +
                "</span>" +
                (tab.count > 0 ? "<span class='sow-store__tab-badge'>" + esc(tab.count) + "</span>" : "") +
                "</button>"
            );
        })
        .join("");
    return (
        "<nav class='sow-store__tabs' role='tablist' aria-label='" +
        esc(SOW_t("store.shop")) +
        "'>" +
        bar +
        "</nav>" +
        "<section class='sow-store__section sow-store__tabpanel" +
        (active.id === "bundles" ? " sow-store__section--bundles" : "") +
        "' id='sow-store-tabpanel' role='tabpanel' aria-labelledby='sow-store-tab-" +
        active.id +
        "' data-store-tabpanel='" +
        active.id +
        "'>" +
        active.body() +
        "</section>"
    );
}

function purchaseItemOwned() {
    if (!menuUi.purchaseIntent) return false;
    if (menuUi.purchaseIntent.type === "store_bundle") {
        const bundle = storeBundleOfferById(menuUi.purchaseIntent.bundleOfferId);
        return !!bundle && computeBundleQuote(bundle).allOwned;
    }
    if (menuUi.purchaseIntent.skinId) {
        const skin = storeSkinById(menuUi.purchaseIntent.skinId);
        return !!skin && !!skin.owned;
    }
    const offer = storeLeaderById(menuUi.purchaseIntent.leaderId);
    return !!offer && !!offer.owned;
}

function renderPurchaseArt(
    leader: MenuLeader | null,
    skin: MenuSkinOffer | null,
    bundle: MenuGemBundle | null,
    storeBundle: MenuStoreBundleOffer | null,
    success: boolean,
) {
    let visualClass = "";
    let art;
    if (storeBundle) {
        const quote = computeBundleQuote(storeBundle);
        visualClass = " sow-purchase-modal__visual--bundle sow-purchase-modal__visual--store-bundle";
        art =
            "<div class='sow-store__bundle-portraits sow-store__bundle-portraits--modal'>" +
            quote.items
                .map(function (item) {
                    return (
                        "<span class='sow-store__bundle-portrait" +
                        (storeBundle.kind === "skin" ? " is-skin" : "") +
                        "'><img " +
                        (storeBundle.kind === "skin"
                            ? skinIconAttributes(item.id, item.art)
                            : "src='" + esc(item.art) + "'") +
                        " alt='" +
                        esc(item.name) +
                        "' width='88' height='88'></span>"
                    );
                })
                .join("") +
            "</div>";
    } else if (bundle) {
        const bundleArt = bundle.asset_path
            ? asset(bundle.asset_path)
            : asset("gameplay/store/gem_bundles/" + bundle.id + ".webp");
        visualClass = " sow-purchase-modal__visual--bundle";
        art =
            "<img class='sow-purchase-modal__art-image sow-purchase-modal__art-image--bundle sow-purchase-modal__bundle-token' src='" +
            esc(bundleArt) +
            "' alt='' width='128' height='128'>";
    } else if (skin) {
        visualClass = " sow-purchase-modal__visual--skin";
        art =
            "<img class='sow-purchase-modal__art-image sow-purchase-modal__art-image--skin' " +
            skinIconAttributes(skin.id, asset(skin.asset_path)) +
            " alt='" +
            esc(skinName(skin)) +
            "' width='256' height='256'>";
    } else {
        const artSlug = leaderArtSlug(leader);
        const portrait =
            typeof window.matchMedia === "function"
                ? window.matchMedia("(orientation: portrait)").matches
                : window.innerHeight >= window.innerWidth;
        const mobileArt = leaderArtUrl(artSlug, "mobile");
        const desktopArt = leaderArtUrl(artSlug, "desktop");
        art =
            "<picture><source media='(orientation: portrait)' srcset='" +
            esc(mobileArt) +
            "'><source media='(orientation: landscape)' srcset='" +
            esc(desktopArt) +
            "'><img class='sow-purchase-modal__art-image' src='" +
            esc(portrait ? mobileArt : desktopArt) +
            "' alt='" +
            esc(leaderDisplayName(leader)) +
            "'></picture>";
    }
    const effects = success
        ? "<div class='sow-purchase-modal__effects' aria-hidden='true'><i></i><i></i><i></i><i></i><i></i><i></i><i></i><i></i></div>"
        : "";
    return "<div class='sow-purchase-modal__visual" + visualClass + "'>" + art + "</div>" + effects;
}

export function renderPurchaseModal() {
    if (!menuUi.purchaseModal) return "";
    const leader = menuUi.purchaseModal.leaderId ? leaderById(menuUi.purchaseModal.leaderId) : null;
    const offer = menuUi.purchaseModal.leaderId ? storeLeaderById(menuUi.purchaseModal.leaderId) : null;
    const skin = menuUi.purchaseModal.skinId ? storeSkinById(menuUi.purchaseModal.skinId) : null;
    const bundle =
        menuUi.purchaseModal.type === "bundle"
            ? storeBundleByProductId(menuUi.purchaseModal.productId)
            : null;
    const storeBundle =
        menuUi.purchaseModal.type === "store_bundle"
            ? storeBundleOfferById(menuUi.purchaseModal.bundleOfferId)
            : null;
    if (
        (menuUi.purchaseModal.leaderId && (!leader || !offer)) ||
        (menuUi.purchaseModal.skinId && !skin) ||
        (menuUi.purchaseModal.type === "bundle" && !bundle) ||
        (menuUi.purchaseModal.type === "store_bundle" && !storeBundle)
    )
        return "";
    const isProduct = menuUi.purchaseModal.type === "product";
    const success = menuUi.purchaseModal.phase === "success";
    const spending = menuUi.purchaseModal.phase === "spending";
    const processing = menuUi.purchaseModal.phase === "processing";
    const busy =
        menuUi.purchaseModal.submitted ||
        menuUi.storeCheckoutBusy ||
        (menuUi.state && menuUi.state.store_busy);
    const itemName = bundle
        ? SOW_t("store.gems_count", { amount: bundle.gems })
        : storeBundle
          ? storeBundleText(storeBundle, "title")
          : skin
            ? skinName(skin)
            : leaderDisplayName(leader);
    const heading = bundle
        ? "<span class='sow-purchase-modal__bundle-amount sow-purchase-modal__price--gem'>" +
          renderCurrencyAmount(bundle.gems, "gem") +
          "</span>"
        : esc(itemName);
    // "product" modals only show delivery of an already paid leader/skin.
    const storeOffer = storeOfferById(menuUi.purchaseModal.offerId);
    const storeBundleQuote = storeBundle ? computeBundleQuote(storeBundle) : null;
    const currencyKind = menuUi.purchaseModal.currency === "gems" ? "gem" : "crown";
    const baseCost = storeBundleQuote
        ? menuUi.purchaseModal.currency === "gems"
            ? storeBundleQuote.baseGems
            : storeBundleQuote.baseCrowns
        : storeOffer
          ? storeOffer.base_cost
          : 0;
    const summary =
        bundle || isProduct
            ? ""
            : (baseCost > 0
                  ? "<s class='sow-store__list-price'>" +
                    renderCurrencyAmount(baseCost, currencyKind) +
                    "</s> "
                  : "") + renderCurrencyAmount(purchaseModalCost(), currencyKind);
    const error =
        !success && !spending && !processing && menuUi.state && menuUi.state.error
            ? "<div class='sow-menu__status sow-menu__status--error' role='alert'>" +
              esc(localizedText(menuUi.state.error)) +
              "</div>"
            : "";
    const body = success
        ? skin
            ? "<p class='sow-purchase-modal__equip-prompt'>" +
              esc(SOW_t("store.equip_prompt")) +
              "</p><div class='sow-menu__modal-actions sow-purchase-modal__skin-actions'><button class='sow-menu__primary' type='button' data-command='equip_skin' data-skin-id='" +
              esc(skin.id) +
              "'>" +
              esc(SOW_t("store.equip")) +
              "</button><button class='sow-menu__ghost-button' type='button' data-command='cancel_purchase'>" +
              esc(SOW_t("tutorial.continue")) +
              "</button></div>"
            : "<div class='sow-menu__modal-actions'><button class='sow-menu__primary' type='button' data-command='cancel_purchase'>" +
              esc(SOW_t("tutorial.continue")) +
              "</button></div>"
        : processing
          ? menuUi.purchaseModal.timedOut
              ? "<div class='sow-menu__modal-actions'><button class='sow-menu__primary' type='button' data-command='cancel_purchase'>" +
                esc(SOW_t("tutorial.continue")) +
                "</button></div>"
              : "<div class='sow-purchase-modal__pending' aria-busy='true' aria-hidden='true'><i></i></div>"
          : spending
            ? "<div class='sow-purchase-modal__spend' aria-hidden='true'><i></i><i></i><i></i></div>"
            : "<div class='sow-menu__modal-actions'><button class='sow-menu__ghost-button' type='button' data-command='cancel_purchase'>" +
              esc(SOW_t("lobbies.cancel")) +
              "</button><button class='sow-menu__primary' type='button' data-command='confirm_purchase'" +
              (busy ? " disabled" : "") +
              ">" +
              esc(SOW_t("store.buy")) +
              "</button></div>";
    const eyebrow = success ? SOW_t("store.unlocked") : SOW_t("store.purchase");
    const price =
        success || spending || processing || !summary
            ? ""
            : "<strong class='sow-purchase-modal__price sow-purchase-modal__price--" +
              currencyKind +
              "'>" +
              summary +
              "</strong>";
    const successClass = success ? " is-success" : "";
    const skinPurchaseClass = success && skin ? " is-skin-purchase" : "";
    const itemClass = menuUi.purchaseModal.leaderId ? " is-leader" : "";
    const phaseClass =
        (spending ? " is-spending" : processing ? " is-processing" : "") +
        (reducedRewardMotion() ? " is-reduced-motion" : "");
    const head = spending
        ? ""
        : "<div class='sow-menu__modal-head'><div><p class='sow-purchase-modal__eyebrow'>" +
          esc(eyebrow) +
          "</p><h2>" +
          heading +
          "</h2></div></div>";
    return (
        "<div class='sow-menu__overlay" +
        skinPurchaseClass +
        "' data-menu-overlay='purchase'><section class='sow-menu__modal sow-purchase-modal" +
        successClass +
        itemClass +
        phaseClass +
        "' role='dialog' aria-modal='true' aria-live='polite' aria-busy='" +
        (spending || processing ? "true" : "false") +
        "' aria-label='" +
        esc(itemName) +
        "'><div class='sow-purchase-modal__layout'>" +
        renderPurchaseArt(leader, skin, bundle, storeBundle, success) +
        "<div class='sow-purchase-modal__copy'>" +
        head +
        price +
        error +
        body +
        "</div></div></section></div>"
    );
}

export function resolvePurchaseModal() {
    if (
        !menuUi.purchaseModal ||
        menuUi.purchaseModal.phase === "success" ||
        !menuUi.purchaseModal.submitted ||
        !menuUi.purchaseIntent
    )
        return;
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
    if (purchaseItemOwned()) {
        if (menuUi.purchaseModal.type === "leader" && menuUi.purchaseModal.leaderId) {
            menuUi.tempSelectedLeader = menuUi.purchaseModal.leaderId;
            menuUi.tempSelectedRandom = false;
            stageLeaderSelection(false, menuUi.purchaseModal.leaderId);
            send("set_leader", {
                leader_id: menuUi.purchaseModal.leaderId,
                prefer_random: false,
            });
        }
        menuUi.storeCheckoutRequestId = null;
        menuUi.storeCheckoutBusy = false;
        trackStoreEvent(
            "store_purchase_complete",
            menuUi.purchaseModal.type,
            menuUi.purchaseModal.type === "skin"
                ? menuUi.purchaseModal.skinId
                : menuUi.purchaseModal.type === "store_bundle"
                  ? menuUi.purchaseModal.bundleOfferId
                  : menuUi.purchaseModal.leaderId,
            menuUi.purchaseModal.currency === "gems" ? "gems" : "crowns",
        );
        menuUi.purchaseModal.phase = "spending";
        menuUi.purchaseModal.submitted = false;
        menuUi.purchaseIntent = null;
        if (menuUi.state) menuUi.state.error = null;
        beginPurchaseSuccessReveal();
    } else if (menuUi.state && !menuUi.state.store_busy && menuUi.state.error) {
        MenuSfx.purchaseDenied();
        menuUi.purchaseModal.submitted = false;
        menuUi.purchaseIntent = null;
    }
}

export function renderStore() {
    const store = menuUi.state!.store || {};
    const leaders = Array.isArray(store.leaders) ? store.leaders : [];
    const skins = Array.isArray(store.skins) ? store.skins : [];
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
    const bodyHtml = renderStoreTabs(leaders, skins);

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
