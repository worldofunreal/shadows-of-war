import { asset, esc, menuUi, root } from "./main_menu.core.ts";
import type { MenuSkinOffer, MenuState } from "./main_menu.state.ts";

export function skinName(skin: MenuSkinOffer) {
    const key = "store.skin_" + skin.id;
    return window.SOW_hasText?.(key) ? SOW_t(key) : skin.name;
}

export function skinIconAttributes(id: string, url: string): string {
    return "src='" + esc(url) + "' data-skin-icon='" + esc(id) + "'";
}

/** The skin in PREVIEW dresses the menu too, so the player sees all of what it changes. */
export function syncMenuSkinTheme(state: MenuState | null): void {
    const viewed = menuUi.skinPreviewId;
    const skin = state?.store?.skins?.find((item) =>
        viewed ? item.id === viewed : item.owned && item.id === state.selected_skin,
    );
    const html = document.documentElement;
    const hud = document.getElementById("sow-hud");
    if (skin) {
        root.dataset.skin = skin.id;
        if (hud) hud.dataset.skin = skin.id;
        if (html.dataset.sowSkin !== skin.id) {
            const url = new URL(asset(skin.asset_path), document.baseURI).href;
            html.style.setProperty("--sow-skin-artwork", `url(${JSON.stringify(url)})`);
            html.dataset.sowSkin = skin.id;
        }
    } else {
        delete root.dataset.skin;
        if (hud) delete hud.dataset.skin;
        if (html.dataset.sowSkin !== undefined) {
            delete html.dataset.sowSkin;
            html.style.removeProperty("--sow-skin-artwork");
        }
    }
}

export function renderSkinsButton() {
    return (
        "<button class='sow-heroes__skins sow-store__buy' type='button' data-command='open_skin_picker'>" +
        esc(SOW_t("store.skins")) +
        "</button>"
    );
}

function skinEquipped(skin: MenuSkinOffer) {
    return skin.owned && menuUi.state?.selected_skin === skin.id;
}

function renderSkinAction(skin: MenuSkinOffer, lockedAction: string) {
    const equipped = skinEquipped(skin);
    return skin.owned
        ? "<button class='sow-store__buy" + (equipped ? " sow-store__buy--equipped" : "") +
          "' type='button' data-command='" + (equipped ? "unequip_skin" : "equip_skin") +
          "' data-skin-id='" + esc(skin.id) +
          "' aria-pressed='" + String(equipped) + "'" + (menuUi.state?.store_busy ? " disabled" : "") +
          ">" + esc(SOW_t(equipped ? "store.equipped" : "store.equip")) +
          (equipped ? "<span aria-hidden='true'>×</span>" : "") + "</button>"
        : lockedAction;
}

export function renderDiscount(percent: number) {
    return percent > 0 ? "<b class='sow-store__discount'>-" + esc(percent) + "%</b>" : "";
}

/** The store card of a hero or a skin: picture, words, and the prices or the action at the end.
 *  The open button covers the whole card, so a tap outside the prices shows the item. */
export function renderStoreCard(card: {
    className: string;
    attributes: string;
    open: string;
    image: string;
    label: string;
    name: string;
    note: string;
    discount: number;
    action: string;
}) {
    return (
        "<article class='sow-store__card" + card.className + "' " + card.attributes +
        "><button type='button' class='sow-store__card-open' " + card.open +
        "><span class='sow-store__card-art'><img " + card.image +
        " alt='' width='192' height='192' loading='lazy' decoding='async'></span><span class='sow-store__card-copy'>" +
        (card.label ? "<em class='sow-store__card-label'>" + esc(card.label) + "</em>" : "") +
        "<strong class='sow-store__card-name'>" + esc(card.name) + "</strong>" + card.note +
        "</span></button>" + renderDiscount(card.discount) +
        (card.action ? "<div class='sow-store__card-buy'>" + card.action + "</div>" : "") +
        "</article>"
    );
}

