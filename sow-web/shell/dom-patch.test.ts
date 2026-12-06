import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import { patchElement } from "./dom-patch.ts";

class MockTextNode {
    nodeType = 3;
    parentNode: MockElement | null = null;
    private _value: string;

    constructor(value: string) {
        this._value = value;
    }

    get nodeValue(): string {
        return this._value;
    }

    set nodeValue(val: string | null) {
        this._value = val ?? "";
    }

    get textContent(): string {
        return this._value;
    }

    set textContent(val: string | null) {
        this._value = val ?? "";
    }
}

let activeMockElement: MockElement | null = null;

class MockClassList {
    constructor(private el: MockElement) {}

    private tokens(): string[] {
        const raw = this.el.getAttribute("class") || "";
        return raw.trim() ? raw.trim().split(/\s+/) : [];
    }

    private save(list: string[]) {
        if (list.length === 0) this.el.removeAttribute("class");
        else this.el.setAttribute("class", list.join(" "));
    }

    contains(cls: string): boolean {
        return this.tokens().includes(cls);
    }

    add(...classes: string[]): void {
        const list = this.tokens();
        for (const cls of classes) {
            if (cls && !list.includes(cls)) list.push(cls);
        }
        this.save(list);
    }

    remove(...classes: string[]): void {
        const list = this.tokens().filter((t) => !classes.includes(t));
        this.save(list);
    }

    toggle(cls: string, force?: boolean): boolean {
        const has = this.contains(cls);
        const target = force === undefined ? !has : force;
        if (target && !has) this.add(cls);
        else if (!target && has) this.remove(cls);
        return target;
    }
}

function toKebab(prop: string): string {
    return prop.replace(/[A-Z]/g, (m) => "-" + m.toLowerCase());
}

class MockElement {
    nodeType = 1;
    tagName: string;
    namespaceURI: string;
    parentNode: MockElement | null = null;
    childNodes: Array<MockElement | MockTextNode> = [];
    classList: MockClassList;
    dataset: Record<string, string>;
    activePseudo = false;

    private attrs = new Map<string, string>();
    private _value: string | null = null;
    private _checked: boolean | null = null;
    private _selected: boolean | null = null;

    constructor(tagName: string, namespaceURI = "http://www.w3.org/1999/xhtml") {
        this.tagName =
            namespaceURI === "http://www.w3.org/1999/xhtml" ? tagName.toUpperCase() : tagName;
        this.namespaceURI = namespaceURI;
        this.classList = new MockClassList(this);
        this.dataset = new Proxy(
            {},
            {
                get: (_t, prop) => {
                    if (typeof prop !== "string") return undefined;
                    return this.getAttribute("data-" + toKebab(prop)) ?? undefined;
                },
                set: (_t, prop, value) => {
                    if (typeof prop === "string") {
                        this.setAttribute("data-" + toKebab(prop), String(value));
                    }
                    return true;
                },
                deleteProperty: (_t, prop) => {
                    if (typeof prop === "string") {
                        this.removeAttribute("data-" + toKebab(prop));
                    }
                    return true;
                },
            },
        );
    }

    get attributes(): Array<{ name: string; value: string }> {
        return Array.from(this.attrs.entries()).map(([name, value]) => ({ name, value }));
    }

    get type(): string {
        return this.attrs.get("type") || "text";
    }

    get value(): string {
        if (this.tagName === "SELECT" && this._value === null) {
            const opts = this.querySelectorAll("option");
            const sel = opts.find((o) => o.hasAttribute("selected")) || opts[0];
            return sel ? sel.getAttribute("value") || sel.textContent : "";
        }
        return this._value !== null ? this._value : this.attrs.get("value") ?? "";
    }

    set value(v: string) {
        this._value = String(v);
    }

    get checked(): boolean {
        return this._checked !== null ? this._checked : this.attrs.has("checked");
    }

    set checked(v: boolean) {
        this._checked = Boolean(v);
    }

    get selected(): boolean {
        return this._selected !== null ? this._selected : this.attrs.has("selected");
    }

    set selected(v: boolean) {
        this._selected = Boolean(v);
    }

    getAttribute(name: string): string | null {
        const key = name.toLowerCase();
        return this.attrs.has(key) ? this.attrs.get(key)! : null;
    }

