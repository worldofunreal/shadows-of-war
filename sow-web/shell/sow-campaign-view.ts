import { renderHudIcon } from "./sow-icons.ts";
import { campaignBaseExpressions, goalPercent, stepDimsOutside } from "./campaign/rules.ts";
import { closeLayer, openLayer } from "./layer-motion.ts";
import { createFocusPanel } from "./sow-focus-panel.ts";
import {
    avatarAtlasCell,
    loadAvatarImage,
    setAvatarPortrait,
    type AvatarExpressionTransition,
} from "./avatar-presentation.ts";
import {
    resolveUiTarget,
    resolveUiAnchor,
    resolveUiRangeAnchor,
    resolveUiRangeGuideAnchor,
} from "./campaign/view.ts";
import type {
    CampaignAnchor,
    CampaignDefinition,
    CampaignFaction,
    CampaignMachineView,
    CampaignRecord,
    CampaignSchoolCelebration,
    CampaignStep,
    CampaignView,
    CampaignViewApi,
    CampaignViewOptions,
} from "./campaign/types.ts";

const host = (typeof window === "undefined" ? globalThis : window) as Window & typeof globalThis;
let instance = 0;
export function isCompactViewport(root?: HTMLElement | null, width?: number, height?: number): boolean {
    if (root && root.dataset && root.dataset.compact === "true") return true;
    width = Number.isFinite(Number(width)) ? Number(width) : Number(root && root.clientWidth);
    height = Number.isFinite(Number(height)) ? Number(height) : Number(root && root.clientHeight);
    if (!(width > 0) || !(height > 0)) return false;
    return width <= height ? width <= 959 : Math.min(width / 960, height / 720) < 1;
}
export function isCameraCue(step: CampaignStep): boolean {
    return Boolean(
        step &&
        step.camera_only &&
        step.guide &&
        ["zoom_in", "zoom_out", "drag", "hover"].includes(step.guide.gesture),
    );
}
export function compactGuideMetric(
    step: CampaignStep,
    progress: CampaignRecord,
): {
    text?: string;
    kind?: string;
    mode?: string;
    current?: number;
    target?: number;
    label?: string;
} | null {
    const trigger = (step && step.trigger) || {};
    if (
        !step ||
        (step.guide && step.guide.show_label === false) ||
        !progress ||
        !(
            step.guide ||
            step.marker ||
            trigger.target ||
            trigger.recipient ||
            (Array.isArray(trigger.targets) && trigger.targets.length > 0)
        ) ||
        (trigger.type === "territory" && trigger.scope === "total" && trigger.comparison === "lte")
    )
        return null;
    const current = Number(progress.current),
        target = Number(progress.target);
    if (!Number.isFinite(current) || !Number.isFinite(target)) return null;
    if (trigger.type === "ui" && trigger.action === "attack_ratio") {
        const percent = (value: number) => Math.round(Math.max(0, Math.min(1, value)) * 100) + "%";
        return { text: percent(current) + " / " + percent(target) };
    }
    if (trigger.type === "territory" && trigger.scope === "total" && !trigger.comparison) {
        return { text: goalPercent(current, target) };
    }
    if (trigger.type === "structure_level" && target > 1) {
        return {
            kind: "distance",
            mode: "progress",
            current: Math.max(0, Math.min(target, current)),
            target,
            label: Math.floor(current).toLocaleString() + " / " + Math.ceil(target).toLocaleString(),
        };
    }
    if (target > 1)
        return { text: Math.floor(current).toLocaleString() + " / " + Math.ceil(target).toLocaleString() };
    return null;
}
export function compactStatusLabel(
    step: CampaignStep,
    context: CampaignRecord,
    translate: (key: string) => string,
): string {
    if (context.statusLabel) return context.statusLabel;
    return translate(step.hint_key || step.body_key || step.title_key);
}
function isModalStep(step: CampaignRecord): boolean {
    return ["scene", "choice", "end"].includes(step.type);
}
export function mount(root: HTMLElement, options: CampaignViewOptions): CampaignView {
    const doc = root.ownerDocument;
    const uid = "sow-story-" + ++instance;
    const touchEffects = root.id === "sow-story"
        ? doc.defaultView?.matchMedia?.("(hover: none) and (pointer: coarse)")
        : undefined;
    let model: CampaignMachineView | null = null,
        renderKey = "",
        lastBeatKey = "",
        focusBefore: HTMLElement | null = null,
        wasModal = false,
        lastAction = -Infinity;
    let compactViewport = false,
        lastRenderContext: CampaignRecord | null = null;
    let renderedWidth = 0,
        renderedHeight = 0;
    let mapTap: { x: number; y: number; style: string } | null = null;
    let guideWasVisible = false,
        guidePositionStepId: string | null = null,
        guideMoveAnimation: Animation | null = null,
        guideX: number | null = null,
        guideY: number | null = null,
        guideLabelWidth = 0,
        guideLabelHeight = 0,
        guideLabelMeasureKey = "",
        nudgeTimer = 0;
    let homeGuideAnimation: Animation | null = null,
        homeGuideAnimationStep: string | null = null;
    let hostNudgeTimer = 0,
        hostPokeTimer = 0,
        goldLoanTimer = 0,
        goldLoanText = "",
        goldLoanUntil = 0,
        hostNudgeStepId: string | null = null,
        hostNudgeFired = false,
        lastHostStepId: string | null = null,
        // The pose last shown, kept across story gaps and dialogs, and the line it was picked for.
        shownPose = { cue: "", line: "", sprite: "" },
        poseTurn = 0,
        lastCalloutText = "",
        lastHostSprite: string | null = null,
        hostPosePendingName = "",
        hostPoseRequestId = 0,
        hostPokeIndex = 0,
        hostSwapAnimation: Animation | null = null,
        hostLeaveAnimation: Animation | null = null,
        hostExitTimer = 0,
        hostPokeAnimation: Animation | null = null;
    type BubbleAnimMode = "words" | "phrase";
    type BubbleState = {
        text: string;
        hint: string;
        visible: boolean;
        closing: boolean;
        swapToken: number;
        anim: Animation | null;
        hintAnim: Animation | null;
        swapOut: Animation | null;
        swapApply: (() => void) | null;
    };
    const hostBubbleState: BubbleState = {
        text: "",
        hint: "",
        visible: false,
        closing: false,
        swapToken: 0,
        anim: null,
        hintAnim: null,
        swapOut: null,
        swapApply: null,
    };
    const handBubbleState: BubbleState = {
        text: "",
        hint: "",
        visible: false,
        closing: false,
        swapToken: 0,
        anim: null,
        hintAnim: null,
        swapOut: null,
        swapApply: null,
    };
    const KINETIC_MAX_STAGGER = 7;
    const KINETIC_ACCENT_RE = /[!\u00a1\u061f%\d]/;
    const KINETIC_CJK_RE = /[\u3040-\u30ff\u3400-\u9fff\uac00-\ud7af]/;
    const wordSegmenter =
        typeof Intl !== "undefined" && typeof Intl.Segmenter === "function"
            ? new Intl.Segmenter(undefined, { granularity: "word" })
            : null;
    function resetBubbleState(state: BubbleState) {
        state.swapToken += 1;
        if (state.anim) {
            state.anim.cancel();
            state.anim = null;
        }
        if (state.hintAnim) {
            state.hintAnim.cancel();
            state.hintAnim = null;
        }
        state.text = "";
        state.hint = "";
        state.visible = false;
        state.closing = false;
    }
    function renderKineticText(el: HTMLElement, text: string, mode: BubbleAnimMode, animated: boolean) {
        if (!animated || !text) {
            setText(el, text);
            return;
        }
        const fragment = doc.createDocumentFragment();
        if (mode === "phrase") {
            const span = doc.createElement("span");
            span.className = "sow-kinetic-phrase";
            span.textContent = text;
            fragment.appendChild(span);
            el.replaceChildren(fragment);
            return;
        }
        let tokens = text.split(/(\s+)/);
        const nonSpaceCount = tokens.filter((part) => part && !/^\s+$/.test(part)).length;
        if (nonSpaceCount <= 1 && KINETIC_CJK_RE.test(text) && wordSegmenter) {
            tokens = Array.from(wordSegmenter.segment(text), (item) => item.segment);
        }
        let wordIndex = 0;
        for (const part of tokens) {
            if (!part) continue;
            if (/^\s+$/.test(part)) {
                fragment.appendChild(doc.createTextNode(part));
                continue;
            }
            const span = doc.createElement("span");
            span.className = KINETIC_ACCENT_RE.test(part)
                ? "sow-kinetic-word is-accent"
                : "sow-kinetic-word";
            span.style.setProperty("--k-i", String(Math.min(wordIndex, KINETIC_MAX_STAGGER)));
            span.textContent = part;
            fragment.appendChild(span);
            wordIndex += 1;
        }
        el.replaceChildren(fragment);
    }
    function updateBubble(params: {
        bubble: HTMLElement;
        textEl: HTMLElement;
        hintEl?: HTMLElement;
        state: BubbleState;
        text: string;
        hint?: string;
        visible: boolean;
        mode: BubbleAnimMode;
        reducedMotion: boolean;
        delay?: number;
        hintVisible?: boolean;
        onTextSwapped?: () => void;
        onExitDone?: () => void;
    }) {
        const { bubble, textEl, hintEl, state, text, mode, reducedMotion } = params;
        const hint = params.hint || "";
        const hintVisible = Boolean(params.hintVisible && hint);
        const kineticAnimated = !reducedMotion;
        const canAnimate = kineticAnimated && typeof bubble.animate === "function";
        const animateHint = (baseDelay: number) => {
            if (!hintEl) return;
            hintEl.hidden = !hintVisible;
            if (hintVisible) {
                setText(hintEl, hint);
                if (state.hintAnim) {
                    state.hintAnim.cancel();
                    state.hintAnim = null;
                }
                if (kineticAnimated && typeof hintEl.animate === "function") {
                    const hintAnim = hintEl.animate(
                        [
                            { opacity: 0, translate: "0 6px" },
                            { opacity: 1, translate: "0 0" },
                        ],
                        {
                            duration: 180,
                            delay: baseDelay + 55,
                            easing: "cubic-bezier(0.22, 1, 0.36, 1)",
                            fill: "backwards",
                        },
                    );
                    state.hintAnim = hintAnim;
                    hintAnim.onfinish = () => {
                        if (state.hintAnim === hintAnim) state.hintAnim = null;
                    };
                }
            } else if (state.hintAnim) {
                state.hintAnim.cancel();
                state.hintAnim = null;
            }
        };
        if (!params.visible || !text) {
            if (!state.visible && !state.closing) {
                bubble.hidden = true;
                if (hintEl) hintEl.hidden = true;
                return;
            }
            if (state.closing) return;
            if (!canAnimate) {
                bubble.hidden = true;
                if (hintEl) hintEl.hidden = true;
                resetBubbleState(state);
                params.onExitDone?.();
                return;
            }
            const exitToken = ++state.swapToken;
            state.visible = false;
            state.closing = true;
            if (state.anim) {
                state.anim.cancel();
                state.anim = null;
            }
            if (state.hintAnim) {
                state.hintAnim.cancel();
                state.hintAnim = null;
            }
            const exitAnim = bubble.animate(
                [
                    { opacity: 0.94, scale: "1.04 0.96", translate: "0 -2px", offset: 0.25 },
                    { opacity: 0, scale: "0.80 0.90", translate: "0 10px" },
                ],
                {
                    duration: 135,
                    easing: "cubic-bezier(0.4, 0, 1, 1)",
                    fill: "forwards",
                },
            );
            state.anim = exitAnim;
            exitAnim.onfinish = () => {
                if (state.swapToken !== exitToken || state.anim !== exitAnim || !state.closing) return;
                state.anim = null;
                state.closing = false;
                state.text = "";
                state.hint = "";
                exitAnim.cancel();
                bubble.hidden = true;
                if (hintEl) hintEl.hidden = true;
                params.onExitDone?.();
            };
            return;
        }
        const appeared = !state.visible;
        const textChanged = state.text !== text;
        const hintChanged = state.hint !== hint || Boolean(hintEl && hintEl.hidden === hintVisible);
        const enterDelay = appeared ? params.delay || 0 : 0;
        bubble.hidden = false;
        if (appeared) {
            state.closing = false;
            const token = ++state.swapToken;
            if (state.anim) {
                state.anim.cancel();
                state.anim = null;
            }
            bubble.style.setProperty("--k-delay", enterDelay + "ms");
            renderKineticText(textEl, text, mode, kineticAnimated);
            if (canAnimate) {
                const enterAnim = bubble.animate(
                    [
                        { opacity: 0, scale: "0.78 1.14", translate: "0 12px" },
                        { opacity: 1, scale: "1.07 0.95", translate: "0 -4px", offset: 0.56 },
                        { opacity: 1, scale: "0.98 1.02", translate: "0 1px", offset: 0.80 },
                        { opacity: 1, scale: "1 1", translate: "0 0" },
                    ],
                    {
                        duration: 260,
                        delay: enterDelay,
                        easing: "cubic-bezier(0.22, 1, 0.36, 1)",
                        fill: enterDelay ? "backwards" : "none",
                    },
                );
                state.anim = enterAnim;
                enterAnim.onfinish = () => {
                    if (state.swapToken === token && state.anim === enterAnim) state.anim = null;
                };
            }
            animateHint(enterDelay);
        } else if (textChanged) {
            const apply = () => {
                bubble.style.setProperty("--k-delay", "0ms");
                renderKineticText(textEl, text, mode, kineticAnimated);
                animateHint(0);
                params.onTextSwapped?.();
            };
            if (canAnimate && state.swapOut && state.anim === state.swapOut) {
                // A swap is already leaving: let it finish and land on the newest text. Restarting it
                // would snap the bubble back to full opacity and the pop would never be seen.
                state.swapApply = apply;
            } else {
                const token = ++state.swapToken;
                if (state.anim) {
                    state.anim.cancel();
                    state.anim = null;
                }
                if (state.hintAnim) {
                    state.hintAnim.cancel();
                    state.hintAnim = null;
                }
                if (!canAnimate) {
                    apply();
                } else {
                    const outAnim = bubble.animate(
                        [{ opacity: 0.12, scale: "0.86 1.08", translate: "0 -6px" }],
                        {
                            duration: 90,
                            easing: "cubic-bezier(0.4, 0, 1, 1)",
                            fill: "forwards",
                        },
                    );
                    state.anim = outAnim;
                    state.swapOut = outAnim;
                    state.swapApply = apply;
                    outAnim.onfinish = () => {
                        if (state.swapToken !== token || state.anim !== outAnim || !state.visible || destroyed) return;
                        outAnim.cancel();
                        state.swapOut = null;
                        state.swapApply?.();
                        state.swapApply = null;
                        const inAnim = bubble.animate(
                            [
                                { opacity: 0, scale: "0.82 1.12", translate: "0 10px" },
                                { opacity: 1, scale: "1.07 0.95", translate: "0 -3px", offset: 0.54 },
                                { opacity: 1, scale: "0.985 1.015", translate: "0 1px", offset: 0.80 },
                                { opacity: 1, scale: "1 1", translate: "0 0" },
                            ],
                            {
                                duration: 240,
                                easing: "cubic-bezier(0.22, 1, 0.36, 1)",
                            },
                        );
                        state.anim = inAnim;
                        inAnim.onfinish = () => {
                            if (state.swapToken === token && state.anim === inAnim) state.anim = null;
                        };
                    };
                }
            }
        } else if (hintChanged && !state.anim) {
            animateHint(0);
        }
        state.text = text;
        state.hint = hintVisible ? hint : "";
        state.visible = true;
    }
    root.classList.add("sow-story");
    root.innerHTML =
        '<div class="sow-story__shade sow-layer" hidden></div>' +
        '<article class="sow-story__dialog" tabindex="-1" hidden>' +
        '<div class="sow-story__main"><div class="sow-story__portrait" hidden><img alt="" draggable="false"><span class="sow-story__portrait-line" aria-hidden="true"></span></div>' +
        '<div class="sow-story__conversation"><header class="sow-story__heading"><span class="sow-story__lines" aria-hidden="true"></span><button class="sow-story__close" type="button" data-story-dismiss>' + renderHudIcon("close", "sow-close-icon") + '</button></header>' +
        '<div class="sow-story__scroll"><h2 class="sow-story__title" id="' +
        uid +
        '-title"></h2><p class="sow-story__body" id="' +
        uid +
        '-body" aria-live="polite" aria-atomic="true"></p>' +
        '<button class="sow-story__continue" type="button" data-story-continue><span class="sow-story__continue-copy"><small hidden></small><span></span></span><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m8 5 7 7-7 7"/></svg></button></div></div></div>' +
        '<div class="sow-story__actions"><div class="sow-story__choices"></div><footer class="sow-story__footer"></footer></div>' +
        "</article>" +
        '<aside class="sow-story__objective" hidden>' +
        '<div class="sow-story__objective-copy"><h3></h3><p id="' +
        uid +
        '-hint"></p><div class="sow-story__meter"><progress></progress><output aria-hidden="true"></output></div></div>' +
        '<button class="sow-story__locate" type="button" data-story-focus>⌖</button></aside>' +
        '<div class="sow-story__stage" hidden>' +
        '<div class="sow-story__confetti" aria-hidden="true"></div>' +
        '<div class="sow-story__host" data-host-side="left" data-host-idle="none">' +
        '<div class="sow-story__host-poke" role="status" aria-live="polite" hidden></div>' +
        '<div class="sow-story__host-figure"><span class="sow-story__host-shadow" aria-hidden="true"></span><img class="sow-story__host-sprite" alt="" draggable="false"></div>' +
        '<div class="sow-story__host-callout" role="status" aria-live="polite" hidden><p class="sow-story__host-callout-text"></p></div>' +
        "</div></div>" +
        '<aside class="sow-story__mastery" role="status" aria-live="polite" aria-atomic="true" hidden>' +
        '<span class="sow-story__mastery-beam" aria-hidden="true"></span>' +
        '<span class="sow-story__mastery-sparks" aria-hidden="true"></span>' +
        '<span class="sow-story__mastery-emblem" aria-hidden="true">' +
        '<span class="sow-story__mastery-ring"></span>' +
        '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="m5 12.5 4.5 4.5L19 7.5"/></svg>' +
        '</span>' +
        '<span class="sow-story__mastery-copy">' +
        '<span class="sow-story__mastery-kicker"></span>' +
        '<strong class="sow-story__mastery-title"></strong>' +
        '</span>' +
        '<span class="sow-story__mastery-count"></span>' +
        '</aside>' +
        '<button class="sow-story__guide-skip" type="button" data-story-guide-skip hidden></button>' +
        '<div class="sow-story__gesture" data-tutorial-hand hidden><span class="sow-story__hand" aria-hidden="true"><img alt="" draggable="false" data-pose="point"><img alt="" draggable="false" data-pose="press"><img alt="" draggable="false" data-pose="pinch-closed"><img alt="" draggable="false" data-pose="pinch-mid"><img alt="" draggable="false" data-pose="pinch-open"></span><span class="sow-story__zoom" aria-hidden="true"><span class="sow-story__zoom-wheel"></span></span><span class="sow-story__pan-keys" aria-hidden="true"><kbd>↑</kbd><span><kbd>←</kbd><kbd>↓</kbd><kbd>→</kbd></span></span><span class="sow-story__gesture-label" role="status" aria-live="polite" aria-atomic="true" hidden><span class="sow-story__gesture-copy"></span><span class="sow-story__gesture-hint" hidden></span><span class="sow-story__gesture-metric" hidden><span class="sow-story__distance-tile" aria-hidden="true"></span><b class="sow-story__zoom-current"></b><i aria-hidden="true">→</i><span class="sow-story__distance-target" aria-hidden="true">⌖</span><b class="sow-story__zoom-target"></b></span></span></div>';
    const find = <T extends Element = HTMLElement>(selector: string): T => root.querySelector<T>(selector)!;
    const dialog = find(".sow-story__dialog"),
        shade = find(".sow-story__shade");
    const guideSkip = find("[data-story-guide-skip]");
    const portrait = find(".sow-story__portrait"),
        portraitLine = portrait.querySelector<HTMLElement>(".sow-story__portrait-line")!;
    let image = portrait.querySelector<HTMLImageElement>("img")!;
    const title = find(".sow-story__title"),
        body = find(".sow-story__body");
    const heading = find(".sow-story__heading"),
        conversation = find(".sow-story__conversation"),
        scrollContent = find(".sow-story__scroll"),
        actions = find(".sow-story__actions"),
        choices = find(".sow-story__choices"),
        footer = find(".sow-story__footer");
    const continueButton = find("[data-story-continue]"),
        continueLabel = find(".sow-story__continue-copy > span"),
        nextLabel = find(".sow-story__continue-copy > small"),
        lines = find(".sow-story__lines");
    const objective = find(".sow-story__objective"),
        objectiveTitle = objective.querySelector<HTMLHeadingElement>("h3")!,
        hint = objective.querySelector<HTMLParagraphElement>("p")!;
    const meterWrap = objective.querySelector<HTMLElement>(".sow-story__meter")!,
        objectiveBody = meterWrap.parentElement!,
        meter = objective.querySelector<HTMLProgressElement>("progress")!,
        amount = objective.querySelector<HTMLOutputElement>("output")!;
    const mastery = find(".sow-story__mastery"),
        masteryBeam = find(".sow-story__mastery-beam"),
        masteryRing = find(".sow-story__mastery-ring"),
        masterySparks = find(".sow-story__mastery-sparks"),
        masteryKicker = find(".sow-story__mastery-kicker"),
        masteryTitle = find(".sow-story__mastery-title"),
        masteryCount = find(".sow-story__mastery-count");
    const gesture = find(".sow-story__gesture"),
        gestureLabel = find(".sow-story__gesture-label"),
        gestureCopy = find(".sow-story__gesture-copy"),
        gestureHint = find(".sow-story__gesture-hint");
    const gestureMetric = find(".sow-story__gesture-metric"),
        guideCurrent = find(".sow-story__zoom-current"),
        guideArrow = gestureMetric.querySelector<HTMLElement>("i")!,
        guideTarget = find(".sow-story__zoom-target");
    function guideTransform(x: number, y: number) {
        return "translate3d(" + x + "px, " + y + "px, 0)";
    }
    function moveGuideTo(x: number, y: number, stepId: string, animate: boolean) {
        const changedStep = guideWasVisible && guidePositionStepId !== null && guidePositionStepId !== stepId;
        const changedPosition = x !== guideX || y !== guideY;
        if (!changedStep && !changedPosition) return;
        if (guideMoveAnimation) {
            guideMoveAnimation.cancel();
            guideMoveAnimation = null;
        }
        const fromX = guideX,
            fromY = guideY;
        gesture.style.transform = guideTransform(x, y);
        if (
            changedStep &&
            animate &&
            fromX !== null &&
            fromY !== null &&
            typeof gesture.animate === "function"
        ) {
            const animation = gesture.animate(
                [{ transform: guideTransform(fromX, fromY) }, { transform: guideTransform(x, y) }],
                { duration: 250, easing: "cubic-bezier(.2,.8,.2,1)" },
            );
            guideMoveAnimation = animation;
            animation.onfinish = () => {
                if (guideMoveAnimation !== animation) return;
                guideMoveAnimation = null;
                animation.cancel();
            };
        }
        guideX = x;
        guideY = y;
        guidePositionStepId = stepId;
    }
    function clearHomeGuideAnimation() {
        if (homeGuideAnimation) homeGuideAnimation.cancel();
        homeGuideAnimation = null;
        if (homeGuideAnimationStep !== null) gesture.style.opacity = "";
        homeGuideAnimationStep = null;
    }
    // Plain talking poses for a line that names none. The strong ones (shocked, oops, shrug,
    // celebrate) appear only when a step or a line asks for them.
    const LINE_POSES = ["scheming", "presenting", "pose", "pointing", "thinking"].map((pose) => "six_sky_" + pose);
    const POSE_IDLE: Record<string, string> = { six_sky_pointing: "point_bob", six_sky_celebrate: "cheer" };
    // Every new line gets a pose different from the one on screen: the pose asked for on a new cue,
    // then the talking poses in turn. A line that only changes its numbers is still the same line.
    function poseForLine(cue: string, asked: string, text: string): string {
        const line = text.replace(/\p{N}[\p{N}.,\s]*[kmb]?/giu, "");
        const newCue = shownPose.cue !== cue;
        if (!newCue && (!line || shownPose.line === line)) return shownPose.sprite;
        let sprite = asked;
        // The first words of a cue belong to the pose it already has.
        if (!newCue && !shownPose.line) sprite = shownPose.sprite;
        else if (!newCue || asked === shownPose.sprite)
            do sprite = LINE_POSES[poseTurn++ % LINE_POSES.length];
            while (sprite === shownPose.sprite);
        shownPose = { cue, line, sprite };
        return sprite;
    }
    // She leaves before a new pose or before the story hides, the same way her bubble does.
    function leaveHost(done: () => void) {
        hostLeaveAnimation?.cancel();
        const leaving = hostFigure.animate(
            [{ opacity: 0, transform: "translate3d(0, 12px, 0) scale(0.95, 0.92)" }],
            { duration: 110, easing: "cubic-bezier(0.4, 0, 1, 1)", fill: "forwards" },
        );
        hostLeaveAnimation = leaving;
        leaving.onfinish = () => {
            if (hostLeaveAnimation !== leaving) return;
            hostLeaveAnimation = null;
            done();
            leaving.cancel();
        };
    }
    function clearHostState() {
        if (hostExitTimer) {
            clearTimeout(hostExitTimer);
            hostExitTimer = 0;
        }
        hostLeaveAnimation?.cancel();
        hostLeaveAnimation = null;
        if (hostNudgeTimer) {
            clearTimeout(hostNudgeTimer);
            hostNudgeTimer = 0;
        }
        if (hostPokeTimer) {
            clearTimeout(hostPokeTimer);
            hostPokeTimer = 0;
        }
        if (goldLoanTimer) {
            clearTimeout(goldLoanTimer);
            goldLoanTimer = 0;
        }
        goldLoanText = "";
        goldLoanUntil = 0;
        if (hostSwapAnimation) {
            hostSwapAnimation.cancel();
            hostSwapAnimation = null;
        }
        if (hostPokeAnimation) {
            hostPokeAnimation.cancel();
            hostPokeAnimation = null;
        }
        resetBubbleState(hostBubbleState);
        if (hostFrontTimer) {
            clearTimeout(hostFrontTimer);
            hostFrontTimer = 0;
        }
        hostFrontActive = false;
        if (hostBackdrop) {
            hostBackdrop.hidden = true;
            delete hostBackdrop.dataset.hostEra;
            delete hostBackdrop.dataset.hostModal;
            delete hostBackdrop.dataset.hostFront;
            const homeParent = root.parentElement || doc.body;
            if (hostBackdrop.parentElement !== homeParent) homeParent.insertBefore(hostBackdrop, root);
            if (hostFigure.parentElement === hostBackdrop) hostBox.insertBefore(hostFigure, hostCallout);
        }
        cancelScheduledPortraitPanelSync();
        clearPortraitPanelClearance();
        lastBaseHostFront = false;
        lastHostModal = false;
        delete hostBox.dataset.hostBehindHud;
        delete hostBox.dataset.hostUnder;
        delete hostBox.dataset.hostEra;
        hostNudgeStepId = null;
        hostNudgeFired = false;
        lastHostStepId = null;
        lastHostSprite = null;
        hostPosePendingName = "";
        hostPoseRequestId++;
        hostPoke.hidden = true;
        hostCallout.hidden = true;
        hostConfetti.replaceChildren();
        stage.hidden = true;
        root.classList.remove("has-host");
    }
    let hostBackdrop: HTMLElement | null = null;
    let hostFrontActive = false;
    let hostFrontTimer = 0;
    let portraitPanelOpen = false;
    let lastBaseHostFront = false;
    let lastHostModal = false;
    let portraitPanelSyncFrame = 0;
    let portraitPanelSyncTimer = 0;
    let portraitPanelMutationObserver: MutationObserver | null = null;
    let portraitPanelResizeObserver: ResizeObserver | null = null;
    let portraitObservedHud: HTMLElement | null = null;
    const portraitObservedPanels = new Set<HTMLElement>();
    const PORTRAIT_BOTTOM_PANEL_SELECTOR = [
        ".sow-hud__sheet",
        ".sow-hud__map-menu",
        ".sow-era",
        ".sow-policies",
        ".sow-hud__dialog",
        "#sow-hud [role='dialog']",
        "#sow-hud-placement-overlay:not(.hidden) .sow-hud__placement-panel",
    ].join(", ");
    const PORTRAIT_FLOATING_PANEL_SELECTOR =
        ".sow-hud__map-menu:not(.is-building-card), .sow-hud__placement-panel";
    function mirrorHostPanelState(source: HTMLElement, target: HTMLElement) {
        if (source.dataset.hostPanelOpen === "true") target.dataset.hostPanelOpen = "true";
        else delete target.dataset.hostPanelOpen;
        if (source.dataset.hostPanelTight === "true") target.dataset.hostPanelTight = "true";
        else delete target.dataset.hostPanelTight;
        for (const prop of ["--host-panel-height", "--host-panel-bottom", "--host-panel-bubble-bottom"]) {
            const val = source.style.getPropertyValue(prop);
            if (val) target.style.setProperty(prop, val);
            else target.style.removeProperty(prop);
        }
    }
    function cancelScheduledPortraitPanelSync() {
        if (portraitPanelSyncFrame) {
            view?.cancelAnimationFrame?.(portraitPanelSyncFrame);
            portraitPanelSyncFrame = 0;
        }
        if (portraitPanelSyncTimer) {
            clearTimeout(portraitPanelSyncTimer);
            portraitPanelSyncTimer = 0;
        }
    }
    function clearPortraitPanelClearance() {
        portraitPanelOpen = false;
        for (const el of [hostBox, hostBackdrop]) {
            if (!el) continue;
            delete el.dataset.hostPanelOpen;
            delete el.dataset.hostPanelTight;
            el.style.removeProperty("--host-panel-height");
            el.style.removeProperty("--host-panel-bottom");
            el.style.removeProperty("--host-panel-bubble-bottom");
        }
        if (portraitPanelResizeObserver && portraitObservedPanels.size > 0) {
            for (const panel of portraitObservedPanels) {
                portraitPanelResizeObserver.unobserve(panel);
            }
            portraitObservedPanels.clear();
        }
    }
    function applyPortraitPanelMetrics(heightPx: number, bottomPx: number, bubbleBottomPx: number, tight: boolean) {
        for (const el of [hostBox, hostBackdrop]) {
            if (!el) continue;
            el.dataset.hostPanelOpen = "true";
            if (tight) el.dataset.hostPanelTight = "true";
            else delete el.dataset.hostPanelTight;
            el.style.setProperty("--host-panel-height", heightPx + "px");
            el.style.setProperty("--host-panel-bottom", bottomPx + "px");
            el.style.setProperty("--host-panel-bubble-bottom", bubbleBottomPx + "px");
        }
    }
    function setHostFront(front: boolean, immediate = false) {
        if (!hostBackdrop || hostBackdrop.hidden) return;
        if (front) {
            if (hostFrontTimer) {
                clearTimeout(hostFrontTimer);
                hostFrontTimer = 0;
            }
            if (hostFrontActive && hostBackdrop.parentElement === stage) return;
            hostFrontActive = true;
            hostBackdrop.dataset.hostFront = "true";
            // First child of stage (z-index: 3): above spotlight darkbg (2), below bubble (2, later) & hand (10).
            if (hostBackdrop.parentElement !== stage) stage.insertBefore(hostBackdrop, stage.firstChild);
        } else {
            const drop = () => {
                hostFrontTimer = 0;
                hostFrontActive = false;
                if (!hostBackdrop) return;
                delete hostBackdrop.dataset.hostFront;
                const homeParent = root.parentElement || doc.body;
                if (hostBackdrop.parentElement !== homeParent) homeParent.insertBefore(hostBackdrop, root);
            };
            if (immediate) {
                if (hostFrontTimer) {
                    clearTimeout(hostFrontTimer);
                    hostFrontTimer = 0;
                }
                if (!hostFrontActive && hostBackdrop.parentElement !== stage) return;
                drop();
                return;
            }
            if (!hostFrontActive || hostFrontTimer) return;
            // Wait for the guide dim's 220ms fade-out before dropping Six Sky back behind the HUD.
            if (reducedMotionActive() || doc.hidden || !view) drop();
            else hostFrontTimer = view.setTimeout(drop, 240);
        }
    }
    function syncPortraitPanelClearance(): boolean {
        const active =
            !destroyed &&
            !root.hidden &&
            root.classList.contains("has-host") &&
            !lastHostModal &&
            view?.matchMedia?.("(orientation: portrait)").matches === true;
        if (!active) {
            const hadOpen = portraitPanelOpen || hostBox.dataset.hostPanelOpen === "true";
            if (hadOpen || portraitObservedPanels.size > 0) {
                clearPortraitPanelClearance();
                if (hadOpen) setHostFront(lastBaseHostFront);
            }
            return false;
        }
        const viewH = view?.innerHeight || root.clientHeight || doc.documentElement.clientHeight || 0;
        if (viewH <= 0) {
            if (portraitPanelOpen || portraitObservedPanels.size > 0) clearPortraitPanelClearance();
            return false;
        }
        const candidates = doc.querySelectorAll<HTMLElement>(PORTRAIT_BOTTOM_PANEL_SELECTOR);
        const visiblePanels: HTMLElement[] = [];
        let minTop = Infinity;
        for (const panel of candidates) {
            if (panel.hidden) continue;
            if (panel.closest(".hidden, [hidden], .is-closing")) continue;
            if (panel.closest("#sow-hud-surrender-modal, #sow-hud-endgame-modal")) continue;
            const rect = panel.getBoundingClientRect();
            if (rect.width <= 0 || rect.height <= 0 || rect.top >= viewH) continue;
            const isFloating = panel.matches(PORTRAIT_FLOATING_PANEL_SELECTOR);
            if (isFloating) {
                if (rect.bottom < viewH * 0.55 || rect.top <= 96) continue;
                let top = Math.max(0, rect.top);
                // The build card sits under its building: clear the building and its arrows too.
                if (panel.matches(".sow-hud__placement-panel")) {
                    const up = doc.querySelector<HTMLElement>("#sow-hud-placement-overlay [data-placement-nudge='up']");
                    const upRect = up?.getBoundingClientRect();
                    if (upRect && upRect.height > 0) top = Math.min(top, upRect.top);
                    // No room above it: she stays at her default spot.
                    if (top <= 96) continue;
                }
                if (panel.matches(".sow-hud__map-menu:not(.is-building-card)")) {
                    const readout = panel.querySelector<HTMLElement>(".sow-hud__ring-readout");
                    if (readout && !readout.hidden) {
                        const readoutRect = readout.getBoundingClientRect();
                        if (readoutRect.height > 0 && readoutRect.top > 0) {
                            top = Math.min(top, readoutRect.top);
                        }
                    }
                }
                visiblePanels.push(panel);
                minTop = Math.min(minTop, top);
            } else {
                if (rect.bottom < viewH * 0.45) continue;
                // Compensate bottom slide-up entrance animations (e.g. translate3d(0, 26px, 0)).
                const overshoot = Math.max(0, rect.bottom - viewH);
                const top = Math.max(0, rect.top - overshoot);
                visiblePanels.push(panel);
                minTop = Math.min(minTop, top);
            }
        }
        if (portraitPanelResizeObserver) {
            const visibleSet = new Set(visiblePanels);
            for (const panel of portraitObservedPanels) {
                if (!visibleSet.has(panel)) {
                    portraitPanelResizeObserver.unobserve(panel);
                    portraitObservedPanels.delete(panel);
                }
            }
            for (const panel of visiblePanels) {
                if (!portraitObservedPanels.has(panel)) {
                    portraitPanelResizeObserver.observe(panel);
                    portraitObservedPanels.add(panel);
                }
            }
        }
        if (!Number.isFinite(minTop)) {
            if (portraitPanelOpen || hostBox.dataset.hostPanelOpen === "true") {
                clearPortraitPanelClearance();
                setHostFront(lastBaseHostFront);
            }
            return false;
        }
        const panelHeight = Math.max(0, viewH - minTop);
        const insetTop =
            parseFloat(view?.getComputedStyle?.(root).getPropertyValue("--story-inset-top") || "") || 0;
        const safeTop = Math.max(12, insetTop + 4);
        const available = Math.max(0, minTop - safeTop);
        const rawBubbleH = hostCallout.hidden ? 0 : hostCallout.offsetHeight;
        const bubbleH = rawBubbleH > 0 ? Math.min(140, Math.max(48, rawBubbleH)) : 76;
        const gap = available >= 220 ? Math.min(36, Math.max(12, available - bubbleH - 120)) : 10;
        const desiredBubbleBottom = panelHeight + gap;
        const topCeiling = viewH - safeTop - bubbleH - 6;
        const rawBubbleBottom =
            topCeiling >= panelHeight + 6
                ? Math.min(desiredBubbleBottom, topCeiling)
                : Math.min(panelHeight + 8, Math.max(panelHeight + 4, viewH - safeTop - 48));
        const bubbleBottom = Math.round(Math.max(0, rawBubbleBottom));
        const headRoom = Math.max(36, viewH - safeTop - bubbleBottom);
        const spriteH = Math.round(Math.max(112, Math.min(220, available * 0.85, headRoom / 0.34)));
        const spriteBottom = Math.round(bubbleBottom - spriteH * 0.66);
        const tight = available < 155;
        const wasOpen = portraitPanelOpen;
        portraitPanelOpen = true;
        applyPortraitPanelMetrics(spriteH, spriteBottom, bubbleBottom, tight);
        if (!wasOpen || hostFrontActive) setHostFront(false, true);
        return true;
    }
    function schedulePortraitPanelSync() {
        if (destroyed || portraitPanelSyncFrame || portraitPanelSyncTimer) return;
        if (view && typeof view.requestAnimationFrame === "function") {
            portraitPanelSyncFrame = view.requestAnimationFrame(() => {
                portraitPanelSyncFrame = 0;
                syncPortraitPanelClearance();
            });
        } else {
            portraitPanelSyncTimer = setTimeout(() => {
                portraitPanelSyncTimer = 0;
                syncPortraitPanelClearance();
            }, 16);
        }
    }
    function handlePortraitPanelLayoutEvent(event: Event) {
        if (destroyed || root.hidden || lastHostModal) return;
        if (event.target instanceof Element && event.target.matches(PORTRAIT_BOTTOM_PANEL_SELECTOR)) {
            schedulePortraitPanelSync();
        }
    }
    function handleViewportResize() {
        if (destroyed || root.hidden || !root.classList.contains("has-host")) return;
        schedulePortraitPanelSync();
    }
    function isPortraitPanelNode(node: Node): boolean {
        if (!(node instanceof Element)) return false;
        return (
            node.matches(PORTRAIT_BOTTOM_PANEL_SELECTOR) ||
            Boolean(node.closest(PORTRAIT_BOTTOM_PANEL_SELECTOR)) ||
            Boolean(node.querySelector(PORTRAIT_BOTTOM_PANEL_SELECTOR))
        );
    }
    function detachPortraitPanelObservers() {
        if (portraitPanelMutationObserver) {
            portraitPanelMutationObserver.disconnect();
            portraitPanelMutationObserver = null;
        }
        if (portraitPanelResizeObserver) {
            portraitPanelResizeObserver.disconnect();
            portraitPanelResizeObserver = null;
        }
        portraitObservedPanels.clear();
        if (portraitObservedHud) {
            portraitObservedHud.removeEventListener("animationend", handlePortraitPanelLayoutEvent);
            portraitObservedHud.removeEventListener("transitionend", handlePortraitPanelLayoutEvent);
            portraitObservedHud = null;
        }
    }
    function ensurePortraitPanelObservers() {
        const hud = doc.getElementById("sow-hud");
        if (!hud || hud === portraitObservedHud) return;
        detachPortraitPanelObservers();
        portraitObservedHud = hud;
        if (typeof MutationObserver !== "undefined") {
            portraitPanelMutationObserver = new MutationObserver((mutations) => {
                if (destroyed || root.hidden || lastHostModal) return;
                for (const mutation of mutations) {
                    const target = mutation.target;
                    if (target === hud || isPortraitPanelNode(target)) {
                        schedulePortraitPanelSync();
                        return;
                    }
                    if (mutation.type === "childList") {
                        for (const node of mutation.addedNodes) {
                            if (isPortraitPanelNode(node)) {
                                schedulePortraitPanelSync();
                                return;
                            }
                        }
                        for (const node of mutation.removedNodes) {
                            if (isPortraitPanelNode(node)) {
                                schedulePortraitPanelSync();
                                return;
                            }
                        }
                    }
                }
            });
            portraitPanelMutationObserver.observe(hud, {
                subtree: true,
                childList: true,
                attributes: true,
                attributeFilter: ["class", "hidden"],
            });
        }
        if (typeof ResizeObserver !== "undefined") {
            portraitPanelResizeObserver = new ResizeObserver(() => {
                if (destroyed || root.hidden || lastHostModal) return;
                schedulePortraitPanelSync();
            });
        }
        hud.addEventListener("animationend", handlePortraitPanelLayoutEvent, { passive: true });
        hud.addEventListener("transitionend", handlePortraitPanelLayoutEvent, { passive: true });
    }
    function syncHostLayer(behindHud: boolean) {
        if (behindHud) {
            if (!hostBackdrop) {
                hostBackdrop = doc.createElement("div");
                hostBackdrop.className = "sow-story-host-backdrop";
                hostBackdrop.setAttribute("aria-hidden", "true");
                hostBackdrop.hidden = true;
                (root.parentElement || doc.body).insertBefore(hostBackdrop, root);
            }
            hostBackdrop.dataset.hostSide = hostBox.dataset.hostSide || "left";
            hostBackdrop.dataset.hostFlip = hostBox.dataset.hostFlip || "false";
            hostBackdrop.dataset.hostIdle = hostBox.dataset.hostIdle || "none";
            hostBackdrop.dataset.hostModal = hostBox.dataset.hostModal || "false";
            hostBackdrop.dataset.hostEra = hostBox.dataset.hostEra || "false";
            mirrorHostPanelState(hostBox, hostBackdrop);
            if (hostFigure.parentElement !== hostBackdrop) hostBackdrop.appendChild(hostFigure);
            hostBackdrop.hidden = false;
        } else {
            if (hostFrontTimer) {
                clearTimeout(hostFrontTimer);
                hostFrontTimer = 0;
            }
            hostFrontActive = false;
            if (hostBackdrop) {
                delete hostBackdrop.dataset.hostFront;
                const homeParent = root.parentElement || doc.body;
                if (hostBackdrop.parentElement !== homeParent) homeParent.insertBefore(hostBackdrop, root);
                hostBackdrop.hidden = true;
            }
            if (hostFigure.parentElement !== hostBox) hostBox.insertBefore(hostFigure, hostCallout);
        }
    }
    let masteryTimer = 0,
        masteryAnimations: Animation[] = [],
        hostCelebrateTimer = 0,
        hostCelebrateActive = false,
        hostCelebrateRestoreSprite = "";
    const hostConfettiPool: HTMLElement[] = [];
    const masterySparkPool: HTMLElement[] = [];
    function clearCelebrationTimers() {
        if (masteryTimer) {
            clearTimeout(masteryTimer);
            masteryTimer = 0;
        }
        if (hostCelebrateTimer) {
            clearTimeout(hostCelebrateTimer);
            hostCelebrateTimer = 0;
        }
        hostCelebrateActive = false;
        hostCelebrateRestoreSprite = "";
        for (const anim of masteryAnimations) anim.cancel();
        masteryAnimations = [];
        mastery.hidden = true;
    }
    function ensureSparkPool(container: HTMLElement, pool: HTMLElement[], count: number) {
        if (pool.length >= count) return;
        const fragment = doc.createDocumentFragment();
        while (pool.length < count) {
            const node = doc.createElement("i");
            node.style.opacity = "0";
            pool.push(node);
            fragment.appendChild(node);
        }
        container.appendChild(fragment);
    }
    function firePooledBurst(
        container: HTMLElement,
        pool: HTMLElement[],
        count: number,
        spreadDeg: number,
        baseAngleDeg: number,
        minDist: number,
        stepDist: number,
        durationMs: number,
        liftY: number,
    ) {
        const colors = ["#f5c249", "#ffe39a", "#48c78e", "#7ce8ff", "#fff6d6"];
        ensureSparkPool(container, pool, count);
        for (let i = 0; i < pool.length; i++) {
            const spark = pool[i];
            if (i >= count) {
                spark.style.opacity = "0";
                continue;
            }
            const tPos = count > 1 ? i / (count - 1) : 0.5;
            const angle = (baseAngleDeg + tPos * spreadDeg + ((i % 3) - 1) * 9) * (Math.PI / 180);
            const dist = minDist + (i % 4) * stepDist;
            const dx = Math.round(Math.cos(angle) * dist);
            const dy = Math.round(Math.sin(angle) * dist + liftY);
            const rot = (i % 2 === 0 ? 1 : -1) * (120 + i * 26);
            spark.style.setProperty("--cc", colors[i % colors.length]);
            if (typeof spark.animate === "function") {
                const anim = spark.animate(
                    [
                        { opacity: 0, transform: "translate3d(0, 0, 0) rotate(0deg) scale(0.4)" },
                        { opacity: 1, transform: `translate3d(${Math.round(dx * 0.25)}px, ${Math.round(dy * 0.25)}px, 0) rotate(${Math.round(rot * 0.25)}deg) scale(1)`, offset: 0.16 },
                        { opacity: 1, transform: `translate3d(${Math.round(dx * 0.72)}px, ${Math.round(dy * 0.72)}px, 0) rotate(${Math.round(rot * 0.7)}deg) scale(0.95)`, offset: 0.65 },
                        { opacity: 0, transform: `translate3d(${dx}px, ${dy + 26}px, 0) rotate(${rot}deg) scale(0.55)` },
                    ],
                    {
                        duration: durationMs,
                        delay: i * 18,
                        easing: "cubic-bezier(.16, .84, .32, 1)",
                        fill: "forwards",
                    },
                );
                masteryAnimations.push(anim);
            }
        }
    }
    function spawnHostConfetti(count: number) {
        firePooledBurst(hostConfetti, hostConfettiPool, count, 140, -115, 110, 48, 1250, -40);
    }
    function celebrateSchool(celebration: CampaignSchoolCelebration) {
        if (destroyed || !model || root.hidden || model.step.type === "end") return;
        const reducedMotion = reducedMotionActive();
        const liteEffects = touchEffects?.matches === true;
        clearCelebrationTimers();
        const schoolKey = "tutorial.campaign_school_" + celebration.id;
        const schoolName = t(schoolKey);
        const kicker = t("tutorial.campaign_school_complete_kicker");
        setText(masteryKicker, kicker && kicker !== "tutorial.campaign_school_complete_kicker" ? kicker : "School Complete");
        setText(masteryTitle, schoolName && schoolName !== schoolKey ? schoolName : celebration.id);
        setText(masteryCount, `${celebration.index} / ${celebration.total}`);
        mastery.hidden = false;
        if (!reducedMotion && typeof mastery.animate === "function") {
            masteryAnimations.push(
                mastery.animate(
                    [
                        { opacity: 0, transform: "translate3d(0, -18px, 0) scale(0.92)" },
                        { opacity: 1, transform: "translate3d(0, 2px, 0) scale(1.025)", offset: 0.14 },
                        { opacity: 1, transform: "translate3d(0, 0, 0) scale(1)", offset: 0.22 },
                        { opacity: 1, transform: "translate3d(0, 0, 0) scale(1)", offset: 0.82 },
                        { opacity: 0, transform: "translate3d(0, -10px, 0) scale(0.96)" },
                    ],
                    { duration: 2400, easing: "cubic-bezier(.2, .85, .3, 1)", fill: "forwards" },
                ),
            );
            if (typeof masteryRing.animate === "function") {
                masteryAnimations.push(
                    masteryRing.animate(
                        [
                            { opacity: 0.9, transform: "scale(0.65)" },
                            { opacity: 0, transform: "scale(2.1)" },
                        ],
                        { duration: 760, easing: "cubic-bezier(.16, .84, .32, 1)", fill: "forwards" },
                    ),
                );
            }
            if (typeof masteryBeam.animate === "function") {
                masteryAnimations.push(
                    masteryBeam.animate(
                        [
                            { opacity: 0, transform: "translate3d(-110%, 0, 0) skewX(-22deg)" },
                            { opacity: 0.55, transform: "translate3d(0%, 0, 0) skewX(-22deg)", offset: 0.45 },
                            { opacity: 0, transform: "translate3d(130%, 0, 0) skewX(-22deg)" },
                        ],
                        { duration: 860, delay: 90, easing: "cubic-bezier(.2, .8, .2, 1)", fill: "forwards" },
                    ),
                );
            }
            firePooledBurst(
                masterySparks,
                masterySparkPool,
                liteEffects ? 6 : 10,
                320,
                -160,
                42,
                22,
                920,
                -6,
            );
        } else if (typeof mastery.animate === "function") {
            masteryAnimations.push(
                mastery.animate(
                    [
                        { opacity: 0 },
                        { opacity: 1, offset: 0.12 },
                        { opacity: 1, offset: 0.85 },
                        { opacity: 0 },
                    ],
                    { duration: 2100, fill: "forwards" },
                ),
            );
        }
        masteryTimer = setTimeout(() => {
            masteryTimer = 0;
            mastery.hidden = true;
            masteryAnimations = [];
        }, 2450);

        const hostVisible =
            !stage.hidden &&
            root.classList.contains("has-host") &&
            hostBox.dataset.hostModal === "false" &&
            view?.matchMedia?.("(orientation: portrait)").matches !== true;
        if (hostVisible && !reducedMotion) {
            spawnHostConfetti(liteEffects ? 8 : 18);
            if (typeof hostFigure.animate === "function") {
                masteryAnimations.push(
                    hostFigure.animate(
                        [
                            { transform: "translate3d(0, 0, 0) scale(1)" },
                            { transform: "translate3d(0, -14px, 0) scale(1.045)", offset: 0.25 },
                            { transform: "translate3d(0, 0, 0) scale(0.99)", offset: 0.5 },
                            { transform: "translate3d(0, -7px, 0) scale(1.02)", offset: 0.72 },
                            { transform: "translate3d(0, 0, 0) scale(1)" },
                        ],
                        { duration: 680, easing: "cubic-bezier(.2, .85, .3, 1)" },
                    ),
                );
            }
            const celebrateSrc = options.asset("campaign/sprites/six_sky_celebrate.webp");
            const restoreSprite = lastHostSprite;
            if (restoreSprite && restoreSprite !== "six_sky_celebrate") {
                hostCelebrateActive = true;
                hostCelebrateRestoreSprite = restoreSprite;
                hostPosePendingName = "";
                const reqId = ++hostPoseRequestId;
                portraitImage(celebrateSrc, "six_sky", "school_celebrate", model.definition.episode_id).then(
                    (sprite) => {
                        if (destroyed || reqId !== hostPoseRequestId || !hostCelebrateActive || !sprite || root.hidden)
                            return;
                        sprite.className = hostSprite.className;
                        sprite.dataset.pose = "six_sky_celebrate";
                        hostSprite.replaceWith(sprite);
                        hostSprite = sprite;
                        hostSprite.hidden = false;
                    },
                );
                hostCelebrateTimer = setTimeout(() => {
                    hostCelebrateTimer = 0;
                    if (!hostCelebrateActive || destroyed || root.hidden) return;
                    const targetSprite = lastHostSprite || hostCelebrateRestoreSprite;
                    hostCelebrateActive = false;
                    hostCelebrateRestoreSprite = "";
                    if (!targetSprite || targetSprite === "six_sky_celebrate" || !model) return;
                    hostPosePendingName = "";
                    const restoreReq = ++hostPoseRequestId;
                    portraitImage(
                        options.asset("campaign/sprites/" + targetSprite + ".webp"),
                        "six_sky",
                        model.step.id,
                        model.definition.episode_id,
                    ).then((sprite) => {
                        if (destroyed || restoreReq !== hostPoseRequestId || !sprite || root.hidden) return;
                        sprite.className = hostSprite.className;
                        sprite.dataset.pose = targetSprite;
                        hostSprite.replaceWith(sprite);
                        hostSprite = sprite;
                        hostSprite.hidden = false;
                    });
                }, 1600);
            }
        }
    }
    function triggerHostPoke(hostConfig: CampaignRecord) {
        if (!model || !hostConfig || hostConfig.interactive !== true) return;
        const reducedMotion = reducedMotionActive();
        if (!reducedMotion && typeof hostFigure.animate === "function") {
            if (hostPokeAnimation) hostPokeAnimation.cancel();
            hostPokeAnimation = hostFigure.animate(
                [
                    { transform: "translate3d(0, 0, 0) scale(1, 1) rotate(0deg)" },
                    { transform: "translate3d(0, 4px, 0) scale(1.045, 0.945) rotate(-1.4deg)", offset: 0.24 },
                    { transform: "translate3d(0, -9px, 0) scale(0.965, 1.045) rotate(1.2deg)", offset: 0.56 },
                    { transform: "translate3d(0, 1px, 0) scale(1.015, 0.985) rotate(-0.3deg)", offset: 0.8 },
                    { transform: "translate3d(0, 0, 0) scale(1, 1) rotate(0deg)" },
                ],
                { duration: 420, easing: "cubic-bezier(0.22, 1, 0.36, 1)" },
            );
            hostPokeAnimation.onfinish = () => {
                hostPokeAnimation = null;
            };
        }
        const pokeKeys = Array.isArray(hostConfig.poke_keys) ? hostConfig.poke_keys : [];
        if (pokeKeys.length) {
            const key = String(pokeKeys[hostPokeIndex % pokeKeys.length] || "");
            hostPokeIndex++;
            const lineText = t(key);
            if (lineText) {
                setText(hostPoke, lineText);
                hostPoke.hidden = false;
                if (hostPokeTimer) clearTimeout(hostPokeTimer);
                hostPokeTimer = setTimeout(() => {
                    hostPokeTimer = 0;
                    hostPoke.hidden = true;
                }, 3200);
            }
        }
        options.onHostCue?.("poke");
    }
    /** Returns `"right"` or `"left"` when an open HUD sheet occupies that edge instead of a full-width bottom sheet. */
    function openSidePanelSide(): "left" | "right" | null {
        const viewW = root.clientWidth || doc.documentElement.clientWidth || 0;
        if (viewW <= 0) return null;
        const panels = doc.querySelectorAll<HTMLElement>(
            ".sow-hud__sheet:not(.hidden):not(.is-closing), " +
                ".sow-policies:not(.hidden):not(.is-closing), " +
                ".sow-era:not(.hidden):not(.is-closing)",
        );
        for (const panel of panels) {
            if (panel.hidden) continue;
            const rect = panel.getBoundingClientRect();
            if (rect.width <= 0 || rect.height <= 0 || rect.width >= viewW * 0.72) continue;
            if (rect.left >= viewW * 0.32 && rect.right >= viewW * 0.6) return "right";
            if (rect.right <= viewW * 0.68 && rect.left <= viewW * 0.4) return "left";
        }
        return null;
    }
    function renderHost(
        step: CampaignStep,
        modal: boolean,
        context: CampaignRecord,
        reducedMotion: boolean,
    ): boolean {
        const hostConfig = step && step.host && typeof step.host === "object" ? step.host : null;
        if (!hostConfig || !hostConfig.sprite) {
            clearHostState();
            return false;
        }
        const stepChanged = lastHostStepId !== step.id;
        const loanActive = Boolean(goldLoanText && Date.now() < goldLoanUntil);
        const calloutKey =
            hostNudgeFired && !stepChanged && hostConfig.nudge_key
                ? hostConfig.nudge_key
                : step.hint_key || step.body_key || step.title_key;
        const calloutText = modal
            ? ""
            : loanActive
              ? goldLoanText
              : context.hostCalloutOverride || context.hintOverride || t(calloutKey, context.hintValues);
        const asked = String(context.hostSpriteOverride || hostConfig.sprite);
        const hostSpriteName = poseForLine(step.id + "|" + asked, asked, calloutText);
        // The idle follows the art actually shown.
        const hostIdleName =
            hostSpriteName === asked && (context.hostIdleOverride || asked === hostConfig.sprite)
                ? String(context.hostIdleOverride || hostConfig.idle || "breathe")
                : POSE_IDLE[hostSpriteName] || "breathe";
        const spriteSrc = options.asset("campaign/sprites/" + hostSpriteName + ".webp");
        const spriteChanged = lastHostSprite !== hostSpriteName;
        const firstAppearance = lastHostStepId === null;
        root.classList.add("has-host");
        stage.hidden = false;

        let side = hostConfig.side === "right" ? "right" : "left";
        const anchor = context && context.anchor;
        const panelSide = !modal ? openSidePanelSide() : null;
        if (panelSide) {
            side = panelSide === "right" ? "left" : "right";
        } else if (!modal && hostConfig.side === "auto") {
            const viewW = root.clientWidth;
            const anchorOnRight = viewW > 0 && Number.isFinite(anchor?.x) && anchor.x > viewW * 0.55;
            if (anchorOnRight) {
                side = "left";
            } else if (!firstAppearance && (!stepChanged || !spriteChanged) && hostBox.dataset.hostModal === "false") {
                // An attack and its follow-up use the same pose as the frontier moves.
                side = hostBox.dataset.hostSide === "right" ? "right" : "left";
            } else if (viewW > 0 && Number.isFinite(anchor?.x) && anchor.x < viewW * 0.45) {
                side = "right";
            }
        }
        hostBox.dataset.hostSide = side;
        hostBox.dataset.hostModal = modal ? "true" : "false";
        const liteEffects = touchEffects?.matches === true;
        hostBox.dataset.hostIdle = reducedMotion || liteEffects ? "none" : hostIdleName;
        hostBox.dataset.hostInteractive = modal && hostConfig.interactive === true ? "true" : "false";
        // Host sprites face right, so a host on the right is mirrored to point into the screen.
        hostBox.dataset.hostFlip = String(side === "right");
        // Keep Six Sky's sprite behind #sow-hud and overlays (z-index 40 < 90/210) on every step
        // except portrait modals (where her full-body sprite is hidden anyway), so HUD buttons
        // stay unobstructed while only her dialog/speech bubble renders on top (#sow-story).
        const isPortrait = view?.matchMedia?.("(orientation: portrait)").matches === true;
        const behindHud = !(modal && isPortrait);
        lastHostModal = modal;
        const eraOfferOpen =
            !modal &&
            (step.guide?.target === "era_offer_card" ||
                Boolean(doc.querySelector(".sow-era:not(.hidden):not(.is-closing)")));
        hostBox.dataset.hostBehindHud = String(behindHud);
        hostBox.dataset.hostEra = String(eraOfferOpen);
        syncHostLayer(behindHud);
        ensurePortraitPanelObservers();

        if (stepChanged) {
            lastHostStepId = step.id;
            hostPoke.hidden = true;
            if (hostPokeAnimation) {
                hostPokeAnimation.cancel();
                hostPokeAnimation = null;
            }
            if (hostPokeTimer) {
                clearTimeout(hostPokeTimer);
                hostPokeTimer = 0;
            }
            if (hostNudgeTimer) {
                clearTimeout(hostNudgeTimer);
                hostNudgeTimer = 0;
            }
            hostNudgeStepId = step.id;
            hostNudgeFired = false;
        }

        if (!modal) {
            const enterKind = firstAppearance
                ? hostConfig.enter || "slide_left"
                : hostConfig.enter || "swap_pop";
            const bubbleDelay =
                !hostBubbleState.visible &&
                (firstAppearance || enterKind === "slide_left" || enterKind === "slide_right" || enterKind === "pop_up")
                    ? 120
                    : 0;
            // The hand and camera may delay a line's entrance, never take down one already on screen:
            // hiding it there replays her pop on every camera correction.
            const onScreen = hostBubbleState.visible && (!stepChanged || hostBubbleState.text === calloutText);
            updateBubble({
                bubble: hostCallout,
                textEl: hostCalloutText,
                state: hostBubbleState,
                text: calloutText,
                visible:
                    Boolean(calloutText) &&
                    (onScreen || loanActive || (!context.deferAction && !context.recovering)),
                mode: "words",
                reducedMotion,
                delay: bubbleDelay,
            });
            hostCallout.classList.toggle("is-nudged", hostNudgeFired || loanActive);
            hostCallout.classList.toggle("is-waiting-line", Boolean(context.hostCalloutOverride));
            // A line that keeps its pose (the next number of a count) gets the same hop as a nudge.
            if (!stepChanged && !spriteChanged && lastCalloutText && calloutText && calloutText !== lastCalloutText) {
                if (!reducedMotion && typeof hostFigure.animate === "function")
                    hostFigure.animate(
                        [
                            { transform: "translateY(0)" },
                            { transform: "translateY(-14px) scale(1.04)", offset: 0.35 },
                            { transform: "translateY(0)", offset: 0.65 },
                            { transform: "translateY(-8px)", offset: 0.82 },
                            { transform: "translateY(0)" },
                        ],
                        { duration: 520, easing: "cubic-bezier(.2,.8,.3,1)" },
                    );
            }
            // Every new line of hers ticks like an emote bubble changing (her entrance has its own cue).
            if (!firstAppearance && calloutText && calloutText !== lastCalloutText) options.onHostCue?.("say");
            lastCalloutText = calloutText;
            if (
                hostConfig.nudge_key &&
                !hostNudgeFired &&
                !hostNudgeTimer &&
                hostNudgeStepId === step.id
            ) {
                const delay = Number(hostConfig.nudge_after_ms) || 6000;
                hostNudgeTimer = setTimeout(() => {
                    hostNudgeTimer = 0;
                    if (destroyed || root.hidden || !model || model.step.id !== step.id) return;
                    hostNudgeFired = true;
                    const nudgeText = t(hostConfig.nudge_key, context.hintValues);
                    if (nudgeText) {
                        updateBubble({
                            bubble: hostCallout,
                            textEl: hostCalloutText,
                            state: hostBubbleState,
                            text: nudgeText,
                            visible: true,
                            mode: "words",
                            reducedMotion: reducedMotionActive(),
                        });
                        hostCallout.classList.add("is-nudged");
                        lastCalloutText = nudgeText;
                    }
                    if (!reducedMotion && !liteEffects && typeof hostFigure.animate === "function") {
                        hostFigure.animate(
                            [
                                { transform: "translateY(0)" },
                                { transform: "translateY(-14px) scale(1.04)", offset: 0.35 },
                                { transform: "translateY(0)", offset: 0.65 },
                                { transform: "translateY(-8px)", offset: 0.82 },
                                { transform: "translateY(0)" },
                            ],
                            { duration: 520, easing: "cubic-bezier(.2,.8,.3,1)" },
                        );
                    }
                    options.onHostCue?.("nudge");
                }, delay);
            }
        } else {
            updateBubble({
                bubble: hostCallout,
                textEl: hostCalloutText,
                state: hostBubbleState,
                text: "",
                visible: false,
                mode: "words",
                reducedMotion,
            });
            hostCallout.classList.remove("is-nudged");
        }
        if (syncPortraitPanelClearance() && !hostCallout.hidden) {
            schedulePortraitPanelSync();
        }

        if (!stepChanged && !spriteChanged) return true;
        lastHostSprite = hostSpriteName;
        if (hostSwapAnimation) {
            hostSwapAnimation.cancel();
            hostSwapAnimation = null;
        }
        hostSwapAnimation = null;
        if (hostCelebrateTimer) {
            clearTimeout(hostCelebrateTimer);
            hostCelebrateTimer = 0;
        }
        hostCelebrateActive = false;
        hostCelebrateRestoreSprite = "";
        const playEntrance = () => {
            if (!reducedMotion && typeof hostBox.animate === "function") {
                // A new line inside the step pops in place; only a new step makes an entrance.
                const enterKind = firstAppearance
                    ? hostConfig.enter || "slide_left"
                    : (stepChanged && hostConfig.enter) || "swap_pop";
                if (firstAppearance || enterKind === "slide_left" || enterKind === "slide_right" || enterKind === "pop_up") {
                    const startX =
                        enterKind === "slide_left" ? "-36%" : enterKind === "slide_right" ? "36%" : "0%";
                    const startY = enterKind === "pop_up" ? "26%" : "10%";
                    const tilt = enterKind === "slide_left" ? "-2.2deg" : enterKind === "slide_right" ? "2.2deg" : "0deg";
                    // Animate hostFigure directly so portrait backdrop mode moves Six Sky cleanly (not just the bubble).
                    // Anticipation → arc overshoot → volume-preserving settle (no blur/filter).
                    hostSwapAnimation = hostFigure.animate(
                        [
                            { opacity: 0, transform: `translate3d(${startX}, ${startY}, 0) scale(0.95, 1.04) rotate(${tilt})` },
                            { opacity: 1, transform: "translate3d(0, -8px, 0) scale(0.985, 1.028) rotate(0.6deg)", offset: 0.62 },
                            { opacity: 1, transform: "translate3d(0, 2px, 0) scale(1.018, 0.982) rotate(-0.3deg)", offset: 0.82 },
                            { opacity: 1, transform: "translate3d(0, 0, 0) scale(1, 1) rotate(0deg)" },
                        ],
                        { duration: 460, easing: "cubic-bezier(0.22, 1, 0.36, 1)" },
                    );
                    if (firstAppearance) options.onHostCue?.("enter");
                } else if (spriteChanged) {
                    // Anticipation squash → arc pop stretch → settle.
                    hostSwapAnimation = hostFigure.animate(
                        [
                            { opacity: 0, transform: "translate3d(0, 12px, 0) scale(1.04, 0.92)" },
                            { opacity: 1, transform: "translate3d(0, -8px, 0) scale(0.96, 1.05)", offset: 0.42 },
                            { transform: "translate3d(0, 1px, 0) scale(1.015, 0.985)", offset: 0.76 },
                            { transform: "translate3d(0, 0, 0) scale(1, 1)" },
                        ],
                        { duration: 340, easing: "cubic-bezier(0.22, 1, 0.36, 1)" },
                    );
                }
                if (hostSwapAnimation) {
                    const activeAnim = hostSwapAnimation;
                    activeAnim.onfinish = () => {
                        if (hostSwapAnimation === activeAnim) hostSwapAnimation = null;
                    };
                }
            }
            if (hostConfig.confetti === true && stepChanged) {
                if (!reducedMotion) spawnHostConfetti(liteEffects ? 6 : 18);
                options.onHostCue?.("celebrate");
            }
        };
        if (hostSprite.dataset.pose === hostSpriteName) {
            hostPosePendingName = "";
            hostPoseRequestId++;
            hostLeaveAnimation?.cancel();
            hostLeaveAnimation = null;
            hostSprite.hidden = false;
            playEntrance();
        } else if (hostPosePendingName !== hostSpriteName) {
            const requestId = ++hostPoseRequestId;
            hostPosePendingName = hostSpriteName;
            // Only hide before the first pose has loaded; keep the previous pose visible during swaps.
            if (!hostSprite.dataset.pose) hostSprite.hidden = true;
            portraitImage(spriteSrc, step.speaker || "host", step.id, model!.definition.episode_id).then(
                (sprite) => {
                    const stale = () => destroyed || requestId !== hostPoseRequestId || root.hidden;
                    if (stale()) return;
                    const swap = () => {
                        if (stale()) return;
                        hostPosePendingName = "";
                        if (sprite) {
                            sprite.className = hostSprite.className;
                            sprite.dataset.pose = hostSpriteName;
                            hostSprite.replaceWith(sprite);
                            hostSprite = sprite;
                        }
                        hostSprite.hidden = !sprite && !hostSprite.dataset.pose;
                        playEntrance();
                    };
                    if (
                        sprite && !firstAppearance && !reducedMotion && !doc.hidden &&
                        hostSprite.dataset.pose && typeof hostFigure.animate === "function"
                    )
                        leaveHost(swap);
                    else swap();
                },
            );
        }
        return true;
    }
    const stage = find(".sow-story__stage"),
        hostConfetti = find(".sow-story__confetti"),
        hostBox = find(".sow-story__host"),
        hostFigure = find(".sow-story__host-figure"),
        hostPoke = find(".sow-story__host-poke"),
        hostCallout = find(".sow-story__host-callout"),
        hostCalloutText = find(".sow-story__host-callout-text");
    const focusPanel = createFocusPanel({
        container: root,
        scoped: true,
        zIndex: 2,
        priority: 20,
        before: stage,
        reducedMotion: reducedMotionActive,
        liteEffects: () => touchEffects?.matches === true,
    });
    let focusCompletedStepId = "";
    let placementRafId = 0;
    let placementTrackedControl: HTMLElement | null = null;
    let placementTrackedSpec: {
        dim: boolean;
        round: boolean;
        radius: number | undefined;
    } | null = null;
    let placementTrackedKey = "";
    function stopPlacementControlLoop() {
        if (placementRafId && typeof view?.cancelAnimationFrame === "function") {
            view.cancelAnimationFrame(placementRafId);
        }
        placementRafId = 0;
        placementTrackedControl = null;
        placementTrackedSpec = null;
        placementTrackedKey = "";
    }
    function syncPlacementControlFrame() {
        placementRafId = 0;
        if (destroyed || root.hidden || !model || !placementTrackedControl || !placementTrackedSpec) {
            stopPlacementControlLoop();
            return;
        }
        const control = placementTrackedControl;
        if (
            !control.isConnected ||
            (typeof control.matches === "function" && control.matches(":disabled")) ||
            !control.getClientRects?.().length
        ) {
            stopPlacementControlLoop();
            return;
        }
        const rect = control.getBoundingClientRect();
        const rootRect =
            typeof root.getBoundingClientRect === "function" ? root.getBoundingClientRect() : null;
        const ox = rootRect && Number.isFinite(rootRect.left) ? rootRect.left : 0;
        const oy = rootRect && Number.isFinite(rootRect.top) ? rootRect.top : 0;
        if (rect.width > 0 && rect.height > 0) {
            const key =
                `${Math.round(rect.left * 2)},${Math.round(rect.top * 2)},` +
                `${Math.round(rect.width * 2)},${Math.round(rect.height * 2)}|` +
                `${Math.round(ox * 2)},${Math.round(oy * 2)}`;
            if (key !== placementTrackedKey) {
                placementTrackedKey = key;
                const cx = rect.left + rect.width / 2;
                const cy = rect.top + rect.height / 2;
                focusPanel.show({
                    x: cx,
                    y: cy,
                    width: rect.width,
                    height: rect.height,
                    pad: 6,
                    radius: placementTrackedSpec.radius,
                    round: placementTrackedSpec.round,
                    retarget: false,
                    dim: placementTrackedSpec.dim,
                });
                const localX = cx - ox;
                const localY = cy - oy;
                gesture.style.transform = guideTransform(localX, localY);
                gesture.dataset.handFlip = String(localX + 64 > root.clientWidth);
                guideX = localX;
                guideY = localY;
                if (!gestureLabel.hidden) {
                    positionGuideLabel({ x: localX, y: localY }, gesture.classList.contains("is-status"));
                }
            }
        }
        if (typeof view?.requestAnimationFrame === "function") {
            placementRafId = view.requestAnimationFrame(syncPlacementControlFrame);
        }
    }
    function startPlacementControlLoop(
        control: HTMLElement,
        spec: { dim: boolean; round: boolean; radius: number | undefined },
    ) {
        placementTrackedControl = control;
        placementTrackedSpec = spec;
        if (!placementRafId && typeof view?.requestAnimationFrame === "function") {
            placementRafId = view.requestAnimationFrame(syncPlacementControlFrame);
        }
    }
    let hostSprite = find<HTMLImageElement>(".sow-story__host-sprite");
    const view = doc.defaultView;
    let portraitFrame = 0,
        guideStepId = "",
        guideLastPulseValue = NaN,
        guideLastPulseAt = 0,
        guidePulse: Animation | null = null;
    let portraitRequestId = 0,
        destroyed = false;
    const portraitCache = new Map<string, Promise<HTMLImageElement | null>>(),
        preparedDefinitions = new WeakSet(),
        reportedPortraitFailures = new Set();
    const fallbackPortrait =
        "data:image/svg+xml;charset=utf-8," +
        encodeURIComponent(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 128 128'><rect width='128' height='128' rx='16' fill='#13221f'/><circle cx='64' cy='48' r='24' fill='#a97a50'/><path d='M20 128c3-32 19-49 44-49s41 17 44 49' fill='#a97a50'/><path d='M38 44c2-23 15-34 28-34 17 0 28 13 28 34-8-9-17-13-28-13s-20 5-28 13' fill='#302419'/><path d='M0 4h128v5H0zM0 119h128v5H0z' fill='#d9aa55'/></svg>",
        );
    function reportPortraitFailure(
        source: string,
        speakerKey: string,
        stepId: string,
        episodeId: string,
        attempt: number | string,
    ) {
        const failureKey = source + "\n" + stepId + "\n" + attempt;
        if (reportedPortraitFailures.has(failureKey)) return;
        reportedPortraitFailures.add(failureKey);
        if (host.console && typeof host.console.warn === "function")
            host.console.warn("Campaign portrait load failed", {
                episode_id: episodeId,
                speaker: speakerKey,
                dialogue_id: stepId,
                image: source,
                attempt,
            });
    }
    function portraitImage(
        source: string,
        speakerKey: string,
        stepId: string,
        episodeId: string,
    ): Promise<HTMLImageElement | null> {
        if (portraitCache.has(source)) return portraitCache.get(source)!;
        if (avatarAtlasCell(source)) {
            const promise = loadAvatarImage(source).catch((error) => {
                reportPortraitFailure(source, speakerKey, stepId, episodeId, String(error));
                return null;
            });
            portraitCache.set(source, promise);
            return promise;
        }
        const promise = new Promise<HTMLImageElement | null>((resolve) => {
            const candidate = doc.createElement("img");
            candidate.alt = "";
            candidate.draggable = false;
            let retried = false;
            candidate.addEventListener("load", () => resolve(candidate), { once: true });
            candidate.addEventListener("error", () => {
                if (!retried) {
                    retried = true;
                    reportPortraitFailure(source, speakerKey, stepId, episodeId, 1);
                    candidate.src = source + (source.includes("?") ? "&" : "?") + "sow_portrait_retry=1";
                } else {
                    reportPortraitFailure(source, speakerKey, stepId, episodeId, 2);
                    if (portraitCache.get(source) === promise) portraitCache.delete(source);
                    resolve(null);
                }
            });
            candidate.src = source;
        });
        portraitCache.set(source, promise);
        return promise;
    }
    function preparePortraits(definition: CampaignDefinition) {
        if (preparedDefinitions.has(definition)) return;
        preparedDefinitions.add(definition);
        const hostSprites = new Set<string>();
        for (const step of definition.steps || []) {
            const host = step.host && typeof step.host === "object" ? step.host : null;
            if (host?.sprite) hostSprites.add(String(host.sprite));
        }
        for (const spriteName of hostSprites) {
            portraitImage(
                options.asset("campaign/sprites/" + spriteName + ".webp"),
                "six_sky",
                "preload_" + spriteName,
                definition.episode_id,
            );
        }
        const roster = typeof options.roster === "function" ? options.roster() : options.roster;
        (Object.entries(definition.speakers || {}) as [string, CampaignRecord][]).forEach(
            ([key, character]) => {
                let avatar = character.avatar;
                if (character.faction) {
                    const faction = ((roster && roster.factions) || []).find(
                        (item: CampaignFaction) => item.id === character.faction,
                    );
                    avatar = faction && (faction.avatar || avatar);
                }
                if (!avatar || avatar === "null" || avatar === "player") return;
                const step = (definition.steps || []).find(
                    (item) =>
                        item.speaker === key ||
                        (item.lines || []).some((line: CampaignRecord) => line.speaker === key),
                );
                const reaction = (definition.reactions || []).find(
                    (item: CampaignRecord) => item.speaker === key,
                );
                portraitImage(
                    options.asset("gameplay/avatars/" + avatar + ".webp"),
                    key,
                    (step && step.id) || (reaction && reaction.id) || "preload",
                    definition.episode_id,
                );
                (definition.steps || []).forEach((item) => {
                    if (
                        item.portrait_expression &&
                        item.portrait_expression !== "calm" &&
                        item.speaker === key
                    )
                        portraitImage(
                            options.asset(
                                "gameplay/avatars/expressions/" +
                                    avatar +
                                    "_" +
                                    item.portrait_expression +
                                    ".webp",
                            ),
                            key,
                            item.id,
                            definition.episode_id,
                        );
                });
            },
        );
    }
    function showPortrait(
        source: string,
        speakerKey: string,
        stepId: string,
        episodeId: string,
        transition: AvatarExpressionTransition | null = null,
        reducedSource: string = source,
    ) {
        const requestId = ++portraitRequestId;
        if (image.parentElement !== portrait) {
            image.src = fallbackPortrait;
            portrait.replaceChildren(image, portraitLine);
        }
        image.alt = "";
        image.draggable = false;
        portrait.hidden = false;
        root.classList.add("has-portrait");
        const reducedMotion = reducedMotionActive();
        if (!source) {
            reportPortraitFailure("missing-avatar-source", speakerKey, stepId, episodeId, "missing-source");
            setAvatarPortrait(image, fallbackPortrait, null, reducedMotion);
            return;
        }
        if (transition && transition.stage === "exit" && !reducedMotion) {
            setAvatarPortrait(image, source, transition, reducedMotion, reducedSource);
            return;
        }
        const loadSource = reducedMotion && transition ? reducedSource : source;
        const load = portraitImage(loadSource, speakerKey, stepId, episodeId);
        load.then((candidate) => {
            if (!candidate) reportPortraitFailure(loadSource, speakerKey, stepId, episodeId, "fallback");
            if (destroyed || requestId !== portraitRequestId || root.hidden) return;
            image.onerror = () => {
                if (portraitCache.get(loadSource) === load) portraitCache.delete(loadSource);
                if (destroyed || requestId !== portraitRequestId) return;
                reportPortraitFailure(loadSource, speakerKey, stepId, episodeId, "after-load");
                setAvatarPortrait(image, fallbackPortrait, null, reducedMotionActive());
            };
            setAvatarPortrait(
                image,
                candidate ? candidate.src : fallbackPortrait,
                candidate ? transition : null,
                reducedMotion,
                reducedSource,
            );
        });
    }

    function reducedMotionActive(): boolean {
        if (typeof options.reducedMotion === "function") return Boolean(options.reducedMotion());
        return Boolean(host.matchMedia && host.matchMedia("(prefers-reduced-motion: reduce)").matches);
    }
    function clearNudge() {
        if (nudgeTimer) {
            clearTimeout(nudgeTimer);
            nudgeTimer = 0;
        }
        dialog.classList.remove("is-nudged", "is-waiting");
    }
    function triggerNudge() {
        if (!model || model.step.type !== "choice") return;
        dialog.classList.remove("is-nudged", "is-waiting");
        void dialog.offsetWidth;
        dialog.classList.add("is-nudged");
        try {
            const nav = doc.defaultView && doc.defaultView.navigator;
            if (nav && typeof nav.vibrate === "function") nav.vibrate(12);
        } catch {
            /* haptics are best-effort */
        }
        if (nudgeTimer) clearTimeout(nudgeTimer);
        nudgeTimer = setTimeout(() => {
            nudgeTimer = 0;
            if (model && model.step.type === "choice" && !root.hidden) {
                dialog.classList.remove("is-nudged");
                dialog.classList.add("is-waiting");
            }
        }, host.SOWCampaign.WAIT_MS);
    }
    const ResizeObserverCtor = view && view.ResizeObserver;
    const portraitObserver =
        typeof ResizeObserverCtor === "function"
            ? new ResizeObserverCtor(() => {
                  if (portraitFrame || !view) return;
                  portraitFrame = view.requestAnimationFrame(() => {
                      portraitFrame = 0;
                      const width = root.clientWidth,
                          height = root.clientHeight;
                      const nextCompact = isCompactViewport(root, width, height);
                      if (
                          model &&
                          !root.hidden &&
                          (nextCompact !== compactViewport ||
                              width !== renderedWidth ||
                              height !== renderedHeight)
                      ) {
                          render(model, lastRenderContext);
                      }
                  });
              })
            : null;
    if (portraitObserver) {
        portraitObserver.observe(conversation);
        portraitObserver.observe(root);
    }
    // DO NOT SWAP THE PINCH HAND. zoom_out = OPEN -> CLOSED (Pinch). zoom_in = CLOSED -> OPEN (Spread).
    // Reported "backwards"? Compare the tutorial-hand-pinch-* images and tell the owner BEFORE touching anything.
    const handImage = find<HTMLElement>(".sow-story__hand");
    // When the hand presses the map, the game draws its own order ping under the fingertip.
    let mapTapTimer = 0;
    function landMapTap(event: AnimationEvent) {
        if (event.target !== handImage || !view) return;
        // Time into each loop when the finger lands (story-tap and story-hold keyframes).
        const press = event.animationName === "story-tap" ? 480 : event.animationName === "story-hold" ? 300 : 0;
        view.clearTimeout(mapTapTimer);
        if (press) mapTapTimer = view.setTimeout(() => {
            if (mapTap && !gesture.hidden) options.onMapTap?.(mapTap.x, mapTap.y, mapTap.style);
        }, press);
    }
    handImage.addEventListener("animationstart", landMapTap);
    handImage.addEventListener("animationiteration", landMapTap);
    for (const pose of handImage.querySelectorAll<HTMLImageElement>("img")) {
        const suffix = pose.dataset.pose === "point" ? "" : "_" + pose.dataset.pose!.replace("-", "_");
        pose.src = options.asset("gameplay/icons/tutorial_hand" + suffix + ".webp");
    }
    const dismissButtons = Array.from(root.querySelectorAll<HTMLButtonElement>("[data-story-dismiss]"));
    const t = (key: string, values?: Record<string, unknown>) => (key ? options.translate(key, values) : "");
    function avoidTopRightToolbar(x: number, y: number): { x: number; y: number } {
        const toolbar = doc.querySelector<HTMLElement>("#sow-hud .sow-hud__status-right");
        if (!toolbar || toolbar.hidden) return { x, y };
        const rect = toolbar.getBoundingClientRect();
        if (rect.width <= 0 || rect.height <= 0) return { x, y };
        const pad = 14;
        if (
            x < rect.left - pad ||
            x > rect.right + pad ||
            y < rect.top - pad ||
            y > rect.bottom + pad
        ) {
            return { x, y };
        }
        const minCoord = 24;
        const maxX = Math.max(minCoord, root.clientWidth - minCoord);
        const maxY = Math.max(minCoord, root.clientHeight - minCoord);
        const sideX = root.dir === "rtl" ? rect.right + 20 : rect.left - 20;
        const sideY = Math.max(minCoord, Math.min(maxY, y));
        const belowX = Math.max(minCoord, Math.min(maxX, x));
        const belowY = rect.bottom + 20;
        const candidates: { x: number; y: number }[] = [];
        if (sideX >= minCoord && sideX <= maxX) {
            candidates.push({ x: sideX, y: sideY });
        }
        if (belowY <= maxY) {
            candidates.push({ x: belowX, y: belowY });
        }
        if (candidates.length === 0) {
            return {
                x: Math.max(minCoord, Math.min(maxX, sideX)),
                y: Math.max(minCoord, Math.min(maxY, belowY)),
            };
        }
        candidates.sort(
            (a, b) => Math.hypot(a.x - x, a.y - y) - Math.hypot(b.x - x, b.y - y),
        );
        return candidates[0];
    }
    function positionGuideLabel(anchor: CampaignAnchor, statusOnly: boolean) {
        if (!anchor || !Number.isFinite(anchor.x) || !Number.isFinite(anchor.y)) return;
        const ratioGuide = !statusOnly && gesture.dataset.guideTarget === "attack_ratio";
        const measureKey =
            gestureCopy.textContent +
            ":" +
            gestureMetric.classList.contains("is-distance") +
            ":" +
            gestureMetric.classList.contains("is-text") +
            ":" +
            gestureMetric.textContent.length +
            ":" +
            root.clientWidth +
            ":" +
            root.clientHeight +
            ":" +
            (statusOnly ? "status" : "guide");
        if (measureKey !== guideLabelMeasureKey) {
            guideLabelMeasureKey = measureKey;
            guideLabelWidth = gestureLabel.offsetWidth;
            guideLabelHeight = gestureLabel.offsetHeight;
        }
        const viewportWidth = root.clientWidth,
            viewportHeight = root.clientHeight;
        const halfLabel = guideLabelWidth / 2;
        const labelLeft = ratioGuide
            ? root.dir === "rtl"
                ? anchor.x - 68 - guideLabelWidth
                : anchor.x + 68
            : anchor.x - halfLabel;
        const shiftX = Math.max(
            12 - labelLeft,
            Math.min(0, viewportWidth - 12 - (labelLeft + guideLabelWidth)),
        );
        let labelTop;
        let shiftY;
        if (ratioGuide) {
            gestureLabel.style.removeProperty("top");
            gestureLabel.style.removeProperty("bottom");
            labelTop = anchor.y - guideLabelHeight / 2;
            shiftY = Math.max(
                12 - labelTop,
                Math.min(0, viewportHeight - 12 - (labelTop + guideLabelHeight)),
            );
            gestureLabel.style.transform =
                "translateY(-50%) translateX(" + shiftX + "px) translateY(" + shiftY + "px)";
            return;
        }
        const labelOffset = gesture.dataset.gesture === "tap" ? 72 : 61;
        if (statusOnly) {
            // The hand hangs below its fingertip, so a status under a visible hand clears it.
            const below = gesture.classList.contains("is-construction-waiting") ? 14 : 72;
            const above =
                anchor.y > root.clientHeight / 2 ||
                anchor.y + below + guideLabelHeight > root.clientHeight - 12;
            gestureLabel.style.top = above ? "auto" : below + "px";
            gestureLabel.style.bottom = above ? "14px" : "auto";
            labelTop = above ? anchor.y - 14 - guideLabelHeight : anchor.y + below;
        } else if (anchor.y + labelOffset + guideLabelHeight > root.clientHeight - 12) {
            gestureLabel.style.top = "auto";
            gestureLabel.style.bottom = "14px";
            labelTop = anchor.y - 14 - guideLabelHeight;
        } else {
            gestureLabel.style.removeProperty("top");
            gestureLabel.style.removeProperty("bottom");
            labelTop = anchor.y + labelOffset;
        }
        shiftY = Math.max(12 - labelTop, Math.min(0, viewportHeight - 12 - (labelTop + guideLabelHeight)));
        gestureLabel.style.transform =
            "translateX(calc(-50% + " + shiftX + "px)) translateY(" + shiftY + "px)";
    }
    function dismissDialog() {
        if (!model) return;
        if (
            model.step.type === "choice" ||
            model.choices.length ||
            (model.step.type === "end" && model.step.next_episode_id)
        ) {
            triggerNudge();
            return;
        }
        if (options.onDismiss) options.onDismiss();
        else if (options.onContinue) options.onContinue();
    }
    function setText(node: Node, value: string) {
        if (node.textContent !== value) node.textContent = value;
    }
    function formatZoom(value: number) {
        const number = Number(value);
        return Number.isFinite(number) ? number.toFixed(2).replace(/\.?0+$/, "") + "×" : "";
    }
    function clearGuideMetric() {
        if (guidePulse) {
            guidePulse.cancel();
            guidePulse = null;
        }
        guideStepId = "";
        guideLastPulseValue = NaN;
        guideLastPulseAt = 0;
        gestureMetric.hidden = true;
        gestureMetric.classList.remove("is-text", "is-distance", "is-progress", "is-complete");
        gestureLabel.classList.remove("has-distance-metric");
        gestureMetric.removeAttribute("role");
        gestureMetric.removeAttribute("aria-label");
        setText(guideCurrent, "");
        setText(guideTarget, "");
    }
    function renderGuideMetric(
        metric: CampaignRecord | null | undefined,
        reducedMotion: boolean,
        stepId: string,
    ) {
        if (!metric) {
            clearGuideMetric();
            return;
        }
        if (metric.kind === "distance") {
            const current = Number(metric.current),
                target = Number(metric.target);
            if (!Number.isFinite(current) || !Number.isFinite(target)) {
                clearGuideMetric();
                return;
            }
            if (guidePulse) {
                guidePulse.cancel();
                guidePulse = null;
            }
            guideStepId = stepId;
            guideLastPulseValue = NaN;
            guideLastPulseAt = 0;
            gestureMetric.hidden = false;
            gestureMetric.classList.remove("is-text");
            gestureMetric.classList.add("is-distance");
            const isProgress = metric.mode === "progress";
            const ratio = Math.max(0, Math.min(1, current / Math.max(1, target)));
            const hasProgressText = isProgress && typeof metric.text === "string" && metric.text.length > 0;
            gestureMetric.classList.toggle("is-progress", isProgress);
            gestureMetric.classList.toggle("has-progress-text", hasProgressText);
            gestureMetric.classList.toggle("is-complete", isProgress && ratio >= 1);
            if (isProgress) {
                gestureMetric.style.setProperty("--drag-progress-ratio", ratio.toFixed(4));
                gestureMetric.style.setProperty("--drag-progress", (ratio * 100).toFixed(2) + "%");
            }
            gestureLabel.classList.add("has-distance-metric");
            setText(
                guideCurrent,
                (isProgress ? Math.floor(current) : Math.ceil(current)).toLocaleString(),
            );
            setText(guideArrow, isProgress ? "/" : "→");
            setText(
                guideTarget,
                hasProgressText
                    ? metric.text
                    : (isProgress ? "" : "≤") + Math.ceil(target).toLocaleString(),
            );
            if (metric.label) {
                gestureMetric.setAttribute("role", "img");
                gestureMetric.setAttribute("aria-label", metric.label);
            } else {
                gestureMetric.removeAttribute("role");
                gestureMetric.removeAttribute("aria-label");
            }
            return;
        }
        gestureMetric.classList.remove("is-distance", "is-progress", "has-progress-text", "is-complete");
        setText(guideArrow, "→");
        gestureLabel.classList.remove("has-distance-metric");
        gestureMetric.removeAttribute("role");
        gestureMetric.removeAttribute("aria-label");
        if (typeof metric.text === "string" && metric.text) {
            if (guidePulse) {
                guidePulse.cancel();
                guidePulse = null;
            }
            guideStepId = stepId;
            guideLastPulseValue = NaN;
            guideLastPulseAt = 0;
            gestureMetric.hidden = false;
            gestureMetric.classList.add("is-text");
            setText(guideCurrent, "");
            setText(guideTarget, metric.text);
            return;
        }
        if (metric.current == null || metric.target == null) {
            clearGuideMetric();
            return;
        }
        const current = Number(metric && metric.current),
            target = Number(metric && metric.target);
        if (!Number.isFinite(current) || !Number.isFinite(target)) {
            clearGuideMetric();
            return;
        }
        gestureMetric.classList.remove("is-text");
        gestureMetric.hidden = false;
        const operator = metric.direction === "min" ? "≥" : metric.direction === "max" ? "≤" : "";
        setText(guideTarget, operator + formatZoom(target));
        const now = view && view.performance ? view.performance.now() : Date.now();
        if (stepId !== guideStepId) {
            if (guidePulse) {
                guidePulse.cancel();
                guidePulse = null;
            }
            guideStepId = stepId;
            guideLastPulseValue = current;
            guideLastPulseAt = now;
            setText(guideCurrent, formatZoom(current));
            return;
        }
        if (reducedMotion) {
            if (guidePulse) {
                guidePulse.cancel();
                guidePulse = null;
            }
            guideLastPulseValue = current;
            guideLastPulseAt = now;
        }
        const currentText = formatZoom(current);
        if (guideCurrent.textContent === currentText) return;
        setText(guideCurrent, currentText);
        if (reducedMotion) return;
        if (
            Math.abs(current - guideLastPulseValue) >= 0.2 &&
            now - guideLastPulseAt >= 100 &&
            guideCurrent.animate
        ) {
            if (guidePulse) guidePulse.cancel();
            guidePulse = guideCurrent.animate(
                [
                    {
                        opacity: 0.35,
                        transform: "translateY(7px) scale(.78) rotateX(-22deg)",
                        filter: "blur(2px)",
                    },
                    {
                        opacity: 1,
                        transform: "translateY(-2px) scale(1.14) rotateX(0)",
                        filter: "blur(0)",
                        offset: 0.68,
                    },
                    { opacity: 1, transform: "translateY(0) scale(1)", filter: "blur(0)" },
                ],
                { duration: 300, easing: "cubic-bezier(.16, 1.25, .3, 1)" },
            );
            guideLastPulseValue = current;
            guideLastPulseAt = now;
        }
    }
    function releaseFocus() {
        if (focusBefore && focusBefore.isConnected && typeof focusBefore.focus === "function")
            focusBefore.focus({ preventScroll: true });
        focusBefore = null;
    }
    function stepHasContinueAction(step: CampaignRecord, line: CampaignRecord): boolean {
        if (step.type === "end") return true;
        if (step.type !== "scene") return false;
        if (["dialogue", "chapter", "celebration"].includes(step.presentation || "")) return true;
        if (line.title_key || step.title_key || line.body_key || step.body_key || step.lines)
            return true;
        return step.pause_game !== true;
    }
    function focusAction() {
        if (!model) return;
        const line = model.line || model.step;
        const target =
            model.step.type === "choice"
                ? choices.querySelector<HTMLButtonElement>("button")
                : stepHasContinueAction(model.step, line)
                  ? continueButton
                  : dialog;
        (target || dialog).focus({ preventScroll: true });
    }
    function dialogLeft() {
        dialog.hidden = true;
        wasModal = false;
        // If the owner hid the story meanwhile, only an ending still needs its cleanup.
        if (!destroyed && (!model || !root.hidden)) render(model, lastRenderContext);
    }
    function render(next: CampaignMachineView | null, context: CampaignRecord | null = null) {
        context = context || {};
        lastRenderContext = context;
        model = next;
        // Off screen the dialog settles at once, so it comes back with its entrance.
        if (root.hidden) closeLayer(dialog);
        const leaving = dialog.classList.contains("is-closing");
        if (model && !model.done && isModalStep(model.step)) {
            if (leaving) wasModal = false;
        } else if (wasModal && !root.hidden) {
            // The dialog leaves with its own words and layout; the next step is drawn once it is gone.
            if (!leaving) {
                clearNudge();
                closeLayer(shade);
                closeLayer(dialog, dialogLeft);
                releaseFocus();
            }
            return;
        }
        // Between lines the story can go blank for a moment: she and her bubble leave first.
        if (!model && !root.hidden && lastHostStepId !== null && !destroyed) {
            if (hostExitTimer) return;
            if (!reducedMotionActive() && !doc.hidden && typeof hostFigure.animate === "function") {
                gesture.hidden = true;
                stopPlacementControlLoop();
                focusPanel.close();
                updateBubble({
                    bubble: hostCallout,
                    textEl: hostCalloutText,
                    state: hostBubbleState,
                    text: "",
                    visible: false,
                    mode: "words",
                    reducedMotion: false,
                });
                hostPoseRequestId++;
                hostPosePendingName = "";
                hostSwapAnimation?.cancel();
                hostSwapAnimation = null;
                hostLeaveAnimation?.cancel();
                hostLeaveAnimation = hostFigure.animate(
                    [{ opacity: 0, transform: "translate3d(0, 16px, 0) scale(0.95, 0.92)" }],
                    { duration: 135, easing: "cubic-bezier(0.4, 0, 1, 1)", fill: "forwards" },
                );
                hostExitTimer = setTimeout(() => {
                    hostExitTimer = 0;
                    lastHostStepId = null;
                    if (!destroyed && !model) render(null, lastRenderContext);
                }, 140);
                return;
            }
        } else if (model && hostExitTimer) {
            // She was on her way out and has something to say: she comes back with her entrance.
            clearHostState();
        }
        renderedWidth = root.clientWidth;
        renderedHeight = root.clientHeight;
        compactViewport = isCompactViewport(root, renderedWidth, renderedHeight);
        const wasHidden = root.hidden;
        root.hidden = !model || model.done;
        if (!model || root.hidden) {
            renderKey = "";
            portraitRequestId++;
            if (guideMoveAnimation) guideMoveAnimation.cancel();
            guideMoveAnimation = null;
            guideWasVisible = false;
            guidePositionStepId = null;
            clearHomeGuideAnimation();
            clearHostState();
            resetBubbleState(handBubbleState);
            gesture.classList.remove("is-exiting");
            focusCompletedStepId = "";
            stopPlacementControlLoop();
            focusPanel.close();
            closeLayer(shade);
            gesture.classList.remove("is-following", "is-camera-following", "is-status", "is-compact");
            clearNudge();
            clearGuideMetric();
            if (wasModal) releaseFocus();
            wasModal = false;
            return;
        }
        preparePortraits(model.definition);
        const step = model.step,
            line = model.line || step;
        footer.hidden = step.type === "choice" || !stepHasContinueAction(step, line);
        // Inline mode lives outside the footer, so the footer's hidden flag must carry over.
        continueButton.hidden = footer.hidden;
        const beatKey = step.id + "|" + String((model.state && model.state.line) ?? "");
        const beatChanged = Boolean(lastBeatKey && beatKey !== lastBeatKey);
        lastBeatKey = beatKey;
        if (beatChanged || step.type !== "choice") clearNudge();
        const reducedMotion = Boolean(
            context.reducedMotion ||
            (doc.defaultView &&
                doc.defaultView.matchMedia &&
                doc.defaultView.matchMedia("(prefers-reduced-motion: reduce)").matches),
        );
        root.dir = context.direction || doc.documentElement.dir || "ltr";
        root.dataset.localeScript =
            context.localeScript || doc.documentElement.dataset.localeScript || "latin";
        const modal = isModalStep(step);
        if (modal) {
            openLayer(shade);
            openLayer(dialog);
        } else {
            closeLayer(shade);
            dialog.hidden = true;
        }
        root.classList.toggle("is-chapter", step.presentation === "chapter");
        // Authored titles stay visible unless explicitly hidden; chapter cards keep theirs.
        const showTitle =
            !modal ||
            step.show_title !== false ||
            step.presentation === "chapter";
        if (!context.anchor?.closePanel && step.guide?.kind === "ui" && step.guide.target === "attack_ratio")
            root.dataset.guideTarget = "attack_ratio";
        else delete root.dataset.guideTarget;
        root.classList.toggle("is-modal", modal);
        root.classList.toggle("is-celebration", step.presentation === "celebration");
        root.classList.toggle("is-reduced", reducedMotion);
        root.classList.toggle("is-touch-lite", touchEffects?.matches === true);
        root.dataset.stepId = step.id;
        root.dataset.stepType = step.type;
        const cameraCue = isCameraCue(step);
        const hasHost = renderHost(step, modal, context, reducedMotion);
        objective.hidden =
            modal || hasHost || context.hideObjective === true || compactViewport || cameraCue;
        dialog.setAttribute("role", "dialog");
        dialog.setAttribute("aria-modal", "true");
        dialog.setAttribute(
            "aria-labelledby",
            uid + (showTitle && (line.title_key || step.title_key) ? "-title" : "-body"),
        );
        dialog.setAttribute("aria-describedby", uid + "-body");
        const focusModal = modal && (!wasModal || wasHidden);
        if (modal && !wasModal) focusBefore = doc.activeElement as HTMLElement | null;
        if (!modal && wasModal) releaseFocus();
        const speakerKey = line.speaker || step.speaker;
        const character = Object.assign({}, (model.definition.speakers || {})[speakerKey] || {});
        if (!speakerKey && model.reactionTarget) character.faction = model.reactionTarget;
        let factionName = "";
        if (character.faction || model.reactionTarget) {
            const roster = typeof options.roster === "function" ? options.roster() : options.roster;
            const factionId = character.faction || model.reactionTarget;
            const faction = ((roster && roster.factions) || []).find(function (item: CampaignFaction) {
                return item.id === factionId;
            });
            if (faction) {
                factionName = faction.name;
                character.avatar = faction.avatar || character.avatar || "null";
            }
        }
        const reactionRole = model.reactionData && model.reactionData.speaker_role_key;
        const roleName = character.name_key
            ? t(character.name_key)
            : character.name || (!speakerKey && reactionRole ? t(reactionRole) : "");
        const speakerName = [roleName, factionName].filter(Boolean).join(" · ");
        const copyTitle = showTitle ? t(line.title_key || step.title_key) : "",
            copyBody =
                t(line.body_key || step.body_key) ||
                (modal ? context.hintOverride || t(step.hint_key, context.hintValues) : "");
        const faction = character.faction || "player";
        const actor = (context.players || []).find((player: CampaignRecord) =>
            faction === "player" ? player.is_me : player.campaign_faction_id === faction,
        );
        // `player` is a dynamic portrait source: use the selected hero for the local player.
        if (character.avatar === "player") {
            const selectedHero = (context.players || []).find((player: CampaignRecord) => player.is_me);
            const playerAvatar =
                typeof selectedHero?.avatar_slug === "string" ? selectedHero.avatar_slug : "";
            character.avatar = playerAvatar && playerAvatar !== "null" ? playerAvatar : "null";
        }
        const authoredExpression = line.portrait_expression || step.portrait_expression;
        const expression = hasHost
            ? "calm"
            : actor && Object.hasOwn(actor, "avatar_expression")
                ? actor.avatar_expression
                : authoredExpression ||
                  campaignBaseExpressions(model.definition, context.facts || {})[faction];
        const transition = !hasHost && actor?.avatar_transition
            ? (actor.avatar_transition as AvatarExpressionTransition)
            : null;
        const key =
            expression +
            "|" +
            step.id +
            "|" +
            String((model.state && model.state.line) ?? "") +
            "|" +
            copyTitle +
            "|" +
            copyBody +
            "|" +
            speakerName +
            "|" +
            String(character.avatar ?? "") +
            "|" +
            String(hasHost) +
            "|" +
            String(transition ?? "") +
            "|" +
            String(reducedMotionActive()) +
            "|" +
            String(step.presentation ?? "") +
            "|" +
            model.choices
                .map(
                    (c: CampaignRecord) =>
                        c.id +
                        ":" +
                        t(c.label_key) +
                        ":" +
                        t(c.body_key) +
                        ":" +
                        String(c.gold_available) +
                        ":" +
                        String(c.gold_insufficient),
                )
                .join(";");
        if (renderKey !== key) {
            renderKey = key;
            conversation.scrollTop = 0;
            scrollContent.scrollTop = 0;
            actions.scrollTop = 0;
            setText(title, copyTitle);
            title.hidden = !copyTitle;
            setText(body, copyBody);
            body.hidden = !copyBody;
            const portraitSource = (pose: string | null | undefined) => {
                const avatarPath =
                    pose && pose !== "calm"
                        ? "expressions/" + character.avatar + "_" + pose
                        : character.avatar;
                return character.avatar && character.avatar !== "null"
                    ? options.asset("gameplay/avatars/" + avatarPath + ".webp")
                    : "";
            };
            const avatar = portraitSource(expression);
            const reducedSource = portraitSource(transition ? transition.to : expression);
            if (modal && speakerName)
                showPortrait(
                    avatar,
                    speakerKey || model.reactionTarget || "unknown",
                    step.id,
                    model.definition.episode_id,
                    transition,
                    reducedSource,
                );
            else {
                portrait.hidden = true;
                root.classList.remove("has-portrait");
                portraitRequestId++;
            }
            choices.replaceChildren();
            model.choices.forEach((choice: CampaignRecord) => {
                const button = doc.createElement("button");
                button.type = "button";
                button.className = "sow-story__choice";
                button.dataset.storyChoice = choice.id;
                const mark = doc.createElement("span");
                mark.className = "sow-story__choice-mark";
                mark.textContent = "◇";
                mark.setAttribute("aria-hidden", "true");
                const copy = doc.createElement("span");
                copy.className = "sow-story__choice-copy";
                const label = doc.createElement("strong");
                label.textContent = t(choice.label_key);
                copy.appendChild(label);
                if (Number(choice.gold_cost || 0) > 0 && Number.isFinite(choice.gold_available)) {
                    const price = doc.createElement("span");
                    price.className =
                        "sow-story__choice-price" + (choice.gold_insufficient ? " is-insufficient" : "");
                    const icon = doc.createElement("img");
                    icon.src = options.asset("gameplay/currency/gold.webp");
                    icon.alt = "";
                    icon.setAttribute("aria-hidden", "true");
                    const amounts = doc.createElement("span");
                    const formatGold = (value: number) =>
                        Number(value).toLocaleString(undefined, { maximumFractionDigits: 2 });
                    amounts.textContent =
                        formatGold(choice.gold_available) + " / " + formatGold(choice.gold_cost);
                    price.append(icon, amounts);
                    copy.appendChild(price);
                    button.setAttribute(
                        "aria-label",
                        label.textContent + ". " + t("hud.gold") + " " + amounts.textContent,
                    );
                }
                button.append(mark, copy);
                choices.appendChild(button);
            });
            lines.replaceChildren();
            if (step.lines && step.lines.length > 1) {
                const currentLine = model.state.line;
                step.lines.forEach((_: unknown, index: number) => {
                    const dot = doc.createElement("i");
                    dot.className = index === currentLine ? "is-current" : "";
                    lines.appendChild(dot);
                });
            }
            if (modal && (focusModal || beatChanged)) focusAction();
            // The entrance already brings the words in.
            if (beatChanged && !focusModal && !reducedMotion) {
                [title, body, image, choices].forEach((node) => {
                    if (!node.hidden && node.animate)
                        node.animate(
                            [
                                { opacity: 0, transform: "translateY(6px)" },
                                { opacity: 1, transform: "translateY(0)" },
                            ],
                            { duration: 180, easing: "cubic-bezier(.2,.7,.2,1)" },
                        );
                });
            }
        } else if (focusModal) focusAction();
        wasModal = modal;
        const hasNextEpisode = Boolean(step.type === "end" && step.next_episode_id);
        nextLabel.hidden = !hasNextEpisode || !step.next_episode_key;
        if (!nextLabel.hidden) setText(nextLabel, t("lobbies.next") + ":");
        setText(
            continueLabel,
            t(
                (hasNextEpisode && step.next_episode_key) ||
                    step.continue_key ||
                    (step.type === "end" ? "tutorial.complete" : "tutorial.continue"),
            ),
        );
        const dismissContinues = modal && step.type !== "choice" && model.choices.length === 0;
        // Modal dialogs close through Continue or Escape; the X stays only for the non-modal guide skip.
        const dismissVisible = !modal && (step.type === "choice" || Boolean(options.onDismiss));
        // The heading also carries the line-progress dashes; keep it while they exist.
        heading.hidden = !dismissVisible && lines.childElementCount === 0;
        dismissButtons.forEach((button) => {
            button.hidden = !dismissVisible;
            button.setAttribute(
                "aria-label",
                t(dismissContinues || step.type === "choice" ? "tutorial.continue" : "hud.leave"),
            );
        });
        setText(objectiveTitle, t(step.title_key));
        setText(hint, context.hintOverride || t(step.hint_key || step.body_key, context.hintValues));
        hint.hidden = !hint.textContent;
        const progress = model.progress;
        const barOnlyProgress = context.guideMetric?.mode === "progress";
        meterWrap.hidden = progress.target <= 1;
        meterWrap.classList.toggle("is-bar-only", barOnlyProgress);
        meter.max = Math.max(1, progress.target);
        meter.value = progress.current;
        meter.setAttribute("aria-label", t(step.title_key));
        const isTerritoryPercent =
            step.trigger?.type === "territory" && step.trigger.scope === "total" && !step.trigger.comparison;
        // The objective card hides behind Six Sky, so the final goal fills up under her line.
        const meterHome = isTerritoryPercent && hasHost ? hostCallout : objectiveBody;
        if (meterWrap.parentElement !== meterHome) meterHome.appendChild(meterWrap);
        setText(
            amount,
            barOnlyProgress
                ? ""
                : isTerritoryPercent
                  ? goalPercent(progress.current, progress.target)
                  : Math.floor(progress.current).toLocaleString() +
                        " / " +
                        Math.ceil(progress.target).toLocaleString(),
        );
        const focus = find("[data-story-focus]");
        const hasMapTarget =
            !(step.trigger && ["camera_target", "hover", "ui"].includes(step.trigger.type)) &&
            (step.marker ||
                (step.guide &&
                    step.guide.kind === "world" &&
                    step.guide.target === "target_action" &&
                    step.trigger &&
                    (step.trigger.target || Array.isArray(step.trigger.targets))));
        focus.hidden = !options.onFocus || !hasMapTarget;
        focus.setAttribute("aria-label", t("hud.center_camera"));
        objective.setAttribute("role", "status");
        if (beatChanged && !reducedMotion && objective.animate)
            objective.animate(
                [
                    { opacity: 0, transform: "translateY(-6px)" },
                    { opacity: 1, transform: "translateY(0)" },
                ],
                { duration: 180, easing: "cubic-bezier(.2,.7,.2,1)" },
            );
        const gestureType = context.gestureOverride || (step.guide && step.guide.gesture);
        const showGestureText =
            !step.guide || step.guide.show_label !== false || context.forceGestureText === true;
        const zoomGuide = gestureType && gestureType.startsWith("zoom_");
        const cameraCueLabel = cameraCue
            ? gestureType === "zoom_in"
                ? t("hud.zoom_in")
                : gestureType === "zoom_out"
                  ? t("hud.zoom_out")
                  : t(step.title_key)
            : "";
        // DO NOT SWAP THE PINCH HAND. zoom_out = OPEN -> CLOSED (Pinch). zoom_in = CLOSED -> OPEN (Spread).
        // Reported "backwards"? Compare the tutorial-hand-pinch-* images and tell the owner BEFORE touching anything.
        const cameraCueHint =
            cameraCue && zoomGuide
                ? context.zoomMode === "wheel"
                    ? "Mouse wheel"
                    : gestureType === "zoom_in"
                      ? "Spread"
                      : "Pinch"
                : cameraCue && gestureType === "drag" &&
                    (step.trigger?.type === "camera_target" || context.zoomMode === "wheel")
                  ? t(step.hint_key)
                  : cameraCue && gestureType === "hover" && context.zoomMode === "pinch"
                    ? "Hold"
                    : "";
        const zoomButtonGuide =
            step.guide &&
            step.guide.kind === "ui" &&
            ["hud_zoom_in", "hud_zoom_out"].includes(step.guide.target);
        const homeGuide = Boolean(
            step.guide &&
            step.guide.kind === "ui" &&
            step.guide.target === "hud_center_camera" &&
            step.guide.gesture === "tap" &&
            step.trigger &&
            step.trigger.type === "ui" &&
            step.trigger.action === "hud_center_camera",
        );
        const anchor = context.anchor;
        const statusOnly = context.statusOnly === true;
        const statusVisible =
            !modal && !context.deferAction && !anchor?.offscreen &&
            Boolean(anchor?.waiting) &&
            anchor &&
            Number.isFinite(anchor.x) &&
            Number.isFinite(anchor.y);
        const statusLabel = statusVisible ? compactStatusLabel(step, context, t) : "";
        const compactStatusVisible = Boolean(statusVisible && statusLabel);
        const labeledGesture =
            cameraCue ||
            compactStatusVisible ||
            (showGestureText &&
                (zoomGuide ||
                    zoomButtonGuide ||
                    ["drag", "pan_keys", "hover"].includes(gestureType) ||
                    Boolean(context.gestureLabel)));
        // A tapped UI target is done: the guide leaves at once, even while the step lingers
        // (e.g. Home keeps its step until the camera arrives).
        const uiGuideDone = Boolean(
            step.guide?.kind === "ui" &&
            model.progress &&
            model.progress.target > 0 &&
            model.progress.current >= model.progress.target,
        );
        const guideVisible = Boolean(
            !modal &&
            !uiGuideDone &&
            !anchor?.waiting &&
            !context.deferAction &&
            step.guide &&
            anchor &&
            Number.isFinite(anchor.x) &&
            Number.isFinite(anchor.y),
        );
        const statusDrawable = Boolean(compactStatusVisible && statusLabel);
        const gestureTitleKey = zoomGuide
            ? gestureType === "zoom_in"
                ? "hud.zoom_in"
                : "hud.zoom_out"
            : zoomButtonGuide
              ? step.guide.target === "hud_zoom_in"
                  ? "hud.zoom_in"
                  : "hud.zoom_out"
              : step.title_key;
        const gestureCopyText = labeledGesture
            ? cameraCue
                ? cameraCueLabel
                : compactStatusVisible
                  ? statusLabel
                  : context.gestureLabel || t(gestureTitleKey)
            : "";
        const showGestureHint = cameraCue
            ? Boolean(cameraCueHint)
            : !compactStatusVisible &&
              showGestureText &&
              (["drag", "hover"].includes(gestureType) || zoomGuide || context.gestureHintAlways) &&
              Boolean(context.gestureHint || context.hintOverride);
        const gestureHintText = showGestureHint
            ? cameraCue
                ? cameraCueHint
                : context.gestureHint || context.hintOverride
            : "";
        const showGesture = Boolean(guideVisible || statusDrawable);
        updateBubble({
            bubble: gestureLabel,
            textEl: gestureCopy,
            hintEl: gestureHint,
            state: handBubbleState,
            text: gestureCopyText,
            hint: gestureHintText,
            hintVisible: showGestureHint,
            visible: Boolean(labeledGesture && showGesture),
            mode: "phrase",
            reducedMotion,
            onTextSwapped: () => {
                if (guideX !== null && guideY !== null && !gesture.hidden && !gestureLabel.hidden) {
                    positionGuideLabel({ x: guideX, y: guideY }, gesture.classList.contains("is-status"));
                }
            },
            onExitDone: () => {
                if (!handBubbleState.visible && !handBubbleState.closing && !gesture.classList.contains("is-exiting")) return;
                if (!handBubbleState.visible && !handBubbleState.closing) {
                    gesture.hidden = true;
                    gesture.classList.remove("is-exiting");
                }
            },
        });
        const guideMetric =
            context.guideMetric ||
            (showGesture && !anchor?.conquestWhileWaiting && !(step.trigger?.type === "territory" && step.guide?.target === "assault")
                ? compactGuideMetric(step, model.progress)
                : null);
        renderGuideMetric(
            // Camera cues keep only the distance left to a camera target.
            anchor?.closePanel || (cameraCue && guideMetric?.kind !== "distance")
                ? null
                : guideMetric,
            reducedMotion,
            step.id,
        );
        const keepLabelForExit = !showGesture && handBubbleState.closing;
        gesture.classList.toggle("is-exiting", keepLabelForExit);
        gesture.hidden = !showGesture && !keepLabelForExit;
        gesture.classList.toggle("is-construction-waiting", anchor?.waiting === true);
        gesture.classList.toggle("is-status", statusDrawable);
        gesture.classList.toggle("is-compact", compactViewport);
        const placementControl = Boolean(
            anchor?.control && anchor.control.closest?.("#sow-hud-placement-panel"),
        );
        const showFocus = Boolean(guideVisible && anchor?.width && !anchor.offscreen && !context.deferFocus);
        const focusDim = Boolean(
            step.dim_outside !== false &&
                anchor?.dimOutside !== false &&
                Boolean(anchor?.dimOutside || stepDimsOutside(step)),
        );
        const focusRadius = anchor?.round ? undefined : 8;
        const focusRound = anchor?.round === true;
        if (showFocus) {
            focusCompletedStepId = "";
            const spotlightX = Number.isFinite(anchor.spotlightX) ? anchor.spotlightX : anchor.x;
            const spotlightY = Number.isFinite(anchor.spotlightY) ? anchor.spotlightY : anchor.y;
            const spotlightWidth = Number.isFinite(anchor.spotlightWidth)
                ? anchor.spotlightWidth
                : anchor.width;
            const spotlightHeight = Number.isFinite(anchor.spotlightHeight)
                ? anchor.spotlightHeight
                : anchor.height;
            focusPanel.show({
                x: spotlightX,
                y: spotlightY,
                width: spotlightWidth,
                height: spotlightHeight,
                pad: 6,
                radius: focusRadius,
                round: focusRound,
                ...(anchor.cameraTracked || placementControl ? { retarget: false } : {}),
                // `dim_outside: false` keeps the map lit while the player still acts on it.
                dim: focusDim,
            });
            if (placementControl && anchor.control) {
                placementTrackedKey = "";
                startPlacementControlLoop(anchor.control, {
                    dim: focusDim,
                    round: focusRound,
                    radius: focusRadius,
                });
            } else {
                stopPlacementControlLoop();
            }
        } else {
            stopPlacementControlLoop();
            if (context.deferFocus) {
                focusPanel.close();
            } else if (uiGuideDone && focusPanel.isOpen && focusCompletedStepId !== step.id) {
                focusCompletedStepId = step.id;
                focusPanel.complete(() => {
                    if (focusCompletedStepId === step.id) focusPanel.close();
                });
            } else if (!(uiGuideDone && focusCompletedStepId === step.id)) {
                focusPanel.close();
            }
        }
        // The build panel's Build/Cancel buttons must stay free: Six Sky stays behind the HUD (not
        // above the dim) and her bubble steps aside while the guide points inside that panel.
        // The betrayal confirm sits in a centered modal: same rule, Six Sky stays behind and silent.
        const underPanel =
            placementControl || Boolean(anchor?.control?.closest?.("#sow-hud-betrayal-modal"));
        hostBox.dataset.hostUnder = String(underPanel);
        // In portrait, bottom sheets share the edge with her, so they stay on top.
        const isPortrait = view?.matchMedia?.("(orientation: portrait)").matches === true;
        const underSheet =
            isPortrait &&
            (hostBox.dataset.hostEra === "true" ||
                Boolean(
                    anchor?.control?.closest?.(
                        ".sow-era, .sow-policies, .sow-hud__sheet, .sow-hud__map-menu.is-building-card, .sow-hud__dialog",
                    ),
                ));
        lastBaseHostFront = !underPanel && !underSheet && focusPanel.isDimmed;
        syncPortraitPanelClearance();
        setHostFront(lastBaseHostFront && !portraitPanelOpen, portraitPanelOpen);
        guideSkip.hidden = !(
            options.guideSkipLabel &&
            options.onDismiss &&
            focusPanel.isDimmed
        );
        if (!guideSkip.hidden) {
            setText(guideSkip, options.guideSkipLabel);
            // The corner of the control being taught stays free.
            const toEnd = root.dir === "rtl" ? anchor.x : root.clientWidth - anchor.x;
            guideSkip.classList.toggle("is-start",
                anchor.y - (anchor.height || 0) / 2 < 72 && toEnd - (anchor.width || 0) / 2 < 132);
        }
        if (!guideVisible || !homeGuide) clearHomeGuideAnimation();
        if (guideVisible) {
            let targetX = anchor.x;
            let targetY = anchor.y;
            if (placementControl && typeof root.getBoundingClientRect === "function") {
                const rootRect = root.getBoundingClientRect();
                if (Number.isFinite(rootRect.left)) targetX -= rootRect.left;
                if (Number.isFinite(rootRect.top)) targetY -= rootRect.top;
            }
            if (step.guide.kind === "world" && !anchor.control && !anchor.width) {
                ({ x: targetX, y: targetY } = avoidTopRightToolbar(targetX, targetY));
            }
            const labelAnchor =
                targetX !== anchor.x || targetY !== anchor.y
                    ? { ...anchor, x: targetX, y: targetY }
                    : anchor;
            const cameraTracking = anchor.cameraTracked === true;
            const guideAppeared = !guideWasVisible || guidePositionStepId !== step.id;
            gesture.classList.toggle("is-camera-following", cameraTracking);
            gesture.dataset.gesture = gestureType;
            gesture.dataset.zoomMode = context.zoomMode || "pinch";
            mapTap = step.guide.kind === "world" && !anchor.control && !anchor.offscreen
                ? {
                    x: targetX,
                    y: targetY,
                    style: step.guide.target === "warship_destination" ? "move"
                        : (anchor.landTarget || step.guide.target) === "assault" ||
                            step.guide.target === "nuke_target_city" ||
                            anchor.landTarget === "attack" ? "attack" : "expand",
                }
                : null;
            // A 60px hand hanging right of its fingertip would leave the screen.
            gesture.dataset.handFlip = String(targetX + 64 > root.clientWidth);
            if (homeGuide) gesture.dataset.guideTarget = "hud_center_camera";
            else if (root.dataset.guideTarget === "attack_ratio")
                gesture.dataset.guideTarget = "attack_ratio";
            else delete gesture.dataset.guideTarget;
            gesture.dataset.guidePath =
                homeGuide || (anchor.toX != null && anchor.toY != null) ? "true" : "false";
            const animateHomeGuide = homeGuide && !reducedMotion;
            const originX = animateHomeGuide ? root.clientWidth * 0.5 : targetX;
            const originY = animateHomeGuide ? root.clientHeight * 0.5 : targetY;
            const homeMotionPending = animateHomeGuide && homeGuideAnimationStep !== step.id;
            const follow = !homeGuide && !placementControl && guideWasVisible && !wasHidden;
            gesture.classList.toggle("is-following", follow);
            if (homeMotionPending) {
                gesture.style.transform = guideTransform(originX, originY);
            } else moveGuideTo(targetX, targetY, step.id, !reducedMotion && !cameraTracking && !placementControl);
            if (
                guideAppeared &&
                !reducedMotion &&
                !homeMotionPending &&
                typeof handImage.animate === "function"
            ) {
                handImage.animate(
                    [
                        { transform: "scale(.8)", opacity: 0.65 },
                        { transform: "scale(1.14)", opacity: 1, offset: 0.55 },
                        { transform: "scale(1)", opacity: 1 },
                    ],
                    { duration: 340, easing: "ease-out" },
                );
            }
            guidePositionStepId = step.id;
            guideX = targetX;
            guideY = targetY;
            guideWasVisible = true;
            if (homeMotionPending) {
                homeGuideAnimationStep = step.id;
                gesture.style.transform = guideTransform(targetX, targetY);
                gesture.style.opacity = "1";
                if (typeof gesture.animate === "function") {
                    const animation = gesture.animate(
                        [
                            { transform: guideTransform(originX, originY), opacity: 0 },
                            { transform: guideTransform(originX, originY), opacity: 1, offset: 0.16 },
                            { transform: guideTransform(targetX, targetY), opacity: 1 },
                        ],
                        { duration: 1100, easing: "cubic-bezier(.2,.7,.2,1)", fill: "both" },
                    );
                    homeGuideAnimation = animation;
                    animation.onfinish = () => {
                        if (homeGuideAnimation !== animation) return;
                        homeGuideAnimation = null;
                        animation.cancel();
                    };
                }
            }
            if (labeledGesture) positionGuideLabel(labelAnchor, statusDrawable);
            const direction = root.dir === "rtl" ? -1 : 1;
            const localDragX = anchor.width ? Math.min(64, anchor.width * 0.35) * direction : 0;
            const guideDx = homeGuide
                ? targetX - originX
                : (anchor.toX == null ? targetX + localDragX : anchor.toX) - targetX;
            const guideDy = homeGuide
                ? targetY - originY
                : (anchor.toY == null ? targetY : anchor.toY) - targetY;
            gesture.style.setProperty("--guide-dx", guideDx + "px");
            gesture.style.setProperty("--guide-dy", guideDy + "px");
        } else if (statusDrawable) {
            gesture.classList.remove("is-following");
            const cameraTracking = anchor.cameraTracked === true;
            gesture.classList.toggle("is-camera-following", cameraTracking);
            delete gesture.dataset.gesture;
            delete gesture.dataset.zoomMode;
            delete gesture.dataset.guideTarget;
            delete gesture.dataset.guidePath;
            moveGuideTo(anchor.x, anchor.y, step.id, !reducedMotion && !cameraTracking);
            guideWasVisible = true;
            positionGuideLabel(anchor, true);
        } else {
            if (guideMoveAnimation) guideMoveAnimation.cancel();
            guideMoveAnimation = null;
            gesture.classList.remove("is-following");
            gesture.classList.remove("is-camera-following", "is-status");
            guideWasVisible = false;
            guidePositionStepId = null;
        }
    }
    function click(event: MouseEvent) {
        event.stopPropagation();
        if (!model) return;
        const targetEl = event.target as Element | null;
        if (targetEl && targetEl.closest(".sow-story__host-figure")) {
            if (model.step && model.step.host && model.step.host.interactive === true) {
                event.preventDefault();
                triggerHostPoke(model.step.host);
            }
            return;
        }
        const button = targetEl && targetEl.closest("button");
        if (!button || !root.contains(button)) return;
        event.preventDefault();
        if (event.timeStamp - lastAction < 220) return;
        lastAction = event.timeStamp;
        if (button.hasAttribute("data-story-choice")) {
            choices.querySelector(".is-chosen")?.classList.remove("is-chosen");
            button.classList.add("is-chosen");
            options.onChoice(button.dataset.storyChoice);
        }
        else if (button.hasAttribute("data-story-continue")) {
            const nextEpisodeId = model.step && model.step.type === "end" ? model.step.next_episode_id : null;
            if (nextEpisodeId && options.onContinueNext) options.onContinueNext(String(nextEpisodeId));
            else options.onContinue();
        }
        else if (button.hasAttribute("data-story-focus") && options.onFocus) options.onFocus();
        else if (button.hasAttribute("data-story-dismiss") || button.hasAttribute("data-story-guide-skip"))
            dismissDialog();
    }
    function outsideClick(event: MouseEvent) {
        const target = event.target as Element;
        if (
            !model ||
            root.hidden ||
            !model.paused ||
            !root.classList.contains("is-modal") ||
            root.contains(target)
        )
            return;
        const control =
            target.closest &&
            target.closest(
                "button, a[href], input:not([type='hidden']), select, textarea, [role='button'], [data-command], [data-map-action]",
            );
        if (control) return;
        event.preventDefault();
        event.stopPropagation();
        if (event.timeStamp - lastAction < 220) return;
        lastAction = event.timeStamp;
        if (model.step.type === "choice" || (model.step.type === "end" && model.step.next_episode_id)) {
            triggerNudge();
            return;
        }
        // An outside tap acts as Continue only where Continue is on screen.
        if (!dialog.hidden && !footer.hidden) options.onContinue();
    }
    function stop(event: Event) {
        event.stopPropagation();
    }
    function keys(event: KeyboardEvent) {
        if (!model || root.hidden) return;
        if (model.paused) event.stopPropagation();
        if (event.repeat) return;
        if (event.key === "Escape" && (options.onDismiss || options.onContinue)) {
            event.preventDefault();
            if (options.guideSkipLabel) event.stopPropagation();
            dismissDialog();
        } else if (
            event.key === "Tab" &&
            model.paused &&
            ["scene", "choice", "end"].includes(model.step.type)
        ) {
            const buttons = Array.from(dialog.querySelectorAll("button") as NodeListOf<HTMLButtonElement>)
                .filter((button) => !button.hidden && !button.closest("[hidden]"))
                .sort(
                    (a, b) =>
                        Number(a.hasAttribute("data-story-dismiss")) -
                        Number(b.hasAttribute("data-story-dismiss")),
                );
            const index = buttons.indexOf(doc.activeElement as HTMLButtonElement);
            const next = event.shiftKey
                ? index <= 0
                    ? buttons.length - 1
                    : index - 1
                : (index + 1) % buttons.length;
            event.preventDefault();
            if (buttons.length) buttons[next].focus();
            else dialog.focus({ preventScroll: true });
        } else if (
            (event.key === "Enter" || event.key === " ") &&
            doc.activeElement === dialog &&
            !footer.hidden
        ) {
            event.preventDefault();
            continueButton.click();
        }
    }
    root.addEventListener("click", click);
    doc.addEventListener("click", outsideClick, true);
    view?.addEventListener("resize", handleViewportResize, { passive: true });
    ["pointerdown", "pointerup", "touchstart", "touchend", "wheel"].forEach((type) =>
        root.addEventListener(type, stop, { passive: true }),
    );
    root.addEventListener("keydown", keys as EventListener);
    function repositionGuide(x: number, y: number): boolean {
        if (!guideWasVisible || gesture.hidden || gesture.classList.contains("is-exiting") || !model || root.hidden) return false;
        if (!Number.isFinite(x) || !Number.isFinite(y)) return false;
        if (x === guideX && y === guideY) return true;
        gesture.style.transform = guideTransform(x, y);
        gesture.dataset.handFlip = String(x + 64 > root.clientWidth);
        guideX = x;
        guideY = y;
        if (!gestureLabel.hidden) {
            positionGuideLabel({ x, y }, gesture.classList.contains("is-status"));
        }
        return true;
    }
    function showGoldLoan(text: string) {
        if (destroyed || !text) return;
        if (goldLoanTimer) {
            clearTimeout(goldLoanTimer);
            goldLoanTimer = 0;
        }
        goldLoanText = text;
        goldLoanUntil = Date.now() + 1450;
        const reducedMotion = reducedMotionActive();
        // Her loan line is a line like any other: same bubble, pose and pop.
        if (model && !isModalStep(model.step) && !root.hidden && root.classList.contains("has-host"))
            render(model, lastRenderContext);
        const goldBadge = doc.querySelector<HTMLElement>(".sow-hud__nameplate-stat--gold");
        if (!reducedMotion && goldBadge && typeof goldBadge.animate === "function") {
            goldBadge.animate(
                [
                    { transform: "scale(1)", filter: "brightness(1)" },
                    { transform: "scale(1.16)", filter: "brightness(1.55)", offset: 0.25 },
                    { transform: "scale(1.04)", filter: "brightness(1.25)", offset: 0.65 },
                    { transform: "scale(1)", filter: "brightness(1)" },
                ],
                { duration: 950, easing: "cubic-bezier(0.22, 1, 0.36, 1)" },
            );
        }
        goldLoanTimer = setTimeout(() => {
            goldLoanTimer = 0;
            goldLoanText = "";
            goldLoanUntil = 0;
            if (!destroyed && !root.hidden && model) {
                render(model, lastRenderContext);
            }
        }, 1450);
    }
    return {
        render,
        celebrateSchool,
        showGoldLoan,
        repositionGuide,
        destroy() {
            releaseFocus();
            cancelScheduledPortraitPanelSync();
            detachPortraitPanelObservers();
            clearHomeGuideAnimation();
            clearCelebrationTimers();
            clearHostState();
            resetBubbleState(handBubbleState);
            stopPlacementControlLoop();
            focusPanel.destroy();
            if (hostBackdrop) {
                hostBackdrop.remove();
                hostBackdrop = null;
            }
            clearNudge();
            clearGuideMetric();
            destroyed = true;
            portraitRequestId++;
            portraitCache.clear();
            reportedPortraitFailures.clear();
            if (portraitObserver) portraitObserver.disconnect();
            root.removeEventListener("click", click);
            root.removeEventListener("keydown", keys as EventListener);
            doc.removeEventListener("click", outsideClick, true);
            view?.removeEventListener("resize", handleViewportResize);
            ["pointerdown", "pointerup", "touchstart", "touchend", "wheel"].forEach((type) =>
                root.removeEventListener(type, stop),
            );
            root.replaceChildren();
            root.classList.remove("sow-story", "is-modal", "is-touch-lite");
            root.hidden = true;
        },
    };
}
const api: CampaignViewApi = {
    mount,
    isCompactViewport,
    compactGuideMetric,
    resolveUiTarget,
    resolveUiAnchor,
    resolveUiRangeAnchor,
    resolveUiRangeGuideAnchor,
};
host.SOWCampaignView = api;
export default api;
