export interface ScreenTransitionVector {
    kind: "rail-vertical" | "dock-horizontal" | "drill-in" | "drill-out" | "lateral";
    enterX: string;
    enterY: string;
    enterScale: string;
    leaveX: string;
    leaveY: string;
    leaveScale: string;
}

const SCREEN_NAV_GROUP: Record<string, string> = {
    home: "battle",
    campaign: "battle",
    browser: "battle",
    create: "battle",
    queue: "battle",
    heroes: "heroes",
    profile: "profile",
    store: "store",
};

const SCREEN_DEPTH: Record<string, number> = {
    home: 0,
    heroes: 0,
    profile: 0,
    store: 0,
    campaign: 1,
    browser: 1,
    create: 1,
    queue: 2,
};

const DESKTOP_RAIL_SLOT: Record<string, number> = {
    battle: 0,
    heroes: 1,
    profile: 2,
    store: 3,
};

const MOBILE_DOCK_SLOT: Record<string, number> = {
    store: 0,
    heroes: 1,
    battle: 2,
    profile: 3,
};

export function computeScreenTransitionVector(
    fromPanel: string | null | undefined,
    toPanel: string | null | undefined,
    isDesktopRail: boolean,
    isRtl = false,
): ScreenTransitionVector {
    const fromKey = fromPanel || "home";
    const toKey = toPanel || "home";
    const fromNav = SCREEN_NAV_GROUP[fromKey] || "battle";
    const toNav = SCREEN_NAV_GROUP[toKey] || "battle";

    if (fromNav === toNav) {
        const fromDepth = SCREEN_DEPTH[fromKey] ?? 0;
        const toDepth = SCREEN_DEPTH[toKey] ?? 0;
        if (toDepth > fromDepth) {
            return {
                kind: "drill-in",
                enterX: "0px",
                enterY: "18px",
                enterScale: "0.984",
                leaveX: "0px",
                leaveY: "-10px",
                leaveScale: "0.974",
            };
        }
        if (toDepth < fromDepth) {
            return {
                kind: "drill-out",
                enterX: "0px",
                enterY: "-12px",
                enterScale: "0.984",
                leaveX: "0px",
                leaveY: "14px",
                leaveScale: "0.982",
            };
        }
        if (
            (fromKey === "browser" && toKey === "create") ||
            (fromKey === "create" && toKey === "browser")
        ) {
            const tabDir = (toKey === "create" ? 1 : -1) * (isRtl ? -1 : 1);
            return {
                kind: "lateral",
                enterX: `${tabDir * 22}px`,
                enterY: "0px",
                enterScale: "0.992",
                leaveX: `${-tabDir * 16}px`,
                leaveY: "0px",
                leaveScale: "0.99",
            };
        }
        return {
            kind: "lateral",
            enterX: "0px",
            enterY: "14px",
            enterScale: "0.988",
            leaveX: "0px",
            leaveY: "-10px",
            leaveScale: "0.985",
        };
    }

    if (isDesktopRail) {
        const fromSlot = DESKTOP_RAIL_SLOT[fromNav] ?? 0;
        const toSlot = DESKTOP_RAIL_SLOT[toNav] ?? 0;
        const dir = toSlot >= fromSlot ? 1 : -1;
        return {
            kind: "rail-vertical",
            enterX: "0px",
            enterY: dir * 24 + "px",
            enterScale: "0.988",
            leaveX: "0px",
            leaveY: dir * -18 + "px",
            leaveScale: "0.985",
        };
    }

    const fromSlot = MOBILE_DOCK_SLOT[fromNav] ?? 2;
    const toSlot = MOBILE_DOCK_SLOT[toNav] ?? 2;
    const rtlSign = isRtl ? -1 : 1;
    const dir = (toSlot >= fromSlot ? 1 : -1) * rtlSign;
    return {
        kind: "dock-horizontal",
        enterX: dir * 26 + "px",
        enterY: "6px",
        enterScale: "0.99",
        leaveX: dir * -20 + "px",
        leaveY: "0px",
        leaveScale: "0.986",
    };
}

export type GpuPerfTier = "low" | "high";

export interface GpuTierEnvironment {
    coarsePointer?: boolean;
    deviceMemory?: number;
    hardwareConcurrency?: number;
}

/**
 * Classifies devices with coarse touch pointers or constrained memory/CPU cores
 * as low-end tile GPUs so CSS and WAAPI can skip multi-pass blur and heavy masks.
 */
export function detectLowEndGpuTier(env?: GpuTierEnvironment): GpuPerfTier {
    const coarsePointer =
        env?.coarsePointer !== undefined
            ? env.coarsePointer
            : typeof window !== "undefined" &&
              typeof window.matchMedia === "function" &&
              window.matchMedia("(hover: none) and (pointer: coarse)").matches;
    if (coarsePointer) return "low";

    const nav =
        typeof navigator !== "undefined"
            ? (navigator as Navigator & { deviceMemory?: number })
            : undefined;
    const deviceMemory = env?.deviceMemory !== undefined ? env.deviceMemory : nav?.deviceMemory;
    if (typeof deviceMemory === "number" && Number.isFinite(deviceMemory) && deviceMemory > 0 && deviceMemory <= 4) {
        return "low";
    }

    const hardwareConcurrency =
        env?.hardwareConcurrency !== undefined ? env.hardwareConcurrency : nav?.hardwareConcurrency;
    if (
        typeof hardwareConcurrency === "number" &&
        Number.isFinite(hardwareConcurrency) &&
        hardwareConcurrency > 0 &&
        hardwareConcurrency <= 4
    ) {
        return "low";
    }

    return "high";
}

let gpuTierBound = false;

export function applyGpuPerfTier(): GpuPerfTier {
    const tier = detectLowEndGpuTier();
    if (typeof document !== "undefined" && document.documentElement) {
        document.documentElement.dataset.sowGpuTier = tier;
    }
    if (!gpuTierBound && typeof window !== "undefined" && typeof window.matchMedia === "function") {
        gpuTierBound = true;
        const mq = window.matchMedia("(hover: none) and (pointer: coarse)");
        const onChange = function () {
            if (typeof document !== "undefined" && document.documentElement) {
                document.documentElement.dataset.sowGpuTier = detectLowEndGpuTier();
            }
        };
        if (typeof mq.addEventListener === "function") mq.addEventListener("change", onChange);
    }
    return tier;
}

export function isLowEndGpuTier(): boolean {
    if (typeof document !== "undefined" && document.documentElement?.dataset?.sowGpuTier) {
        return document.documentElement.dataset.sowGpuTier === "low";
    }
    return detectLowEndGpuTier() === "low";
}

const decodedImageCache = new Set<string>();

/**
 * Decodes an artwork URL off the animation critical path (with a hard timeout cap)
 * so optical transitions never reveal an empty or half-decoded frame.
 */
