import type { CampaignAnchor } from "./types.ts";

// Yield to a swipe in this panel without delaying a new action in another panel.
const scrollUntil = new WeakMap<Element, number>();

export function noteGuidedScroll(panel: Element) {
    scrollUntil.set(panel, performance.now() + 250);
}

// Center only clipped controls. An oversized control is visible when its center is in view.
function scrollDelta(start: number, size: number, edge: number, span: number) {
    const center = start + size / 2;
    const radius = size <= span ? size / 2 : 0;
    return center - radius < edge - 1 || center + radius > edge + span + 1
        ? center - edge - span / 2 : 0;
}

export function revealGuidedControl(control: HTMLElement) {
    let moved = false;
    let swipe: CampaignAnchor | null = null;
    let retry = false;
    // Work outwards: a horizontal strip may itself be below a sheet's fold.
    // Scroll only the panels, never the document or the map behind them.
    for (let node = control.parentElement; node && node !== document.body; node = node.parentElement) {
        const style = window.getComputedStyle(node);
        const vertical = /(auto|scroll)/.test(style.overflowY) && node.scrollHeight > node.clientHeight + 1;
        const horizontal = /(auto|scroll)/.test(style.overflowX) && node.scrollWidth > node.clientWidth + 1;
        if (!vertical && !horizontal) continue;
        const box = node.getBoundingClientRect();
        if (!box.width || !box.height || !node.clientWidth || !node.clientHeight) continue;
        // Panel entrance transforms scale screen coordinates but not scroll offsets.
        const sx = box.width / node.offsetWidth, sy = box.height / node.offsetHeight;
        const left = box.left + node.clientLeft * sx, top = box.top + node.clientTop * sy;
        const width = node.clientWidth * sx, height = node.clientHeight * sy;
        let rect = control.getBoundingClientRect();
        const dx = horizontal ? scrollDelta(rect.left, rect.width, left, width) : 0;
        const dy = vertical ? scrollDelta(rect.top, rect.height, top, height) : 0;
        if (!dx && !dy) continue;
        if (performance.now() < (scrollUntil.get(node) ?? 0)) {
            retry = true;
        } else {
            node.scrollBy({ left: dx / sx, top: dy / sy, behavior: "instant" });
            const next = control.getBoundingClientRect();
            if (next.left !== rect.left || next.top !== rect.top) moved = true;
            rect = next;
        }
        const x = rect.left + rect.width / 2, y = rect.top + rect.height / 2;
        const direction = vertical && y > top + height ? "down" : vertical && y < top ? "up"
            : horizontal && x > left + width ? "right" : horizontal && x < left ? "left" : null;
        if (direction) swipe = scrolledAwayAnchor(control, box, rect, direction);
    }
    return { moved, swipe, retry };
}

// During a manual scroll the hand can still show where the action is.
function scrolledAwayAnchor(
    control: HTMLElement, box: DOMRect, rect: DOMRect, direction: "up" | "down" | "left" | "right",
): CampaignAnchor {
    const inset = 36;
    const vertical = direction === "down" || direction === "up";
    const x = vertical ? Math.max(box.left + inset, Math.min(box.right - inset, rect.left + rect.width / 2))
        : direction === "right" ? box.right - inset : box.left + inset;
    const y = vertical ? (direction === "down" ? box.bottom - inset : box.top + inset)
        : Math.max(box.top + inset, Math.min(box.bottom - inset, rect.top + rect.height / 2));
    // Swiping against the direction brings the hidden row in, like a finger on the panel.
    const reach = Math.min(120, (vertical ? box.height : box.width) * 0.35);
    return {
        x, y, width: 56, height: 56,
        gesture: "drag",
        toX: vertical ? x : x + (direction === "right" ? -reach : reach),
        toY: vertical ? y + (direction === "down" ? -reach : reach) : y,
        control,
    };
}
