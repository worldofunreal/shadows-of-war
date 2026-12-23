// Focus Panel: canonical spotlight overlay shared by campaign tutorials and menu guides.
// Dimmed: one radial gradient, clear over the target and darker outward. It enters as an iris that
// closes onto the target and leaves by opening again (transform and opacity only, no repaint).
// Not dimmed: a tactical frame with corner reticles marks the target instead.
// Outside clicks remain pass-through so system controls stay reachable while paused tutorial
// state guards game intents.

export interface FocusPanelOptions {
    container: HTMLElement;
    /** When true, mounts position:absolute inside container; otherwise position:fixed. */
    scoped?: boolean;
    zIndex?: number;
    /** Higher priority suppresses lower-priority open focus panels to avoid double dimming. */
    priority?: number;
    dimColor?: string;
    accentColor?: string;
    before?: ChildNode | null;
    reducedMotion?: () => boolean;
    liteEffects?: () => boolean;
}

export interface FocusRect {
    /** Center X in container (scoped) or viewport (fixed) CSS pixels. */
    x: number;
    /** Center Y in container (scoped) or viewport (fixed) CSS pixels. */
    y: number;
    width: number;
    height: number;
    pad?: number;
    radius?: number;
    round?: boolean;
    /** When false, keeps only the focus frame without darkening the background. */
    dim?: boolean;
    /** When false, snaps straight to the new rect without a FLIP glide. */
    retarget?: boolean;
}

export interface FocusPanelController {
    readonly element: HTMLElement;
    readonly isOpen: boolean;
    readonly isDimmed: boolean;
    show(rect: FocusRect): void;
    /** Play the AAA confirmation ring/flash, then run optional callback (never stalls if hidden). */
    complete(onDone?: () => void): void;
    close(onDone?: () => void): void;
    destroy(): void;
}

type RectBox = {
    x: number;
    y: number;
    w: number;
    h: number;
    r: number;
    vw: number;
    vh: number;
    dim: boolean;
};

const DEFAULT_PAD = 6;
const DEFAULT_RADIUS = 10;
const ENTER_MS = 220;
const RETARGET_MS = 190;
const EXIT_MS = 160;
const COMPLETE_MS = 220;
const IRIS_ENTER_MS = 460;
const IRIS_EXIT_MS = 240;
/** Narrowest iris side relative to its widest, so wide buttons keep an eye shape, not a slit. */
const IRIS_MIN_ASPECT = 0.6;
const EASE_OUT = "cubic-bezier(0.22, 1, 0.36, 1)";
const EASE_OVERSHOOT = "cubic-bezier(0.22, 1.24, 0.36, 1)";
const EASE_EXIT = "cubic-bezier(0.4, 0, 1, 1)";

const activeRegistry = new Set<{
    priority: number;
    setSuppressed: (suppressed: boolean) => void;
}>();

function reconcilePriorities() {
    let topPriority = -Infinity;
    for (const entry of activeRegistry) {
        if (entry.priority > topPriority) topPriority = entry.priority;
    }
    for (const entry of activeRegistry) {
        entry.setSuppressed(entry.priority < topPriority);
    }
}

function r2(n: number): number {
    return Math.round(n * 2) / 2;
}

/** Ellipse around the target: `clear` is the transparent share of the outer (dark) radii. */
function irisOf(box: RectBox): { cx: number; cy: number; rx: number; ry: number; clear: number } {
    // An ellipse through a rectangle's corners has radii side / sqrt(2); a circle needs only side / 2.
    const round = box.r * 2 >= Math.min(box.w, box.h) - 0.5 && Math.abs(box.w - box.h) < 1;
    const fit = round ? 0.5 : Math.SQRT1_2;
    const w = box.w * fit;
    const h = box.h * fit;
    const rx = Math.max(w, h * IRIS_MIN_ASPECT);
    const ry = Math.max(h, w * IRIS_MIN_ASPECT);
    const widest = Math.max(rx, ry);
    const grow = 1 + Math.max(110, Math.min(260, widest)) / widest;
    return { cx: box.x + box.w / 2, cy: box.y + box.h / 2, rx: rx * grow, ry: ry * grow, clear: 100 / grow };
}