export function predecodeImageUrl(url: string | null | undefined, timeoutMs = 90): Promise<boolean> {
    const src = String(url || "").trim();
    if (!src || decodedImageCache.has(src)) return Promise.resolve(true);
    if (typeof Image === "undefined") return Promise.resolve(true);

    return new Promise<boolean>((resolve) => {
        let settled = false;
        const done = (ok: boolean) => {
            if (settled) return;
            settled = true;
            window.clearTimeout(timer);
            if (ok) {
                if (decodedImageCache.size >= 160) {
                    const first = decodedImageCache.values().next().value;
                    if (first !== undefined) decodedImageCache.delete(first);
                }
                decodedImageCache.add(src);
            }
            resolve(ok);
        };
        const timer = window.setTimeout(() => done(false), Math.max(16, timeoutMs));
        const img = new Image();
        img.decoding = "async";
        img.onload = () => {
            if (typeof img.decode === "function") {
                img.decode().then(() => done(true), () => done(true));
            } else {
                done(true);
            }
        };
        img.onerror = () => done(false);
        img.src = src;
        if (img.complete && img.naturalWidth > 0) {
            if (typeof img.decode === "function") {
                img.decode().then(() => done(true), () => done(true));
            } else {
                done(true);
            }
        }
    });
}

export const sowScreenMotion = (function () {
    interface StageMotionState {
        seq: number;
        active: boolean;
        pendingRaf?: number;
        pendingTimer?: number;
        onSettled?: () => void;
    }

    const panelCleanupTimers = new WeakMap<Element, number>();
    const stageSweepTimers = new WeakMap<HTMLElement, number>();
    const stageStates = new WeakMap<HTMLElement, StageMotionState>();

    function getStageState(stage: HTMLElement): StageMotionState {
        let state = stageStates.get(stage);
        if (!state) {
            state = { seq: 0, active: false };
            stageStates.set(stage, state);
        }
        return state;
    }

    function clearPendingStageLaunch(state: StageMotionState) {
        if (state.pendingRaf !== undefined && typeof window.cancelAnimationFrame === "function") {
            window.cancelAnimationFrame(state.pendingRaf);
            state.pendingRaf = undefined;
        }
        if (state.pendingTimer !== undefined) {
            window.clearTimeout(state.pendingTimer);
            state.pendingTimer = undefined;
        }
    }

    function settleStage(stage: HTMLElement) {
        const state = getStageState(stage);
        const cb = state.onSettled;
        state.active = false;
        state.onSettled = undefined;
        if (cb) cb();
    }

    function clearPanelTimer(panel: Element) {
        const timer = panelCleanupTimers.get(panel);
        if (timer !== undefined) {
            window.clearTimeout(timer);
            panelCleanupTimers.delete(panel);
        }
    }

    function clearStageSweepTimer(stage: HTMLElement) {
        const timer = stageSweepTimers.get(stage);
        if (timer !== undefined) {
            window.clearTimeout(timer);
            stageSweepTimers.delete(stage);
        }
    }

    function reducedMotion() {
        return (
            typeof window.matchMedia === "function" &&
            window.matchMedia("(prefers-reduced-motion: reduce)").matches
        );
    }

    function desktopRailLayout() {
        return (
            typeof window.matchMedia === "function" &&
            window.matchMedia("(min-width: 681px) and (orientation: landscape)").matches
        );
    }

    function isRtlDocument() {
        return typeof document !== "undefined" && document.documentElement?.dir === "rtl";
    }

    function setInactive(panel: Element) {
        const active = typeof document !== "undefined" ? document.activeElement : null;
        if (active instanceof HTMLElement && panel.contains(active)) active.blur();
        panel.classList.remove("is-active", "sow-screen-panel--entering", "sow-screen-panel--staying", "sow-screen-panel--pre-enter");
        panel.classList.add("sow-screen-panel--leaving");
        panel.setAttribute("aria-hidden", "true");
        if ("inert" in panel) panel.inert = true;
    }

    function setActive(panel: Element) {
        panel.classList.add("is-active");
        panel.classList.remove("sow-screen-panel--leaving", "sow-screen-panel--staying");
        panel.removeAttribute("aria-hidden");
        if ("inert" in panel) panel.inert = false;
    }

    function finish(event: AnimationEvent) {
        if (
            event.target === event.currentTarget &&
            event.animationName.startsWith("sow-stage-light-sweep")
        ) {
            const stage = event.currentTarget as HTMLElement;
            clearStageSweepTimer(stage);
            stage.classList.remove("sow-screen-stage--sweeping");
            return;
        }
        const panel = event.target as Element | null;
        if (!panel || panel.parentNode !== event.currentTarget || !panel.matches("[data-screen-panel]"))
            return;
        if (event.animationName.startsWith("sow-screen-panel-leave")) {
            clearPanelTimer(panel);
            panel.remove();
        }
        if (event.animationName.startsWith("sow-screen-panel-enter")) {
            clearPanelTimer(panel);
            panel.classList.remove("sow-screen-panel--entering");
            const stage = event.currentTarget as HTMLElement;
            clearStageSweepTimer(stage);
            stage.classList.remove("sow-screen-stage--sweeping");
            if (event.type === "animationend" && panel.classList.contains("is-active")) {
                settleStage(stage);
            }
        }
    }

    function bind(stage: HTMLElement) {
        if (stage.dataset.motionBound) return;
        stage.dataset.motionBound = "true";
        stage.addEventListener("animationend", finish);
        stage.addEventListener("animationcancel", finish);
    }

    function applyVector(stage: HTMLElement, vector: ScreenTransitionVector) {
        stage.dataset.motionKind = vector.kind;
        const enterX = parseFloat(vector.enterX) || 0;
        const enterY = parseFloat(vector.enterY) || 0;
        stage.dataset.motionDir = enterX < 0 || enterY < 0 ? "backward" : "forward";
        stage.style.setProperty("--sow-screen-enter-x", vector.enterX);
        stage.style.setProperty("--sow-screen-enter-y", vector.enterY);
        stage.style.setProperty("--sow-screen-enter-scale", vector.enterScale);
        stage.style.setProperty("--sow-screen-leave-x", vector.leaveX);
        stage.style.setProperty("--sow-screen-leave-y", vector.leaveY);
        stage.style.setProperty("--sow-screen-leave-scale", vector.leaveScale);
    }

    function isActive(stage: HTMLElement | null): boolean {
        return Boolean(stage && stageStates.get(stage)?.active);
    }

    function show(
        stage: HTMLElement,
        next: HTMLElement,
        disableMotion: boolean,
        onSettled?: () => void,
    ) {
        bind(stage);
        const state = getStageState(stage);
        const token = ++state.seq;
        clearPendingStageLaunch(state);

        const current =
            stage.querySelector("[data-screen-panel].is-active:not(.sow-screen-panel--pre-enter)") ||
            stage.querySelector("[data-screen-panel].sow-screen-panel--staying") ||
            stage.querySelector("[data-screen-panel].is-active") ||
            stage.lastElementChild;
        const panels = stage.querySelectorAll("[data-screen-panel]");
        for (let i = 0; i < panels.length; i++) {
            if (panels[i] !== current) {
                clearPanelTimer(panels[i]);
                panels[i].remove();
            }
        }
        const fromPanel = current ? current.getAttribute("data-screen-panel") : null;
        const toPanel = next.getAttribute("data-screen-panel");
        stage.dataset.fromScreen = fromPanel || "";
        stage.dataset.toScreen = toPanel || "";
        const vector = computeScreenTransitionVector(
            fromPanel,
            toPanel,
            desktopRailLayout(),
            isRtlDocument(),
        );
        applyVector(stage, vector);
        clearStageSweepTimer(stage);
        stage.classList.remove("sow-screen-stage--sweeping");
        if (typeof stage.getAnimations === "function") {
            stage.getAnimations().forEach(function (anim) {
                const animName = (anim as CSSAnimation).animationName || "";
                if (animName.startsWith("sow-stage-light-sweep")) {
                    try {
                        anim.cancel();
                    } catch {}
                }
            });
        }

        if (disableMotion || reducedMotion() || (typeof document !== "undefined" && document.hidden)) {
            if (current) {
                clearPanelTimer(current);
                current.remove();
            }
            next.classList.remove("sow-screen-panel--pre-enter", "sow-screen-panel--entering", "sow-screen-panel--leaving");
            setActive(next);
            stage.appendChild(next);
            state.active = false;
            state.onSettled = undefined;
            if (onSettled) onSettled();
            return;
        }

        state.active = true;
        state.onSettled = onSettled;

        // Keep outgoing panel opaque and laid out in place while the incoming panel finishes mounting & pre-decoding.
        if (current) {
            clearPanelTimer(current);
            current.classList.remove("is-active", "sow-screen-panel--entering", "sow-screen-panel--pre-enter");
            current.classList.add("sow-screen-panel--staying");
            const activeEl = typeof document !== "undefined" ? document.activeElement : null;
            if (activeEl instanceof HTMLElement && current.contains(activeEl)) activeEl.blur();
            current.setAttribute("aria-hidden", "true");
            if ("inert" in current) current.inert = true;
        }
        setActive(next);
        next.classList.add("sow-screen-panel--pre-enter");
        stage.appendChild(next);

        const primaryImg = next.querySelector<HTMLImageElement>(
            "[data-hero-featured-art], [data-campaign-hero-art], .sow-create__map-art, img[fetchpriority='high']",
        );
        const primaryUrl =
            primaryImg && !primaryImg.complete
                ? primaryImg.currentSrc || primaryImg.src || primaryImg.getAttribute("src") || ""
                : "";

        const launch = function () {
            if (token !== state.seq || !next.isConnected) return;
            if (current && current.isConnected) {
                setInactive(current);
                clearPanelTimer(current);
                panelCleanupTimers.set(
                    current,
                    window.setTimeout(function () {
                        panelCleanupTimers.delete(current);
                        if (current.isConnected && current.classList.contains("sow-screen-panel--leaving")) {
                            current.remove();
                        }
                    }, 320),
                );
            }
            next.classList.remove("sow-screen-panel--pre-enter");
            next.classList.add("sow-screen-panel--entering");
            clearPanelTimer(next);
            panelCleanupTimers.set(
                next,
                window.setTimeout(function () {
                    panelCleanupTimers.delete(next);
                    next.classList.remove("sow-screen-panel--entering");
                    settleStage(stage);
                }, 400),
            );
            if (!isLowEndGpuTier()) {
                stage.classList.add("sow-screen-stage--sweeping");
                stageSweepTimers.set(
                    stage,
                    window.setTimeout(function () {
                        stageSweepTimers.delete(stage);
                        stage.classList.remove("sow-screen-stage--sweeping");
                    }, 380),
                );
            }
        };

        const scheduleRafLaunch = function () {
            if (token !== state.seq || !next.isConnected) return;
            if (typeof window.requestAnimationFrame === "function") {
                state.pendingRaf = window.requestAnimationFrame(function () {
                    state.pendingRaf = undefined;
                    launch();
                });
            } else {
                launch();
            }
        };

        if (primaryUrl) {
            const minFrame = new Promise<void>((res) => {
                if (typeof window.requestAnimationFrame === "function") {
                    state.pendingRaf = window.requestAnimationFrame(() => {
                        state.pendingRaf = undefined;
                        res();
                    });
                } else {
                    res();
                }
            });
            Promise.all([minFrame, predecodeImageUrl(primaryUrl, 64)]).then(function () {
                if (token !== state.seq || !next.isConnected) return;
                scheduleRafLaunch();
            });
        } else if (typeof window.requestAnimationFrame === "function") {
            // Yield 1 frame so synchronous post-mount setup (profile/leaderboard/dropdowns) lays out before clocks start.
            state.pendingRaf = window.requestAnimationFrame(function () {
                state.pendingRaf = undefined;
                if (token !== state.seq || !next.isConnected) return;
                launch();
            });
        } else {
            launch();
        }
    }

    return { show: show, isActive: isActive };
})();

