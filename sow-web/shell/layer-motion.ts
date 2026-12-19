// Layer motion: how every layer over the menu or the game (dark backdrops, guide dims,
// modals, overlays) enters and leaves. `openLayer` adds `is-entering`; `closeLayer` adds
// `is-closing`, then hides the layer once its own animations end. The look and the
// durations live only in CSS (`.sow-layer` in main_menu.base.css); reduced motion turns
// the animations off there, and the layer then settles at once.

const settling = new WeakMap<Element, () => void>();
const open = new WeakSet<Element>();
const hidesByClass = new WeakSet<Element>();

function concealed(el: HTMLElement) {
    return el.hidden || el.classList.contains("hidden");
}

// Runs `done` once every finite animation in the layer has finished; looping ones are ignored.
function afterAnimations(el: HTMLElement, done: () => void) {
    settling.get(el)?.();
    let live = true;
    settling.set(el, () => {
        live = false;
        settling.delete(el);
    });
    const finish = () => {
        if (!live) return;
        settling.get(el)?.();
        done();
    };
    if (document.hidden) return finish();
    const running = el
        .getAnimations({ subtree: true })
        .filter((animation) => Number(animation.effect?.getComputedTiming().endTime) < Infinity);
    if (!running.length) return finish();
    void Promise.allSettled(running.map((animation) => animation.finished)).then(finish);
}

/** Show the layer and play its entrance. Safe to call every frame. */
export function openLayer(el: HTMLElement, keepEntering = false) {
    if (open.has(el) && !el.classList.contains("is-closing")) return;
    settling.get(el)?.();
    open.add(el);
    if (el.classList.contains("hidden")) hidesByClass.add(el);
    el.classList.remove("is-closing", "hidden");
    el.hidden = false;
    el.inert = false;
    el.classList.add("is-entering");
    // A staged entrance whose last frame differs from the resting style keeps its class.
    if (!keepEntering) afterAnimations(el, () => el.classList.remove("is-entering"));
}

/** Play the exit, then hide the layer (or hand it to `done`, e.g. to remove it). Safe to call every frame. */
export function closeLayer(el: HTMLElement, done?: () => void) {
    if (el.classList.contains("is-closing") || (!open.has(el) && concealed(el))) return;
    open.delete(el);
    el.classList.remove("is-entering");
    el.classList.add("is-closing");
    el.inert = true;
    afterAnimations(el, () => {
        el.classList.remove("is-closing");
        el.inert = false;
        if (done) return done();
        if (hidesByClass.has(el)) el.classList.add("hidden");
        else el.hidden = true;
    });
}

/** Open and not on its way out. */
export function layerOpen(el: HTMLElement | null) {
    return Boolean(el && open.has(el) && !el.classList.contains("is-closing"));
}
