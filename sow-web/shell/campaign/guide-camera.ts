import { guideFocus, guidePolicy, guideZoom } from "./rules.ts";
import type { CampaignRecord, CampaignStep } from "./types.ts";
import type { TutorialAnchor } from "./tutorial-guides.ts";

export interface GuideFrame {
    key: string;
    phase: "pending" | "moving" | "settling" | "settled" | "interrupted" | "lost" | "invalidated";
    visited: boolean;
    lostAt: number;
    releaseAt: number;
    settleAt: number;
    sentAt: number;
    attempts: number;
    completedMoves: number;
}

// Objectives already shown: attack hands, and the Tower or Camp of the bomb lessons.
// The camera takes the player there once, never back.
const shownOnce = new Set<string>();

// Ancient through Future, indexed by the live council Era. Territory is an area:
// use its square root for the extra viewing distance, capped at 25% wider.
const conquestScale = [1, .93, .85, .75, .65, .45, .35, .25];

export function guideSubject(step: CampaignStep, anchor: TutorialAnchor, hud: CampaignRecord) {
    const { camera = {}, facts } = hud.tutorial;
    const policy = guidePolicy(step, anchor);
    const target = step.guide?.target;
    const zoomMode = guideZoom(step, anchor);
    const building = zoomMode === "building";
    const ship = zoomMode === "fleet";
    const expand = zoomMode === "frontier";
    const scale = Math.max(0.01, Number(camera.scale) || 1);
    const width = camera.width / scale;
    const height = camera.height / scale;
    const x = anchor.x, y = anchor.y;
    // Reserve space for the nameplate, rail, dock and finger-sized cutout.
    const margin = Math.min(64, width * .15);
    // Controls can cover even the center of the viewport, e.g. a sheet in landscape.
    const inset = anchor.round ? Math.max(24, Number(anchor.width || 0) / 2) : 24;
    const inside = !anchor.offscreen && x >= inset && y >= inset && x <= width - inset && y <= height - inset;
    const covered = inside && typeof document !== "undefined" && document.elementsFromPoint?.(x, y)
        .some(el => !el.closest("#sow-story") && el.closest(
            "button, [role=button], input, .sow-hud__sheet, .sow-era, .sow-policies, #sow-hud-map-menu, " +
            "#sow-hud-placement-panel, #sow-hud-operations, #sow-hud-nameplate, #sow-hud-inbox, #sow-hud-transfer",
        ));
    const visible = inside && !covered && x >= margin && x <= width - margin &&
        y >= Math.min(108, height * .22) && y <= height - Math.min(106, height * .22);
    const centered = visible && Math.abs(x - width / 2) <= width * .28 &&
        Math.abs(y - height / 2) <= height * .28;
    const tracked = visible && Math.abs(x - width / 2) <= width * .36 &&
        Math.abs(y - height / 2) <= height * .36;
    const floor = Number(facts?.camera_zoom_floor) || .01;
    const ceiling = Math.max(floor, Number(facts?.camera_zoom_ceiling) || Infinity);
    const opening = Math.max(floor, Number(facts?.camera_zoom_start) || 1);
    let strike = Math.max(floor, Math.min(floor * 2.2, .75));
    // At a clamped edge, zooming in moves the City clear of the HUD. Elsewhere
    // leave room for the rival's nameplate. The tap target takes priority.
    const city = step.camera?.to === "nuke_target" ||
        (target === "nuke_target_city" && step.trigger?.type === "nuke")
        ? hud.tutorial.nuke_target_city : null;
    if (city?.edge_distance) {
        const [dx, dy] = city.plate_distance || [0, 0];
        const [ex, ey] = city.edge_distance;
        const vertical = Math.min(108, height * .22);
        const fit = Math.min((width / 2 - margin) / Math.max(1, dx),
            (height / 2 - vertical) / Math.max(1, dy)) * scale;
        const clear = Math.max((margin + 8) / Math.max(1, ex),
            (vertical + 8) / Math.max(1, ey)) * scale;
        strike = Math.max(floor, clear, Math.min(strike, fit));
    }
    // `camera.pull_out`: end at most that far out from the zoom-in lesson's scale; never zooms in.
    const pull = Number(step.camera?.pull_out) || 0;
    const strikeMin = Math.max(floor, strike * 0.88);
    const strikeMax = Math.max(strike * 1.3, strike + 0.4);
    const attack = Boolean(anchor.conquestWhileWaiting || anchor.landTarget ||
        ["assault", "expand", "target_action"].includes(String(target)));
    const conquest = attack && !anchor.mover && anchor.guideState !== "story" &&
        guideFocus(step) !== "navigation" && (expand || zoomMode === "territory") && !pull;
    const eraScale = conquestScale[hud.era?.index] ?? 1;
    const territory = Math.max(0, Number(facts?.territory_percent) || 0);
    const conquestMax = opening * eraScale / (1 + Math.min(.25, Math.sqrt(territory) * .1));
    const [min, max] = conquest ? [floor, conquestMax]
        : pull ? [0, (Number(facts?.camera_zoom_target) || 10) * pull]
        : building ? [camera.build_zoom || 0, ceiling]
        : ship || expand ? [10, Math.max(10, opening)]
        : zoomMode === "strike" ? [strikeMin, strikeMax]
        : zoomMode === "territory" || zoomMode === "crossing" ? [opening, Math.max(opening, 10)]
        : [floor, ceiling];
    const zoom = Math.max(floor, Math.min(ceiling, Math.max(min, Math.min(max, camera.zoom))));
    const readable = Boolean(anchor.mover) || !Number.isFinite(zoom) || Math.abs(camera.zoom - zoom) <= Math.max(0.05, zoom * 0.05);
    // Track the entity, not a changing projection or the cell under a moving ship.
    const identity = anchor.subjectId ?? (building && !hud.building_placement
        ? anchor.worldX + "," + anchor.worldY
        : step.trigger?.target || step.marker?.target || target);
    // Who is attacked, not which tile: the frontier tile changes with every conquest.
    const enemy = anchor.landTarget === "expand" || target === "expand" ? "free"
        : (!anchor.landTarget && (step.trigger?.target || step.marker?.target)) || hud.tutorial.assault_owner;
    // Manual conquest keeps the player's center, even as the hand switches enemies.
    const zoomOnly = conquest && (policy === "manual" || visible);
    const key = conquest && policy === "manual"
        ? [hud.tutorial.campaign_session_id, step.id, "manual"].join(":")
        : attack
        ? [hud.tutorial.campaign_session_id, step.id, "attack", enemy].join(":")
        : [hud.tutorial.campaign_session_id, step.id, policy, anchor.mover || target, identity, anchor.guideState,
            hud.building_placement?.kind].join(":");
    const once = attack || (["upgrade_building", "upgrade_structure"].includes(String(target)) &&
        ["Tower", "MilitaryCamp"].includes(String(step.trigger?.kind)) && guideFocus(step) === "nuclear");
    return { key, attack, zoomOnly, once, policy, building, ship, expand, visible, centered, readable, tracked, zoom,
        onScreen: !anchor.offscreen && x >= 0 && y >= 0 && x <= width && y <= height };
}