export type RewardStageKind = "xp" | "crowns" | "gems" | "laurels" | "leader" | "level" | "achievement";

export interface RewardChoreographyStageInput {
    kind: RewardStageKind;
    amount: number;
}

export interface RewardChoreographyOptions {
    xpFillPct?: number;
    levelsGained?: number;
    hasBanner?: boolean;
}

export interface PlannedRewardStageTiming {
    index: number;
    kind: RewardStageKind;
    revealDelayMs: number;
    revealDurationMs: number;
    countStartMs: number;
    countDurationMs: number;
    launchAtMs: number;
    flyDurationMs: number;
    landAtMs: number;
    applyDurationMs: number;
    settleAtMs: number;
}

export interface RewardChoreographyPlan {
    stages: PlannedRewardStageTiming[];
    curtainDurationMs: number;
    revealEndMs: number;
    launchPhaseStartMs: number;
    exitAtMs: number;
    exitDurationMs: number;
    totalDurationMs: number;
}

export type RewardPlaybackMode = "normal" | "accelerating" | "immediate";

export interface AcceleratedChoreographyResult {
    plan: RewardChoreographyPlan;
    speed: number;
    exitSpeed: number;
}

export interface FlyArcPoint {
    offset: number;
    x: number;
    y: number;
    scale: number;
    rotateDeg: number;
    opacity: number;
}

function clampNumber(min: number, value: number, max: number): number {
    return Math.max(min, Math.min(max, value));
}

function easeInOutCubic(t: number): number {
    return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
}

/**
 * Builds a staggered, overlapping choreography timeline for post-match or mission rewards.
 * Preserves order: server-confirmed rewards -> unlocked leaders -> each gained level (ascending).
 */
