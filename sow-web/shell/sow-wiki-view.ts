import type { GameCodex } from "./sow-buildings-view.ts";
import { escapeAttr, renderHudIcon, renderUnitIcon } from "./sow-icons.ts";
import {
  WIKI_ARTICLE_IDS,
  WIKI_PAGE_IDS,
  wikiContent,
  type WikiArticle,
  type WikiArticleId,
  type WikiBlock,
  type WikiContent,
  type WikiPageId,
  type WikiSprite,
  type WikiTable,
} from "./wiki-articles.ts";

/**
 * The wiki, as HTML text. It has no DOM dependency, so the website generator and the game shell
 * draw the same pages. Whatever differs between the two hosts comes in through `WikiParams`.
 */
export interface WikiParams {
  locale: string;
  /** Game catalog, for policy names and texts. */
  translate: (key: string) => string;
  codex: GameCodex;
  /** URL of a file under `assets/`. */
  assetUrl: (relativePath: string) => string;
  /**
   * Link to an article, a page outside the wiki, or the `hub`. `null` when the host has no such
   * page: the text stays without a link.
   */
  href: (target: WikiTarget) => string | null;
  /** `src` attribute for art the host may keep in a sheet. Default: the file itself. */
  imageAttribute?: (relativePath: string) => string;
  /** Public address of a source file. Without it the page carries no references. */
  sourceHref?: (path: string) => string;
}

export type WikiTarget = WikiArticleId | WikiPageId | "hub";

type Draw = {
  params: WikiParams;
  content: WikiContent;
  format: Intl.NumberFormat;
  article?: WikiArticle;
};

const isArticle = (id: string): id is WikiArticleId =>
  (WIKI_ARTICLE_IDS as readonly string[]).includes(id);
const isPage = (id: string): id is WikiPageId => (WIKI_PAGE_IDS as readonly string[]).includes(id);

function lookup(root: unknown, path: string): unknown {
  return path
    .split(".")
    .reduce<any>((value, key) => (value === null || value === undefined ? value : value[key]), root);
}

/** Replaces `{path}` marks with engine numbers, or returns `null` when one is missing. */
function fill(text: string, draw: Draw, row?: unknown): string | null {
  let missing = false;
  const filled = text.replace(/\{([\w.]+)\}/g, (mark, path: string) => {
    const value = path.startsWith(".")
      ? lookup(row, path.slice(1))
      : lookup(draw.params.codex, path);
    if (typeof value === "number" && Number.isFinite(value)) return draw.format.format(value);
    console.warn(`[wiki] no number for ${mark}`);
    missing = true;
    return "";
  });
  return missing ? null : filled;
}

function link(target: string, label: string | undefined, draw: Draw): string {
  const [id, anchor] = target.split("#");
  const { content, params } = draw;
  const title = isArticle(id)
    ? content.articles[id].title
    : isPage(id)
      ? content.pages[id].title
      : id;
  const text = escapeAttr(label ?? title);
  const href = isArticle(id) || isPage(id) ? params.href(id) : null;
  if (!href) return text;
  const own = draw.article && isArticle(id) && content.articles[id] === draw.article;
  const url = (own && anchor ? "" : href) + (anchor ? "#" + anchor : "");
  return `<a href="${escapeAttr(url)}">${text}</a>`;
}

