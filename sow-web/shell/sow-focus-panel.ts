// Focus Panel: canonical GPU-only spotlight overlay shared by campaign tutorials and menu guides.
// Renders a single evenodd SVG cutout (zero 9999px box-shadow, zero offscreen mask buffer),
// a FLIP-glided tactical frame with corner reticles, and a confirmation pulse ring.
// Animates only compositor properties (transform, opacity); outside clicks remain pass-through
// so system controls stay reachable while paused tutorial state guards game intents.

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

const SVG_NS = "http://www.w3.org/2000/svg";
const DEFAULT_PAD = 6;
const DEFAULT_RADIUS = 10;
const ENTER_MS = 220;
const RETARGET_MS = 190;
const EXIT_MS = 160;
const COMPLETE_MS = 220;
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

function roundedCutoutPath(box: RectBox): string {
    const outer = `M0,0H${box.vw}V${box.vh}H0Z`;
    if (box.w <= 0 || box.h <= 0) return outer;
    const x = r2(box.x);
    const y = r2(box.y);
    const w = r2(box.w);
    const h = r2(box.h);
    const cr = Math.max(0, Math.min(r2(box.r), w / 2, h / 2));
    if (cr <= 0.5) {
        return `${outer}M${x},${y}H${x + w}V${y + h}H${x}Z`;
    }
    const x2 = x + w;
    const y2 = y + h;
    return (
        outer +
        `M${x + cr},${y}H${x2 - cr}A${cr},${cr},0,0,1,${x2},${y + cr}` +
        `V${y2 - cr}A${cr},${cr},0,0,1,${x2 - cr},${y2}` +
        `H${x + cr}A${cr},${cr},0,0,1,${x},${y2 - cr}` +
        `V${y + cr}A${cr},${cr},0,0,1,${x + cr},${y}Z`
    );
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

    const svg = doc.createElementNS(SVG_NS, "svg");
    svg.setAttribute("class", "sow-focus-panel__dim");
    svg.setAttribute("aria-hidden", "true");
    svg.setAttribute("focusable", "false");
    svg.setAttribute("preserveAspectRatio", "none");
    const path = doc.createElementNS(SVG_NS, "path");
    path.setAttribute("class", "sow-focus-panel__shade");
    path.setAttribute("fill-rule", "evenodd");
    svg.appendChild(path);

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
    root.appendChild(svg);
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
    let lastPathKey = "";
    let lastViewKey = "";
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

    function stopAnimations() {
        dimAnim = cancelAnim(dimAnim);
        targetAnim = cancelAnim(targetAnim);
        frameAnim = cancelAnim(frameAnim);
        cornersAnim = cancelAnim(cornersAnim);
        pulseAnim = cancelAnim(pulseAnim);
    }

    function applyGeometry(box: RectBox) {
        const viewKey = `${box.vw}x${box.vh}`;
        if (viewKey !== lastViewKey) {
            lastViewKey = viewKey;
            svg.setAttribute("viewBox", `0 0 ${box.vw} ${box.vh}`);
        }
        svg.style.display = box.dim ? "" : "none";
        if (box.dim) {
            const pathKey = `${box.vw}|${box.vh}|${r2(box.x)}|${r2(box.y)}|${r2(box.w)}|${r2(box.h)}|${r2(box.r)}`;
            if (pathKey !== lastPathKey) {
                lastPathKey = pathKey;
                path.setAttribute("d", roundedCutoutPath(box));
            }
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

        root.classList.toggle("is-lite", isLite);
        root.classList.toggle("is-reduced", isReduced);
        root.classList.toggle("is-round", Boolean(rect.round));
        root.classList.toggle("is-dimmed", dim);

        if (closing || completing) {
            runToken += 1;
            closing = false;
            completing = false;
            stopAnimations();
        }
        lastBox = box;

        if (!wasOpen) {
            open = true;
            root.hidden = false;
            activeRegistry.add(entry);
            reconcilePriorities();
            applyGeometry(box);
            if (!isReduced) {
                if (dim && typeof svg.animate === "function") {
                    dimAnim = svg.animate([{ opacity: 0 }, { opacity: 1 }], {
                        duration: ENTER_MS - 20,
                        easing: EASE_OUT,
                        fill: "backwards",
                    });
                    const active = dimAnim;
                    active.onfinish = () => {
                        if (dimAnim === active) dimAnim = null;
                    };
                }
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

        applyGeometry(box);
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
        lastPathKey = "";
        root.hidden = true;
        root.classList.remove("is-dimmed", "is-suppressed");
        activeRegistry.delete(entry);
        reconcilePriorities();
        stopAnimations();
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
        dimAnim = cancelAnim(dimAnim);
        frameAnim = cancelAnim(frameAnim);
        cornersAnim = cancelAnim(cornersAnim);
        targetAnim = cancelAnim(targetAnim);

        const anims: Animation[] = [];
        if (lastBox?.dim && typeof svg.animate === "function") {
            const d = svg.animate([{ opacity: 1 }, { opacity: 0 }], {
                duration: EXIT_MS,
                easing: EASE_EXIT,
                fill: "forwards",
            });
            dimAnim = d;
            anims.push(d);
        }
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
            stopAnimations();
            root.remove();
        },
    };
}