export function planRewardChoreography(
    inputs: readonly RewardChoreographyStageInput[],
    options: RewardChoreographyOptions = {},
): RewardChoreographyPlan {
    const curtainDurationMs = 160;
    const count = inputs.length;
    if (!count) {
        return {
            stages: [],
            curtainDurationMs,
            revealEndMs: 0,
            launchPhaseStartMs: 0,
            exitAtMs: 0,
            exitDurationMs: 160,
            totalDurationMs: 0,
        };
    }

    const revealStaggerMs = count <= 1 ? 0 : Math.round(clampNumber(36, 210 / count, 54));
    const revealDurationMs = 350;
    const xpFillPct = clampNumber(0, Number(options.xpFillPct) || 0, 100);
    const levelsGained = Math.max(0, Math.floor(Number(options.levelsGained) || 0));
    const hasBanner = Boolean(options.hasBanner);
    let lastReadyMs = 0;
    const stages: PlannedRewardStageTiming[] = inputs.map((input, index) => {
        const revealDelayMs = 40 + index * revealStaggerMs;
        const isNumeric =
            input.kind === "xp" ||
            input.kind === "crowns" ||
            input.kind === "gems" ||
            input.kind === "laurels";
        const countStartMs = revealDelayMs + 80;
        const countDurationMs = isNumeric ? (count <= 2 ? 280 : 320) : 0;
        const readyMs = Math.max(revealDelayMs + revealDurationMs, countStartMs + countDurationMs);
        if (readyMs > lastReadyMs) lastReadyMs = readyMs;
        return {
            index,
            kind: input.kind,
            revealDelayMs,
            revealDurationMs,
            countStartMs,
            countDurationMs,
            launchAtMs: 0,
            flyDurationMs: 0,
            landAtMs: 0,
            applyDurationMs: 0,
            settleAtMs: 0,
        };
    });

    if (hasBanner) {
        lastReadyMs = Math.max(lastReadyMs, 520);
    }
    // Keep the complete set readable before the first card leaves.
    const revealHoldMs = 1000;
    const revealEndMs = lastReadyMs + revealHoldMs;
    const launchPhaseStartMs = revealEndMs;

    const rewardIndices: number[] = [];
    const leaderIndices: number[] = [];
    const levelIndices: number[] = [];
    stages.forEach((stage, index) => {
        if (stage.kind === "leader") leaderIndices.push(index);
        else if (stage.kind === "level") levelIndices.push(index);
        else rewardIndices.push(index);
    });

    const rewardStaggerMs = rewardIndices.length <= 1 ? 0 : 240;
    const rewardFlyMs = 370;

    let wave1LastLaunch = launchPhaseStartMs;
    let wave1LastLand = launchPhaseStartMs;
    let xpSettleAtMs = launchPhaseStartMs;
    let lastSettleAtMs = launchPhaseStartMs;

    rewardIndices.forEach((stageIdx, pos) => {
        const stage = stages[stageIdx];
        const launchAtMs = launchPhaseStartMs + pos * rewardStaggerMs;
        const landAtMs = launchAtMs + rewardFlyMs;
        let applyDurationMs = 0;
        if (stage.kind === "crowns" || stage.kind === "gems") {
            applyDurationMs = 260;
        } else if (stage.kind === "xp") {
            applyDurationMs = Math.round(
                clampNumber(340, 320 + (xpFillPct / 100) * 280 + (levelsGained > 0 ? 120 : 0), 960),
            );
        }
        const settleAtMs = landAtMs + applyDurationMs;
        stage.launchAtMs = launchAtMs;
        stage.flyDurationMs = rewardFlyMs;
        stage.landAtMs = landAtMs;
        stage.applyDurationMs = applyDurationMs;
        stage.settleAtMs = settleAtMs;

        wave1LastLaunch = Math.max(wave1LastLaunch, launchAtMs);
        wave1LastLand = Math.max(wave1LastLand, landAtMs);
        if (stage.kind === "xp") xpSettleAtMs = settleAtMs;
        lastSettleAtMs = Math.max(lastSettleAtMs, settleAtMs);
    });

    let wave2LastLaunch = wave1LastLaunch;
    if (leaderIndices.length) {
        const leaderStart = rewardIndices.length > 0 ? wave1LastLaunch + 64 : launchPhaseStartMs;
        const leaderStaggerMs = 250;
        const leaderFlyMs = 390;
        leaderIndices.forEach((stageIdx, pos) => {
            const stage = stages[stageIdx];
            const launchAtMs = leaderStart + pos * leaderStaggerMs;
            const landAtMs = launchAtMs + leaderFlyMs;
            const applyDurationMs = 120;
            const settleAtMs = landAtMs + applyDurationMs;
            stage.launchAtMs = launchAtMs;
            stage.flyDurationMs = leaderFlyMs;
            stage.landAtMs = landAtMs;
            stage.applyDurationMs = applyDurationMs;
            stage.settleAtMs = settleAtMs;

            wave2LastLaunch = Math.max(wave2LastLaunch, launchAtMs);
            lastSettleAtMs = Math.max(lastSettleAtMs, settleAtMs);
        });
    }

    if (levelIndices.length) {
        const levelAnchor = Math.max(
            launchPhaseStartMs,
            wave1LastLand,
            xpSettleAtMs,
            leaderIndices.length > 0 ? wave2LastLaunch + 64 : launchPhaseStartMs,
        );
        const levelStaggerMs = 250;
        const levelFlyMs = 300;
        levelIndices.forEach((stageIdx, pos) => {
            const stage = stages[stageIdx];
            const isFinalLevel = pos === levelIndices.length - 1;
            const launchAtMs = levelAnchor + pos * levelStaggerMs;
            const landAtMs = launchAtMs + levelFlyMs;
            const applyDurationMs = isFinalLevel ? 340 : 210;
            const settleAtMs = landAtMs + applyDurationMs;
            stage.launchAtMs = launchAtMs;
            stage.flyDurationMs = levelFlyMs;
            stage.landAtMs = landAtMs;
            stage.applyDurationMs = applyDurationMs;
            stage.settleAtMs = settleAtMs;

            lastSettleAtMs = Math.max(lastSettleAtMs, settleAtMs);
        });
    }

    const exitAtMs = lastSettleAtMs + 32;
    const exitDurationMs = 180;
    return {
        stages,
        curtainDurationMs,
        revealEndMs,
        launchPhaseStartMs,
        exitAtMs,
        exitDurationMs,
        totalDurationMs: exitAtMs + exitDurationMs,
    };
}

/**
 * Compresses remaining idle gaps and future stage launches on first skip so the
 * choreography accelerates smoothly into early completion instead of snapping abruptly.
 */
