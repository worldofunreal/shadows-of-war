export interface PatchOptions {
    /** Runtime-managed classes to keep on the patched root element if present. */
    preserveRootClasses?: readonly string[];
    /** Runtime-managed classes to keep on matching elements anywhere in the subtree. */
    preserveElementClasses?: readonly string[];
}

const ELEMENT_NODE = 1;
const TEXT_NODE = 3;
const COMMENT_NODE = 8;

function isElement(node: Node | null | undefined): node is Element {
    return Boolean(node && node.nodeType === ELEMENT_NODE);
}

function safeMatches(el: Element, selector: string): boolean {
    if (typeof el.matches !== "function") return false;
    try {
        return el.matches(selector);
    } catch {
        return false;
    }
}

function isControlActive(el: Element): boolean {
    if (typeof document !== "undefined" && document.activeElement === el) return true;
    return safeMatches(el, ":active");
}

function normalizeClassTokens(raw: string | null): string[] {
    if (!raw) return [];
    const out: string[] = [];
    const seen = new Set<string>();
    const parts = raw.trim().split(/\s+/);
    for (let i = 0; i < parts.length; i++) {
        const token = parts[i];
        if (token && !seen.has(token)) {
            seen.add(token);
            out.push(token);
        }
    }
    return out;
}

function findDescendantFailedImgs(root: Element): Element[] {
    if (typeof root.querySelectorAll === "function") {
        return Array.from(root.querySelectorAll("img[data-patch-failed-src]"));
    }
    const found: Element[] = [];
    const walk = (el: Element) => {
        const children = el.childNodes;
        for (let i = 0; i < children.length; i++) {
            const child = children[i];
            if (!isElement(child)) continue;
            if (child.tagName.toUpperCase() === "IMG" && child.getAttribute("data-patch-failed-src")) {
                found.push(child);
            }
            walk(child);
        }
    };
    walk(root);
    return found;
}

function collectImgs(root: Element): Element[] {
    if (typeof root.querySelectorAll === "function") {
        return Array.from(root.querySelectorAll("img"));
    }
    const found: Element[] = [];
    const walk = (el: Element) => {
        const children = el.childNodes;
        for (let i = 0; i < children.length; i++) {
            const child = children[i];
            if (!isElement(child)) continue;
            if (child.tagName.toUpperCase() === "IMG") found.push(child);
            walk(child);
        }
    };
    walk(root);
    return found;
}

function hasMatchingFailedImg(current: Element, next: Element): boolean {
    const failedImgs = findDescendantFailedImgs(current);
    if (!failedImgs.length) return false;
    const nextImgs = collectImgs(next);
    for (let i = 0; i < failedImgs.length; i++) {
        const failedSrc = failedImgs[i].getAttribute("data-patch-failed-src");
        if (!failedSrc) continue;
        for (let j = 0; j < nextImgs.length; j++) {
            if (nextImgs[j].getAttribute("src") === failedSrc) return true;
        }
    }
    return false;
}

function collectPreservedClasses(
    current: Element,
    next: Element,
    isRoot: boolean,
    options: PatchOptions,
): string[] {
    const preserved: string[] = [];
    const hasClass = (cls: string): boolean => {
        if (current.classList && typeof current.classList.contains === "function") {
            return current.classList.contains(cls);
        }
        return normalizeClassTokens(current.getAttribute("class")).includes(cls);
    };

    if (isRoot && options.preserveRootClasses) {
        for (let i = 0; i < options.preserveRootClasses.length; i++) {
            const cls = options.preserveRootClasses[i];
            if (hasClass(cls)) preserved.push(cls);
        }
    }
    if (options.preserveElementClasses) {
        for (let i = 0; i < options.preserveElementClasses.length; i++) {
            const cls = options.preserveElementClasses[i];
            if (hasClass(cls)) preserved.push(cls);
        }
    }
    if (hasClass("is-missing") && hasMatchingFailedImg(current, next)) {
        preserved.push("is-missing");
    }
    return preserved;
}

function syncClassAttribute(
    current: Element,
    next: Element,
    isRoot: boolean,
    options: PatchOptions,
): void {
    const nextTokens = normalizeClassTokens(next.getAttribute("class"));
    const preserved = collectPreservedClasses(current, next, isRoot, options);
    const seen = new Set(nextTokens);
    for (let i = 0; i < preserved.length; i++) {
        const cls = preserved[i];
        if (!seen.has(cls)) {
            seen.add(cls);
            nextTokens.push(cls);
        }
    }
    const merged = nextTokens.join(" ");
    const curRaw = current.getAttribute("class");
    const curNormalized = normalizeClassTokens(curRaw).join(" ");
    if (merged === "") {
        if (curRaw !== null) current.removeAttribute("class");
    } else if (curNormalized !== merged) {
        current.setAttribute("class", merged);
    }
}

