import { avatarImageAttribute } from "./avatar-presentation.ts";
import {
    renderDiscount,
    renderSkinCard,
    renderSkinPicker,
    renderSkinPreview,
    renderStoreCard,
    skinIconAttributes,
    skinName,
} from "./main_menu.skins.ts";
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
    send,
    stageLeaderSelection,
} from "./main_menu.core.ts";
import { reducedRewardMotion, render } from "./main_menu.shell.ts";
import type {
    MenuGemBundle,
    MenuLeader,
    MenuLeaderOffer,
    MenuSkinOffer,
    MenuStoreBundleOffer,
    MenuStoreOffer,
} from "./main_menu.state.ts";

// Shared shop. Only the platform surface can initiate or reconcile real-money payments.
let purchaseSuccessTimer: number | null = null;

// Store funnel: store_open -> store_buy_tap -> store_checkout_open (real
// money only) -> store_purchase_complete. Taxonomy lives in
// experience_events.js and sow-data/src/events.rs.
export function trackStoreEvent(name: string, kind: string, itemId: string | undefined, currency: string) {
    if (typeof window.SOW_trackExperienceEvent !== "function") return;
    window.SOW_trackExperienceEvent({
        name: name,
        props: { kind: kind, item_id: String(itemId || ""), currency: currency },
    });
}

// Building a number format is slow and the hero list needs hundreds of prices.
let priceLocale = "";
let priceFormat: Intl.NumberFormat | null = null;
function priceText(amount: number) {
    const locale = window.SOW_LOCALE || "en";
    if (!priceFormat || priceLocale !== locale) {
        priceLocale = locale;
        priceFormat = new Intl.NumberFormat(locale, { numberingSystem: "latn" });
    }
    return priceFormat.format(amount);
}

function renderCurrencyAmount(amount: number, kind: "gem" | "crown", amountClass?: string) {
    const className = amountClass ? " class='" + esc(amountClass) + "'" : "";
    return (
        "<img class='sow-store__currency-icon' src='" +
        esc(currencyAsset(kind)) +
        "' alt='" +
        esc(SOW_t(kind === "gem" ? "store.gems" : "store.crowns")) +
        "'> <span" +
        className +
        ">" +
        esc(priceText(amount)) +
        "</span>"
    );
}

function storeBalance(currency: "gems" | "crowns") {
    return Math.max(0, Number(menuUi.state && menuUi.state[currency]) || 0);
}