export function accelerateChoreographyPlan(
    plan: RewardChoreographyPlan,
    virtualNowMs: number,
    targetRealMs = 220,
): AcceleratedChoreographyResult {
    const vNow = Math.max(0, virtualNowMs);
    if (!plan.stages.length || vNow >= plan.exitAtMs) {
        return {
            plan,
            speed: 5.5,
            exitSpeed: 1.5,
        };
    }

    const nextStages = plan.stages.map((s) => Object.assign({}, s));
    const rewardGap = 36;
    const leaderGap = 48;
    const levelGap = 56;
    const firstLaunch = Math.max(vNow, Math.min(plan.launchPhaseStartMs, vNow + 36));

    let rewardCursor = firstLaunch;
    let hasWave1 = false;
    let wave1MaxLaunch = vNow;
    let wave1MaxLand = vNow;
    let xpSettleAt = vNow;
    let maxSettleAt = vNow;

    for (const stage of nextStages) {
        if (stage.kind === "leader" || stage.kind === "level") continue;
        hasWave1 = true;
        if (stage.launchAtMs > vNow) {
            stage.launchAtMs = Math.min(stage.launchAtMs, rewardCursor);
            stage.landAtMs = stage.launchAtMs + stage.flyDurationMs;
            rewardCursor = stage.launchAtMs + rewardGap;
        }
        if (stage.applyDurationMs > 0) {
            const remainingApply = Math.max(0, stage.settleAtMs - Math.max(vNow, stage.landAtMs));
            const capApply = stage.kind === "xp" ? 280 : 180;
            if (remainingApply > capApply) {
                const startApply = Math.max(vNow, stage.landAtMs);
                stage.settleAtMs = startApply + capApply;
                stage.applyDurationMs = Math.max(1, stage.settleAtMs - stage.landAtMs);
            } else {
                stage.settleAtMs = stage.landAtMs + stage.applyDurationMs;
            }
        } else {
            stage.settleAtMs = stage.landAtMs;
        }
        wave1MaxLaunch = Math.max(wave1MaxLaunch, stage.launchAtMs);
        wave1MaxLand = Math.max(wave1MaxLand, stage.landAtMs);
        if (stage.kind === "xp") xpSettleAt = Math.max(xpSettleAt, stage.settleAtMs);
        maxSettleAt = Math.max(maxSettleAt, stage.settleAtMs);
    }

    let leaderCursor = hasWave1 ? Math.max(firstLaunch, wave1MaxLaunch + 48) : firstLaunch;
    let hasWave2 = false;
    let wave2MaxLaunch = wave1MaxLaunch;
    for (const stage of nextStages) {
        if (stage.kind !== "leader") continue;
        hasWave2 = true;
        if (stage.launchAtMs > vNow) {
            stage.launchAtMs = Math.min(stage.launchAtMs, leaderCursor);
            stage.landAtMs = stage.launchAtMs + stage.flyDurationMs;
            stage.applyDurationMs = Math.min(stage.applyDurationMs, 70);
            stage.settleAtMs = stage.landAtMs + stage.applyDurationMs;
            leaderCursor = stage.launchAtMs + leaderGap;
        } else {
            stage.settleAtMs = Math.min(stage.settleAtMs, Math.max(vNow, stage.landAtMs) + 70);
        }
        wave2MaxLaunch = Math.max(wave2MaxLaunch, stage.launchAtMs);
        maxSettleAt = Math.max(maxSettleAt, stage.settleAtMs);
    }

    let levelCursor = Math.max(
        firstLaunch,
        wave1MaxLand,
        xpSettleAt,
        hasWave2 ? wave2MaxLaunch + 48 : firstLaunch,
    );
    for (const stage of nextStages) {
        if (stage.kind !== "level") continue;
        if (stage.launchAtMs > vNow) {
            stage.launchAtMs = Math.min(stage.launchAtMs, levelCursor);
            stage.landAtMs = stage.launchAtMs + stage.flyDurationMs;
            stage.applyDurationMs = Math.min(stage.applyDurationMs, 180);
            stage.settleAtMs = stage.landAtMs + stage.applyDurationMs;
            levelCursor = stage.launchAtMs + levelGap;
        } else {
            const remainingApply = Math.max(0, stage.settleAtMs - Math.max(vNow, stage.landAtMs));
            if (remainingApply > 180) {
                stage.settleAtMs = Math.max(vNow, stage.landAtMs) + 180;
                stage.applyDurationMs = Math.max(1, stage.settleAtMs - stage.landAtMs);
            }
        }
        maxSettleAt = Math.max(maxSettleAt, stage.settleAtMs);
    }

    const exitAtMs = Math.min(plan.exitAtMs, Math.max(vNow, maxSettleAt + 36));
    const remainingVirtual = Math.max(1, exitAtMs - vNow);
    const speed = clampNumber(5.5, remainingVirtual / Math.max(80, targetRealMs), 10);
    // Keep the exit curtain fade readable (~115ms real time) even under high cascade speed.
    const exitSpeed = 1.55;
    const nextPlan: RewardChoreographyPlan = {
        stages: nextStages,
        curtainDurationMs: plan.curtainDurationMs,
        revealEndMs: Math.min(plan.revealEndMs, firstLaunch),
        launchPhaseStartMs: firstLaunch,
        exitAtMs,
        exitDurationMs: plan.exitDurationMs,
        totalDurationMs: exitAtMs + plan.exitDurationMs,
    };
    return { plan: nextPlan, speed, exitSpeed };
}

/**
 * Samples an analytically eased quadratic Bezier arc so WAAPI can run with linear
 * segment interpolation (zero per-keyframe stutter and smooth playbackRate scaling).
 */
export function sampleFlyArcPoints(dx: number, dy: number, steps = 16): FlyArcPoint[] {
    const safeSteps = Math.max(4, Math.floor(steps));
    const bend = clampNumber(56, Math.hypot(dx, dy) * 0.18, 140);
    const controlX = dx * 0.5 + (dx < 0 ? -bend * 0.55 : bend * 0.55);
    const controlY = dy * 0.5 - bend;
    const tiltDir = dx < 0 ? -1 : 1;

    const points: FlyArcPoint[] = [
        { offset: 0, x: 0, y: 0, scale: 1, rotateDeg: 0, opacity: 1 },
        { offset: 0.08, x: 0, y: 5, scale: 1.055, rotateDeg: 0, opacity: 1 },
    ];

    for (let i = 1; i <= safeSteps; i++) {
        const r = i / safeSteps;
        const t = easeInOutCubic(r);
        const inv = 1 - t;
        const x = 2 * inv * t * controlX + t * t * dx;
        const y = 2 * inv * t * controlY + t * t * dy + 5 * (1 - t);
        const scale = 1.055 - 0.815 * t;
        const rotateDeg = Math.sin(Math.PI * t) * 7 * tiltDir;
        const opacity = t > 0.82 ? 1 - 0.42 * ((t - 0.82) / 0.18) : 1;
        points.push({
            offset: 0.08 + 0.92 * r,
            x,
            y,
            scale,
            rotateDeg,
            opacity,
        });
    }
    return points;
}

export function flyArcPointsToKeyframes(points: readonly FlyArcPoint[]): Keyframe[] {
    return points.map((p) => ({
        offset: p.offset,
        transform:
            "translate3d(" +
            p.x.toFixed(2) +
            "px," +
            p.y.toFixed(2) +
            "px,0) scale(" +
            p.scale.toFixed(4) +
            ") rotate(" +
            p.rotateDeg.toFixed(2) +
            "deg)",
        opacity: Number(p.opacity.toFixed(4)),
    }));
}