function syncAttributes(
    current: Element,
    next: Element,
    isRoot: boolean,
    options: PatchOptions,
): { skipChildren: boolean } {
    const tag = current.tagName.toUpperCase();
    const isInput = tag === "INPUT";
    const isTextarea = tag === "TEXTAREA";
    const isOption = tag === "OPTION";
    const isImg = tag === "IMG";
    const activeControl =
        (isInput || isTextarea || tag === "SELECT") && isControlActive(current);

    let keepFailedImageFallback = false;
    if (isImg) {
        const failedSrc = current.getAttribute("data-patch-failed-src");
        const nextSrc = next.getAttribute("src");
        keepFailedImageFallback = Boolean(failedSrc && nextSrc === failedSrc);
    }

    syncClassAttribute(current, next, isRoot, options);

    const curAttrs = Array.from(current.attributes);
    for (let i = 0; i < curAttrs.length; i++) {
        const name = curAttrs[i].name;
        if (name === "class") continue;
        if (keepFailedImageFallback) {
            if (
                name === "data-patch-failed-src" ||
                name === "hidden" ||
                name === "src"
            ) {
                continue;
            }
        }
        if (activeControl && (name === "style" || name === "value" || name === "checked")) {
            continue;
        }
        if (!next.hasAttribute(name)) {
            current.removeAttribute(name);
        }
    }

    const nextAttrs = Array.from(next.attributes);
    for (let i = 0; i < nextAttrs.length; i++) {
        const { name, value } = nextAttrs[i];
        if (name === "class") continue;
        if (keepFailedImageFallback) {
            if (
                name === "src" ||
                name === "hidden" ||
                name === "data-map-preview-fallback"
            ) {
                continue;
            }
        }
        if (activeControl && (name === "style" || name === "value" || name === "checked")) {
            continue;
        }
        if (current.getAttribute(name) !== value) {
            current.setAttribute(name, value);
        }
    }

    if (isInput && !activeControl) {
        const inputEl = current as HTMLInputElement;
        const type = (next.getAttribute("type") || inputEl.type || "").toLowerCase();
        if (type === "checkbox" || type === "radio") {
            const nextChecked = next.hasAttribute("checked");
            if (inputEl.checked !== nextChecked) inputEl.checked = nextChecked;
        } else {
            const nextValue = next.getAttribute("value") ?? "";
            if (inputEl.value !== nextValue) inputEl.value = nextValue;
        }
    } else if (isTextarea && !activeControl) {
        const textareaEl = current as HTMLTextAreaElement;
        const nextValue = next.textContent ?? "";
        if (textareaEl.value !== nextValue) textareaEl.value = nextValue;
    } else if (isOption) {
        const selectParent = current.parentNode;
        const parentSelectActive =
            isElement(selectParent) &&
            selectParent.tagName.toUpperCase() === "SELECT" &&
            isControlActive(selectParent);
        if (!parentSelectActive) {
            const optEl = current as HTMLOptionElement;
            const nextSelected = next.hasAttribute("selected");
            if (optEl.selected !== nextSelected) optEl.selected = nextSelected;
        }
    }

    return { skipChildren: isTextarea && activeControl };
}

function childKey(node: Node): string | null {
    if (!isElement(node)) return null;
    const patchKey = node.getAttribute("data-patch-key");
    if (patchKey) return "k:" + patchKey;
    const preserveKey = node.getAttribute("data-patch-preserve");
    if (preserveKey) return "p:" + preserveKey;
    const id = node.getAttribute("id");
    if (id) return "i:" + id;
    return null;
}

function nodesCompatible(a: Node, b: Node): boolean {
    if (a.nodeType !== b.nodeType) return false;
    if (isElement(a) && isElement(b)) {
        return a.tagName === b.tagName && a.namespaceURI === b.namespaceURI;
    }
    return true;
}

function isNamedPreserveMatch(current: Element, next: Element): boolean {
    const curPreserve = current.getAttribute("data-patch-preserve");
    if (!curPreserve) return false;
    return (
        curPreserve === next.getAttribute("data-patch-preserve") &&
        current.tagName === next.tagName &&
        current.namespaceURI === next.namespaceURI
    );
}