export function beginPurchaseSuccessReveal() {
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

export function storeLeaderById(id: string | undefined) {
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

export function storeSkinById(id: string) {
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

// A short balance may navigate to packs, never straight to a paid checkout.
function currencyAction(command: string, currency: "crowns" | "gems", insufficient: boolean) {
    const topUp = insufficient && currency === "gems" && window.SOW_PORTAL === "jest";
    const action = topUp
        ? "data-command='main_nav' data-nav-screen='store' data-store-tab='gems' data-top-up"
        : "data-command='" + command + "'";
    return action + ((insufficient && !topUp) || menuUi.state?.store_busy ? " disabled" : "");
}

type StoreCurrency = "crowns" | "gems";

/** One price. `data` says what it buys; `className` is only for the gold button of the main offer. */
function renderPriceButton(
    command: string,
    data: string,
    currency: StoreCurrency,
    baseCost: number,
    cost: number,
    className = "",
) {
    const insufficient = storeBalance(currency) < cost;
    const onSale = cost < baseCost;
    return (
        "<button class='sow-store__buy" +
        (onSale ? " sow-store__buy--on-sale" : "") +
        (insufficient ? " sow-store__buy--insufficient" : className) +
        "' type='button' " +
        currencyAction(command, currency, insufficient) +
        " data-currency='" +
        currency +
        "' " +
        data +
        ">" +
        (onSale ? "<s class='sow-store__list-price'>" + esc(priceText(baseCost)) + "</s> " : "") +
        renderCurrencyAmount(
            cost,
            currency === "gems" ? "gem" : "crown",
            insufficient ? "sow-store__currency-amount--insufficient" : "",
        ) +
        "</button>"
    );
}

/** The prices of a hero, or none if the player already has them. */
function renderLeaderPrices(offer: MenuLeaderOffer, order: StoreCurrency[] = ["crowns", "gems"], firstClass = "") {
    if (offer.owned || offer.permanently_free) return "";
    return order
        .map(function (currency, index) {
            const baseCost = Math.max(0, Number(currency === "gems" ? offer.cost_gems : offer.cost_crowns) || 0);
            if (!baseCost) return "";
            const sale = activeOfferForItem("leader", offer.id, currency);
            return renderPriceButton(
                "unlock_leader",
                "data-leader-id='" + esc(offer.id) + "'",
                currency,
                baseCost,
                sale ? Number(sale.cost) : baseCost,
                index === 0 ? firstClass : "",
            );
        })
        .join("");
}

export function renderLeaderPurchase(leader: MenuLeader) {
    const offer = storeLeaderById(leader.id);
    const prices = offer ? renderLeaderPrices(offer) : "";
    return prices ? "<div class='sow-heroes__purchase-actions'>" + prices + "</div>" : "";
}

export { renderSkinsButton } from "./main_menu.skins.ts";

export function renderSkinPickerModal() {
    return renderSkinPicker(renderStoreSkinPromo);
}

export function renderSkinPreviewModal() {
    return renderSkinPreview(renderSkinUnlock);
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

// Event ids allow no colons: "bundle:weekly:2950:europe" is reported as "europe".
function bundleEventId(bundleOfferId: string | undefined) {
    return String(bundleOfferId || "").split(":").pop();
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
        trackStoreEvent("store_buy_tap", "bundle", bundleEventId(bundleOffer.id), isGems ? "gems" : "crowns");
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

function renderSkinPrice(skin: MenuSkinOffer, currency: StoreCurrency) {
    const baseCost = Math.max(0, Number(currency === "gems" ? skin.cost_gems : skin.cost_crowns) || 0);
    if (!baseCost) return "";
    const sale = activeOfferForItem("skin", skin.id, currency);
    return renderPriceButton(
        "open_skin_purchase",
        "data-skin-id='" + esc(skin.id) + "'",
        currency,
        baseCost,
        sale ? Number(sale.cost) : baseCost,
    );
}

/** How a skin the player does not own is bought or earned. */
function renderSkinUnlock(skin: MenuSkinOffer) {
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
              : introReward
                ? "open_missions"
                : "start_campaign_episode";
        const targetAttributes = missionReady
            ? ""
            : achievementReward
              ? " data-profile-tab='achievements'"
              : introReward
                ? ""
                : " data-episode-id='deploy_ffa'";
        action =
            "<div class='sow-store__buy-row'>" +
            (achievementReward
                ? "<p class='sow-store__skin-requirement'><strong>" +
                  esc(SOW_t("profile.achievement_battle_hardened_title")) +
                  "</strong><span>" +
                  esc(SOW_t("profile.achievement_battle_hardened_description")) +
                  "</span></p>"
                : "") +
            "<button class='sow-store__buy' type='button' data-command='" + command + "'" +
            targetAttributes + ">" +
            esc(
                missionReady
                    ? SOW_t("missions.directive_view_all")
                    : achievementReward
                      ? SOW_t("profile.achievements")
                      : SOW_t("lobbies.campaign_deploy_ffa_title"),
            ) +
            "</button></div>";
    } else if (!skin.owned) {
        action =
            "<div class='sow-store__buy-row'>" +
            renderSkinPrice(skin, "crowns") +
            renderSkinPrice(skin, "gems") +
            "</div>";
    }
    return action;
}

function itemDiscount(kind: "leader" | "skin", itemId: string) {
    const offer = activeOfferForItem(kind, itemId, "gems") || activeOfferForItem(kind, itemId, "crowns");
    return offer ? offer.discount_percent : 0;
}

function renderStoreSkinPromo(skin: MenuSkinOffer) {
    return renderSkinCard(skin, renderSkinUnlock(skin), itemDiscount("skin", skin.id));
}

function storeBundleTitle(bundle: MenuStoreBundleOffer): string {
    const themeKey = String(bundle.theme_key || "")
        .trim()
        .toLowerCase();
    if (themeKey) {
        const key = "store.bundle_" + themeKey + "_title";
        const translated = SOW_t(key);
        if (translated && translated !== key) return translated;
    }
    return bundle.title;
}

function openHeroAttributes(leaderId: string) {
    return "data-command='open_hero_info' data-leader-id='" + esc(leaderId) + "' data-hero-info-tab='overview'";
}

// Three pictures cut on the slant. Each one opens its hero or its skin PREVIEW.
function renderBundleFace(item: BundleQuoteItem, isSkin: boolean) {
    const rarity = isSkin ? "" : leaderById(item.id)?.rarity || "";
    return (
        "<button type='button' class='sow-store__bundle-face" +
        (isSkin ? " is-skin" : "") +
        (item.owned ? " is-owned" : "") +
        "' " +
        (isSkin
            ? "data-command='preview_skin' data-skin-id='" + esc(item.id) + "' data-skin-card='" + esc(item.id) + "'"
            : openHeroAttributes(item.id) + (rarity ? " data-rarity='" + esc(rarity) + "'" : "")) +
        "><img " +
        (isSkin ? skinIconAttributes(item.id, item.art) : avatarImageAttribute(item.art)) +
        " alt='' width='192' height='192' loading='lazy' decoding='async'><span>" +
        esc(item.name) +
        "</span>" +
        (item.owned ? "<i class='sow-store__owned' aria-hidden='true'>✓</i>" : "") +
        "</button>"
    );
}

function renderBundleCard(bundle: MenuStoreBundleOffer, quote: ReturnType<typeof computeBundleQuote>) {
    const isSkin = bundle.kind === "skin";
    const data = "data-offer-id='" + esc(bundle.id) + "'";
    const partlyOwned =
        quote.ownedCount > 0 && !quote.allOwned
            ? "<span class='sow-store__bundle-prorated'>✓ " +
              esc(quote.ownedCount + "/" + quote.items.length) +
              " " +
              esc(SOW_t("store.unlocked")) +
              "</span>"
            : "";
    return (
        "<article class='sow-store__bundle-card is-theme-" +
        esc(bundle.theme_key) +
        (quote.allOwned ? " is-owned" : "") +
        "'><div class='sow-store__bundle-wall'>" +
        quote.items.map((item) => renderBundleFace(item, isSkin)).join("") +
        "</div><div class='sow-store__bundle-body'><h3>" +
        esc(storeBundleTitle(bundle)) +
        "</h3>" +
        partlyOwned +
        (quote.allOwned
            ? "<div class='sow-store__bundle-complete'>✓ " + esc(SOW_t("store.unlocked")) + "</div>"
            : "<div class='sow-store__buy-row'>" +
              renderPriceButton("open_offer_purchase", data, "crowns", quote.baseCrowns, quote.costCrowns) +
              renderPriceButton("open_offer_purchase", data, "gems", quote.baseGems, quote.costGems) +
              "</div>") +
        "</div>" +
        renderDiscount(quote.allOwned ? 0 : bundle.discount_percent) +
        "</article>"
    );
}

function renderBundles() {
    const cards = storeBundleOffers()
        .map((bundle) => ({ bundle, quote: computeBundleQuote(bundle) }))
        .filter(({ quote }) => quote.items.length > 0)
        .sort(
            (left, right) =>
                Number(left.quote.allOwned) - Number(right.quote.allOwned) ||
                left.quote.costCrowns - right.quote.costCrowns,
        )
        .map(({ bundle, quote }) => renderBundleCard(bundle, quote))
        .join("");
    return cards ? "<div class='sow-store__bundle-grid'>" + cards + "</div>" : "";
}

function renderHeroNote(offer: MenuLeaderOffer, leader: MenuLeader | null) {
    if (offer.owned || offer.permanently_free)
        return "<small class='sow-store__card-note is-good'>" + esc(SOW_t("store.unlocked")) + "</small>";
    if (offer.free_rotation)
        return "<small class='sow-store__card-note is-good'>" + esc(SOW_t("heroes.status_weekly_free")) + "</small>";
    return "<small class='sow-store__card-note'>" + esc(leaderCivilization(leader)) + "</small>";
}

function renderStoreHero(offer: MenuLeaderOffer) {
    const leader = leaderById(offer.id);
    const rarity = leader?.rarity || "";
    const prices = renderLeaderPrices(offer);
    return renderStoreCard({
        className: prices ? "" : " is-owned",
        attributes: rarity ? "data-rarity='" + esc(rarity) + "'" : "",
        open: openHeroAttributes(offer.id),
        image: avatarImageAttribute(avatarImage(offer.id)),
        label: rarity ? SOW_t("heroes.rarity_" + rarity) : "",
        name: leaderDisplayName(leader),
        note: renderHeroNote(offer, leader),
        discount: prices ? itemDiscount("leader", offer.id) : 0,
        action: prices || "<i class='sow-store__owned' aria-hidden='true'>✓</i>",
    });
}

// The hero of the week, large. The discounted price comes first and is gold when it can be paid.
function renderBanner(offer: MenuStoreOffer) {
    const hero = storeLeaderById(offer.item_id)!;
    const leader = leaderById(hero.id);
    const rarity = leader?.rarity || "";
    return (
        "<article class='sow-store__banner'" +
        (rarity ? " data-rarity='" + esc(rarity) + "'" : "") +
        "><img class='sow-store__banner-art' src='" +
        esc(leaderArtUrl(leaderArtSlug(leader), "desktop")) +
        "' alt='' width='1024' height='576' decoding='async'>" +
        "<button type='button' class='sow-store__banner-open' " +
        openHeroAttributes(hero.id) +
        "><span class='sow-store__banner-top'>" +
        renderDiscount(offer.discount_percent) +
        (rarity ? "<em class='sow-store__card-label'>" + esc(SOW_t("heroes.rarity_" + rarity)) + "</em>" : "") +
        "</span><strong class='sow-store__card-name'>" +
        esc(leaderDisplayName(leader)) +
        "</strong>" +
        renderHeroNote(hero, leader) +
        "</button><div class='sow-store__banner-buy'>" +
        renderLeaderPrices(
            hero,
            offer.currency === "gems" ? ["gems", "crowns"] : ["crowns", "gems"],
            " sow-store__buy--primary",
        ) +
        "</div></article>"
    );
}

function renderOfferCards(offers: MenuStoreOffer[]) {
    return offers
        .slice()
        .sort((left, right) => Number(offerItemOwned(left)) - Number(offerItemOwned(right)))
        .map(function (offer) {
            if (offer.kind === "skin") {
                const skin = storeSkinById(offer.item_id);
                return skin ? renderStoreSkinPromo(skin) : "";
            }
            const hero = storeLeaderById(offer.item_id);
            return hero ? renderStoreHero(hero) : "";
        })
        .join("");
}

function renderCardGrid(cards: string) {
    return cards ? "<div class='sow-store__card-grid'>" + cards + "</div>" : "";
}

function renderWeeklyOffers(offers: MenuStoreOffer[]) {
    // The gem hero is listed before the crown hero, so it takes the banner until it is owned.
    const banner = offers.find((offer) => offer.kind === "leader" && !offerItemOwned(offer));
    const cards = renderOfferCards(offers.filter((offer) => offer !== banner));
    if (!banner) return renderCardGrid(cards);
    return (
        "<div class='sow-store__weekly'>" +
        renderBanner(banner) +
        (cards ? "<div class='sow-store__weekly-side'>" + cards + "</div>" : "") +
        "</div>"
    );
}

const CLOCK_ICON =
    "<svg viewBox='0 0 24 24' width='14' height='14' fill='none' stroke='currentColor' stroke-width='2.4' stroke-linecap='round' aria-hidden='true'><circle cx='12' cy='12' r='9'/><path d='M12 7v5l3 2'/></svg>";

function renderOfferSection(title: string, body: string, endsAt?: number) {
    if (!body) return "";
    return (
        "<section class='sow-store__section'><header class='sow-store__section-head'><h2>" +
        esc(title) +
        "</h2>" +
        (endsAt
            ? "<span>" + CLOCK_ICON + esc(SOW_t("store.ends_in", { time: offerTimeLeft(endsAt) })) + "</span>"
            : "") +
        "</header>" +
        body +
        "</section>"
    );
}

function renderOffers() {
    const offers = storeOffers();
    const weekly = offers.filter((offer) => offer.cadence === "weekly");
    const daily = offers.filter((offer) => offer.cadence === "daily");
    return (
        renderOfferSection(SOW_t("store.weekly_offers"), renderWeeklyOffers(weekly), weekly[0]?.ends_at) +
        renderOfferSection(SOW_t("store.daily_offers"), renderCardGrid(renderOfferCards(daily)), daily[0]?.ends_at) +
        renderOfferSection(SOW_t("store.weekly_bundles"), renderBundles())
    );
}

const STORE_RARITIES = ["all", "common", "rare", "epic", "legendary"];

function renderHeroSection(locked: MenuLeaderOffer[]) {
    const chips = STORE_RARITIES.map(function (rarity) {
        const active = menuUi.storeRarity === rarity;
        return (
            "<button type='button' class='sow-store__chip" +
            (active ? " is-active" : "") +
            "' aria-pressed='" +
            active +
            "' data-command='filter_store_rarity' data-rarity='" +
            rarity +
            "'>" +
            esc(SOW_t(rarity === "all" ? "hud.inbox_filter_all" : "heroes.rarity_" + rarity)) +
            "</button>"
        );
    }).join("");
    const cards = locked
        .filter((offer) => menuUi.storeRarity === "all" || leaderById(offer.id)?.rarity === menuUi.storeRarity)
        .sort((left, right) => Number(left.cost_crowns) - Number(right.cost_crowns))
        .map(renderStoreHero)
        .join("");
    return (
        "<div class='sow-store__chips' role='group' aria-label='" +
        esc(SOW_t("heroes.rarity_filter")) +
        "'>" +
        chips +
        "<button class='sow-store__link' type='button' data-command='main_nav' data-nav-screen='heroes'>" +
        esc(SOW_t("store.view_heroes")) +
        "</button></div>" +
        (renderCardGrid(cards) || "<p class='sow-menu__empty'>" + esc(SOW_t("store.unlocked")) + "</p>")
    );
}

function renderSkinsSection(skins: MenuSkinOffer[]) {
    const cards = skins
        .slice()
        .sort(
            (left, right) =>
                Number(!!left.owned) - Number(!!right.owned) ||
                Number(left.cost_gems || 0) - Number(right.cost_gems || 0),
        )
        .map(renderStoreSkinPromo)
        .join("");
    return renderCardGrid(cards);
}

export const STORE_TAB_ORDER = ["gems", "leaders", "skins"] as const;
export type StoreTab = (typeof STORE_TAB_ORDER)[number];

// The web hides empty categories. Jest keeps its three destinations while its SDK loads.
type GemsTab = { body: () => string; icon: (id: StoreTab) => string };

function storeTabs(leaders: MenuLeaderOffer[], skins: MenuSkinOffer[], gems?: GemsTab) {
    const locked = leaders.filter((offer) => !offer.owned && !offer.permanently_free && Number(offer.cost_crowns) > 0);
    const tabs: { id: StoreTab; label: string; count: number; body: () => string }[] = [];
    if (gems) tabs.push({ id: "gems", label: SOW_t("store.gems"), count: 0, body: gems.body });
    if (locked.length || gems)
        tabs.push({
            id: "leaders",
            label: SOW_t("menu.heroes"),
            count: locked.length,
            body: () => renderHeroSection(locked),
        });
    tabs.push({
        id: "skins",
        label: SOW_t("store.skins"),
        count: skins.filter((skin) => !skin.owned).length,
        body: () => renderSkinsSection(skins),
    });
    return tabs;
}

/** The whole store on one page: the offers, then the tab bar with everything for sale.
 *  `offersEnd` closes the offers (the Android restore link). */
export function renderStorePage(gems?: GemsTab, offersEnd = "") {
    const store = menuUi.state?.store;
    const tabs = storeTabs(
        Array.isArray(store?.leaders) ? store.leaders : [],
        Array.isArray(store?.skins) ? store.skins : [],
        gems,
    );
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
                (gems ? "' aria-label='" + esc(tab.label) + "'>" + gems.icon(tab.id) : "'>") +
                "<span class='sow-store__tab-label'>" +
                esc(tab.label) +
                "</span>" +
                (tab.count > 0 ? "<span class='sow-store__tab-badge'>" + esc(tab.count) + "</span>" : "") +
                "</button>"
            );
        })
        .join("");
    const offers = renderOffers() + offersEnd;
    return (
        (offers ? "<div class='sow-store__offers' data-patch-key='offers'>" + offers + "</div>" : "") +
        "<nav class='sow-store__tabs' data-patch-key='tabs' role='tablist' aria-label='" +
        esc(SOW_t("store.shop")) +
        "'>" +
        bar +
        "</nav>" +
        "<section class='sow-store__section sow-store__tabpanel" +
        "' id='sow-store-tabpanel' role='tabpanel' aria-labelledby='sow-store-tab-" +
        active.id +
        "' data-store-tabpanel='" +
        active.id +
        "'>" +
        (active.body() || "<p class='sow-menu__empty'>" + esc(SOW_t("store.offers_unavailable")) + "</p>") +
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
            "<div class='sow-store__bundle-portraits'>" +
            quote.items
                .map(function (item) {
                    return (
                        "<span class='sow-store__bundle-portrait" +
                        (storeBundle.kind === "skin" ? " is-skin" : "") +
                        "'><img " +
                        (storeBundle.kind === "skin"
                            ? skinIconAttributes(item.id, item.art)
                            : avatarImageAttribute(item.art)) +
                        " alt='" +
                        esc(item.name) +
                        "' width='88' height='88'></span>"
                    );
                })
                .join("") +
            "</div>";
    } else if (bundle) {
        const bundleArt = asset(bundle.asset_path);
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

export function renderPurchaseModal(bundle: MenuGemBundle | null = null) {
    if (!menuUi.purchaseModal) return "";
    const leader = menuUi.purchaseModal.leaderId ? leaderById(menuUi.purchaseModal.leaderId) : null;
    const offer = menuUi.purchaseModal.leaderId ? storeLeaderById(menuUi.purchaseModal.leaderId) : null;
    const skin = menuUi.purchaseModal.skinId ? storeSkinById(menuUi.purchaseModal.skinId) : null;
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
          ? storeBundleTitle(storeBundle)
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
              esc(SOW_t(menuUi.purchaseModal.submitted ? "menu.loading" : "store.buy")) +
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

/** The offer being confirmed ended: paying now would cost more than the price on screen. */
function purchaseOfferExpired() {
    const modal = menuUi.purchaseModal;
    if (!modal || modal.phase !== "confirm" || modal.submitted) return false;
    if (modal.type === "store_bundle") return !storeBundleOfferById(modal.bundleOfferId);
    return !!modal.offerId && !storeOfferById(modal.offerId);
}

export function resolvePurchaseModal() {
    if (purchaseOfferExpired()) {
        dismissPurchaseModal();
        render();
        return;
    }
    if (
        !menuUi.purchaseModal ||
        menuUi.purchaseModal.phase === "success" ||
        !menuUi.purchaseModal.submitted ||
        !menuUi.purchaseIntent
    )
        return;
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
            menuUi.purchaseModal.type === "store_bundle" ? "bundle" : menuUi.purchaseModal.type,
            menuUi.purchaseModal.type === "skin"
                ? menuUi.purchaseModal.skinId
                : menuUi.purchaseModal.type === "store_bundle"
                  ? bundleEventId(menuUi.purchaseModal.bundleOfferId)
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
        // Keep the intent while the confirmation stays open so a retry can resolve.
        menuUi.purchaseModal.submitted = false;
    }
}