/**
 * Samples a stylized Disney/CapCut perk-delivery trajectory: squash & gather at the card origin,
 * pop up slightly larger in mid-air so the icon reads crisply, bow along a smooth quadratic Bézier
 * arc, and compress cleanly into the topbar Era slot at impact.
 */
export function samplePerkDeliveryArc(dx: number, dy: number, steps = 18): FlyArcPoint[] {
    const safeSteps = Math.max(6, Math.floor(steps));
    const sx = dx * 0.02;
    const sy = -8;
    const dist = Math.hypot(dx, dy);
    const sideSign = dx < 0 ? -1 : 1;
    const sideBow = sideSign * clampNumber(22, dist * 0.12, 84);
    const controlX = dx * 0.48 + sideBow;
    const controlY = dy * 0.55 - clampNumber(18, Math.abs(dx) * 0.15, 72);

    const points: FlyArcPoint[] = [
        { offset: 0, x: 0, y: 0, scale: 1, rotateDeg: 0, opacity: 1 },
        { offset: 0.06, x: 0, y: 5, scale: 0.9, rotateDeg: 0, opacity: 1 },
        { offset: 0.13, x: sx, y: sy, scale: 1.22, rotateDeg: dx < 0 ? -4 : 4, opacity: 1 },
    ];

    for (let i = 1; i <= safeSteps; i++) {
        const r = i / safeSteps;
        const t = easeInOutCubic(r);
        const inv = 1 - t;
        const x = inv * inv * sx + 2 * inv * t * controlX + t * t * dx;
        const y = inv * inv * sy + 2 * inv * t * controlY + t * t * dy;
        const swell = t < 0.35 ? Math.sin((t / 0.35) * Math.PI) * 0.06 : 0;
        const scale = 1.22 - 0.8 * t + swell;
        const rotateDeg = Math.sin(Math.PI * t) * 11 * sideSign;
        const opacity = t > 0.9 ? 1 - 0.15 * ((t - 0.9) / 0.1) : 1;
        points.push({
            offset: Number((0.13 + 0.87 * r).toFixed(4)),
            x,
            y,
            scale,
            rotateDeg,
            opacity,
        });
    }
    return points;
}

/**
 * Returns staggered launch offsets (ms) for multi-token store bundle gem bursts.
 */
export function planStoreBurstStagger(count: number, staggerMs = 55): number[] {
    const safeCount = Math.max(0, Math.floor(count));
    const safeStagger = Math.max(0, staggerMs);
    const delays: number[] = [];
    for (let i = 0; i < safeCount; i++) {
        delays.push(i * safeStagger);
    }
    return delays;
}

/**
 * Computes staggered easeOutCubic roll-up values for HUD endgame stat rows.
 */
export function computeEndgameStatRollups(
    elapsedMs: number,
    targets: readonly number[],
    baseDelayMs = 200,
    staggerMs = 45,
    durationMs = 280,
): number[] {
    const safeDuration = Math.max(1, durationMs);
    return targets.map(function (rawTarget, index) {
        const target = Math.max(0, Math.round(Number(rawTarget) || 0));
        if (target === 0) return 0;
        const start = baseDelayMs + index * staggerMs;
        if (elapsedMs <= start) return 0;
        const t = Math.min(1, (elapsedMs - start) / safeDuration);
        const eased = 1 - Math.pow(1 - t, 3);
        return Math.round(target * eased);
    });
}

export type LobbyTransitionFx = "blade" | "iris" | "whip";
export type LobbyModeTone = "coop" | "ffa" | "teams" | "neutral";

export interface StatusCountdownParts {
    prefix: string;
    numeric: string;
    suffix: string;
}

export interface KineticMapTokens {
    mode: "glyph" | "word" | "line";
    tokens: string[];
}

export interface LobbyCardSnapshot {
    id: number;
    kind: string;
    mapName: string;
    mapLabel: string;
    gameMode: string;
    modeTone: LobbyModeTone;
    modeLabel: string;
    statusText: string;
    statusNumeric: string | null;
    isCountingDown: boolean;
    timerSecs: number;
    numPlayers: number;
    maxPlayers: number;
    hasPassword: boolean;
}

export interface LobbyCardTransitionPlan {
    isRotation: boolean;
    mapChanged: boolean;
    mapLabelChanged: boolean;
    modeChanged: boolean;
    statusChanged: boolean;
    etaTickOnly: boolean;
    etaUrgent: boolean;
    playersDelta: number;
    maxPlayersChanged: boolean;
    nearFull: boolean;
    modeDelayMs: number;
    mapDelayMs: number;
    etaDelayMs: number;
    countDelayMs: number;
    maxCountDelayMs: number;
}

const LOBBY_FX_ROTATION: readonly LobbyTransitionFx[] = ["blade", "iris", "whip"];

/**
 * Maps raw lobby game-mode keys/aliases into normalized semantic color tones.
 */
export function normalizeLobbyModeTone(mode: string | null | undefined): LobbyModeTone {
    const normalized = String(mode || "").trim().toLowerCase();
    if (
        normalized === "coop" ||
        normalized === "co-op" ||
        normalized === "pve" ||
        normalized === "humansvsnations" ||
        normalized === "humans vs nations" ||
        normalized === "hvn" ||
        normalized === "hnv"
    ) {
        return "coop";
    }
    if (normalized === "ffa" || normalized === "free_for_all" || normalized === "free for all") {
        return "ffa";
    }
    if (normalized === "teams" || normalized === "teams_two" || normalized === "2 teams" || normalized.startsWith("team")) {
        return "teams";
    }
    return "neutral";
}

/**
 * Picks the CapCut-style optical transition cut for a lobby card transition.
 */
export function pickLobbyTransitionFx(
    sequenceIndex: number,
    modeChanged: boolean,
    mapChanged: boolean,
): LobbyTransitionFx {
    if (!mapChanged && modeChanged) return "whip";
    const idx = Math.abs(Math.floor(Number(sequenceIndex) || 0)) % LOBBY_FX_ROTATION.length;
    return LOBBY_FX_ROTATION[idx];
}

/**
 * Extracts a localized status label's dynamic countdown token (e.g. "7s") so
 * per-second ticks roll only the digits without disturbing surrounding text.
 */
export function splitStatusCountdownParts(text: string): StatusCountdownParts | null {
    const raw = String(text || "");
    const match = raw.match(/^(.*?)(\d+[a-zA-Z]?)(.*)$/);
    if (!match) return null;
    return {
        prefix: match[1],
        numeric: match[2],
        suffix: match[3],
    };
}

/**
 * Tokenizes a map title into glyphs (short Latin/Cyrillic LTR), words
 * (Arabic/CJK/RTL/long titles to preserve ligatures), or a single line on low-GPU tiers.
 */
