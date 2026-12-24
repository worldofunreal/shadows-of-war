import { asset, root } from "./main_menu.core.ts";
import type { CampaignView } from "./campaign/types.ts";

// The menu owns the next action. The campaign view owns the hand, iris,
// host poses, speech, motion settings and handoff between live controls.
let layer: HTMLElement | undefined;
let view: CampaignView | undefined;
let owner: string | undefined;
let target: HTMLElement | undefined;
let lastFrame = "";
const definition = { episode_id: "menu", steps: [] };

export function hideMenuCue(source: string) {
    if (owner !== source) return;
    target?.classList.remove("sow-tutorial-guide-target");
    target = undefined;
    owner = undefined;
    lastFrame = "";
    view?.render(null);
}

export function showMenuCue(
    source: string, id: string, action: HTMLElement, speech: string, pose: string,
    focus = action, panel?: HTMLElement,
) {
    if (!layer || !view) {
        layer = document.createElement("div");
        layer.className = "sow-menu-guide";
        layer.hidden = true;
        root.appendChild(layer);
        view = window.SOWCampaignView.mount(layer, {
            asset,
            translate: (key) => SOW_t(key),
            reducedMotion: () => root.dataset.reducedMotion === "true",
        });
    }
    if (!layer.isConnected) root.appendChild(layer);
    if (target !== focus) {
        target?.classList.remove("sow-tutorial-guide-target");
        target = focus;
        lastFrame = "";
    }
    owner = source;
    if (!focus.classList.contains("sow-tutorial-guide-target")) focus.classList.add("sow-tutorial-guide-target");
    const anchor = window.SOWCampaignView.resolveUiAnchor(action, action === focus ? null : focus);
    const reducedMotion = root.dataset.reducedMotion === "true";
    const frame = [id, speech, pose, reducedMotion, root.clientWidth, root.clientHeight,
        anchor.x, anchor.y, anchor.width, anchor.height, anchor.spotlightX, anchor.spotlightY,
        anchor.spotlightWidth, anchor.spotlightHeight].join("|");
    if (frame === lastFrame && (!panel || panel.parentElement === layer)) return;
    lastFrame = frame;
    layer.classList.toggle("is-low-target", anchor.y > root.clientHeight * .58);
    layer.classList.toggle("at-bottom", anchor.y > root.clientHeight - 68);
    view.render({
        definition, waiting: false, paused: false, choices: [], progress: { current: 0, target: 1 },
        step: {
            id, type: "guide", dim_outside: true,
            guide: { kind: "ui", target: id, gesture: "tap", show_label: false },
            trigger: { type: "ui", action: id },
            host: speech ? {
                sprite: "six_sky_" + pose, side: "auto",
                idle: pose === "pointing" ? "point_bob" : pose === "celebrate" ? "cheer" : "breathe",
            } : undefined,
        },
    }, {
        anchor: { ...anchor, control: action, dimOutside: true, cameraTracked: true },
        hostCalloutOverride: speech, hideObjective: true, reducedMotion,
    });
    // The opt-out explanation sits above the iris and below its own hand.
    if (panel && panel.parentElement !== layer) layer.appendChild(panel);
}