/** Scale at which the clear centre reaches the farthest screen corner (bounded). */
function irisOpenScale(box: RectBox): number {
    const { cx, cy, rx, ry, clear } = irisOf(box);
    const reach = Math.hypot(Math.max(cx, box.vw - cx), Math.max(cy, box.vh - cy));
    return Math.max(3, Math.min(10, reach / ((Math.min(rx, ry) * clear) / 100)));
}

function cancelAnim(anim: Animation | null): null {
    if (anim) anim.cancel();
    return null;
}

export function createFocusPanel(options: FocusPanelOptions): FocusPanelController {
    const doc = options.container.ownerDocument || document;
    const win = doc.defaultView;
    const priority = options.priority ?? 10;

    const root = doc.createElement("div");
    root.className = "sow-focus-panel";
    root.setAttribute("aria-hidden", "true");
    root.hidden = true;
    if (options.scoped) root.classList.add("is-scoped");
    if (typeof options.zIndex === "number") root.style.zIndex = String(options.zIndex);
    if (options.dimColor) root.style.setProperty("--sow-focus-dim", options.dimColor);
    if (options.accentColor) root.style.setProperty("--sow-focus-accent", options.accentColor);

    const shade = doc.createElement("div");
    shade.className = "sow-focus-panel__dim";

    const target = doc.createElement("div");
    target.className = "sow-focus-panel__target";

    const frame = doc.createElement("span");
    frame.className = "sow-focus-panel__frame";

    const corners = doc.createElement("span");
    corners.className = "sow-focus-panel__corners";
    for (let i = 0; i < 4; i += 1) {
        corners.appendChild(doc.createElement("i"));
    }

    const pulse = doc.createElement("span");
    pulse.className = "sow-focus-panel__pulse";

    target.appendChild(frame);
    target.appendChild(corners);
    target.appendChild(pulse);
    root.appendChild(shade);
    root.appendChild(target);

    if (options.before && options.before.parentNode === options.container) {
        options.container.insertBefore(root, options.before);
    } else {
        options.container.appendChild(root);
    }

    let open = false;
    let closing = false;
    let completing = false;
    let destroyed = false;
    let suppressed = false;
    let lastBox: RectBox | null = null;
    let lastIrisKey = "";
    let runToken = 0;

    let dimAnim: Animation | null = null;
    let targetAnim: Animation | null = null;
    let frameAnim: Animation | null = null;
    let cornersAnim: Animation | null = null;
    let pulseAnim: Animation | null = null;

    const entry = {
        priority,
        setSuppressed(next: boolean) {
            if (suppressed === next) return;
            suppressed = next;
            root.classList.toggle("is-suppressed", suppressed);
        },
    };

    function reducedMotion(): boolean {
        if (options.reducedMotion) return Boolean(options.reducedMotion());
        return Boolean(win?.matchMedia?.("(prefers-reduced-motion: reduce)")?.matches);
    }

    function liteEffects(): boolean {
        if (options.liteEffects) return Boolean(options.liteEffects());
        return Boolean(win?.matchMedia?.("(hover: none) and (pointer: coarse)")?.matches);
    }

    /** The shade is left running: playIris picks it up from wherever it is. */
    function stopTargetAnimations() {
        targetAnim = cancelAnim(targetAnim);
        frameAnim = cancelAnim(frameAnim);
        cornersAnim = cancelAnim(cornersAnim);
        pulseAnim = cancelAnim(pulseAnim);
    }

    /** Close the iris onto the target, or open it away; continues from the current pose if interrupted. */
    function playIris(box: RectBox, closeIn: boolean): Animation | null {
        if (typeof shade.animate !== "function") return null;
        const away = { opacity: "0", transform: `scale(${irisOpenScale(box).toFixed(2)})` };
        const onTarget = { opacity: "1", transform: "scale(1)" };
        let from = closeIn ? away : onTarget;
        if (dimAnim && win) {
            const live = win.getComputedStyle(shade);
            from = { opacity: live.opacity, transform: live.transform };
        }
        dimAnim = cancelAnim(dimAnim);
        const anim = shade.animate([from, closeIn ? onTarget : away], {
            duration: closeIn ? IRIS_ENTER_MS : IRIS_EXIT_MS,
            easing: closeIn ? EASE_OUT : EASE_EXIT,
            fill: closeIn ? "none" : "forwards",
        });
        dimAnim = anim;
        return anim;
    }

    function setDim(box: RectBox, animate: boolean) {
        if (box.dim) shade.style.display = "";
        const anim = animate ? playIris(box, box.dim) : null;
        if (!anim) {
            dimAnim = cancelAnim(dimAnim);
            if (!box.dim) shade.style.display = "none";
            return;
        }
        anim.onfinish = () => {
            if (dimAnim !== anim) return;
            if (!box.dim) shade.style.display = "none";
            dimAnim = cancelAnim(dimAnim);
        };
    }

    function applyGeometry(box: RectBox, glide: boolean) {
        const iris = irisOf(box);
        const irisKey = `${r2(iris.cx)}|${r2(iris.cy)}|${r2(iris.rx)}|${r2(iris.ry)}`;
        if (irisKey !== lastIrisKey) {
            lastIrisKey = irisKey;
            shade.classList.toggle("is-gliding", glide);
            shade.style.setProperty("--sow-focus-x", `${r2(iris.cx)}px`);
            shade.style.setProperty("--sow-focus-y", `${r2(iris.cy)}px`);
            shade.style.setProperty("--sow-focus-rx", `${r2(iris.rx)}px`);
            shade.style.setProperty("--sow-focus-ry", `${r2(iris.ry)}px`);
            shade.style.setProperty("--sow-focus-clear", `${iris.clear.toFixed(1)}%`);
        }
        target.style.width = `${r2(box.w)}px`;
        target.style.height = `${r2(box.h)}px`;
        target.style.borderRadius = `${r2(box.r)}px`;
        target.style.transform = `translate3d(${r2(box.x)}px, ${r2(box.y)}px, 0)`;
    }

    function measureViewport(): { vw: number; vh: number; ox: number; oy: number } {
        if (options.scoped) {
            const rect =
                typeof options.container.getBoundingClientRect === "function"
                    ? options.container.getBoundingClientRect()
                    : null;
            const hasRect = Boolean(rect && rect.width > 0 && rect.height > 0);
            return {
                vw: Math.max(1, hasRect ? rect!.width : options.container.clientWidth || win?.innerWidth || 1),
                vh: Math.max(1, hasRect ? rect!.height : options.container.clientHeight || win?.innerHeight || 1),
                ox: hasRect && Number.isFinite(rect!.left) ? rect!.left : 0,
                oy: hasRect && Number.isFinite(rect!.top) ? rect!.top : 0,
            };
        }
        return {
            vw: Math.max(1, win?.innerWidth || doc.documentElement.clientWidth || 1),
            vh: Math.max(1, win?.innerHeight || doc.documentElement.clientHeight || 1),
            ox: 0,
            oy: 0,
        };
    }

    function show(rect: FocusRect) {
        if (destroyed) return;
        const rawW = Number(rect.width);
        const rawH = Number(rect.height);
        const rawX = Number(rect.x);
        const rawY = Number(rect.y);
        if (![rawW, rawH, rawX, rawY].every(Number.isFinite) || rawW <= 0 || rawH <= 0) {
            close();
            return;
        }
        const pad = rect.pad ?? DEFAULT_PAD;
        const w = rawW + pad * 2;
        const h = rawH + pad * 2;
        const { vw, vh, ox, oy } = measureViewport();
        const x = rawX - ox - w / 2;
        const y = rawY - oy - h / 2;
        const r = rect.round ? Math.min(w, h) / 2 : (rect.radius ?? DEFAULT_RADIUS);
        const dim = rect.dim !== false;
        const box: RectBox = { x, y, w, h, r, vw, vh, dim };

        const wasOpen = open && !closing;
        const prev = lastBox;
        const isReduced = reducedMotion();
        const isLite = liteEffects();

        root.classList.toggle("is-round", Boolean(rect.round));
        root.classList.toggle("is-dimmed", dim);

        if (closing || completing) {
            runToken += 1;
            closing = false;
            completing = false;
            stopTargetAnimations();
        }
        lastBox = box;

        if (!wasOpen) {
            open = true;
            root.hidden = false;
            activeRegistry.add(entry);
            reconcilePriorities();
            applyGeometry(box, false);
            setDim(box, !isReduced && dim);
            if (!isReduced) {
                if (typeof frame.animate === "function") {
                    frameAnim = frame.animate(
                        [
                            { opacity: 0, transform: "scale(1.06)" },
                            { opacity: 1, transform: "scale(1)" },
                        ],
                        { duration: ENTER_MS, easing: EASE_OVERSHOOT, fill: "backwards" },
                    );
                    const active = frameAnim;
                    active.onfinish = () => {
                        if (frameAnim === active) frameAnim = null;
                    };
                }
                if (!isLite && typeof corners.animate === "function") {
                    cornersAnim = corners.animate(
                        [
                            { opacity: 0, transform: "scale(1.18)" },
                            { opacity: 1, transform: "scale(1)" },
                        ],
                        {
                            duration: ENTER_MS + 20,
                            delay: 30,
                            easing: EASE_OVERSHOOT,
                            fill: "backwards",
                        },
                    );
                    const active = cornersAnim;
                    active.onfinish = () => {
                        if (cornersAnim === active) cornersAnim = null;
                    };
                }
            }
            return;
        }

        // Already open: skip work if geometry unchanged.
        const snap = rect.retarget === false;
        const eps = snap ? 0.25 : 1.5;
        const moved =
            !prev ||
            Math.abs(prev.x - box.x) > eps ||
            Math.abs(prev.y - box.y) > eps ||
            Math.abs(prev.w - box.w) > eps ||
            Math.abs(prev.h - box.h) > eps;
        const dimChanged = !prev || prev.dim !== box.dim;
        const viewChanged = !prev || Math.abs(prev.vw - box.vw) > eps || Math.abs(prev.vh - box.vh) > eps || prev.r !== box.r;
        if (snap && targetAnim) targetAnim = cancelAnim(targetAnim);
        if (!moved && !dimChanged && !viewChanged) return;

        applyGeometry(box, moved && !snap && !isReduced);
        if (dimChanged) setDim(box, !isReduced);
        if (
            moved &&
            prev &&
            !snap &&
            !isReduced &&
            !isLite &&
            typeof target.animate === "function"
        ) {
            targetAnim = cancelAnim(targetAnim);
            const sx = Math.max(0.2, Math.min(5, prev.w / Math.max(1, box.w)));
            const sy = Math.max(0.2, Math.min(5, prev.h / Math.max(1, box.h)));
            const anim = target.animate(
                [
                    { transform: `translate3d(${r2(prev.x)}px, ${r2(prev.y)}px, 0) scale(${sx}, ${sy})` },
                    { transform: `translate3d(${r2(box.x)}px, ${r2(box.y)}px, 0) scale(1, 1)` },
                ],
                { duration: RETARGET_MS, easing: EASE_OUT },
            );
            targetAnim = anim;
            anim.onfinish = () => {
                if (targetAnim === anim) targetAnim = null;
            };
        }
    }

    function complete(onDone?: () => void) {
        if (destroyed || !open || root.hidden) {
            onDone?.();
            return;
        }
        const isReduced = reducedMotion();
        if (isReduced || doc.hidden) {
            onDone?.();
            return;
        }
        const token = ++runToken;
        completing = true;
        closing = false;
        const isLite = liteEffects();
        pulseAnim = cancelAnim(pulseAnim);
        frameAnim = cancelAnim(frameAnim);
        targetAnim = cancelAnim(targetAnim);

        const anims: Animation[] = [];
        if (typeof pulse.animate === "function") {
            const p = pulse.animate(
                [
                    { opacity: 0.92, transform: "scale(0.98)" },
                    { opacity: 0, transform: isLite ? "scale(1.12)" : "scale(1.17)" },
                ],
                { duration: COMPLETE_MS, easing: "cubic-bezier(0.16, 1, 0.3, 1)" },
            );
            pulseAnim = p;
            anims.push(p);
        }
        if (typeof frame.animate === "function") {
            const f = frame.animate(
                [
                    { transform: "scale(1)", opacity: 1 },
                    { transform: "scale(1.045)", opacity: 0.95, offset: 0.36 },
                    { transform: "scale(1)", opacity: 1 },
                ],
                { duration: COMPLETE_MS - 30, easing: EASE_OUT },
            );
            frameAnim = f;
            anims.push(f);
        }
        if (!anims.length) {
            completing = false;
            onDone?.();
            return;
        }
        void Promise.allSettled(anims.map((a) => a.finished)).then(() => {
            if (destroyed || runToken !== token) return;
            completing = false;
            pulseAnim = null;
            frameAnim = null;
            onDone?.();
        });
    }

    function finalizeClose(onDone?: () => void) {
        open = false;
        closing = false;
        completing = false;
        lastBox = null;
        lastIrisKey = "";
        root.hidden = true;
        root.classList.remove("is-dimmed", "is-suppressed");
        activeRegistry.delete(entry);
        reconcilePriorities();
        dimAnim = cancelAnim(dimAnim);
        stopTargetAnimations();
        onDone?.();
    }

    function close(onDone?: () => void) {
        if (destroyed || (!open && root.hidden) || closing) {
            if (!open && onDone) onDone();
            return;
        }
        const isReduced = reducedMotion();
        if (isReduced || doc.hidden) {
            finalizeClose(onDone);
            return;
        }
        const token = ++runToken;
        closing = true;
        completing = false;
        frameAnim = cancelAnim(frameAnim);
        cornersAnim = cancelAnim(cornersAnim);
        targetAnim = cancelAnim(targetAnim);

        const anims: Animation[] = [];
        const iris = lastBox?.dim ? playIris(lastBox, false) : null;
        if (iris) anims.push(iris);
        if (typeof frame.animate === "function") {
            const f = frame.animate(
                [
                    { opacity: 1, transform: "scale(1)" },
                    { opacity: 0, transform: "scale(1.03)" },
                ],
                { duration: EXIT_MS - 20, easing: EASE_EXIT, fill: "forwards" },
            );
            frameAnim = f;
            anims.push(f);
        }
        if (typeof corners.animate === "function") {
            const c = corners.animate(
                [
                    { opacity: 1, transform: "scale(1)" },
                    { opacity: 0, transform: "scale(1.08)" },
                ],
                { duration: EXIT_MS - 30, easing: EASE_EXIT, fill: "forwards" },
            );
            cornersAnim = c;
            anims.push(c);
        }
        if (!anims.length) {
            finalizeClose(onDone);
            return;
        }
        void Promise.allSettled(anims.map((a) => a.finished)).then(() => {
            if (destroyed || runToken !== token) return;
            finalizeClose(onDone);
        });
    }

    return {
        element: root,
        get isOpen() {
            return open && !closing;
        },
        get isDimmed() {
            return open && !closing && !suppressed && Boolean(lastBox?.dim);
        },
        show,
        complete,
        close,
        destroy() {
            if (destroyed) return;
            destroyed = true;
            runToken += 1;
            activeRegistry.delete(entry);
            reconcilePriorities();
            dimAnim = cancelAnim(dimAnim);
            stopTargetAnimations();
            root.remove();
        },
    };
}