/** Text marks to HTML. `null` when a number is missing. */
function inline(text: string, draw: Draw, row?: unknown): string | null {
  const filled = fill(text, draw, row);
  if (filled === null) return null;
  return escapeAttr(filled)
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/\[\[([\w#-]+)(?:\|(.+?))?\]\]/g, (_mark, target: string, label?: string) =>
      // The label is already escaped here, and `link` escapes it again.
      link(target, label?.replace(/&#39;/g, "'").replace(/&quot;/g, '"').replace(/&amp;/g, "&"), draw),
    )
    .replace(/\[\^([\w-]+)\]/g, (_mark, id: string) => {
      const index = draw.article?.sources.findIndex((source) => source.id === id) ?? -1;
      return index < 0 || !draw.params.sourceHref
        ? ""
        : `<sup class="sow-wiki__ref"><a href="#ref-${escapeAttr(id)}">[${index + 1}]</a></sup>`;
    });
}

function plain(text: string, draw: Draw): string {
  return fill(text, draw) ?? "";
}

function sprite(item: Omit<WikiSprite, "label">, cls: string, params: WikiParams): string {
  if (item.unit) return renderUnitIcon(item.unit, cls, params.assetUrl);
  return item.glyph ? renderHudIcon(item.glyph, cls, params.assetUrl) : "";
}

function table(data: WikiTable, draw: Draw): string {
  const rows = Array.isArray(data.rows)
    ? data.rows.map((cells) => cells.map((cell) => inline(cell, draw)))
    : ((lookup(draw.params.codex, data.rows.each) as unknown[] | undefined) ?? []).map((row) =>
        (data.rows as { cells: string[] }).cells.map((cell) => inline(cell, draw, row)),
      );
  const complete = rows.filter((cells) => cells.every((cell) => cell !== null));
  if (!complete.length) return "";
  return (
    `<div class="sow-wiki__table-wrap" tabindex="0" role="group" aria-label="${escapeAttr(data.caption)}">` +
    `<table class="sow-wiki__table"><caption>${escapeAttr(data.caption)}</caption>` +
    `<thead><tr>${data.head.map((cell) => `<th scope="col">${escapeAttr(cell)}</th>`).join("")}</tr></thead>` +
    `<tbody>${complete
      .map(
        ([first, ...rest]) =>
          `<tr><th scope="row">${first}</th>${rest.map((cell) => `<td>${cell}</td>`).join("")}</tr>`,
      )
      .join("")}</tbody></table></div>`
  );
}

/** The three blasts side by side, drawn to the same scale from their radii. */
function blastFigure(caption: string, labels: string[], draw: Draw): string {
  const { bombs } = draw.params.codex;
  const blasts = [bombs.atom, bombs.hydrogen, bombs.mirv];
  const gap = 8;
  const height = Math.max(...blasts.map((blast) => blast.outer)) * 2;
  let x = 0;
  const shapes = blasts
    .map((blast, index) => {
      const cx = x + blast.outer;
      x += blast.outer * 2 + gap;
      return (
        `<g><circle class="sow-wiki__blast-ring" cx="${cx}" cy="${height / 2}" r="${blast.outer - 0.5}"/>` +
        `<circle class="sow-wiki__blast-core" cx="${cx}" cy="${height / 2}" r="${blast.inner}"/>` +
        `<text x="${cx}" y="${height + 9}">${escapeAttr(labels[index])}</text></g>`
      );
    })
    .join("");
  return (
    `<figure class="sow-wiki__figure"><svg viewBox="-12 0 ${x - gap + 24} ${height + 12}" role="img" aria-label="${escapeAttr(caption)}">${shapes}</svg>` +
    `<figcaption>${escapeAttr(caption)}</figcaption></figure>`
  );
}

function block(item: WikiBlock, draw: Draw): string {
  if ("p" in item) {
    const text = inline(item.p, draw);
    return text === null ? "" : `<p>${text}</p>`;
  }
  if ("note" in item) {
    const text = inline(item.note, draw);
    return text === null ? "" : `<p class="sow-wiki__note">${text}</p>`;
  }
  if ("list" in item) {
    const items = item.list.map((text) => inline(text, draw)).filter((text) => text !== null);
    return items.length ? `<ul>${items.map((text) => `<li>${text}</li>`).join("")}</ul>` : "";
  }
  if ("table" in item) return table(item.table, draw);
  return blastFigure(item.caption, item.labels, draw);
}

function infobox(article: WikiArticle, draw: Draw): string {
  const { params } = draw;
  const facts = article.facts
    .map(({ label, value }) => {
      const text = inline(value, draw);
      return text === null ? "" : `<div><dt>${escapeAttr(label)}</dt><dd>${text}</dd></div>`;
    })
    .join("");
  const sprites = article.sprites
    .map(
      (item) =>
        `<li>${sprite(item, "sow-wiki__sprite", params)}` +
        (article.sprites.length > 1 ? `<span>${escapeAttr(item.label)}</span>` : "") +
        `</li>`,
    )
    .join("");
  return (
    `<aside class="sow-wiki__infobox" aria-label="${escapeAttr(article.title)}">` +
    `<p class="sow-wiki__infobox-title">${escapeAttr(article.title)}</p>` +
    `<ul class="sow-wiki__sprites">${sprites}</ul><dl>${facts}</dl></aside>`
  );
}

function policies(article: WikiArticle, draw: Draw): string {
  const { params, content } = draw;
  if (!article.policies.length) return "";
  const image =
    params.imageAttribute ?? ((path: string) => `src="${escapeAttr(params.assetUrl(path))}"`);
  const cards = article.policies
    .map(
      (key) =>
        `<li><img ${image(`shell/policies/${key}.webp`)} alt="" width="48" height="48" loading="lazy">` +
        `<div><strong>${escapeAttr(params.translate(`hud.era_card_${key}`))}</strong>` +
        `<p>${escapeAttr(params.translate(`hud.era_card_${key}_body`))}</p></div></li>`,
    )
    .join("");
  return (
    `<section id="policies"><h2>${escapeAttr(content.ui.policies)}</h2>` +
    `<p>${inline(content.ui.policiesIntro, draw) ?? ""}</p><ul class="sow-wiki__policies">${cards}</ul></section>`
  );
}

function references(article: WikiArticle, draw: Draw): string {
  const { ui } = draw.content;
  const { sourceHref } = draw.params;
  if (!sourceHref) return "";
  const items = article.sources
    .map(
      ({ id, label, path }) =>
        `<li id="ref-${escapeAttr(id)}">${escapeAttr(label)}: ` +
        `<a href="${escapeAttr(sourceHref(path))}" target="_blank" rel="noopener"><code>${escapeAttr(path)}</code></a></li>`,
    )
    .join("");
  return (
    `<section id="references" class="sow-wiki__references"><h2>${escapeAttr(ui.references)}</h2>` +
    `<p>${escapeAttr(ui.referencesIntro)}</p><ol>${items}</ol></section>`
  );
}

function entryCard(id: WikiArticleId | WikiPageId, draw: Draw): string {
  const { params, content } = draw;
  const href = params.href(id);
  if (!href) return "";
  const entry = isArticle(id) ? content.articles[id] : content.pages[id];
  const art = "glyph" in entry ? { glyph: entry.glyph } : entry.sprites[0];
  return (
    `<li><a class="sow-wiki__entry" href="${escapeAttr(href)}">` +
    `<span class="sow-wiki__entry-art">${sprite(art, "sow-wiki__entry-sprite", params)}</span>` +
    `<span class="sow-wiki__entry-copy"><strong>${escapeAttr(entry.title)}</strong><span>${escapeAttr(entry.summary)}</span></span></a></li>`
  );
}

function entryList(ids: (WikiArticleId | WikiPageId)[], draw: Draw): string {
  return `<ul class="sow-wiki__entries">${ids.map((id) => entryCard(id, draw)).join("")}</ul>`;
}

/** The box at the foot of every article with links to the whole wiki. */
function navbox(current: WikiArticleId, draw: Draw): string {
  const { params, content } = draw;
  const hub = params.href("hub");
  const name = escapeAttr(content.ui.name);
  const rows = content.hub.groups
    .map(({ title, entries }) => {
      const links = entries
        .map((id) => {
          if (id === current) {
            return `<li><strong aria-current="page">${escapeAttr(content.articles[current].title)}</strong></li>`;
          }
          return params.href(id) ? `<li>${link(id, undefined, draw)}</li>` : "";
        })
        .join("");
      return links ? `<div><dt>${escapeAttr(title)}</dt><dd><ul>${links}</ul></dd></div>` : "";
    })
    .join("");
  return (
    `<nav class="sow-wiki__navbox" aria-label="${escapeAttr(content.ui.browse)}">` +
    `<p>${hub ? `<a href="${escapeAttr(hub)}">${name}</a>` : name}</p><dl>${rows}</dl></nav>`
  );
}

function drawFor(params: WikiParams): Draw {
  return {
    params,
    content: wikiContent(params.translate),
    format: new Intl.NumberFormat(params.locale, { maximumFractionDigits: 1 }),
  };
}

/** Search title and description of the hub or one article. */
export function wikiMeta(id: WikiArticleId | "hub", translate: (key: string) => string) {
  const content = wikiContent(translate);
  const { seoTitle, description, title } = id === "hub" ? content.hub : content.articles[id];
  return { seoTitle, description, title, wikiName: content.ui.name };
}

export function renderWikiHub(params: WikiParams): string {
  const draw = drawFor(params);
  const { hub } = draw.content;
  return (
    `<div class="sow-wiki sow-wiki--hub"><header class="sow-wiki__head"><h1>${escapeAttr(hub.title)}</h1>` +
    `<p class="sow-wiki__lede">${escapeAttr(plain(hub.lead, draw))}</p></header>` +
    hub.groups
      .map(
        ({ title, entries }) =>
          `<section><h2>${escapeAttr(title)}</h2>${entryList(entries, draw)}</section>`,
      )
      .join("") +
    `</div>`
  );
}

export function renderWikiArticle(id: WikiArticleId, params: WikiParams): string {
  const base = drawFor(params);
  const article = base.content.articles[id];
  const draw: Draw = { ...base, article };
  const { ui } = draw.content;
  const sections = article.sections.map(({ id: anchor, title, sprite: art, blocks }) => ({
    anchor,
    title,
    html:
      `<section id="${escapeAttr(anchor)}"><h2>` +
      (art ? sprite(art, "sow-wiki__heading-sprite", params) : "") +
      `<span>${escapeAttr(title)}</span></h2>${blocks.map((item) => block(item, draw)).join("")}</section>`,
  }));
  const contents = [
    ...sections,
    ...(article.policies.length ? [{ anchor: "policies", title: ui.policies }] : []),
    { anchor: "see-also", title: ui.seeAlso },
    ...(params.sourceHref ? [{ anchor: "references", title: ui.references }] : []),
  ]
    .map(
      ({ anchor, title }) => `<li><a href="#${escapeAttr(anchor)}">${escapeAttr(title)}</a></li>`,
    )
    .join("");
  const lead = article.lead
    .map((text) => inline(text, draw))
    .filter((text) => text !== null)
    .map((text) => `<p>${text}</p>`)
    .join("");
  return (
    `<article class="sow-wiki sow-wiki--article"><header class="sow-wiki__head"><h1>${escapeAttr(article.title)}</h1></header>` +
    infobox(article, draw) +
    `<div class="sow-wiki__body"><div class="sow-wiki__lead">${lead}</div>` +
    `<nav class="sow-wiki__toc" aria-label="${escapeAttr(ui.contents)}"><p>${escapeAttr(ui.contents)}</p><ol>${contents}</ol></nav>` +
    sections.map((section) => section.html).join("") +
    policies(article, draw) +
    `<section id="see-also"><h2>${escapeAttr(ui.seeAlso)}</h2>${entryList(article.related, draw)}</section>` +
    references(article, draw) +
    `</div>${navbox(id, draw)}</article>`
  );
}
