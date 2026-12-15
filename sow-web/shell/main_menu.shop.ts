import { avatarImageAttribute } from "./avatar-presentation.ts";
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

function renderLeaderCurrencyButton(offer: MenuLeaderOffer, currency: "gems" | "crowns") {
    const isGems = currency === "gems";
    const liveOffer = activeOfferForItem("leader", offer.id, currency);
    const baseCost = Math.max(0, Number(isGems ? offer.cost_gems : offer.cost_crowns) || 0);
    const cost = liveOffer ? Number(liveOffer.cost) : baseCost;
    const insufficient = storeBalance(currency) < cost;
    const amountClass = insufficient ? "sow-store__currency-amount--insufficient" : "";
    const strikeHtml = liveOffer
        ? "<s class='sow-store__list-price'>" + esc(baseCost) + "</s> "
        : "";
    return (
        "<button class='sow-store__buy" +
        (liveOffer ? " sow-store__buy--on-sale" : "") +
        (insufficient ? " sow-store__buy--insufficient" : "") +
        "' type='button' " + currencyAction("unlock_leader", currency, insufficient) +
        " data-currency='" +
        currency +
        "' data-leader-id='" +
        esc(offer.id) +
        "'>" +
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
    const amountClass = insufficient ? "sow-store__currency-amount--insufficient" : "";
    const strikeHtml = liveOffer
        ? "<s class='sow-store__list-price'>" + esc(baseCost) + "</s> "
        : "";
    return (
        "<button class='sow-store__buy" +
        (liveOffer ? " sow-store__buy--on-sale" : "") +
        (insufficient ? " sow-store__buy--insufficient" : "") +
        "' type='button' " + currencyAction("open_skin_purchase", currency, insufficient) +
        " data-currency='" +
        currency +
        "' data-skin-id='" +
        esc(skin.id) +
        "'>" +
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
    const amountClass = insufficient ? "sow-store__currency-amount--insufficient" : "";
    const strikeHtml = onSale ? "<s class='sow-store__list-price'>" + esc(baseCost) + "</s> " : "";
    return (
        "<button class='sow-store__buy sow-store__bundle-buy" +
        (onSale ? " sow-store__buy--on-sale" : "") +
        (insufficient ? " sow-store__buy--insufficient" : "") +
        "' type='button' " + currencyAction("open_offer_purchase", currency, insufficient) +
        " data-offer-id='" +
        esc(bundle.id) +
        "' data-currency='" +
        currency +
        "'>" +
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
                (isSkin ? skinIconAttributes(item.id, item.art) : avatarImageAttribute(item.art)) +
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
        "<span class='sow-store__leader-art'><img " +
        avatarImageAttribute(avatarImage(offer.id)) +
        " alt='' width='192' height='192' loading='lazy' decoding='async'></span>" +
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

function renderHeroSection(locked: MenuLeaderOffer[]) {
    // Only sort and resolve sale priority when the hero grid is actually visible.
    const onSale = new Set(locked.filter(leaderOfferOnSale));
    locked.sort((left, right) =>
        Number(onSale.has(right)) - Number(onSale.has(left)) ||
        Number(left.cost_crowns) - Number(right.cost_crowns),
    );
    return (
        "<div class='sow-store__section-head sow-store__section-head--meta'><button class='sow-store__link' type='button' data-command='main_nav' data-nav-screen='heroes'>" +
        esc(SOW_t("store.view_heroes")) +
        "</button></div><div class='sow-store__leader-grid'>" +
        (locked.map(renderStoreHero).join("") ||
            "<p class='sow-menu__empty'>" + esc(SOW_t("store.unlocked")) + "</p>") +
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

export const STORE_TAB_ORDER = ["gems", "leaders", "skins", "bundles"] as const;
export type StoreTab = (typeof STORE_TAB_ORDER)[number];

// The web hides empty categories. Jest keeps the same four destinations while its SDK loads.
type GemsTab = { body: () => string; icon: (id: StoreTab) => string };

function storeTabs(leaders: MenuLeaderOffer[], skins: MenuSkinOffer[], gems?: GemsTab) {
    const locked = leaders.filter((offer) => !offer.owned && !offer.permanently_free && Number(offer.cost_crowns) > 0);
    const bundles = storeBundleOffers();
    const tabs: { id: StoreTab; label: string; count: number; body: () => string }[] = [];
    if (gems) tabs.push({ id: "gems", label: SOW_t("store.gems"), count: 0, body: gems.body });
    if (locked.length || gems)
        tabs.push({
            id: "leaders",
            label: SOW_t(gems ? "menu.heroes" : "store.leaders"),
            count: locked.length,
            body: () => renderHeroSection(locked),
        });
    tabs.push({
        id: "skins",
        label: SOW_t("store.skins"),
        count: skins.filter((skin) => !skin.owned).length,
        body: () => renderSkinsSection(skins),
    });
    if (bundles.length || gems)
        tabs.push({
            id: "bundles",
            label: SOW_t("store.weekly_bundles"),
            count: bundles.length,
            body: () => renderBundlesShowcaseSection(bundles),
        });
    return tabs;
}

export function renderStoreTabs(gems?: GemsTab) {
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
            "<div class='sow-store__bundle-portraits sow-store__bundle-portraits--modal'>" +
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

export function resolvePurchaseModal() {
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
        // Keep the intent while the confirmation stays open so a retry can resolve.
        menuUi.purchaseModal.submitted = false;
    }
}