    hasAttribute(name: string): boolean {
        return this.attrs.has(name.toLowerCase());
    }

    setAttribute(name: string, value: string): void {
        const key = name.toLowerCase();
        const str = String(value);
        this.attrs.set(key, str);
    }

    removeAttribute(name: string): void {
        this.attrs.delete(name.toLowerCase());
    }

    get textContent(): string {
        return this.childNodes
            .map((c) => c.textContent)
            .join("");
    }

    set textContent(val: string | null) {
        this.childNodes = val ? [new MockTextNode(val)] : [];
        if (this.childNodes[0]) this.childNodes[0].parentNode = this;
    }

    appendChild<T extends MockElement | MockTextNode>(node: T): T {
        return this.insertBefore(node, null);
    }

    insertBefore<T extends MockElement | MockTextNode>(node: T, ref: MockElement | MockTextNode | null): T {
        if (node.parentNode) {
            node.parentNode.removeChild(node);
        }
        node.parentNode = this;
        if (!ref) {
            this.childNodes.push(node);
            return node;
        }
        const idx = this.childNodes.indexOf(ref);
        if (idx === -1) this.childNodes.push(node);
        else this.childNodes.splice(idx, 0, node);
        return node;
    }

    removeChild<T extends MockElement | MockTextNode>(node: T): T {
        const idx = this.childNodes.indexOf(node);
        if (idx !== -1) {
            this.childNodes.splice(idx, 1);
            node.parentNode = null;
        }
        return node;
    }

    replaceChild(newNode: MockElement | MockTextNode, oldNode: MockElement | MockTextNode): void {
        const idx = this.childNodes.indexOf(oldNode);
        if (idx === -1) return;
        if (newNode.parentNode) newNode.parentNode.removeChild(newNode);
        oldNode.parentNode = null;
        newNode.parentNode = this;
        this.childNodes[idx] = newNode;
    }

    replaceWith(next: MockElement): void {
        if (this.parentNode) {
            this.parentNode.replaceChild(next, this);
        }
    }

    matches(selector: string): boolean {
        if (selector === ":active") return this.activePseudo;
        return matchesCompoundSelector(this, selector.trim());
    }

    querySelector(selector: string): MockElement | null {
        return this.querySelectorAll(selector)[0] || null;
    }

    querySelectorAll(selector: string): MockElement[] {
        const selectors = selector.split(",").map((s) => s.trim()).filter(Boolean);
        const out: MockElement[] = [];
        const walk = (node: MockElement) => {
            for (const child of node.childNodes) {
                if (child.nodeType !== 1) continue;
                const el = child as MockElement;
                if (selectors.some((sel) => matchesSelectorChain(el, sel, this))) {
                    out.push(el);
                }
                walk(el);
            }
        };
        walk(this);
        return out;
    }
}