export function tokenizeKineticMapTitle(
    title: string,
    opts: { isRtl: boolean; lowGpu: boolean; maxGlyphs?: number },
): KineticMapTokens {
    const text = String(title || "");
    if (!text) return { mode: "line", tokens: [] };
    if (opts.lowGpu) return { mode: "line", tokens: [text] };

    const maxGlyphs = Math.max(1, Math.floor(opts.maxGlyphs ?? 18));
    const isLatinOrCyrillic = /^[\p{Script=Latin}\p{Script=Cyrillic}\d\s'’\-:.]+$/u.test(text);
    let visibleCount = 0;
    for (const ch of text) {
        if (!/\s/.test(ch)) visibleCount++;
    }

    if (!opts.isRtl && isLatinOrCyrillic && visibleCount > 0 && visibleCount <= maxGlyphs) {
        return { mode: "glyph", tokens: Array.from(text) };
    }

    const words = text.split(/(\s+)/).filter((part) => part.length > 0);
    return { mode: "word", tokens: words };
}

/**
 * Diffs previous and next lobby card snapshots into an overlapping Disney/CapCut choreography plan.
 */
export function planLobbyCardTransition(
    prev: LobbyCardSnapshot,
    next: LobbyCardSnapshot,
): LobbyCardTransitionPlan {
    const isRotation = prev.id !== next.id;
    const mapChanged = prev.mapName !== next.mapName;
    const mapLabelChanged = prev.mapLabel !== next.mapLabel;
    const modeChanged = prev.gameMode !== next.gameMode || prev.modeLabel !== next.modeLabel;
    const statusChanged = prev.statusText !== next.statusText;
    const etaTickOnly =
        !isRotation &&
        statusChanged &&
        prev.isCountingDown &&
        next.isCountingDown &&
        prev.statusNumeric !== null &&
        next.statusNumeric !== null &&
        prev.statusNumeric !== next.statusNumeric;
    const etaUrgent = next.isCountingDown && next.timerSecs > 0 && next.timerSecs <= 5;
    const playersDelta = next.numPlayers - prev.numPlayers;
    const maxPlayersChanged = prev.maxPlayers !== next.maxPlayers;
    const nearFull = next.maxPlayers > 0 && next.numPlayers / next.maxPlayers >= 0.8;
    const fullBeat = isRotation || mapChanged;

    return {
        isRotation,
        mapChanged,
        mapLabelChanged,
        modeChanged,
        statusChanged,
        etaTickOnly,
        etaUrgent,
        playersDelta,
        maxPlayersChanged,
        nearFull,
        modeDelayMs: fullBeat ? 75 : 0,
        mapDelayMs: fullBeat ? 105 : 0,
        etaDelayMs: fullBeat ? 140 : 0,
        countDelayMs: fullBeat ? 175 : 0,
        maxCountDelayMs: fullBeat ? 210 : playersDelta !== 0 ? 35 : 0,
    };
}

/**
 * Computes signed horizontal travel direction (-1 | 0 | 1) between ordered tabs,
 * mirroring cleanly when the document direction is RTL.
 */
export function computeTabSlideDirection(
    tabs: readonly string[],
    fromTab: string | null | undefined,
    toTab: string | null | undefined,
    isRtl = false,
): -1 | 0 | 1 {
    const fromIdx = tabs.indexOf(String(fromTab || ""));
    const toIdx = tabs.indexOf(String(toTab || ""));
    if (fromIdx < 0 || toIdx < 0 || fromIdx === toIdx) return 0;
    const raw = toIdx > fromIdx ? 1 : -1;
    return (isRtl ? -raw : raw) as -1 | 1;
}

const tabTransitionHandles = new WeakMap<HTMLElement, { timer?: number; raf?: number }>();

function isMotionReducedEnv(explicit?: boolean): boolean {
    if (explicit) return true;
    if (typeof document !== "undefined") {
        if (document.hidden) return true;
        if (document.getElementById("sow-menu")?.dataset.reducedMotion === "true") return true;
        if (document.getElementById("sow-hud")?.dataset.reducedMotion === "true") return true;
    }
    return (
        typeof window !== "undefined" &&
        typeof window.matchMedia === "function" &&
        window.matchMedia("(prefers-reduced-motion: reduce)").matches
    );
}

/**
 * Triggers a zero-reflow directional tab-body reveal via `--sow-tab-dir` and `requestAnimationFrame`,
 * cleaning up classes and custom properties cleanly after settlement.
 */
export function triggerTabBodyTransition(
    container: HTMLElement | null | undefined,
    dir: -1 | 0 | 1,
    opts?: { durationMs?: number; className?: string; reducedMotion?: boolean },
): void {
    if (!container || !container.isConnected) return;
    const className = opts?.className || "is-tab-entering";
    const durationMs = Math.max(80, Math.round(opts?.durationMs ?? 280));
    const reduced = isMotionReducedEnv(opts?.reducedMotion);

    const prevHandle = tabTransitionHandles.get(container);
    if (prevHandle) {
        if (prevHandle.timer !== undefined) window.clearTimeout(prevHandle.timer);
        if (prevHandle.raf !== undefined && typeof window.cancelAnimationFrame === "function") {
            window.cancelAnimationFrame(prevHandle.raf);
        }
        tabTransitionHandles.delete(container);
    }

    container.classList.remove(className);
    if (reduced) {
        container.style.removeProperty("--sow-tab-dir");
        return;
    }

    container.style.setProperty("--sow-tab-dir", String(dir === 0 ? 1 : dir));
    const handle: { timer?: number; raf?: number } = {};
    tabTransitionHandles.set(container, handle);

    const activate = function () {
        handle.raf = undefined;
        if (!container.isConnected) {
            tabTransitionHandles.delete(container);
            return;
        }
        container.classList.add(className);
        handle.timer = window.setTimeout(function () {
            tabTransitionHandles.delete(container);
            container.classList.remove(className);
            container.style.removeProperty("--sow-tab-dir");
        }, durationMs + 60);
    };

    if (typeof window.requestAnimationFrame === "function") {
        handle.raf = window.requestAnimationFrame(activate);
    } else {
        activate();
    }
}

const kineticTextTimers = new WeakMap<HTMLElement, number>();
const chipFlipHandles = new WeakMap<HTMLElement, { timer?: number; raf?: number }>();
const odometerTimers = new WeakMap<HTMLElement, number>();

/**
 * Animates a headline change with per-glyph / per-word kinetic stagger (RTL & Low-GPU aware),
 * restoring a clean plain text node once settled.
 */
export function renderKineticText(
    el: HTMLElement | null | undefined,
    text: string,
    opts?: { dir?: -1 | 0 | 1; maxGlyphs?: number; reduced?: boolean; delayMs?: number },
): void {
    if (!el) return;
    const nextText = String(text ?? "");
    const prevTimer = kineticTextTimers.get(el);
    if (prevTimer !== undefined) {
        window.clearTimeout(prevTimer);
        kineticTextTimers.delete(el);
    }
    const reduced = isMotionReducedEnv(opts?.reduced);
    const lowGpu = isLowEndGpuTier();
    const isRtl = typeof document !== "undefined" && document.documentElement?.dir === "rtl";
    if (reduced || !nextText) {
        el.classList.remove("sow-kt--active");
        el.textContent = nextText;
        return;
    }

    const tokenized = tokenizeKineticMapTitle(nextText, {
        isRtl,
        lowGpu,
        maxGlyphs: opts?.maxGlyphs ?? 20,
    });
    if (tokenized.mode === "line") {
        el.textContent = nextText;
        el.style.setProperty("--sow-kt-delay", `${Math.max(0, Math.round(opts?.delayMs ?? 0))}ms`);
        el.style.setProperty("--sow-kt-dir", String((opts?.dir ?? 1) >= 0 ? 1 : -1));
        el.classList.remove("sow-kt--active");
        const startRaf = typeof window.requestAnimationFrame === "function"
            ? window.requestAnimationFrame
            : (fn: FrameRequestCallback) => window.setTimeout(() => fn(performance.now()), 0);
        startRaf(() => {
            if (el.isConnected) el.classList.add("sow-kt--active");
        });
        kineticTextTimers.set(
            el,
            window.setTimeout(() => {
                kineticTextTimers.delete(el);
                el.classList.remove("sow-kt--active");
                el.style.removeProperty("--sow-kt-delay");
                el.style.removeProperty("--sow-kt-dir");
            }, 340),
        );
        return;
    }

    const frag = document.createDocumentFragment();
    let idx = 0;
    const delayMs = Math.max(0, Math.round(opts?.delayMs ?? 0));
    const dir = (opts?.dir ?? 1) >= 0 ? 1 : -1;
    el.style.setProperty("--sow-kt-delay", `${delayMs}ms`);
    el.style.setProperty("--sow-kt-dir", String(dir));
    for (const token of tokenized.tokens) {
        if (/^\s+$/.test(token)) {
            frag.appendChild(document.createTextNode(token));
            continue;
        }
        const span = document.createElement("span");
        span.className = "sow-kt-token";
        span.style.setProperty("--sow-kt-i", String(Math.min(idx, 16)));
        span.textContent = token;
        frag.appendChild(span);
        idx++;
    }
    el.replaceChildren(frag);
    const totalMs = delayMs + Math.min(idx, 16) * 18 + 290;
    kineticTextTimers.set(
        el,
        window.setTimeout(() => {
            kineticTextTimers.delete(el);
            if (el.isConnected) {
                el.textContent = nextText;
            }
            el.style.removeProperty("--sow-kt-delay");
            el.style.removeProperty("--sow-kt-dir");
        }, totalMs),
    );
}

/**
 * Triggers a micro tactile flip-lock pop + rim shimmer on status pills, badges, and mode chips.
 */
export function triggerChipFlipLock(
    el: HTMLElement | null | undefined,
    opts?: { reduced?: boolean; delayMs?: number },
): void {
    if (!el || !el.isConnected) return;
    const prev = chipFlipHandles.get(el);
    if (prev) {
        if (prev.timer !== undefined) window.clearTimeout(prev.timer);
        if (prev.raf !== undefined && typeof window.cancelAnimationFrame === "function") {
            window.cancelAnimationFrame(prev.raf);
        }
        chipFlipHandles.delete(el);
    }
    el.classList.remove("is-chip-locking");
    if (isMotionReducedEnv(opts?.reduced)) {
        el.style.removeProperty("--sow-chip-delay");
        return;
    }
    const delayMs = Math.max(0, Math.round(opts?.delayMs ?? 0));
    el.style.setProperty("--sow-chip-delay", `${delayMs}ms`);
    const handle: { timer?: number; raf?: number } = {};
    chipFlipHandles.set(el, handle);
    const run = () => {
        handle.raf = undefined;
        if (!el.isConnected) {
            chipFlipHandles.delete(el);
            return;
        }
        el.classList.add("is-chip-locking");
        handle.timer = window.setTimeout(() => {
            chipFlipHandles.delete(el);
            el.classList.remove("is-chip-locking");
            el.style.removeProperty("--sow-chip-delay");
        }, delayMs + 320);
    };
    if (typeof window.requestAnimationFrame === "function") {
        handle.raf = window.requestAnimationFrame(run);
    } else {
        run();
    }
}

function splitOdometerParts(text: string): StatusCountdownParts | null {
    const countdown = splitStatusCountdownParts(text);
    if (countdown) return countdown;
    const match = String(text || "").match(/^(.*?)(\d+(?:\s*\/\s*\d+)?)(.*)$/);
    if (!match) return null;
    return { prefix: match[1], numeric: match[2], suffix: match[3] };
}

/**
 * Updates live counters and countdowns (`tabular-nums`) with per-digit rolling odometer
 * animation on changed digits and optional urgency pulse.
 */
export function syncOdometerValue(
    el: HTMLElement | null | undefined,
    nextText: string,
    opts?: { urgent?: boolean; dir?: -1 | 1; reduced?: boolean },
): void {
    if (!el) return;
    const value = String(nextText ?? "");
    const prevValue = el.dataset.odoValue ?? el.textContent ?? "";
    if (opts?.urgent !== undefined) {
        el.classList.toggle("is-urgent", Boolean(opts.urgent));
    }
    if (prevValue === value) return;
    el.dataset.odoValue = value;

    const prevTimer = odometerTimers.get(el);
    if (prevTimer !== undefined) {
        window.clearTimeout(prevTimer);
        odometerTimers.delete(el);
    }

    if (isMotionReducedEnv(opts?.reduced) || !el.isConnected) {
        el.textContent = value;
        return;
    }

    const nextParts = splitOdometerParts(value);
    const prevParts = splitOdometerParts(prevValue);
    if (!nextParts || !prevParts) {
        el.textContent = value;
        triggerChipFlipLock(el, { reduced: false });
        return;
    }

    const dir = opts?.dir ?? (value < prevValue ? -1 : 1);
    el.style.setProperty("--sow-odo-dir", String(dir));
    const frag = document.createDocumentFragment();
    if (nextParts.prefix) frag.appendChild(document.createTextNode(nextParts.prefix));
    const prevChars = Array.from(prevParts.numeric);
    const nextChars = Array.from(nextParts.numeric);
    const offset = Math.max(0, nextChars.length - prevChars.length);
    for (let i = 0; i < nextChars.length; i++) {
        const ch = nextChars[i];
        const prevIdx = i - (nextChars.length - prevChars.length);
        const changed = prevIdx < 0 || prevIdx >= prevChars.length || prevChars[prevIdx] !== ch || offset > 0;
        const slot = document.createElement("span");
        slot.className = "sow-odo-slot";
        const digit = document.createElement("span");
        digit.className = "sow-odo-digit" + (changed && /\d/.test(ch) ? " is-changed" : "");
        digit.textContent = ch;
        slot.appendChild(digit);
        frag.appendChild(slot);
    }
    if (nextParts.suffix) frag.appendChild(document.createTextNode(nextParts.suffix));
    el.replaceChildren(frag);
    odometerTimers.set(
        el,
        window.setTimeout(() => {
            odometerTimers.delete(el);
            if (el.isConnected && el.dataset.odoValue === value) {
                el.textContent = value;
            }
            el.style.removeProperty("--sow-odo-dir");
        }, 250),
    );
}