const EYE_ICON =
    "<svg viewBox='0 0 24 24' width='14' height='14' fill='none' stroke='currentColor' stroke-width='2.2' aria-hidden='true'><path d='M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12Z'/><circle cx='12' cy='12' r='3'/></svg>";

export function renderSkinCard(skin: MenuSkinOffer, lockedAction = "", discount = 0) {
    return renderStoreCard({
        className:
            " sow-store__card--skin" +
            (skin.owned ? " is-owned" : "") +
            (skinEquipped(skin) ? " is-equipped" : ""),
        attributes: "data-skin-card='" + esc(skin.id) + "'",
        open: "data-command='preview_skin' data-skin-id='" + esc(skin.id) + "'",
        image: skinIconAttributes(skin.id, asset(skin.asset_path)),
        label: SOW_t("store.skin"),
        name: skinName(skin),
        note: "<small class='sow-store__card-note is-preview'>" + EYE_ICON + esc(SOW_t("store.preview")) + "</small>",
        discount: skin.owned ? 0 : discount,
        action: renderSkinAction(skin, lockedAction),
    });
}

/** Panel with a live territory: the game canvas shows through its stage
 *  (sow-client skin_preview.rs). It steps aside while a purchase is confirmed. */
export function renderSkinPreview(lockedAction?: (skin: MenuSkinOffer) => string) {
    const skin = menuUi.state?.store?.skins?.find((item) => item.id === menuUi.skinPreviewId);
    if (!skin || menuUi.purchaseModal) return "";
    const name = esc(skinName(skin));
    return (
        "<div class='sow-menu__overlay' data-menu-overlay='skin-preview'><section class='sow-menu__modal sow-skin-preview' role='dialog' aria-modal='true' aria-label='" +
        name + "'><div class='sow-menu__modal-head'><div><h2>" + name + "</h2><p>" + esc(SOW_t("menu.skin")) +
        "</p></div>" + renderSkinClose("close_skin_preview") +
        "</div><div class='sow-skin-preview__stage' data-skin-stage data-skin-card='" + esc(skin.id) + "'></div><div class='sow-skin-preview__actions'>" +
        renderSkinAction(skin, lockedAction?.(skin) || "") + "</div></section></div>"
    );
}

function renderSkinClose(command: string) {
    return (
        "<button class='sow-menu__icon-button' type='button' data-command='" + command + "' aria-label='" +
        esc(SOW_t("menu.close")) + "'><svg viewBox='0 0 24 24' width='18' height='18' fill='none' stroke='currentColor' stroke-width='2.4' stroke-linecap='round' aria-hidden='true'><line x1='18' y1='6' x2='6' y2='18'/><line x1='6' y1='6' x2='18' y2='18'/></svg></button>"
    );
}

export function renderSkinPicker(renderCard?: (skin: MenuSkinOffer) => string) {
    if (!menuUi.skinPickerOpen) return "";
    const skins = menuUi.state?.store?.skins || [];
    const cards = renderCard ? skins.map(renderCard) : skins.filter((skin) => skin.owned).map((skin) => renderSkinCard(skin));
    const title = esc(SOW_t("store.skins"));
    return (
        "<div class='sow-menu__overlay' data-menu-overlay='skin-picker'><section class='sow-menu__modal sow-skin-picker' role='dialog' aria-modal='true' aria-label='" +
        title + "'><div class='sow-menu__modal-head'><h2>" + title +
        "</h2>" + renderSkinClose("close_skin_picker") + "</div><div class='sow-skin-picker__content'>" +
        "<div class='sow-skin-picker__backpanel' aria-hidden='true'></div><div class='sow-skin-picker__scroll' tabindex='0'>" +
        "<div class='sow-store__card-grid'>" +
        (cards.join("") || "<p class='sow-menu__empty'>" + esc(SOW_t("store.offers_unavailable")) + "</p>") +
        "</div></div></div></section></div>"
    );
}
