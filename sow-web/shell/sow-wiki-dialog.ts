import { playUiCue, AudioCue } from "./audio/index.ts";
import { avatarImageAttribute } from "./avatar-presentation.ts";
import { renderBuildingCodex } from "./sow-buildings-view.ts";
import { escapeAttr, renderHudIcon } from "./sow-icons.ts";
import { assetUrl } from "./sow-profile-helpers.ts";
import type { SowTooltipAction } from "./sow-tooltip.ts";
import { renderWikiArticle, renderWikiHub, type WikiParams } from "./sow-wiki-view.ts";
import { WIKI_ARTICLE_IDS, wikiContent, type WikiArticleId } from "./wiki-articles.ts";

/**
 * The wiki inside the game: one window for the menu and the match, with the same pages as the
 * website. Any element opens it with `data-wiki="<page>"` or `data-wiki="<page>#<section>"`.
 */
type WikiGamePage = "hub" | "buildings" | WikiArticleId;

const LINK = "#wiki/";
const PAGES: WikiGamePage[] = ["hub", ...WIKI_ARTICLE_IDS, "buildings"];

/** Tooltip button that opens the wiki at `target`. */
export function wikiTooltipActions(target: string): SowTooltipAction[] {
    return [{ label: translate("wiki.label"), tone: "secondary", onClick: () => openWiki(target) }];
}

let dialog: HTMLDialogElement | null = null;
let openedInPhase: string | undefined;
let phase: string | undefined;

function translate(key: string): string {
    return window.SOW_t(key);
}

function renderPage(page: WikiGamePage, locale: string): string {
    const codex = window.SOW_GAME_CODEX;
    if (page === "buildings") {
        return renderBuildingCodex({
            locale,
            translate,
            atlas: window.SOW_BUILDING_ART,
            atlasUrl: assetUrl("gameplay/buildings/atlas.webp"),
            badgeAtlasUrl: assetUrl("gameplay/icons/nameplate_status_atlas.webp"),
            codex,
        });
    }
    const params: WikiParams = {
        locale,
        translate,
        codex,
        assetUrl,
        imageAttribute: (path) => avatarImageAttribute(assetUrl(path)),
        href: (target) => ((PAGES as string[]).includes(target) ? LINK + target : null),
    };
    return page === "hub" ? renderWikiHub(params) : renderWikiArticle(page, params);
}

function scrollToSection(body: HTMLElement, anchor: string | undefined) {
    const section = anchor ? body.querySelector(`[id="${CSS.escape(anchor)}"]`) : null;
    if (section) section.scrollIntoView({ block: "start" });
    else if (!anchor) body.scrollTop = 0;
}

function showPage(node: HTMLDialogElement, target: string) {
    const [id, anchor] = target.split("#");
    const page = PAGES.find((known) => known === id) ?? "hub";
    const locale = window.SOW_LOCALE || "en";
    const content = wikiContent(translate);
    const tabs = PAGES.map((entry) => {
        const label =
            entry === "hub"
                ? translate("wiki.label")
                : entry === "buildings"
                  ? translate("site.buildings")
                  : content.articles[entry].title;
        const current = entry === page ? ' aria-current="page"' : "";
        return `<a href="${LINK}${entry}"${current}>${escapeAttr(label)}</a>`;
    }).join("");
    node.querySelector("nav")!.innerHTML = tabs;
    node.querySelector('nav [aria-current="page"]')?.scrollIntoView({ block: "nearest", inline: "nearest" });
    const body = node.querySelector<HTMLElement>(".sow-wiki-dialog__body")!;
    body.innerHTML = renderPage(page, locale);
    scrollToSection(body, anchor);
}

function createDialog(): HTMLDialogElement {
    const node = document.createElement("dialog");
    node.className = "sow-wiki-dialog";
    node.setAttribute("aria-label", translate("wiki.label"));
    node.setAttribute("role", "dialog");
    node.innerHTML =
        `<div class="sow-wiki-dialog__frame"><header class="sow-wiki-dialog__bar"><nav aria-label="${escapeAttr(translate("wiki.label"))}"></nav>` +
        `<button type="button" class="sow-wiki-dialog__close" autofocus>${renderHudIcon("close", "sow-wiki-dialog__close-icon")}</button></header>` +
        `<div class="sow-wiki-dialog__body" tabindex="-1"></div></div>`;
    // The menu, the HUD and the tutorial listen on `document` for clicks outside their own
    // panels and for hotkeys. What happens in this window is not for them.
    for (const type of ["pointerdown", "pointerup", "keydown", "keyup", "wheel"]) {
        node.addEventListener(type, (event) => event.stopPropagation());
    }
    node.addEventListener("click", (event) => {
        event.stopPropagation();
        const target = event.target as Element;
        // The frame fills the dialog, so a click that lands on the dialog itself is on the backdrop.
        if (target === node || target.closest(".sow-wiki-dialog__close")) return node.close();
        const link = target.closest<HTMLAnchorElement>('a[href^="#"]');
        if (!link) return;
        event.preventDefault();
        const href = link.getAttribute("href")!;
        if (href.startsWith(LINK)) showPage(node, href.slice(LINK.length));
        else scrollToSection(node.querySelector<HTMLElement>(".sow-wiki-dialog__body")!, href.slice(1));
    });
    node.addEventListener("close", () => {
        playUiCue(AudioCue.UiModalClose);
        node.querySelector(".sow-wiki-dialog__body")!.innerHTML = "";
    });
    document.body.appendChild(node);
    return node;
}

/** Opens the wiki at `ships`, `ships#trade`, `buildings#port`… Anything unknown opens the front page. */
export function openWiki(target: string): void {
    dialog ??= createDialog();
    dialog.querySelector(".sow-wiki-dialog__close")!.setAttribute("aria-label", translate("menu.close"));
    if (!dialog.open) {
        openedInPhase = phase;
        dialog.showModal();
        playUiCue(AudioCue.UiModalOpen);
    }
    showPage(dialog, target);
}

/** Closes the wiki when a match starts or ends under it. */
export function syncWikiPhase(next: string | undefined): void {
    phase = next;
    if (dialog?.open && phase !== openedInPhase) dialog.close();
}

document.addEventListener(
    "click",
    (event) => {
        const opener = (event.target as Element | null)?.closest?.<HTMLElement>("[data-wiki]");
        if (!opener) return;
        event.preventDefault();
        event.stopPropagation();
        openWiki(opener.dataset.wiki || "hub");
    },
    true,
);