function patchChildren(current: Element, next: Element, options: PatchOptions): void {
    const nextChildren = Array.from(next.childNodes);
    const curChildren = Array.from(current.childNodes);

    const nextKeyCounts = new Map<string, number>();
    for (let i = 0; i < nextChildren.length; i++) {
        const k = childKey(nextChildren[i]);
        if (k !== null) nextKeyCounts.set(k, (nextKeyCounts.get(k) || 0) + 1);
    }

    const curKeyCounts = new Map<string, number>();
    for (let i = 0; i < curChildren.length; i++) {
        const k = childKey(curChildren[i]);
        if (k !== null) curKeyCounts.set(k, (curKeyCounts.get(k) || 0) + 1);
    }

    const curByKey = new Map<string, Element>();
    for (let i = 0; i < curChildren.length; i++) {
        const child = curChildren[i];
        const k = childKey(child);
        if (
            k !== null &&
            isElement(child) &&
            curKeyCounts.get(k) === 1 &&
            nextKeyCounts.get(k) === 1
        ) {
            curByKey.set(k, child);
        }
    }

    for (let i = 0; i < nextChildren.length; i++) {
        const nextChild = nextChildren[i];
        const curChild = current.childNodes[i] || null;
        const nKey = childKey(nextChild);
        const matched = nKey !== null ? curByKey.get(nKey) : undefined;

        if (matched && nodesCompatible(matched, nextChild)) {
            curByKey.delete(nKey!);
            if (matched !== curChild) {
                current.insertBefore(matched, curChild);
            }
            patchNode(matched, nextChild, false, options);
            continue;
        }

        if (nKey !== null) {
            // Fresh keyed node (or tag changed under same key): if current slot holds a
            // stale keyed element no longer in `next`, replace it in place so later siblings
            // stay aligned; otherwise insert before current cursor.
            const cKey = curChild ? childKey(curChild) : null;
            if (curChild && cKey !== null && !curByKey.has(cKey)) {
                current.replaceChild(nextChild, curChild);
            } else {
                current.insertBefore(nextChild, curChild);
            }
            continue;
        }

        if (curChild) {
            const cKey = childKey(curChild);
            if (cKey !== null && curByKey.has(cKey)) {
                // Current slot holds a keyed node that belongs to a later sibling; preserve it.
                current.insertBefore(nextChild, curChild);
            } else if (cKey === null && nodesCompatible(curChild, nextChild)) {
                patchNode(curChild, nextChild, false, options);
            } else {
                current.replaceChild(nextChild, curChild);
            }
        } else {
            current.appendChild(nextChild);
        }
    }

    while (current.childNodes.length > nextChildren.length) {
        const tail = current.childNodes[current.childNodes.length - 1];
        if (!tail) break;
        current.removeChild(tail);
    }
}

function patchNode(
    current: Node,
    next: Node,
    isRoot: boolean,
    options: PatchOptions,
): void {
    if (current.nodeType === TEXT_NODE || current.nodeType === COMMENT_NODE) {
        if (current.nodeValue !== next.nodeValue) {
            current.nodeValue = next.nodeValue;
        }
        return;
    }

    if (!isElement(current) || !isElement(next)) return;

    if (!isRoot && isNamedPreserveMatch(current, next)) {
        return;
    }

    const { skipChildren } = syncAttributes(current, next, isRoot, options);
    if (!skipChildren) {
        patchChildren(current, next, options);
    }

    if (
        current.tagName.toUpperCase() === "SELECT" &&
        !isControlActive(current)
    ) {
        const nextSelect = next as HTMLSelectElement;
        const curSelect = current as HTMLSelectElement;
        if (typeof nextSelect.value === "string" && curSelect.value !== nextSelect.value) {
            curSelect.value = nextSelect.value;
        }
    }
}

/**
 * Incrementally patches `current` in-place to match `next` while preserving live
 * DOM identity, active form state, failed image fallbacks, runtime animation
 * classes, and any subtree marked with matching `data-patch-preserve`.
 */
export function patchElement(
    current: HTMLElement,
    next: HTMLElement,
    options: PatchOptions = {},
): void {
    if (isNamedPreserveMatch(current, next)) return;
    if (!nodesCompatible(current, next)) {
        current.replaceWith(next);
        return;
    }
    patchNode(current, next, true, options);
}