function matchesCompoundSelector(el: MockElement, compound: string): boolean {
    let rest = compound;
    const tagMatch = rest.match(/^[a-zA-Z0-9_-]+/);
    if (tagMatch) {
        if (el.tagName.toLowerCase() !== tagMatch[0].toLowerCase()) return false;
        rest = rest.slice(tagMatch[0].length);
    }
    while (rest.length > 0) {
        if (rest.startsWith(".")) {
            const m = rest.match(/^\.([a-zA-Z0-9_-]+)/);
            if (!m) return false;
            if (!el.classList.contains(m[1])) return false;
            rest = rest.slice(m[0].length);
        } else if (rest.startsWith("[")) {
            const end = rest.indexOf("]");
            if (end === -1) return false;
            const inner = rest.slice(1, end);
            const eqIdx = inner.indexOf("=");
            if (eqIdx === -1) {
                if (!el.hasAttribute(inner.trim())) return false;
            } else {
                const attrName = inner.slice(0, eqIdx).trim();
                const attrVal = inner.slice(eqIdx + 1).trim().replace(/^['"]|['"]$/g, "");
                if (el.getAttribute(attrName) !== attrVal) return false;
            }
            rest = rest.slice(end + 1);
        } else {
            return false;
        }
    }
    return true;
}

function matchesSelectorChain(el: MockElement, selector: string, boundary: MockElement): boolean {
    const parts = selector.trim().split(/\s+/);
    if (!parts.length) return false;
    if (!matchesCompoundSelector(el, parts[parts.length - 1])) return false;
    let cur: MockElement | null = el.parentNode;
    for (let i = parts.length - 2; i >= 0; i--) {
        while (cur && cur !== boundary && !matchesCompoundSelector(cur, parts[i])) {
            cur = cur.parentNode;
        }
        if (!cur || (cur === boundary && !matchesCompoundSelector(cur, parts[i]))) return false;
        cur = cur.parentNode;
    }
    return true;
}

const VOID_TAGS = new Set(["img", "input", "br", "hr", "source", "meta", "link", "path", "polyline", "circle", "rect", "line"]);

function decodeEntities(text: string): string {
    return text
        .replace(/&quot;/g, '"')
        .replace(/&#39;/g, "'")
        .replace(/&lt;/g, "<")
        .replace(/&gt;/g, ">")
        .replace(/&amp;/g, "&");
}

function parseElement(html: string): MockElement {
    const container = new MockElement("div");
    const stack: MockElement[] = [container];
    let i = 0;
    const len = html.length;

    while (i < len) {
        const lt = html.indexOf("<", i);
        if (lt === -1) {
            const txt = html.slice(i);
            if (txt) stack[stack.length - 1].appendChild(new MockTextNode(decodeEntities(txt)));
            break;
        }
        if (lt > i) {
            const txt = html.slice(i, lt);
            if (txt) stack[stack.length - 1].appendChild(new MockTextNode(decodeEntities(txt)));
        }
        if (html.startsWith("<!--", lt)) {
            const endComment = html.indexOf("-->", lt + 4);
            i = endComment === -1 ? len : endComment + 3;
            continue;
        }
        const gt = html.indexOf(">", lt + 1);
        if (gt === -1) break;
        const rawTag = html.slice(lt + 1, gt).trim();
        i = gt + 1;

        if (rawTag.startsWith("/")) {
            const closeName = rawTag.slice(1).trim().toLowerCase();
            while (stack.length > 1) {
                const top = stack.pop()!;
                if (top.tagName.toLowerCase() === closeName) break;
            }
            continue;
        }

        const selfClosing = rawTag.endsWith("/");
        const body = selfClosing ? rawTag.slice(0, -1).trim() : rawTag;
        const spaceIdx = body.search(/\s/);
        const rawName = (spaceIdx === -1 ? body : body.slice(0, spaceIdx)).toLowerCase();
        const attrPart = spaceIdx === -1 ? "" : body.slice(spaceIdx + 1);

        const parent = stack[stack.length - 1];
        const ns =
            rawName === "svg" || parent.namespaceURI === "http://www.w3.org/2000/svg"
                ? "http://www.w3.org/2000/svg"
                : "http://www.w3.org/1999/xhtml";
        const el = new MockElement(rawName, ns);

        const attrRegex = /([^\s=/>]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+)))?/g;
        let match: RegExpExecArray | null;
        while ((match = attrRegex.exec(attrPart)) !== null) {
            const attrName = match[1];
            const attrVal = match[2] ?? match[3] ?? match[4] ?? "";
            el.setAttribute(attrName, decodeEntities(attrVal));
        }

        parent.appendChild(el);
        if (!selfClosing && !VOID_TAGS.has(rawName)) {
            stack.push(el);
        }
    }

    return container.childNodes[0] as MockElement;
}

const initialWindow = (globalThis as { window?: unknown }).window;
const initialDocument = (globalThis as { document?: unknown }).document;
const initialSowT = (globalThis as { SOW_t?: unknown }).SOW_t;

let fakeRoot: MockElement;
let coreMod: typeof import("./main_menu.core.ts");

function installTestGlobals() {
    fakeRoot = new MockElement("div");
    fakeRoot.setAttribute("id", "sow-menu");
    (globalThis as { SOW_t?: unknown }).SOW_t = (key: string) => key;
    (globalThis as { window?: unknown }).window = {
        SOW_PORTAL: "web",
        SOW_getLocale: () => "en",
        SOW_ASSETS_URL: "",
        SOW_MAPS_URL: "/maps",
        SOW_BUILD_TS: "test",
        navigator: { userAgent: "", maxTouchPoints: 0 },
        matchMedia: () => ({ matches: false }),
    };
    (globalThis as { document?: unknown }).document = {
        getElementById: (id: string) => (id === "sow-menu" ? fakeRoot : null),
        get activeElement() {
            return activeMockElement;
        },
        documentElement: { dataset: {} },
        addEventListener() {},
        removeEventListener() {},
    };
}

beforeAll(async () => {
    installTestGlobals();
    coreMod = await import("./main_menu.core.ts");
});

afterAll(() => {
    activeMockElement = null;
    if (initialWindow === undefined) delete (globalThis as { window?: unknown }).window;
    else (globalThis as { window?: unknown }).window = initialWindow;
    if (initialDocument === undefined) delete (globalThis as { document?: unknown }).document;
    else (globalThis as { document?: unknown }).document = initialDocument;
    if (initialSowT === undefined) delete (globalThis as { SOW_t?: unknown }).SOW_t;
    else (globalThis as { SOW_t?: unknown }).SOW_t = initialSowT;
});

function renderHomePanelFixture(opts: {
    pickerOpen: boolean;
    selectedQueue: "Ranked1v1" | "RankedFFA";
    lobbyStatusText?: string;
}): MockElement {
    const q1Sel = opts.selectedQueue === "Ranked1v1";
    const qFfaSel = opts.selectedQueue === "RankedFFA";
    return parseElement(
        `<main class='sow-menu__main sow-home' data-screen-panel='home'>` +
            `<section class='sow-menu__command sow-home__panel'>` +
            `<div class='sow-menu__home-public'>` +
            `<section class='sow-menu__public'>` +
            `<div class='sow-menu__lobbies' data-lobby-list='home' data-patch-preserve='lobby-list-home'></div>` +
            `</section>` +
            `</div>` +
            `<div class='sow-home__directive'>` +
            `<section class='sow-directive-card'>${opts.lobbyStatusText || "Daily Mission"}</section>` +
            `</div>` +
            `</section>` +
            `<div class='sow-home__ranked-dock'>` +
            `<div class='sow-menu__ranked-dock-shell${opts.pickerOpen ? " is-picker-open" : ""}'>` +
            `<div class='sow-menu__ranked-popover' role='menu'${opts.pickerOpen ? "" : " hidden"}>` +
            `<button type='button' role='menuitemradio' aria-checked='${q1Sel}' class='sow-menu__ranked-option${q1Sel ? " is-selected" : ""}' data-command='select_ranked_queue' data-queue='Ranked1v1'>` +
            `<span>1v1</span>${q1Sel ? "<svg class='sow-menu__ranked-opt-check' viewBox='0 0 24 24'><polyline points='20 6 9 17 4 12'/></svg>" : ""}` +
            `</button>` +
            `<button type='button' role='menuitemradio' aria-checked='${qFfaSel}' class='sow-menu__ranked-option${qFfaSel ? " is-selected" : ""}' data-command='select_ranked_queue' data-queue='RankedFFA'>` +
            `<span>FFA</span>${qFfaSel ? "<svg class='sow-menu__ranked-opt-check' viewBox='0 0 24 24'><polyline points='20 6 9 17 4 12'/></svg>" : ""}` +
            `</button>` +
            `</div>` +
            `<div class='sow-menu__ranked-queue-pair'>` +
            `<button class='sow-menu__primary sow-menu__quick-match' type='button' data-command='quick_match'>` +
            `<span class='sow-menu__quick-match-copy'><strong>Play</strong><span class='sow-menu__quick-match-meta'><b data-ranked-active-title>${opts.selectedQueue === "RankedFFA" ? "FFA" : "1v1"}</b></span></span>` +
            `</button>` +
            `<button class='sow-menu__mode-selector' type='button' data-command='toggle_ranked_queue_picker' aria-expanded='${opts.pickerOpen}'>` +
            `<span class='sow-menu__quick-match-emblem' data-ranked-active-emblem></span>` +
            `<svg class='sow-menu__mode-selector-chevron' viewBox='0 0 24 24'><polyline points='18 15 12 9 6 15'/></svg>` +
            `</button>` +
            `</div>` +
            `</div>` +
            `</div>` +
            `</main>`,
    );
}

describe("dom-patch Poka-Yoke menu reconciliation", () => {
    test("toggling ranked dropdown & mode never unmounts or re-animates the matchmaking lobby card", () => {
        const panel = renderHomePanelFixture({ pickerOpen: false, selectedQueue: "Ranked1v1" });
        panel.classList.add("is-active");

        const lobbyList = panel.querySelector("[data-lobby-list='home']")!;
        const liveCard = parseElement(
            `<article class='sow-menu__lobby is-entering' data-lobby-card data-lobby-id='42'>` +
                `<img class='sow-menu__lobby-art' src='/maps/world/thumbnail.webp' alt=''>` +
                `<h3>World</h3>` +
                `</article>`,
        );
        lobbyList.appendChild(liveCard);

        const homePublicBefore = panel.querySelector(".sow-menu__home-public");
        const directiveBefore = panel.querySelector(".sow-home__directive");
        const cardBefore = panel.querySelector("[data-lobby-card]");
        const artBefore = panel.querySelector(".sow-menu__lobby-art");
        const chevronBefore = panel.querySelector(".sow-menu__mode-selector-chevron");
        const popoverBefore = panel.querySelector(".sow-menu__ranked-popover");
        const selectorBefore = panel.querySelector(".sow-menu__mode-selector");

        // Click 1: open ranked dropdown
        const nextOpen = renderHomePanelFixture({ pickerOpen: true, selectedQueue: "Ranked1v1" });
        patchElement(panel as unknown as HTMLElement, nextOpen as unknown as HTMLElement, {
            preserveRootClasses: ["is-active", "sow-screen-panel--entering", "sow-screen-panel--leaving"],
        });

        expect(panel.querySelector(".sow-menu__home-public")).toBe(homePublicBefore);
        expect(panel.querySelector("[data-lobby-list='home']")).toBe(lobbyList);
        expect(panel.querySelector("[data-lobby-card]")).toBe(cardBefore);
        expect(panel.querySelector(".sow-menu__lobby-art")).toBe(artBefore);
        expect(panel.querySelector(".sow-home__directive")).toBe(directiveBefore);
        expect(panel.querySelector(".sow-menu__mode-selector-chevron")).toBe(chevronBefore);
        expect(panel.querySelector(".sow-menu__ranked-popover")).toBe(popoverBefore);
        expect(panel.querySelector(".sow-menu__mode-selector")).toBe(selectorBefore);
        expect(cardBefore!.classList.contains("is-entering")).toBe(true);
        expect(panel.querySelector(".sow-menu__ranked-dock-shell")!.classList.contains("is-picker-open")).toBe(true);
        expect(popoverBefore!.hasAttribute("hidden")).toBe(false);
        expect(selectorBefore!.getAttribute("aria-expanded")).toBe("true");

        // Click 2: select Ranked FFA & close dropdown
        const nextFfa = renderHomePanelFixture({ pickerOpen: false, selectedQueue: "RankedFFA" });
        patchElement(panel as unknown as HTMLElement, nextFfa as unknown as HTMLElement, {
            preserveRootClasses: ["is-active", "sow-screen-panel--entering", "sow-screen-panel--leaving"],
        });

        expect(panel.querySelector("[data-lobby-card]")).toBe(cardBefore);
        expect(panel.querySelector(".sow-menu__lobby-art")).toBe(artBefore);
        expect(panel.querySelector(".sow-menu__mode-selector-chevron")).toBe(chevronBefore);
        expect(panel.querySelector("[data-ranked-active-title]")!.textContent).toBe("FFA");
        expect(popoverBefore!.hasAttribute("hidden")).toBe(true);
        expect(panel.querySelector(".sow-menu__ranked-dock-shell")!.classList.contains("is-picker-open")).toBe(false);
        const ffaBtn = panel.querySelector("[data-queue='RankedFFA']")!;
        expect(ffaBtn.classList.contains("is-selected")).toBe(true);
        expect(ffaBtn.getAttribute("aria-checked")).toBe("true");
    });

    test("data-patch-preserve skips runtime-managed islands when matching and unmounts when removed or renamed", () => {
        const current = parseElement(
            `<div class='host'>` +
                `<div class='roster' data-queue-roster data-patch-preserve='queue-roster-active'><span>Player 1</span></div>` +
                `</div>`,
        );
        const preservedRoster = current.querySelector("[data-queue-roster]")!;
        preservedRoster.classList.add("is-empty");
        preservedRoster.setAttribute("hidden", "");

        // Same preserve key -> untouched even if template says innerHTML differs
        const nextSame = parseElement(
            `<div class='host'><div class='roster' data-queue-roster data-patch-preserve='queue-roster-active'></div></div>`,
        );
        patchElement(current as unknown as HTMLElement, nextSame as unknown as HTMLElement);
        expect(current.querySelector("[data-queue-roster]")).toBe(preservedRoster);
        expect(preservedRoster.classList.contains("is-empty")).toBe(true);
        expect(preservedRoster.hasAttribute("hidden")).toBe(true);
        expect(preservedRoster.textContent).toBe("Player 1");

        // Renamed preserve key -> cleanly replaced
        const nextRenamed = parseElement(
            `<div class='host'><div class='roster' data-queue-roster data-patch-preserve='queue-roster-searching'>Searching</div></div>`,
        );
        patchElement(current as unknown as HTMLElement, nextRenamed as unknown as HTMLElement);
        const afterRename = current.querySelector("[data-queue-roster]")!;
        expect(afterRename).not.toBe(preservedRoster);
        expect(afterRename.textContent).toBe("Searching");
    });

    test("preserveRootClasses preserves entering/active classes on panel root without leaking onto child tabs", () => {
        const current = parseElement(
            `<main class='sow-menu__main is-active sow-screen-panel--entering' data-screen-panel='profile'>` +
                `<nav>` +
                `<button class='sow-profile__tab is-active' data-tab='overview'>Overview</button>` +
                `<button class='sow-profile__tab' data-tab='history'>History</button>` +
                `</nav>` +
                `</main>`,
        );
        const next = parseElement(
            `<main class='sow-menu__main' data-screen-panel='profile'>` +
                `<nav>` +
                `<button class='sow-profile__tab' data-tab='overview'>Overview</button>` +
                `<button class='sow-profile__tab is-active' data-tab='history'>History</button>` +
                `</nav>` +
                `</main>`,
        );
        patchElement(current as unknown as HTMLElement, next as unknown as HTMLElement, {
            preserveRootClasses: ["is-active", "sow-screen-panel--entering", "sow-screen-panel--leaving"],
        });

        expect(current.classList.contains("is-active")).toBe(true);
        expect(current.classList.contains("sow-screen-panel--entering")).toBe(true);
        const tabs = current.querySelectorAll(".sow-profile__tab");
        expect(tabs[0].classList.contains("is-active")).toBe(false);
        expect(tabs[1].classList.contains("is-active")).toBe(true);
    });

    test("preserves active/focused form inputs & sliders while syncing idle inputs and checkboxes", () => {
        const current = parseElement(
            `<div class='form'>` +
                `<input data-role='browser-search' type='search' value='europe'>` +
                `<input data-setting='sfx_volume' type='range' value='0.5' style='--sow-slider-fill: 50%;'>` +
                `<input data-setting='menu_tips' type='checkbox' checked>` +
                `</div>`,
        );
        const searchInput = current.querySelector("[data-role='browser-search']")!;
        searchInput.value = "euro";
        activeMockElement = searchInput;

        const slider = current.querySelector("[data-setting='sfx_volume']")!;
        slider.value = "0.72";
        slider.setAttribute("style", "--sow-slider-fill: 72%;");
        slider.activePseudo = true;

        const next = parseElement(
            `<div class='form'>` +
                `<input data-role='browser-search' type='search' value=''>` +
                `<input data-setting='sfx_volume' type='range' value='0.5' style='--sow-slider-fill: 50%;'>` +
                `<input data-setting='menu_tips' type='checkbox'>` +
                `</div>`,
        );
        patchElement(current as unknown as HTMLElement, next as unknown as HTMLElement);

        expect(current.querySelector("[data-role='browser-search']")).toBe(searchInput);
        expect(searchInput.value).toBe("euro");
        expect(slider.value).toBe("0.72");
        expect(slider.getAttribute("style")).toBe("--sow-slider-fill: 72%;");
        const checkbox = current.querySelector("[data-setting='menu_tips']")!;
        expect(checkbox.checked).toBe(false);
        expect(checkbox.hasAttribute("checked")).toBe(false);

        // Once unfocused / released, values sync cleanly
        activeMockElement = null;
        slider.activePseudo = false;
        patchElement(
            current as unknown as HTMLElement,
            parseElement(
                `<div class='form'>` +
                    `<input data-role='browser-search' type='search' value='asia'>` +
                    `<input data-setting='sfx_volume' type='range' value='0.8' style='--sow-slider-fill: 80%;'>` +
                    `<input data-setting='menu_tips' type='checkbox' checked>` +
                    `</div>`,
            ) as unknown as HTMLElement,
        );
        expect(searchInput.value).toBe("asia");
        expect(slider.value).toBe("0.8");
        expect(checkbox.checked).toBe(true);
    });

    test("keyed reconciliation swaps map preview only when map key changes while preserving sibling controls", () => {
        const current = parseElement(
            `<div class='create-col'>` +
                `<div class='sow-menu__map-preview-wrap' data-patch-key='map-preview-world'><span>World</span></div>` +
                `<div class='controls'><input type='range' value='128'></div>` +
                `</div>`,
        );
        const previewWorld = current.querySelector(".sow-menu__map-preview-wrap");
        const controlsBefore = current.querySelector(".controls");

        // Changing bot count keeps same map key -> preserves exact map preview node
        patchElement(
            current as unknown as HTMLElement,
            parseElement(
                `<div class='create-col'>` +
                    `<div class='sow-menu__map-preview-wrap' data-patch-key='map-preview-world'><span>World</span></div>` +
                    `<div class='controls'><input type='range' value='200'></div>` +
                    `</div>`,
            ) as unknown as HTMLElement,
        );
        expect(current.querySelector(".sow-menu__map-preview-wrap")).toBe(previewWorld);
        expect(current.querySelector(".controls")).toBe(controlsBefore);

        // Changing selected map key -> swaps map preview node cleanly without replacing controls
        patchElement(
            current as unknown as HTMLElement,
            parseElement(
                `<div class='create-col'>` +
                    `<div class='sow-menu__map-preview-wrap is-animating-enter-next' data-patch-key='map-preview-europe'><span>Europe</span></div>` +
                    `<div class='controls'><input type='range' value='200'></div>` +
                    `</div>`,
            ) as unknown as HTMLElement,
        );
        const previewEurope = current.querySelector(".sow-menu__map-preview-wrap")!;
        expect(previewEurope).not.toBe(previewWorld);
        expect(previewEurope.classList.contains("is-animating-enter-next")).toBe(true);
        expect(current.querySelector(".controls")).toBe(controlsBefore);
    });

    test("protects 404 image fallbacks and missing emblem state until template URL actually changes", () => {
        // 1. Custom map preview fallback
        const mapImgWrap = parseElement(
            `<div><img class='sow-create__map-art' src='/maps/foo/custom-preview.webp' data-map-preview-fallback='/maps/foo/thumbnail.webp'></div>`,
        );
        const mapImg = mapImgWrap.querySelector("img")!;
        mapImg.setAttribute("data-patch-failed-src", "/maps/foo/custom-preview.webp");
        mapImg.removeAttribute("data-map-preview-fallback");
        mapImg.setAttribute("src", "/maps/foo/thumbnail.webp");

        patchElement(
            mapImgWrap as unknown as HTMLElement,
            parseElement(
                `<div><img class='sow-create__map-art' src='/maps/foo/custom-preview.webp' data-map-preview-fallback='/maps/foo/thumbnail.webp'></div>`,
            ) as unknown as HTMLElement,
        );
        expect(mapImg.getAttribute("src")).toBe("/maps/foo/thumbnail.webp");
        expect(mapImg.hasAttribute("data-map-preview-fallback")).toBe(false);

        // 2. Ranked emblem .is-missing preservation, then clearing on tier change
        const emblemWrap = parseElement(
            `<span class='sow-ranked__emblem is-missing' data-tier='gold'><img src='/emblems/gold.webp' data-patch-failed-src='/emblems/gold.webp' hidden></span>`,
        );
        const emblemImg = emblemWrap.querySelector("img")!;
        patchElement(
            emblemWrap as unknown as HTMLElement,
            parseElement(
                `<span class='sow-ranked__emblem' data-tier='gold'><img src='/emblems/gold.webp'></span>`,
            ) as unknown as HTMLElement,
        );
        expect(emblemWrap.classList.contains("is-missing")).toBe(true);
        expect(emblemImg.hasAttribute("hidden")).toBe(true);

        patchElement(
            emblemWrap as unknown as HTMLElement,
            parseElement(
                `<span class='sow-ranked__emblem' data-tier='platinum'><img src='/emblems/platinum.webp'></span>`,
            ) as unknown as HTMLElement,
        );
        expect(emblemWrap.classList.contains("is-missing")).toBe(false);
        expect(emblemImg.hasAttribute("hidden")).toBe(false);
        expect(emblemImg.getAttribute("src")).toBe("/emblems/platinum.webp");
        expect(emblemImg.hasAttribute("data-patch-failed-src")).toBe(false);
    });

    test("screenRenderKey isolates home and browser from background lobbies/currency churn", () => {
        coreMod.menuUi.profileOpen = false;
        coreMod.menuUi.heroesOpen = false;
        coreMod.menuUi.storeOpen = false;
        coreMod.menuUi.campaignOpen = false;
        coreMod.menuUi.selectedRankedQueue = "Ranked1v1";
        coreMod.menuUi.rankedQueuePickerOpen = false;
        coreMod.menuUi.state = {
            phase: "MainMenu",
            waiting: false,
            show_browser: false,
            show_create: false,
            account_id: "acc1",
            connected: true,
            selected_leader: "Caesar",
            prefer_random_leader: false,
            gems: 100,
            crowns: 200,
            laurels: 10,
            reward_receipts: [],
            lobbies: [],
            error: null,
            notice: null,
            missions: [],
            missions_progress: {},
            daily_swaps_used: 0,
            weekly_swaps_used: 0,
            menu_tips_disabled: false,
            menu_guides: {},
            store: {
                gems: 100,
                crowns: 200,
                leaders: [],
                skins: [],
                gem_bundles: [],
                offers: [],
                bundles: [],
            },
        } as unknown as NonNullable<typeof coreMod.menuUi.state>;

        const homeKey0 = coreMod.screenRenderKey("home");
        const browserKey0 = coreMod.screenRenderKey("browser");
        const storeKey0 = coreMod.screenRenderKey("store");

        // Changing public/custom lobbies & currency balances MUST NOT invalidate home or browser
        coreMod.menuUi.state.lobbies = [
            {
                id: 1,
                kind: "Matchmaking",
                map_name: "world",
                game_mode: "FFA",
                num_players: 5,
                max_players: 20,
                is_private: false,
                has_password: false,
                is_counting_down: true,
                timer_secs: 12,
                host_name: "",
                bot_count: 50,
                bot_difficulty: "Vanilla",
                nation_count: 0,
                players: [],
            },
            {
                id: 2,
                kind: "Custom",
                map_name: "europe",
                game_mode: "Teams",
                num_players: 3,
                max_players: 8,
                is_private: false,
                has_password: false,
                is_counting_down: false,
                timer_secs: 0,
                host_name: "Host",
                bot_count: 20,
                bot_difficulty: "Vanilla",
                nation_count: 0,
                players: [],
            },
        ];
        coreMod.menuUi.state.gems = 999;
        coreMod.menuUi.state.crowns = 888;
        coreMod.menuUi.state.laurels = 77;
        coreMod.menuUi.state.store.gems = 999;

        expect(coreMod.screenRenderKey("home")).toBe(homeKey0);
        expect(coreMod.screenRenderKey("browser")).toBe(browserKey0);
        expect(coreMod.screenRenderKey("store")).not.toBe(storeKey0);

        // Changing ranked picker / queue / error / missions DOES invalidate home
        coreMod.menuUi.rankedQueuePickerOpen = true;
        const homeKeyPicker = coreMod.screenRenderKey("home");
        expect(homeKeyPicker).not.toBe(homeKey0);

        coreMod.menuUi.selectedRankedQueue = "RankedFFA";
        expect(coreMod.screenRenderKey("home")).not.toBe(homeKeyPicker);
    });
});