export function newFrame(key: string): GuideFrame {
    return { key, phase: "pending", visited: false, lostAt: 0, releaseAt: 0, settleAt: 0,
        sentAt: 0, attempts: 0, completedMoves: 0 };
}

/** Projection is the acknowledgement. Sending, canceling or completing a shot alone
 * cannot make a map action available. Always re-evaluate after input and interrupts. */
export function advanceFrame(
    frame: GuideFrame, subject: ReturnType<typeof guideSubject>, now: number,
    busy: boolean, moving: boolean,
): boolean {
    if (frame.phase === "invalidated") return false;
    // The player took over after the move was sent or with the target in view: it counts as shown.
    if (subject.once && busy && (frame.attempts || frame.visited)) shownOnce.add(frame.key);
    if (busy) {
        frame.phase = "interrupted";
        frame.releaseAt = frame.lostAt = 0;
        frame.settleAt = frame.sentAt = frame.attempts = frame.completedMoves = 0;
        return false;
    }
    if (frame.phase === "interrupted" && !frame.releaseAt) frame.releaseAt = now + 650;
    if (moving) {
        frame.phase = "moving";
        frame.sentAt = frame.settleAt = 0;
        return false;
    }
    if (frame.phase === "moving" && frame.attempts) frame.completedMoves++;
    if (subject.once && (shownOnce.has(frame.key) || frame.completedMoves > 0 ||
        (subject.zoomOnly ? subject.readable || frame.visited :
            subject.visible && (subject.attack || subject.readable)))) {
        // In view from the start, the camera keeps its one trip for when the target moves off by itself.
        if (frame.completedMoves > 0) shownOnce.add(frame.key);
        frame.lostAt = frame.sentAt = frame.settleAt = 0;
        frame.phase = "settled";
        frame.visited = true;
        return false;
    }
    const retained = frame.visited && !frame.lostAt && (subject.policy !== "track" || subject.tracked);
    // A dispatch alone cannot relax the arrival zone. After two complete movements the
    // camera is as close as the map edge lets it get: accept the target anywhere on screen,
    // even under the HUD. Each move locks the player's input, so retrying forever freezes the lesson.
    const arrived = (subject.readable && (subject.centered || (subject.visible &&
        (retained || frame.completedMoves > 0 || subject.policy === "frontier")))) ||
        (subject.onScreen && frame.completedMoves >= 2);
    if (arrived) {
        frame.lostAt = frame.sentAt = 0;
        if (frame.phase !== "settled") {
            frame.phase = "settling";
            frame.settleAt ||= now + 150;
            if (frame.settleAt > now) return false;
        }
        if (subject.visible) frame.attempts = frame.completedMoves = 0;
        frame.phase = "settled";
        frame.visited = true;
        return false;
    }
    frame.settleAt = 0;
    frame.lostAt ||= now;
    frame.phase = frame.visited ? "lost" : "pending";
    const retryAt = frame.sentAt ? frame.sentAt + Math.min(2000, 320 * frame.attempts) : 0;
    const due = Math.max(frame.releaseAt, frame.lostAt + (frame.visited ? 250 : 0), retryAt);
    if (due > now) return false;
    return true;
}
