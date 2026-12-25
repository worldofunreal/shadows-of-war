import { stepDimsOutside, BUILDING_METRIC_KINDS, BUILDING_PANEL_TARGETS, BUILDING_PICK_TARGETS, guideFocus } from "./rules.ts";
import type {
    CampaignDefinition,
    CampaignMachine,
    CampaignMachineView,
    CampaignRecord,
    CampaignStep,
} from "./types.ts";

export const TUTORIAL_HOVER_RADIUS = 72;

export type TutorialAnchor = CampaignRecord & {
    x: number;
    y: number;
    offscreen?: boolean;
    cameraTracked?: boolean;
    subjectId?: string | number;
    /** The map building the hand asks to tap; it glows (`set_tutorial_building_glow`). */
    buildingId?: number;
    worldX?: number;
    worldY?: number;
    toX?: number;
    toY?: number;
};

export type TutorialRenderContext = CampaignRecord & {
    anchor: CampaignRecord | null;
    reducedMotion: boolean;
    direction: string;
    zoomMode?: string;
    hintOverride?: string;
    hostCalloutOverride?: string;
    hintValues?: Record<string, string>;
    gestureHint?: string;
    gestureHintAlways?: boolean;
    gestureLabel?: string;
    gestureOverride?: string;
    forceGestureText?: boolean;
    guideMetric?: {
        text?: string;
        kind?: string;
        mode?: string;
        current?: number;
        target?: number;
        direction?: string;
        label?: string;
    };
    territoryProgress?: {
        current: number;
        target: number;
    };
    statusOnly?: boolean;
    statusLabel?: string;
    deferFocus?: boolean;
};

interface TutorialGuideState {
    episodeId: string | null;
    definition: CampaignDefinition | null;
    latestHud: CampaignRecord | null;
    machine: CampaignMachine | null;
    guidedScrollStepId: string | null;
    guidedControl: HTMLElement | null;
    guidedAmountControls: HTMLElement[];
}

interface TutorialGuideDependencies {
    window: Window;
    document: Document;
    runtime: TutorialGuideState;
    tr(key: string, values?: Record<string, unknown>): string;
    hasText(key: string): boolean;
    stepTextKey(step: CampaignStep, suffix: string): string;
    zoomMode(): "pinch" | "trackpad" | "wheel";
}

// Markers that name whoever the game picks, not a campaign faction.
const PICKED_PLAYER_FACTS: Record<string, string> = {
    nuke_target: "nuke_target_player_id",
    pan_target: "pan_target_player_id",
    boat_target: "boat_target_player_id",
};

export function createTutorialGuides(dependencies: TutorialGuideDependencies) {
    const { window, document, runtime, tr, hasText, stepTextKey, zoomMode } =
        dependencies;
    const HOVER_TARGET_RADIUS = TUTORIAL_HOVER_RADIUS;
    const CITY_MOVE_SETTLE_MS = 220;
    // `tutorial.campaign_conquer_wait_<phase>_<variant>`: three variants, one per wait in turn.
    const WAIT_VARIANTS = 3;
    // Her pose for each of those lines, by what it says.
    const WAIT_POSES: Record<string, string[]> = {
        start: ["presenting", "pointing", "shrug"],
        half: ["thinking", "scheming", "presenting"],
        almost: ["scheming", "celebrate", "pointing"],
    };
    let waitLines: { stepId?: string; count: number } = { count: -1 };
    const WAIT_HINT_INTERVAL_MS = 12000;
    let rotatingWaitHint: { stepId?: string; since: number } = { since: 0 };
    const DEPLOY_SPOT_ROTATION_MS = 2400;
    let deploySpotRotation: {
        stepId: string;
        nextAt: number;
        nextIndex: number;
        worldX: number | null;
        worldY: number | null;
    } = { stepId: "", nextAt: 0, nextIndex: 0, worldX: null, worldY: null };
    let cityPreviewOriginTile: number | null = null;
    let cityPreviewLastTile: number | null = null;
    let cityPreviewMovedAt = 0;
    let cityPreviewStage: "drag" | "nudge" | "confirm" = "drag";
    let cityPreviewNudgeClicked = false;
    let cityPreviewListenerAttached = false;
    const ensureCityNudgeListener = () => {
        if (cityPreviewListenerAttached) return;
        cityPreviewListenerAttached = true;
        document.addEventListener(
            "click",
            (event) => {
                const target = event.target as Element | null;
                if (target?.closest?.("#sow-hud-placement-overlay [data-placement-nudge]")) {
                    cityPreviewNudgeClicked = true;
                    cityPreviewMovedAt = Date.now();
                }
            },
            true,
        );
    };
    const resetCityPreviewState = () => {
        cityPreviewOriginTile = null;
        cityPreviewLastTile = null;
        cityPreviewMovedAt = 0;
        cityPreviewStage = "drag";
        cityPreviewNudgeClicked = false;
    };

    function targetPlayer(step: CampaignRecord | null, hud: CampaignRecord | null | undefined) {
        // A target list is worked in order, so its current target is the marker's.
        const target =
            step &&
            (Array.isArray(step.trigger?.targets)
                ? markerTargetFor(step as CampaignStep)
                : (step.trigger && step.trigger.target) || (step.marker && step.marker.target));
        const players = (hud && hud.players) || [];
        if (Object.hasOwn(PICKED_PLAYER_FACTS, target)) {
            const id = Number(hud?.tutorial?.facts?.[PICKED_PLAYER_FACTS[target]]);
            return Number.isSafeInteger(id) && id > 0
                ? players.find((player: CampaignRecord) => Number(player && player.id) === id) || null
                : null;
        }
        // A hero outside the roster is named `player_<id>` once the boats sail at it.
        const unnamedId = /^player_(\d+)$/.exec(String(target))?.[1];
        if (unnamedId)
            return players.find((player: CampaignRecord) => Number(player && player.id) === Number(unnamedId)) || null;
        return (
            players.find(function (player: CampaignRecord) {
                return player && (target === "player" ? player.is_me : player.campaign_faction_id === target);
            }) || null
        );
    }

    function targetMapMenuOpen(step: CampaignStep, hud: CampaignRecord | null | undefined) {
        const target = targetPlayer(step, hud),
            menu = hud && hud.map_menu;
        return Boolean(
            target &&
            menu &&
            menu.open &&
            menu.view === "radial" &&
            Number(menu.target_player_id) === Number(target.id),
        );
    }

    function cameraTargetDistance(step: CampaignStep, hud: CampaignRecord | null) {
        const player = targetPlayer(step, hud),
            camera = (hud && hud.tutorial && hud.tutorial.camera) || {};
        const zoom = Number(camera.zoom),
            width = Number(camera.width),
            height = Number(camera.height);
        const boardYScale =
            Number.isFinite(Number(camera.board_y_scale)) && Number(camera.board_y_scale) > 0
                ? Number(camera.board_y_scale)
                : 1;
        if (
            !player ||
            !Number.isFinite(Number(player.centroid_x)) ||
            !Number.isFinite(Number(player.centroid_y)) ||
            !Number.isFinite(zoom) ||
            zoom <= 0 ||
            !Number.isFinite(width) ||
            !Number.isFinite(height)
        )
            return null;
        const centerX = (width * 0.5 - Number(camera.x || 0)) / zoom;
        const centerY = (height * 0.5 - Number(camera.y || 0)) / (zoom * boardYScale);
        return Math.hypot(Number(player.centroid_x) - centerX, Number(player.centroid_y) - centerY);
    }

    function cameraTargetAnchor(
        step: CampaignRecord,
        hud: CampaignRecord | null | undefined,
    ): TutorialAnchor | null {
        const player = targetPlayer(step, hud),
            tutorial = (hud && hud.tutorial) || {},
            camera = tutorial.camera || {};
        // Reuse the client's projected nameplate when targeting the active marker so tabletop tilt
        // and elevation never report an on-screen hero as offscreen.
        const plate = tutorial.target_nameplate;
        if (
            player &&
            plate &&
            Number(plate.player_id) === Number(player.id) &&
            typeof plate.offscreen === "boolean" &&
            Number.isFinite(Number(plate.x)) &&
            Number.isFinite(Number(plate.y))
        ) {
            return {
                ...mapGuideAnchor(plate)!,
                subjectId: player.id,
            };
        }
        const zoom = Number(camera.zoom),
            scale = Math.max(Number(camera.scale) || 1, 0.01);
        const boardYScale =
            Number.isFinite(Number(camera.board_y_scale)) && Number(camera.board_y_scale) > 0
                ? Number(camera.board_y_scale)
                : 1;
        const width = Number(camera.width) / scale,
            height = Number(camera.height) / scale;
        if (
            !player ||
            !Number.isFinite(Number(player.centroid_x)) ||
            !Number.isFinite(Number(player.centroid_y)) ||
            !Number.isFinite(zoom) ||
            zoom <= 0 ||
            !Number.isFinite(width) ||
            !Number.isFinite(height)
        )
            return null;
        const x = (Number(camera.x || 0) + Number(player.centroid_x) * zoom) / scale;
        const y = (Number(camera.y || 0) + Number(player.centroid_y) * boardYScale * zoom) / scale;
        const margin = Math.min(80, Math.max(24, Math.min(width, height) * 0.35));
        return {
            x: Math.max(margin, Math.min(width - margin, x)),
            y: Math.max(margin, Math.min(height - margin, y)),
            offscreen: x < 0 || x > width || y < 0 || y > height,
            subjectId: player.id,
            worldX: Number(player.centroid_x) + .5,
            worldY: Number(player.centroid_y) + .5,
        };
    }

    function metricText(key: string, values: CampaignRecord) {
        let text = tr(key);
        Object.keys(values).forEach(function (name) {
            text = text.replace(new RegExp("\\{" + name + "\\}", "g"), String(values[name]));
        });
        return text;
    }

    function anchorWorld(point: CampaignRecord | null | undefined): { worldX?: number; worldY?: number } {
        const worldX = Number(point?.world_x);
        const worldY = Number(point?.world_y);
        return Number.isFinite(worldX) && Number.isFinite(worldY) ? { worldX, worldY } : {};
    }

    function targetNameplate(tutorial: CampaignRecord): TutorialAnchor | null {
        const target = tutorial.target_nameplate;
        return target &&
            !target.offscreen &&
            Number.isFinite(Number(target.x)) &&
            Number.isFinite(Number(target.y))
            ? mapGuideAnchor(target)
            : null;
    }

    // The guide's nameplate unless it is the player's own: an attack never points at your own land.
    function enemyNameplate(
        tutorial: CampaignRecord,
        hud: CampaignRecord | null | undefined,
    ): TutorialAnchor | null {
        const plate = targetNameplate(tutorial);
        const me = campaignPlayer(hud || null, "player");
        const id = Number(tutorial.target_nameplate?.player_id);
        const player = hud?.players?.find((p: CampaignRecord) => Number(p.id) === id);
        if (id === Number(me?.id) || player?.is_allied || player?.is_alive === false ||
            id !== Number(tutorial.assault_owner)) return null;
        return plate;
    }

    function playerAnchor(tutorial: CampaignRecord): TutorialAnchor | null {
        const player = tutorial.player;
        return player && Number.isFinite(Number(player.x)) && Number.isFinite(Number(player.y))
            ? { x: Number(player.x), y: Number(player.y), offscreen: player.offscreen, ...anchorWorld(player), cameraTracked: true }
            : null;
    }

    /** "Click the City": the building by name, so it is found in a cluster. */
    function tapBuildingLabel(kind: unknown, zoomMode: string | undefined) {
        const noun = "tutorial.hand_building_" +
            String(kind || "").replace(/([a-z])([A-Z])/g, "$1_$2").toLowerCase();
        return hasText(noun)
            ? tr("tutorial.hand_" + (zoomMode === "pinch" ? "tap" : "click") + "_building", { building: tr(noun) })
            : "";
    }

    function mapGuideAnchor(point: CampaignRecord | null | undefined): TutorialAnchor | null {
        return point && Number.isFinite(point.x) && Number.isFinite(point.y)
            ? {
                  x: point.x,
                  y: point.y,
                  offscreen: point.offscreen,
                  subjectId: point.id ?? point.player_id ?? point.fleet_id ??
                      (point.tile_idx != null ? [point.owner_id, point.city_id, point.tile_idx].join("/") : undefined),
                  ...(point.building_id != null ? { buildingId: Number(point.building_id) } : {}),
                  ...anchorWorld(point),
                  cameraTracked: true,
              }
            : null;
    }

    // The native follow camera (`follow_tutorial_mover`) keeps the warship framed in its lessons,
    // so the guide never sends its own camera moves for the ship or the water next to it.
    // Hand hopping between equally good map points ("here… or here"): deployment and warship moves.
    function rotatingSpotAnchor(step: CampaignStep, tutorial: CampaignRecord, list: unknown): TutorialAnchor | null {
        const spots = Array.isArray(list) ? list : [];
        const now = Date.now();
        if (deploySpotRotation.stepId !== step.id) {
            deploySpotRotation = {
                stepId: step.id,
                nextAt: 0,
                nextIndex: 0,
                worldX: null,
                worldY: null,
            };
        }
        const validSpots = spots.filter((spot: CampaignRecord) =>
            Number.isFinite(Number(spot?.world_x)) &&
            Number.isFinite(Number(spot?.world_y)),
        );
        if (now >= deploySpotRotation.nextAt && validSpots.length > 0) {
            let index = deploySpotRotation.nextIndex % validSpots.length;
            const previousWorldX = deploySpotRotation.worldX;
            const previousWorldY = deploySpotRotation.worldY;
            if (previousWorldX !== null && previousWorldY !== null && validSpots.length > 1) {
                const previousTile = `${Math.floor(previousWorldX)}:${Math.floor(previousWorldY)}`;
                for (let offset = 0; offset < validSpots.length; offset++) {
                    const candidateIndex = (index + offset) % validSpots.length;
                    const candidate = validSpots[candidateIndex];
                    const candidateTile =
                        `${Math.floor(Number(candidate.world_x))}:` +
                        `${Math.floor(Number(candidate.world_y))}`;
                    if (candidateTile !== previousTile) {
                        index = candidateIndex;
                        break;
                    }
                }
            }
            const spot = validSpots[index];
            deploySpotRotation = {
                stepId: step.id,
                nextAt: now + DEPLOY_SPOT_ROTATION_MS,
                nextIndex: index + 1,
                worldX: Number(spot.world_x),
                worldY: Number(spot.world_y),
            };
        } else if (now >= deploySpotRotation.nextAt && deploySpotRotation.worldX !== null) {
            deploySpotRotation.nextAt = now + DEPLOY_SPOT_ROTATION_MS;
        }
        const camera = tutorial.camera || {};
        const scale = Math.max(Number(camera.scale) || 1, 0.01);
        const zoom = Number(camera.zoom);
        const boardYScale =
            Number.isFinite(Number(camera.board_y_scale)) && Number(camera.board_y_scale) > 0
                ? Number(camera.board_y_scale)
                : 1;
        const width = Number(camera.width) / scale;
        const height = Number(camera.height) / scale;
        if (
            deploySpotRotation.worldX !== null &&
            deploySpotRotation.worldY !== null &&
            Number.isFinite(zoom) &&
            zoom > 0 &&
            Number.isFinite(width) &&
            width > 0 &&
            Number.isFinite(height) && height > 0
        ) {
            const rawX =
                (Number(camera.x || 0) + deploySpotRotation.worldX * zoom) / scale;
            const rawY =
                (Number(camera.y || 0) +
                    deploySpotRotation.worldY * boardYScale * zoom) /
                scale;
            const margin = Math.max(12, Math.min(width, height, 32));
            const maxX = Math.max(margin, width - margin);
            const maxY = Math.max(margin, height - margin);
            return {
                x: Math.max(margin, Math.min(maxX, rawX)),
                y: Math.max(margin, Math.min(maxY, rawY)),
                offscreen: rawX < 0 || rawX > width || rawY < 0 || rawY > height,
                worldX: deploySpotRotation.worldX,
                worldY: deploySpotRotation.worldY,
            };
        }
        return null;
    }

    function warshipAnchor(point: CampaignRecord | null | undefined): TutorialAnchor | null {
        const anchor = mapGuideAnchor(point);
        return anchor && { ...anchor, mover: "warship" };
    }

    // Shared conquest hand for `deploy_ffa_dominate` and long `structure_level` waits:
    // points only at an onscreen enemy or free land target, never yanking the camera.
    function conquestGuideAnchor(
        tutorial: CampaignRecord,
        hud: CampaignRecord | null | undefined,
        allowOffscreen = false,
    ): TutorialAnchor | null {
        const plate = enemyNameplate(tutorial, hud);
        if (plate && !plate.offscreen) return { ...plate, landTarget: "attack" };
        const owner = hud?.players?.find((p: CampaignRecord) => Number(p.id) === Number(tutorial.assault_owner));
        const assault = owner?.is_allied || owner?.is_me || owner?.is_alive === false
            ? null : mapGuideAnchor(tutorial.assault);
        if (assault && !assault.offscreen) return { ...assault, landTarget: "attack" };
        const expand = mapGuideAnchor(tutorial.expand);
        if (expand && !expand.offscreen) return { ...expand, landTarget: "expand" };
        if (!allowOffscreen) return null;
        // A wait with nothing to hit on screen: point at the border target anyway so the camera
        // goes to it (the guide focus moves for any off-screen anchor) and follows it as it changes.
        if (assault) return { ...assault, landTarget: "attack" };
        if (expand) return { ...expand, landTarget: "expand" };
        return null;
    }

    function constructionAnchor(
        step: CampaignStep,
        hud: CampaignRecord | null | undefined,
        kind: string,
    ): TutorialAnchor | null {
        const placement = hud?.building_placement;
        const tutorial = hud?.tutorial || {};
        const controlAnchor = (control: HTMLElement | null, instruction: string, scrollKey?: string) => {
            if (!control || control.matches(":disabled") || !control.getClientRects().length) return null;
            if (scrollKey) revealGuidedUiTarget(step, control, scrollKey);
            return { ...window.SOWCampaignView.resolveUiAnchor(control), control, instruction };
        };
        const placementPanel = "#sow-hud-placement-overlay:not(.hidden) #sow-hud-placement-panel";
        if (!placement || !step.guide?.teach_placement) {
            resetCityPreviewState();
        }
        if (placement) {
            if (placement.pending) return null;
            if (placement.kind !== kind)
                return controlAnchor(
                    document.querySelector<HTMLElement>(`${placementPanel} [data-placement-action="cancel"]`),
                    tr("lobbies.cancel"),
                );
            if (placement.can_confirm) {
                if (step.guide?.teach_placement && kind === "City") {
                    ensureCityNudgeListener();
                    const tileRaw = Number(placement.tile_idx);
                    const validTile = Number.isFinite(tileRaw);
                    const now = Date.now();
                    if (validTile) {
                        if (cityPreviewOriginTile === null) {
                            cityPreviewOriginTile = tileRaw;
                            cityPreviewLastTile = tileRaw;
                        } else if (cityPreviewLastTile === null || tileRaw !== cityPreviewLastTile) {
                            cityPreviewLastTile = tileRaw;
                            cityPreviewMovedAt = now;
                        }
                    }
                    const moved = validTile && cityPreviewOriginTile !== null && tileRaw !== cityPreviewOriginTile;
                    const pendingMove = cityPreviewNudgeClicked || moved;
                    if (cityPreviewStage === "drag" || cityPreviewStage === "nudge") {
                        if (pendingMove) {
                            const elapsed = cityPreviewMovedAt > 0 ? now - cityPreviewMovedAt : 0;
                            if (elapsed >= CITY_MOVE_SETTLE_MS) {
                                if (cityPreviewStage === "drag" && !cityPreviewNudgeClicked) {
                                    cityPreviewStage = "nudge";
                                    cityPreviewOriginTile = validTile ? tileRaw : null;
                                } else {
                                    cityPreviewStage = "confirm";
                                }
                                cityPreviewNudgeClicked = false;
                                cityPreviewMovedAt = 0;
                            }
                        }
                    }
                    const measurePlacementArrows = () => {
                        const arrows = Array.from(
                            document.querySelectorAll<HTMLElement>(
                                "#sow-hud-placement-overlay:not(.hidden) [data-placement-nudge]:not(:disabled)",
                            ),
                        ).filter((el) => el.getClientRects().length > 0);
                        if (!arrows.length) return null;
                        let minL = Infinity,
                            minT = Infinity,
                            maxR = -Infinity,
                            maxB = -Infinity;
                        for (const el of arrows) {
                            const r = el.getBoundingClientRect();
                            minL = Math.min(minL, r.left);
                            minT = Math.min(minT, r.top);
                            maxR = Math.max(maxR, r.right);
                            maxB = Math.max(maxB, r.bottom);
                        }
                        return {
                            arrows,
                            centerX: (minL + maxR) / 2,
                            centerY: (minT + maxB) / 2,
                            width: Math.max(48, maxR - minL + 8),
                            height: Math.max(48, maxB - minT + 8),
                        };
                    };
                    if (cityPreviewStage === "drag") {
                        const preview = mapGuideAnchor({
                            x: placement.anchor_x,
                            y: placement.anchor_y,
                            world_x: placement.world_x,
                            world_y: placement.world_y,
                        });
                        const bounds = measurePlacementArrows();
                        if (preview || bounds) {
                            const cx = bounds ? bounds.centerX : preview!.x;
                            const cy = bounds ? bounds.centerY : preview!.y;
                            return {
                                ...(preview || { x: cx, y: cy }),
                                x: cx,
                                y: cy,
                                spotlightX: cx,
                                spotlightY: cy,
                                width: 84,
                                height: 84,
                                cameraTracked: true,
                                dimOutside: false,
                                gesture: "drag",
                                cityStage: "drag",
                                instruction: hasText("tutorial.campaign_deploy_ffa_city_drag_label")
                                    ? tr("tutorial.campaign_deploy_ffa_city_drag_label")
                                    : tr("hud.build_placement"),
                            };
                        }
                    }
                    if (cityPreviewStage === "nudge") {
                        const bounds = measurePlacementArrows();
                        if (bounds) {
                            const rightArrow =
                                bounds.arrows.find((el) => el.dataset.placementNudge === "right") ||
                                bounds.arrows[0];
                            const base = window.SOWCampaignView.resolveUiAnchor(rightArrow);
                            return {
                                ...base,
                                spotlightX: bounds.centerX,
                                spotlightY: bounds.centerY,
                                spotlightWidth: bounds.width,
                                spotlightHeight: bounds.height,
                                cameraTracked: true,
                                dimOutside: true,
                                control: rightArrow,
                                gesture: "tap",
                                cityStage: "nudge",
                                instruction: hasText("tutorial.campaign_deploy_ffa_city_nudge_label")
                                    ? tr("tutorial.campaign_deploy_ffa_city_nudge_label")
                                    : tr("hud.build_placement"),
                            };
                        }
                    }
                    const confirmAnchor = controlAnchor(
                        document.querySelector<HTMLElement>(`${placementPanel} [data-placement-action="confirm"]`),
                        tr("hud.build_confirm"),
                    );
                    return confirmAnchor && { ...confirmAnchor, gesture: "tap", cityStage: "confirm" };
                }
                return controlAnchor(
                    document.querySelector<HTMLElement>(`${placementPanel} [data-placement-action="confirm"]`),
                    tr("hud.build_confirm"),
                );
            }
            const site = mapGuideAnchor(tutorial.build_site);
            if (site && !site.offscreen) return { ...site, instruction: tr("hud.build_placement") };
            // Only a coastal City lesson reports an off-screen site: point the way to the coast.
            if (site) return { ...site, instruction: tr("tutorial.campaign_deploy_ffa_recover_hint") };
            const preview = mapGuideAnchor({
                x: placement.anchor_x,
                y: placement.anchor_y,
                world_x: placement.world_x,
                world_y: placement.world_y,
            });
            return preview && { ...preview, instruction: tr("hud.build_placement_help") };
        }

        const cityDock = () => controlAnchor(
            window.SOWCampaignView.resolveUiTarget("dock_city", document),
            step.guide.target === "dock_city" ? tr(step.title_key) : tr("hud.map_action_city"),
            step.id + ":city-dock",
        );
        if (kind === "City") return cityDock();

        const menu = hud?.map_menu;
        const siteState = tutorial.district_sites?.[kind] || null;
        const siteStatus = typeof siteState?.status === "string" ? siteState.status : "";
        const targetCityRaw =
            siteState?.city ?? (kind === "Port" ? tutorial.port_city : tutorial.district_city || tutorial.upgrade_buildings?.City);
        const targetCityId = Number(targetCityRaw?.id);
        const cityDockFallback = (guideState: string, hintOverride?: string) => {
            const dock = cityDock();
            return dock ? { ...dock, guideState, ...(hintOverride ? { hintOverride, instruction: hintOverride } : {}) } : null;
        };
        const upgradeCardAction = (card: HTMLElement | null, reason: string) => {
            const upgradeBtn = card?.querySelector<HTMLElement>('[data-map-action="upgrade_structure"]');
            if (upgradeBtn && !upgradeBtn.matches(":disabled") && upgradeBtn.getClientRects().length > 0) {
                return {
                    ...window.SOWCampaignView.resolveUiAnchor(upgradeBtn),
                    control: upgradeBtn,
                    guideState: "upgrade_city_for_cap",
                    instruction: reason,
                    hintOverride: reason,
                };
            }
            return card
                ? {
                      ...window.SOWCampaignView.resolveUiAnchor(card),
                      waiting: true,
                      dimOutside: false,
                      guideState: "blocked",
                      instruction: reason,
                      hintOverride: reason,
                  }
                : null;
        };
        if (menu?.open && menu.view === "building_details") {
            const card = document.querySelector<HTMLElement>(
                "#sow-hud-map-menu.is-building-card:not(.hidden):not(.is-closing)",
            );
            // A district built under a lower/full City hits that City's cap,
            // and a Port needs the City whose coverage reaches legal shore.
            const wrongCity =
                menu.building?.kind === "City" &&
                Number.isFinite(targetCityId) &&
                Number(menu.building.building_id) !== targetCityId;
            if (menu.building?.kind === "City" && !wrongCity) {
                const district = card?.querySelector<HTMLElement>(`[data-select-district="${kind}"]`);
                const name = district?.querySelector("[data-district-name]")?.textContent;
                const button = controlAnchor(district ?? null, name || tr(step.title_key), step.id + ":" + menu.session);
                if (button) return { ...button, guideState: "pick_district" };
                const option = menu.building.district_options?.find((option: CampaignRecord) => option.kind === kind);
                if (option?.at_limit || siteStatus === "at_limit") {
                    const action = upgradeCardAction(card, tr("hud.build_city_district_limit"));
                    if (action) return action;
                }
                if (option?.coast_required) {
                    const reason = tr("hud.build_coast_required");
                    return card
                        ? {
                              ...window.SOWCampaignView.resolveUiAnchor(card),
                              waiting: true,
                              dimOutside: false,
                              guideState: "blocked",
                              instruction: reason,
                              hintOverride: reason,
                          }
                        : null;
                }
                if (card && district) {
                    const reason = tr("hud.action_unavailable");
                    return {
                        ...window.SOWCampaignView.resolveUiAnchor(card),
                        waiting: true,
                        dimOutside: false,
                        guideState: "blocked",
                        instruction: reason,
                        hintOverride: reason,
                    };
                }
            }
        }

        if (siteStatus === "needs_coast_city") {
            return cityDockFallback("needs_coast_city", tr("tutorial.campaign_deploy_ffa_coast_city_place_hint"));
        }
        if (siteStatus === "city_building") {
            const buildingCity = mapGuideAnchor(tutorial.upgrading_buildings?.City);
            const reason = tr("hud.building_in_progress");
            return {
                ...(buildingCity || fallbackAnchor(step, tutorial) || { x: 0, y: 0 }),
                waiting: true,
                dimOutside: false,
                guideState: "waiting_city",
                instruction: reason,
                hintOverride: reason,
            };
        }
        if (siteStatus === "no_site") {
            const reason = tr("hud.build_coast_required");
            return {
                ...(fallbackAnchor(step, tutorial) || { x: 0, y: 0 }),
                waiting: true,
                dimOutside: false,
                guideState: "blocked",
                instruction: reason,
                hintOverride: reason,
            };
        }
        const city = mapGuideAnchor(targetCityRaw);
        if (siteStatus === "at_limit" && city) {
            const reason = tr("hud.build_city_district_limit");
            return {
                ...city,
                dimOutside: false,
                guideState: "upgrade_city_for_cap",
                instruction: reason,
                hintOverride: reason,
            };
        }
        if (city) {
            const instruction = city.offscreen
                ? "tutorial.campaign_deploy_ffa_recover_hint"
                : zoomMode() === "pinch"
                  ? "tutorial.campaign_practice_tap_city"
                  : "tutorial.campaign_practice_click_city";
            const text = tr(instruction);
            const otherCityOpen =
                menu?.open &&
                menu.view === "building_details" &&
                menu.building?.kind === "City" &&
                Number.isFinite(targetCityId) &&
                Number(menu.building.building_id) !== targetCityId;
            return {
                ...city,
                guideState: "open_target_city",
                instruction: text,
                ...(otherCityOpen ? { dimOutside: false, hintOverride: text } : {}),
            };
        }
        return cityDockFallback("no_city");
    }

    function fallbackAnchor(step: CampaignStep, tutorial: CampaignRecord): TutorialAnchor | null {
        // An attack with no enemy on the border has nothing to point at: show no hand, never the player's land.
        if (step.guide?.kind === "world" && step.guide.target === "assault") return null;
        const target = step.marker?.target || step.trigger?.target || step.trigger?.recipient;
        if (target && target !== "player") {
            const targetAnchor = targetNameplate(tutorial);
            if (targetAnchor) return targetAnchor;
            // Off screen, the target still gets the anchor: the hand points the way and the camera
            // goes there, instead of the guide landing on the player's own land.
            if (tutorial.target_nameplate?.offscreen === true) {
                const away = mapGuideAnchor(tutorial.target_nameplate);
                if (away && Number.isFinite(Number(away.worldX))) return away;
            }
        }
        return target && target !== "player" ? null : playerAnchor(tutorial) || targetNameplate(tutorial);
    }


    function renderContext(
        step: CampaignStep,
        hud: CampaignRecord | null,
        anchor: CampaignRecord | null,
        machineView: CampaignMachineView,
    ) {
        const tutorial = (hud && hud.tutorial) || {};
        const context: TutorialRenderContext = {
            anchor: anchor,
            players: (hud && hud.players) || [],
            facts: (hud && hud.tutorial && hud.tutorial.facts) || {},
            reducedMotion: Boolean(hud && hud.settings && hud.settings.reduced_motion),
            direction: document.documentElement.dir,
        };
        // A hint can name the step's target ("Ask {name} to ally."); an unnamed target reads as a neighbor.
        const target = targetPlayer(step, hud);
        context.hintValues = {
            name: target?.name ? String(target.name) : tr("tutorial.campaign_deploy_ffa_ally_unnamed"),
        };
        if (step.trigger?.type === "camera_home" && !step.guide) context.hideObjective = true;
        if (step && step.guide) {
            context.zoomMode = zoomMode();
            const cameraCue =
                step.camera_only === true &&
                ["zoom_in", "zoom_out", "drag", "hover"].includes(step.guide.gesture);
            const facts = (hud && hud.tutorial && hud.tutorial.facts) || {};
            let hintKey = "";
            if (
                !cameraCue &&
                step.guide.kind === "ui" &&
                step.guide.target === "attack_ratio" &&
                step.trigger?.type === "ui" &&
                step.trigger.action === "attack_ratio"
            ) {
                const currentRatio = Number(hud?.attack_ratio ?? facts.attack_ratio);
                const targetRatio = Number(step.trigger.value);
                if (Number.isFinite(currentRatio) && Number.isFinite(targetRatio)) {
                    const percent = (ratio: number) =>
                        Math.round(Math.max(0, Math.min(1, ratio)) * 100) + "%";
                    // Same bar as the conquest hand, with the percentages inside.
                    const text = percent(currentRatio) + " / " + percent(targetRatio);
                    context.guideMetric = {
                        kind: "distance",
                        mode: "progress",
                        current: currentRatio * 100,
                        target: targetRatio * 100,
                        text,
                        label: text,
                    };
                }
            }
            if (!cameraCue && (step.guide.gesture === "zoom_in" || step.guide.gesture === "zoom_out")) {
                const zoomHintKey = stepTextKey(step, "_" + context.zoomMode + "_hint");
                const zoomLabelKey = stepTextKey(step, "_" + context.zoomMode + "_label");
                if (hasText(zoomHintKey)) {
                    context.hintOverride = tr(zoomHintKey);
                    context.gestureHint = context.hintOverride;
                }
                if (hasText(zoomLabelKey)) context.gestureLabel = tr(zoomLabelKey);
                const zoomTarget =
                    step.trigger && step.trigger.type === "zoom_out_complete"
                        ? window.SOWCampaign.zoomOutTarget(facts, step.trigger.value)
                        : step.trigger && step.trigger.type === "zoom_in_complete"
                          ? facts.camera_zoom_target
                          : null;
                if (
                    zoomTarget != null &&
                    Number.isFinite(Number(zoomTarget)) &&
                    Number.isFinite(Number(facts.camera_zoom))
                ) {
                    context.guideMetric = {
                        current: Number(facts.camera_zoom),
                        target: Number(zoomTarget),
                        direction: step.guide.gesture === "zoom_in" ? "min" : "max",
                    };
                }
            } else if (["drag", "hover"].includes(step.guide.gesture)) {
                if (!cameraCue)
                    hintKey = stepTextKey(
                        step,
                        "_" + (context.zoomMode === "pinch" ? "mobile" : "desktop") + "_hint",
                    );
                if (
                    step.trigger &&
                    step.trigger.type === "camera_target" &&
                    Number.isFinite(Number(step.trigger.distance))
                ) {
                    const progressKey = stepTextKey(step, "_progress");
                    if (
                        step.trigger.target === "pan_target" &&
                        Number.isFinite(Number(facts.camera_pan_tiles)) &&
                        Number(facts.camera_pan_goal_tiles) > 0
                    ) {
                        const goal = Math.ceil(Number(facts.camera_pan_goal_tiles));
                        const current = Math.min(goal, Math.floor(Number(facts.camera_pan_tiles)));
                        context.guideMetric = {
                            kind: "distance",
                            mode: "progress",
                            current,
                            target: goal,
                            label: hasText(progressKey)
                                ? metricText(progressKey, {
                                      current,
                                      target: goal,
                                  })
                                : `${current} / ${goal}`,
                        };
                    } else {
                        const distance = cameraTargetDistance(step, hud);
                        const cameraTargetRadius = Number(facts.camera_target_radius);
                        const targetRadius =
                            Number.isFinite(cameraTargetRadius) && cameraTargetRadius > 0
                                ? Math.min(cameraTargetRadius, Number(step.trigger.distance))
                                : Number(step.trigger.distance);
                        if (distance !== null && Number.isFinite(distance)) {
                            const currentDistance = Math.ceil(distance),
                                targetDistance = Math.ceil(targetRadius);
                            context.guideMetric = {
                                kind: "distance",
                                current: currentDistance,
                                target: targetDistance,
                                label: hasText(progressKey)
                                    ? metricText(progressKey, {
                                          current: currentDistance,
                                          target: targetDistance,
                                      })
                                    : "",
                            };
                        }
                    }
                }
            }
            if (step.guide.gesture === "tap" && step.guide.show_label !== false) {
                const expansionResumed =
                    step.paused_action === "expand_once_then_resume" &&
                    machineView &&
                    machineView.paused_action == null;
                const actionSuffix = expansionResumed
                    ? "_continue_action"
                    : context.zoomMode === "pinch"
                      ? "_mobile_action"
                      : "_desktop_action";
                // A step's own `_action` label names what the tap does, on every platform; the
                // desktop/mobile pair overrides it, and the generic "Click here" family is last.
                const actionKey = hasText(stepTextKey(step, actionSuffix))
                    ? stepTextKey(step, actionSuffix)
                    : stepTextKey(step, "_action");
                const dynamicFactionAction =
                    step.guide.kind === "world" &&
                    ["target_action", "nameplate", "player", "expand"].includes(step.guide.target) &&
                    step.trigger &&
                    ["attack", "contact", "defeated", "eliminated"].includes(step.trigger.type) &&
                    !Boolean(
                        (step.trigger?.target || step.marker?.target) &&
                        ((Array.isArray(facts?.live_allies) &&
                            facts.live_allies.includes(step.trigger?.target || step.marker?.target)) ||
                            targetPlayer(step, hud)?.is_allied),
                    );
                // A player walling off the target is attacked, so it reads as an attack.
                const actionMode = tutorial.target_action_mode === "attack_path"
                    ? "attack"
                    : ["attack", "expand"].includes(tutorial.target_action_mode)
                      ? tutorial.target_action_mode
                      : null;
                const action = (dynamicFactionAction && actionMode) || window.SOWCampaign.guideAction(step);
                const fallbackKey =
                    action === "interact"
                        ? "tutorial.hand_" + (context.zoomMode === "pinch" ? "tap" : "click")
                        : "tutorial.hand_" +
                          (context.zoomMode === "pinch" ? "tap" : "click") +
                          "_" +
                          action;
                // The hand may point to neutral land or a blocker on the way to the marked enemy.
                const approaching = dynamicFactionAction && step.trigger?.type === "eliminated" &&
                    tutorial.target_action_mode !== "attack";
                context.gestureLabel =
                    !approaching && hasText(actionKey)
                        ? tr(actionKey)
                        : step.guide.kind === "ui" && step.guide.target === "hud_council_close"
                          ? tr("menu.close")
                          : step.guide.target === "upgrade_building" && tapBuildingLabel(step.trigger?.kind, context.zoomMode)
                            ? tapBuildingLabel(step.trigger?.kind, context.zoomMode)
                          : hasText(fallbackKey)
                            ? tr(fallbackKey)
                            : hasText(step.title_key)
                              ? tr(step.title_key)
                              : "";
            }
            // A counted expansion: Six Sky reacts to every tap (`_tap_<n>`, `_tap_last`) and the bar fills.
            const taps = machineView && machineView.progress;
            if (
                ((step.paused_action === "expand_once_then_resume" && step.trigger?.type === "territory") ||
                    step.trigger?.type === "attack" || step.trigger?.type === "tribes_eaten") &&
                taps &&
                (Number(taps.target) > 1 ||
                    hasText(stepTextKey(step, "_desktop_last_action")))
            ) {
                const target = Math.ceil(Number(taps.target));
                const current = Math.min(target, Math.floor(Number(taps.current)));
                if (target > 1)
                    context.guideMetric = {
                        kind: "distance",
                        mode: "progress",
                        current,
                        target,
                        label: `${current} / ${target}`,
                    };
                const tapKey = stepTextKey(step, current >= target - 1 ? "_tap_last" : "_tap_" + current);
                if (current > 0 && hasText(tapKey)) context.hintOverride = tr(tapKey);
                // The hand names the next tap: first "click to expand", then "again", then "one last time".
                const handKey = stepTextKey(
                    step,
                    (context.zoomMode === "pinch" ? "_mobile" : "_desktop") +
                        (current > 0 && current >= target - 1
                            ? "_last_action"
                            : current > 0
                              ? "_repeat_action"
                              : "_action"),
                );
                if ((current > 0 || target === 1) && hasText(handKey)) context.gestureLabel = tr(handKey);
            }
            if (step.trigger && step.trigger.type === "ui" && step.trigger.action === "map_menu_open") {
                context.gestureOverride = context.zoomMode === "pinch" ? "hold" : "tap";
            }
            if (hintKey && hasText(hintKey)) {
                context.hintOverride = tr(hintKey);
                if (["drag", "hover"].includes(step.guide.gesture))
                    context.gestureHint = context.hintOverride;
            }
            // Desktop only: a step may name its keyboard shortcut.
            const keysHintKey = stepTextKey(step, "_desktop_hint");
            if (context.zoomMode !== "pinch" && hasText(keysHintKey)) context.hintOverride = tr(keysHintKey);
            if (step.guide?.target === "deploy_timer") {
                const secs = Number(hud?.spawn_timer_secs);
                if (Number.isFinite(secs)) {
                    // The closing line starts ~0.35 s earlier (was 1.2 s), so it stays readable.
                    const phaseKey =
                        secs <= 1.55
                            ? "tutorial.campaign_deploy_ffa_countdown_0_hint"
                            : secs <= 5.5
                              ? "tutorial.campaign_deploy_ffa_countdown_5_hint"
                              : secs <= 10.5
                                ? "tutorial.campaign_deploy_ffa_countdown_10_hint"
                                : "";
                    if (phaseKey && hasText(phaseKey)) {
                        context.hintOverride = tr(phaseKey);
                        context.gestureHint = context.hintOverride;
                    }
                }
            }
            const cityStage = context.anchor?.cityStage;
            if (step.guide?.teach_placement && (cityStage === "drag" || cityStage === "nudge" || cityStage === "confirm")) {
                if (cityStage === "drag") {
                    context.gestureOverride = "drag";
                    context.gestureLabel = tr("tutorial.campaign_deploy_ffa_city_drag_label");
                    context.hintOverride = tr("tutorial.campaign_deploy_ffa_city_drag_hint");
                    context.gestureHint = context.hintOverride;
                    context.hostSpriteOverride = "six_sky_pointing";
                    context.hostIdleOverride = "point_bob";
                } else if (cityStage === "nudge") {
                    context.gestureOverride = "tap";
                    context.gestureLabel = tr("tutorial.campaign_deploy_ffa_city_nudge_label");
                    context.hintOverride = tr("tutorial.campaign_deploy_ffa_city_nudge_hint");
                    context.gestureHint = context.hintOverride;
                    context.hostSpriteOverride = "six_sky_pointing";
                    context.hostIdleOverride = "point_bob";
                } else {
                    context.gestureOverride = "tap";
                    context.gestureLabel = tr("hud.build_confirm");
                    context.hintOverride = tr("tutorial.campaign_deploy_ffa_city_confirm_hint");
                    context.gestureHint = "";
                    context.hostSpriteOverride = "six_sky_celebrate";
                    context.hostIdleOverride = "cheer";
                }
            }
        }
        if (step && step.guide?.kind === "ui" && step.guide.target === "deploy_timer") {
            context.statusOnly = true;
            context.statusLabel = tr(step.hint_key || step.title_key);
        } else if (step && step.type === "objective") {
        }
        if (!step.camera_only && anchor?.offscreen && !anchor.closePanel && !anchor.waiting && !anchor.keepLabel) {
            context.gestureLabel = tr("tutorial.campaign_deploy_ffa_recover_hint");
            // Direction only. The director decides when the cue can be shown.
            context.gestureOverride = "hover";
            context.forceGestureText = true;
            context.statusOnly = false;
        } else if (anchor?.waiting) {
            context.statusOnly = true;
            context.statusLabel = anchor.instruction;
            if (anchor.hintOverride) {
                context.hintOverride = anchor.hintOverride;
                context.gestureHint = anchor.hintOverride;
            }
        } else if (anchor?.closePanel || anchor?.instruction) {
            context.statusOnly = false;
            context.gestureLabel = anchor.closePanel ? tr("menu.close") : anchor.instruction;
            context.gestureOverride =
                anchor.offscreen && !anchor.closePanel && !anchor.keepLabel ? "hover" : anchor.gesture || "tap";
            context.forceGestureText = true;
            if (anchor.closePanel) {
                context.hintOverride = context.gestureLabel;
            } else if (anchor.hintOverride) {
                context.hintOverride = anchor.hintOverride;
                context.gestureHint = anchor.hintOverride;
            }
        }
        // Until the border touches the target there is nothing to Conquer yet: `<hint>_reach_hint` says how to get there.
        const reachKey = typeof step?.hint_key === "string" ? step.hint_key.replace(/_hint$/, "_reach_hint") : "";
        const reachRole = step?.trigger?.target;
        if (
            reachKey !== step?.hint_key &&
            hasText(reachKey) &&
            typeof reachRole === "string" &&
            !(context.facts?.bordering_faction_ids || []).includes(reachRole) &&
            !(context.facts?.eliminated_faction_ids || []).includes(reachRole)
        ) {
            context.hintOverride = tr(reachKey);
            context.gestureHint = context.hintOverride;
        }
        if (context.anchor?.conquestWhileWaiting === true) {
            const targetPct = Number(runtime.definition?.settings?.victory_territory_percent) || 25;
            const curPct = Math.max(0, Math.min(100, Number(context.facts.territory_percent || 0)));
            context.territoryProgress = {
                current: curPct,
                target: targetPct,
            };
            // Each wait takes the next variant; the phase follows the real construction progress.
            if (waitLines.stepId !== step?.id) waitLines = { stepId: step?.id, count: waitLines.count + 1 };
            const busy = tutorial.upgrading_buildings?.[step?.trigger?.kind || "City"];
            const progress = Number(busy?.progress) || 0;
            // "Almost done" only on the last level the step asks for.
            const lastLevel = Number(busy?.level || 0) + 1 >= Number(step?.trigger?.value || 0);
            const phase = progress >= 0.75 && lastLevel ? "almost" : progress >= 0.4 ? "half" : "start";
            const variant = waitLines.count % WAIT_VARIANTS;
            context.hintOverride = tr(`tutorial.campaign_conquer_wait_${phase}_${variant}`);
            context.hostSpriteOverride = "six_sky_" + WAIT_POSES[phase][variant];
            // The hand flips between on-screen and off-screen as the camera follows the target; keep the line steady.
            context.gestureHintAlways = true;
            const verb = context.anchor.landTarget === "expand" ? "expand" : "attack";
            const tap = context.zoomMode === "pinch" ? "tap" : "click";
            context.gestureLabel = tr(`tutorial.hand_${tap}_${verb}`);
            const pctText = `${curPct.toFixed(1).replace(/\.0$/, "")}% / ${Math.ceil(targetPct)}%`;
            context.guideMetric = {
                kind: "distance",
                mode: "progress",
                current: curPct,
                target: targetPct,
                text: pctText,
                label: pctText,
            };
        }
        const waitHintKeys = Array.isArray(step?.wait_hint_keys)
            ? step.wait_hint_keys.filter((key: unknown) => typeof key === "string" && key.length > 0)
            : [];
        if (waitHintKeys.length > 0 && context.anchor) {
            if (rotatingWaitHint.stepId !== step.id)
                rotatingWaitHint = { stepId: step.id, since: Date.now() };
            const waitedMs = Date.now() - rotatingWaitHint.since;
            const slice = Math.floor(waitedMs / WAIT_HINT_INTERVAL_MS);
            context.hostCalloutOverride = tr(waitHintKeys[slice % waitHintKeys.length]);
        }
        return context;
    }

    function panelCloseAnchor(panel: Element | null | undefined): TutorialAnchor | null {
        const control = panel?.querySelector<HTMLElement>(
            ".sow-hud__close-btn, .sow-policies__close, .sow-hud__ring-hub",
        );
        if (!control?.getClientRects().length || control.closest(".is-closing")) return null;
        return { ...window.SOWCampaignView.resolveUiAnchor(control), control, closePanel: true };
    }

    function anchorFor(
        step: CampaignStep,
        hud: CampaignRecord | null | undefined,
        guideFacts?: CampaignRecord,
    ): TutorialAnchor | null {
        const menu = hud?.map_menu;
        if (["attack", "defeated", "alliance_broken"].includes(step?.trigger?.type) && hud?.betrayal) {
            const target = targetPlayer(step, hud);
            const confirm = document.querySelector<HTMLElement>(
                '#sow-hud-betrayal-modal [data-command="confirm_betrayal"]',
            );
            if (
                target &&
                Number(hud.betrayal.ally_id) === Number(target.id) &&
                confirm?.getClientRects().length &&
                window.SOWCampaignView &&
                typeof window.SOWCampaignView.resolveUiAnchor === "function"
            )
                return {
                    ...window.SOWCampaignView.resolveUiAnchor(confirm),
                    control: confirm,
                    instruction: tr("tutorial.campaign_deploy_ffa_betrayal_attack_title"),
                };
        }
        const adaptive = runtime.episodeId === "deploy_ffa";
        const guide = step.guide?.target;
        const tutorial = (hud && hud.tutorial) || {};
        if (step.trigger?.type === "emote" && step.guide?.kind === "ui") {
            const player = step.marker?.target && step.marker.target !== "player"
                ? cameraTargetAnchor(step, hud) : playerAnchor(tutorial);
            if (!player) return fallbackAnchor(step, tutorial);
            const cooldown = Number(hud?.emote_cooldown_seconds || 0);
            const menu = document.querySelector<HTMLElement>(
                "#sow-hud-map-menu:not(.hidden):not(.is-closing)",
            );
            const emoteSelector = window.SOWCampaign?.UI_TARGETS?.[step.guide.target];
            const emote = emoteSelector ? menu?.querySelector<HTMLElement>(emoteSelector.replace("#sow-hud-map-menu ", "")) : null;
            if (cooldown > 0 || hud?.emote_locked || emote?.matches(":disabled")) {
                return {
                    ...player,
                    waiting: true,
                    instruction: tr("tutorial.campaign_deploy_ffa_emote_wait_hint"),
                };
            }
            if (!menu || !hud?.map_menu?.open) {
                return {
                    ...player,
                    instruction: tr("tutorial.campaign_deploy_ffa_emote_open_hint"),
                };
            }
            if (emote && emote.getClientRects().length > 0 && window.SOWCampaignView?.resolveUiAnchor) {
                return {
                    ...window.SOWCampaignView.resolveUiAnchor(emote),
                    control: emote,
                    instruction: tr(step.hint_key || step.title_key),
                };
            }
            const group = menu.querySelector<HTMLElement>('[data-map-group="emote"]');
            if (group?.getClientRects().length && !group.matches(":disabled, [aria-disabled=true]") && window.SOWCampaignView?.resolveUiAnchor) {
                return {
                    ...window.SOWCampaignView.resolveUiAnchor(group),
                    control: group,
                    instruction: tr("tutorial.campaign_deploy_ffa_emote_group_hint"),
                };
            }
            return {
                ...player,
                instruction: tr("tutorial.campaign_deploy_ffa_emote_open_hint"),
            };
        }
        if (adaptive && hud?.building_placement && guide !== "build_site" &&
            !(guide === "upgrade_structure" && step.paused_action === "build_until_started") && !hud.building_placement.pending) {
            const cancel = document.querySelector<HTMLElement>(
                '#sow-hud-placement-overlay:not(.hidden) #sow-hud-placement-panel [data-placement-action="cancel"]',
            );
            if (cancel?.getClientRects().length)
                return { ...window.SOWCampaignView.resolveUiAnchor(cancel), control: cancel, instruction: tr("lobbies.cancel") };
        }
        if (
            !adaptive &&
            step?.trigger?.type === "building_selected" &&
            menu?.view === "building_details" &&
            String(menu.building?.kind || "") === String(step.trigger.kind || "")
        ) {
            // The selected building already satisfies this guide step. Let the
            // campaign advance instead of treating its open details panel as a blocker.
            return null;
        }
        let anchor = resolveAnchorFor(step, hud, guideFacts);
        if (
            anchor &&
            !anchor.closePanel &&
            !anchor.waiting &&
            !anchor.offscreen &&
            // Only a step that asks for a tap may be redirected to a panel's close button.
            // Objectives that just wait (a ship under way, a City rising) must keep waiting.
            step?.guide &&
            // Passive construction progress needs no input behind a panel.
            !(step.trigger?.type === "structure_level" && step.guide.target === "upgrade_building") &&
            (adaptive || (step?.guide && (step.guide.kind === "world" || step.guide.kind === "ui") &&
                (step.guide.target !== "upgrade_structure" || anchor.control))) &&
            document.elementFromPoint &&
            document.querySelector(".sow-hud__sheet:not(.hidden), .sow-policies:not(.hidden), .sow-era:not(.hidden)")
        ) {
            const blocker = document.elementFromPoint(anchor.x, anchor.y);
            const panel = blocker?.closest<HTMLElement>(".sow-hud__sheet, .sow-policies, .sow-era");
            const uiSelector =
                step.guide?.kind === "ui"
                    ? window.SOWCampaign?.UI_TARGETS?.[step.guide.target]
                    : step.guide?.kind === "world" && step.guide.target === "upgrade_structure"
                      ? window.SOWCampaign?.UI_TARGETS?.upgrade_structure
                    : null;
            const intendedUiTarget = anchor.control || (uiSelector
                ? document.querySelector<HTMLElement>(uiSelector)
                : null);
            if (!intendedUiTarget || !panel?.contains(intendedUiTarget))
                anchor = panelCloseAnchor(panel) ?? anchor;
        }
        if (anchor?.control && (anchor.control.matches(":disabled, [aria-disabled=true]") ||
            !anchor.control.isConnected || !anchor.control.getClientRects().length)) return null;
        if (anchor?.offscreen) anchor.dimOutside = false;
        // Every button gets the focus. A level goal is world-guided, so it dims only while its
        // upgrade button is there to tap, never during the construction wait.
        const tapsUpgrade = step?.guide?.target === "upgrade_structure" && step.dim_outside !== false &&
            Boolean(anchor?.control);
        if (anchor && step && (stepDimsOutside(step) || tapsUpgrade) && anchor.dimOutside !== false && !anchor.waiting) {
            anchor.dimOutside = true;
            if (!Number.isFinite(Number(anchor.width))) {
                // A building on the map gets a round cutout; a panel control keeps its own frame.
                anchor.width = 92;
                anchor.height = 92;
                anchor.round = true;
            }
        }
        return anchor;
    }

    function resolveAnchorFor(
        step: CampaignStep,
        hud: CampaignRecord | null | undefined,
        guideFacts?: CampaignRecord,
    ): TutorialAnchor | null {
        if (!step) return null;
        const tutorial = (hud && hud.tutorial) || {};
        const triggerType = step.trigger && step.trigger.type;
        if (!step.guide) {
            if (step.type !== "objective") return null;
            const markerTarget = step.marker?.target || step.trigger?.target || step.trigger?.recipient;
            if (markerTarget && markerTarget !== "player") {
                const targetAnchor = targetNameplate(tutorial);
                if (targetAnchor) return targetAnchor;
            }
            if (triggerType === "incoming_nuke_landed") {
                const missile = mapGuideAnchor(tutorial.active_nuke);
                return missile && { ...missile, mover: "missile", waiting: true, instruction: tr(step.title_key) };
            }
            if (triggerType === "warship_built") {
                // The warship comes out of the Port, so the wait points there.
                const port = mapGuideAnchor(tutorial.upgrade_buildings?.Port);
                return port;
            }
            if (triggerType === "warship_arrived") {
                // The ship is sailing to the chosen water; the wait follows it. A wait is
                // never a "close the panel" instruction: patrol closes the sheet by itself.
                const ship = warshipAnchor(tutorial.warship);
                return ship
                    ? {
                          ...ship,
                          waiting: true,
                          instruction: tr(step.hint_key || step.title_key),
                      }
                    : null;
            }
            if (triggerType === "port_site") {
                // The coastal City is still rising; the wait points at it.
                const city = mapGuideAnchor(tutorial.upgrading_buildings?.City) || mapGuideAnchor(tutorial.port_city);
                if (city) return city;
            }
            if (triggerType === "structure_level") {
                const buildingNames: Record<string, string> = { city_level: "City", port_level: "Port" };
                const passiveKind = step.trigger.kind || buildingNames[String(triggerType)];
                const passiveBuilding =
                    tutorial.upgrading_buildings && tutorial.upgrading_buildings[passiveKind];
                if (
                    passiveBuilding &&
                    Number.isFinite(Number(passiveBuilding.x)) &&
                    Number.isFinite(Number(passiveBuilding.y))
                ) {
                    return { x: Number(passiveBuilding.x), y: Number(passiveBuilding.y) };
                }
            }
            return fallbackAnchor(step, tutorial);
        }
        const guide = step.guide;
        if (guide.kind === "world" && guide.target === "assault" && guideFocus(step) === "navigation") {
            // Naval chase: follow a boat in flight; with no border on the target, offer the next boat's shore.
            const boat = Number(tutorial.facts?.boats_in_flight || 0) > 0 ? boatAnchor(tutorial, step) : null;
            if (boat) return boat;
            const role = step.trigger?.target || markerTargetFor(step);
            const touching = Boolean(role) && (tutorial.facts?.bordering_faction_ids || []).includes(role);
            const shore = !touching && mapGuideAnchor(tutorial.landing);
            if (shore) return { ...shore, instruction: tr("tutorial.campaign_deploy_ffa_cross_finish_boat_action") };
            if (!touching) return null;
        }
        if (guide.kind === "world" && guide.target === "assault" && triggerType !== "territory") {
            if (step.trigger?.target) {
                const actor = targetPlayer(step, hud);
                if (!onMap(actor) || actor.is_allied || actor.is_me) return null;
                return cameraTargetAnchor(step, hud);
            }
            // Boudica pattern: always point at the enemy's nameplate, never a corner of its border.
            const plate = enemyNameplate(tutorial, hud);
            if (plate) return plate;
            const remote = tutorial.target_nameplate;
            const owner = step.trigger?.target ? targetPlayer(step, hud)?.id : tutorial.assault_owner;
            const enemy = hud?.players?.find((p: CampaignRecord) => Number(p.id) === Number(owner));
            if (triggerType !== "territory" && remote?.offscreen && Number(owner) === Number(remote.player_id) &&
                enemy && !enemy.is_me && !enemy.is_allied && enemy.is_alive) return mapGuideAnchor(remote);
            if (!step.trigger?.target && tutorial.assault && !enemy?.is_allied && !enemy?.is_me && enemy?.is_alive !== false)
                return mapGuideAnchor(tutorial.assault);
            if (enemy?.is_allied || enemy?.is_me || enemy?.is_alive === false) return null;
        }
        if (guide.target === "assault" && triggerType === "attack" && !step.trigger.target && !tutorial.assault) {
            // Until there is an enemy on the border, point only to free land.
            const land = mapGuideAnchor(tutorial.expand);
            return land && {
                ...land,
                instruction: tr(zoomMode() === "pinch" ? "tutorial.hand_tap_expand" : "tutorial.hand_click_expand"),
                landTarget: "expand",
            };
        }
        if (guide.target === "assault" && triggerType === "territory") {
            // Conquest finale: point only at what the current view can act on, never offscreen.
            return conquestGuideAnchor(tutorial, hud);
        }
        if (guide.kind === "world" && guide.target === "landing") {
            if (guide.radial === true) {
                // The second boat goes through the circle menu: the hand holds a shore, then taps Fleet.
                const fleetBtn = hud?.map_menu?.open
                    ? document.querySelector<HTMLElement>(
                          '#sow-hud-map-menu:not(.hidden):not(.is-closing) [data-map-action="fleet"]:not(:disabled)',
                      )
                    : null;
                if (fleetBtn && fleetBtn.getClientRects().length > 0) {
                    return {
                        ...window.SOWCampaignView.resolveUiAnchor(fleetBtn),
                        control: fleetBtn,
                        gesture: "tap",
                        instruction: tr("tutorial.campaign_deploy_ffa_cross_menu_pick_action"),
                    };
                }
                const shore = mapGuideAnchor(tutorial.landing);
                if (shore && Number(tutorial.facts?.boats_in_flight || 0) === 0) {
                    const coarse = window.matchMedia?.("(hover: none) and (pointer: coarse)")?.matches;
                    return {
                        ...shore,
                        gesture: coarse ? "hold" : "tap",
                        instruction: tr(
                            coarse
                                ? "tutorial.campaign_deploy_ffa_cross_menu_mobile_action"
                                : "tutorial.campaign_deploy_ffa_cross_menu_desktop_action",
                        ),
                    };
                }
            }
            if (Number(tutorial.facts?.boats_in_flight || 0) > 0 && tutorial.active_boat) {
                const boat = boatAnchor(tutorial, step);
                if (boat) return boat;
            }
            return mapGuideAnchor(tutorial.landing);
        }
        const fleetControl = ["fleet_order_move", "fleet_order_patrol", "warship_destination"].includes(guide.target);
        if (fleetControl && !Number(tutorial.facts?.warships_selected)) {
            const ship = warshipAnchor(tutorial.warship);
            const action = zoomMode() === "pinch" ? "tap" : "click";
            return ship && { ...ship, guideState: "select_ship",
                instruction: tr("tutorial.hand_" + action + "_select"),
                hintOverride: tr("tutorial.campaign_deploy_ffa_warship_select_hint") };
        }
        if (guide.target === "warship_destination" && !tutorial.facts?.warship_move_targeting) {
            const move = window.SOWCampaignView.resolveUiTarget("fleet_order_move", document);
            if (!move || move.matches(":disabled") || !move.getClientRects().length) return null;
            return { ...window.SOWCampaignView.resolveUiAnchor(move), control: move,
                instruction: tr("tutorial.campaign_deploy_ffa_warship_move_mode_hint") };
        }
        if (guide.target === "warship_destination") {
            const spot = rotatingSpotAnchor(step, tutorial, tutorial.warship_spots);
            if (spot) {
                const here = tr(zoomMode() === "pinch" ? "tutorial.hand_tap" : "tutorial.hand_click");
                return { ...spot, spot: true,
                    instruction: deploySpotRotation.nextIndex > 1 ? tr("tutorial.hand_or_here") : here };
            }
        }
        if (guide.kind === "world" && ["warship", "warship_destination"].includes(guide.target))
            return warshipAnchor(tutorial[guide.target]);
        if (guide.kind === "world" && guide.target === "nuke_target_city") {
            // No bomb in hand (cancelled, never picked): point back at its button.
            if (triggerType === "nuke" && hud?.selected_nuke !== step.trigger.kind) {
                const button = document.querySelector<HTMLElement>(
                    `#sow-hud-nuclear-strip [data-command="select_nuke"][data-kind="${step.trigger.kind}"]`,
                );
                if (button && !button.matches(":disabled") && button.getClientRects().length)
                    return {
                        ...window.SOWCampaignView.resolveUiAnchor(button),
                        control: button,
                        instruction: tr(zoomMode() === "pinch" ? "tutorial.hand_tap" : "tutorial.hand_click"),
                    };
            }
            // A flying nuke keeps one label, "Watch the impact", on screen or off, in flight or not.
            const watching = triggerType === "nuke_landed";
            const activeNuke = watching ? mapGuideAnchor(tutorial.active_nuke) : null;
            const anchor = activeNuke || mapGuideAnchor(tutorial.nuke_target_city);
            if (!anchor) return null;
            if (watching) {
                return { ...anchor, mover: activeNuke ? "missile" : undefined, instruction: tr(step.title_key), keepLabel: true };
            }
            const ownerId = tutorial.nuke_target_city?.owner_id;
            return {
                ...anchor,
                // Key by rival owner rather than tile_idx so centroid shifts in live play never invalidate guideFrame.
                ...(ownerId != null ? { subjectId: "nuke:" + ownerId } : {}),
                gesture: "tap",
                instruction: tr(zoomMode() === "pinch" ? "tutorial.hand_tap_nuke" : "tutorial.hand_click_nuke"),
            };
        }
        const placingStructure = guide.target === "build_site" ||
            (guide.target === "upgrade_structure" && step.paused_action === "build_until_started" &&
                hud?.building_placement);
        const buildKind = guide.kind === "ui"
            ? BUILDING_PICK_TARGETS[guide.target]
            : placingStructure ? BUILDING_METRIC_KINDS[triggerType] : null;
        if (buildKind) return constructionAnchor(step, hud, buildKind);
        const factionAction =
            step.trigger && ["attack", "contact", "alliance", "defeated", "fleet"].includes(triggerType);
        const dynamicFactionAction =
            guide.kind === "world" &&
            ["target_action", "nameplate", "player", "expand"].includes(guide.target) &&
            step.trigger &&
            ["attack", "contact", "defeated", "eliminated", "alliance_broken"].includes(triggerType);
        if (dynamicFactionAction) {
            const intended = targetPlayer(step, hud);
            if (intended && Number(intended.id) !== Number(tutorial.marker_player_id)) return null;
            const mode = tutorial.target_action_mode;
            const markedFallback = () =>
                mapGuideAnchor(tutorial.target_nameplate) || fallbackAnchor(step, tutorial);
            const targetRole = step.trigger?.target || step.marker?.target;
            const facts = guideFacts || hud?.tutorial?.facts;
            const targetIsAlly = Boolean(
                (targetRole &&
                    Array.isArray(facts?.live_allies) &&
                    facts.live_allies.includes(targetRole)) ||
                    targetPlayer(step, hud)?.is_allied,
            );
            if (targetIsAlly && triggerType !== "alliance_broken") return null;
            if (targetIsAlly) {
                const coarse = window.matchMedia?.("(hover: none) and (pointer: coarse)")?.matches;
                if (targetMapMenuOpen(step, hud)) {
                    const betrayBtn = document.querySelector<HTMLElement>(
                        '#sow-hud-map-menu:not(.hidden):not(.is-closing) [data-map-action="betray"]:not(:disabled)',
                    );
                    if (
                        betrayBtn &&
                        betrayBtn.getClientRects().length > 0 &&
                        window.SOWCampaignView &&
                        typeof window.SOWCampaignView.resolveUiAnchor === "function"
                    ) {
                        return {
                            ...window.SOWCampaignView.resolveUiAnchor(betrayBtn),
                            control: betrayBtn,
                            gesture: "tap",
                            instruction: tr("tutorial.campaign_deploy_ffa_betrayal_attack_title"),
                        };
                    }
                }
                const anchor = targetNameplate(tutorial) || markedFallback();
                if (anchor) {
                    return {
                        ...anchor,
                        gesture: coarse ? "hold" : "tap",
                        instruction: anchor.offscreen
                            ? tr("tutorial.campaign_deploy_ffa_recover_hint")
                            : tr(
                                  coarse
                                      ? "tutorial.campaign_deploy_ffa_ally_menu_mobile_action"
                                      : "tutorial.campaign_deploy_ffa_ally_menu_desktop_action",
                              ),
                    };
                }
                return null;
            }
            const targetEntity = mode === "attack" ? targetNameplate(tutorial) : null;
            if (targetEntity) return targetEntity;
            if (mode === "attack" && tutorial.target_nameplate?.offscreen) {
                return markedFallback();
            }
            const targetAction = tutorial.target_action || (mode === "expand" ? tutorial.expand : null);
            return ["attack", "expand", "attack_path"].includes(mode) &&
                targetAction &&
                Number.isFinite(Number(targetAction.x)) &&
                Number.isFinite(Number(targetAction.y))
                ? {
                      x: Number(targetAction.x),
                      y: Number(targetAction.y),
                      offscreen: Boolean(targetAction.offscreen),
                      ...anchorWorld(targetAction),
                      cameraTracked: true,
                  }
                : markedFallback();
        }
        if ((!factionAction || step.campaign_answer_request) &&
            guide.kind === "world" && guide.target === "nameplate" && (step.marker?.target || step.trigger?.target)) {
            const actor = targetPlayer(step, hud);
            if (!onMap(actor)) return null;
            const point = cameraTargetAnchor(step, hud);
            if (step.campaign_answer_request && point)
                return { ...point, waiting: true, instruction: tr(step.hint_key || step.title_key) };
            return point && step.dim_outside ? { ...point, width: 112, height: 112, round: true } : point;
        }
        if (
            guide.kind === "world" &&
            factionAction &&
            ["target_action", "nameplate", "player", "expand"].includes(guide.target)
        ) {
            if (triggerType === "alliance") return null;
            return targetNameplate(tutorial) || fallbackAnchor(step, tutorial);
        }

        if (guide.kind === "world" && guide.target === "upgrade_building") {
            const trigger = step.trigger || {};
            const buildingNames: Record<string, string> = { city_level: "City", port_level: "Port" };
            const buildingKind = trigger.kind || buildingNames[String(trigger.type)];
            if (["structure_level", "city_level", "port_level"].includes(trigger.type)) {
                const busy = mapGuideAnchor(tutorial.upgrading_buildings?.[buildingKind]);
                if (!busy) return null;
                const conquest = !step.pause_game && conquestGuideAnchor(tutorial, hud, true);
                return conquest ? { ...conquest, conquestWhileWaiting: true } :
                    { ...busy, waiting: true, instruction: tr(step.hint_key || step.title_key) };
            }
            // With none ready, the one under construction is still the one to tap.
            return mapGuideAnchor(tutorial.upgrade_buildings?.[buildingKind]) ||
                mapGuideAnchor(tutorial.upgrading_buildings?.[buildingKind]);
        }

        if (guide.kind === "world" && (guide.gesture === "zoom_out" ||
            (step.camera_only && guide.gesture === "zoom_in") || guide.target === "pan_target")) {
            // Panning and zooming act on the whole view, so keep the cue fixed mid-screen.
            const camera = tutorial.camera || {};
            const scale = Math.max(Number(camera.scale) || 1, 0.01);
            const width = Number(camera.width) / scale,
                height = Number(camera.height) / scale;
            if (width > 0 && height > 0) return { x: width / 2, y: height / 2 };
            if (window.innerWidth > 0 && window.innerHeight > 0)
                return { x: window.innerWidth / 2, y: window.innerHeight / 2 };
        }
        if (
            guide.kind === "world" &&
            guide.target === "player" &&
            step.trigger &&
            ["camera_target", "hover", "zoom_in_complete"].includes(step.trigger.type)
        ) {
            if (["hover", "zoom_in_complete"].includes(step.trigger.type)) {
                const nameplate = tutorial.nameplate;
                if (
                    nameplate &&
                    Number.isFinite(Number(nameplate.x)) &&
                    Number.isFinite(Number(nameplate.y))
                ) {
                    const pointer = tutorial.pointer;
                    if (
                        step.trigger.type === "hover" &&
                        pointer &&
                        Number.isFinite(Number(pointer.x)) &&
                        Number.isFinite(Number(pointer.y)) &&
                        Math.hypot(
                            Number(pointer.x) - Number(nameplate.x),
                            Number(pointer.y) - Number(nameplate.y),
                        ) <= HOVER_TARGET_RADIUS
                    ) {
                        return { x: Number(pointer.x), y: Number(pointer.y) };
                    }
                    return { x: Number(nameplate.x), y: Number(nameplate.y), cameraTracked: true };
                }
            }
            const cameraTarget = cameraTargetAnchor(step, hud);
            if (cameraTarget) {
                cameraTarget.cameraTracked = true;
                return cameraTarget;
            }
        }
        let result;
        if (guide.kind === "world") {
            if (guide.target === "upgrade_structure") {
                const openBuilding =
                    hud?.map_menu?.open && hud.map_menu.view === "building_details"
                        ? hud.map_menu.building
                        : null;
                const expectedKind = step.trigger?.kind || "City";
                const readyEntry = tutorial.upgrade_buildings?.[expectedKind];
                const busyEntry = tutorial.upgrading_buildings?.[expectedKind];
                const expectedId = Number(readyEntry?.id);
                const upgradingId = Number(busyEntry?.id);
                const openMatchesTarget =
                    Boolean(openBuilding) &&
                    String(openBuilding.kind || "") === String(expectedKind) &&
                    (runtime.episodeId !== "deploy_ffa" ||
                        !Number.isFinite(expectedId) ||
                        Number(openBuilding.building_id) === expectedId ||
                        (Number.isFinite(upgradingId) && Number(openBuilding.building_id) === upgradingId));
                if (openMatchesTarget) {
                    // The open card shows its own construction bar: no hand over it. A level goal
                    // still being built falls through to the conquest hand below.
                    if (openBuilding.under_construction && triggerType !== "structure_level") return null;
                    // A level goal takes the Max button (Lv.N in one order); +1 is for a single level.
                    const card = "#sow-hud-map-menu.is-building-card ";
                    const maxBtn =
                        triggerType === "structure_level" && typeof document.querySelector === "function"
                            ? document.querySelector<HTMLElement>(card + '[data-map-action="upgrade_structure_max"]')
                            : null;
                    const upgradeBtn =
                        maxBtn && !maxBtn.matches(":disabled") && maxBtn.getClientRects().length > 0
                            ? maxBtn
                            : typeof document.querySelector === "function"
                              ? document.querySelector<HTMLElement>(card + '[data-map-action="upgrade_structure"]')
                              : null;
                    if (
                        !openBuilding.under_construction &&
                        upgradeBtn && !upgradeBtn.matches(":disabled") &&
                        typeof upgradeBtn.getClientRects === "function" &&
                        upgradeBtn.getClientRects().length > 0 &&
                        window.SOWCampaignView &&
                        typeof window.SOWCampaignView.resolveUiAnchor === "function"
                    ) {
                        const uiAnchor = window.SOWCampaignView.resolveUiAnchor(upgradeBtn, null);
                        if (
                            uiAnchor &&
                            Number.isFinite(Number(uiAnchor.x)) &&
                            Number.isFinite(Number(uiAnchor.y))
                        ) {
                            result = { ...uiAnchor, control: upgradeBtn };
                        }
                    }
                }
            }
            if (!result) {
                if (triggerType === "structure_level") {
                    const kind = step.trigger?.kind || "City";
                    const busyEntry = tutorial.upgrading_buildings?.[kind];
                    if (busyEntry && Number(busyEntry.reserved_level) < Number(step.trigger.value)) {
                        // One level short of the goal: the button is back in seconds, so stay here
                        // instead of sending the player off to conquer and back.
                        const busy = mapGuideAnchor(busyEntry);
                        return busy && { ...busy, waiting: true, instruction: tr(step.hint_key || step.title_key) };
                    }
                    if (busyEntry) {
                        // Already under construction: reuse the conquest hand and territory bar
                        // instead of slapping "Click to upgrade" over the construction bar.
                        const conquest = conquestGuideAnchor(tutorial, hud, true);
                        return conquest ? { ...conquest, conquestWhileWaiting: true } : null;
                    }
                }
                // A stale panel coordinate cannot substitute for an enabled upgrade button.
                const point = guide.target === "upgrade_structure" ? null : tutorial[guide.target];
                if (!point || !Number.isFinite(Number(point.x)) || !Number.isFinite(Number(point.y))) {
                    const kind =
                        triggerType === "structure_level"
                            ? step.trigger.kind
                            : guide.target === "upgrade_structure"
                              ? step.trigger?.kind || "City"
                              : null;
                    const building =
                        kind &&
                        (mapGuideAnchor(tutorial.upgrading_buildings?.[kind]) ||
                            mapGuideAnchor(tutorial.upgrade_buildings?.[kind]));
                    return kind ? building : fallbackAnchor(step, tutorial);
                }
                result = {
                    x: Number(point.x),
                    y: Number(point.y),
                    ...(point.offscreen != null ? { offscreen: Boolean(point.offscreen) } : {}),
                    ...anchorWorld(point),
                    subjectId: point.id ?? point.player_id ?? point.fleet_id,
                    ...(guide.target === "nameplate" && step.dim_outside === true && !point.offscreen
                        ? { width: 112, height: 112, round: true }
                        : {}),
                };
            }
        } else {
            if (guide.target === "era_offer_card") {
                const eraOverlay = document.querySelector<HTMLElement>(".sow-era:not(.hidden):not(.is-closing)");
                if (!eraOverlay) return null;
                const cards = Array.from(eraOverlay.querySelectorAll<HTMLElement>(".sow-era__card"));
                const safeCard =
                    eraOverlay.querySelector<HTMLElement>(".sow-era__card.is-safe") ||
                    eraOverlay.querySelector<HTMLElement>('.sow-era__card[data-slot="1"]') ||
                    cards[0];
                const hoveredCard = eraOverlay.querySelector<HTMLElement>(".sow-era__card:hover");
                // The hand starts on the recommended (default) card and follows the pointer from there.
                const recommend = !hoveredCard;
                const picked = hoveredCard || safeCard;
                if (
                    picked &&
                    picked.getClientRects().length > 0 &&
                    window.SOWCampaignView &&
                    typeof window.SOWCampaignView.resolveUiAnchor === "function"
                ) {
                    const coarse = window.matchMedia?.("(hover: none) and (pointer: coarse)")?.matches;
                    const anchor = window.SOWCampaignView.resolveUiAnchor(picked, eraOverlay);
                    // The hand hangs down-right of its fingertip: aim at the card art's corner so the
                    // hand rests on the picture and the card text stays readable.
                    const art = picked.querySelector<HTMLElement>(".sow-era__card-art");
                    if (art && art.getClientRects().length > 0) {
                        const artRect = art.getBoundingClientRect();
                        const cardRect = picked.getBoundingClientRect();
                        const stacked = artRect.width < cardRect.width * 0.5;
                        anchor.x = stacked ? artRect.left + 6 : artRect.left + artRect.width / 2 - 20;
                        anchor.y = artRect.top + 6;
                    }
                    return {
                        // The spotlight frames the whole offer, so the background darkens and the
                        // cards stay bright; the hand still points at the card.
                        ...anchor,
                        control: picked,
                        instruction: recommend
                            ? tr("tutorial.campaign_deploy_ffa_era_offer_recommended")
                            : tr(coarse ? "tutorial.hand_tap_select" : "tutorial.hand_click_select"),
                    };
                }
                return null;
            }
            if (guide.target === "map_canvas")
                return rotatingSpotAnchor(step, tutorial, tutorial.deploy_spots);
            if (
                (["map_transfer", "map_request", "map_alliance"].includes(guide.target)) &&
                step.marker &&
                !targetMapMenuOpen(step, hud)
            ) {
                const plate = cameraTargetAnchor(step, hud);
                if (plate) {
                    const coarse = window.matchMedia?.("(hover: none) and (pointer: coarse)")?.matches;
                    return {
                        ...plate,
                        gesture: coarse ? "hold" : "tap",
                        instruction: plate.offscreen
                            ? tr("tutorial.campaign_deploy_ffa_recover_hint")
                            : tr(
                                  coarse
                                      ? "tutorial.campaign_deploy_ffa_ally_menu_mobile_action"
                                      : "tutorial.campaign_deploy_ffa_ally_menu_desktop_action",
                              ),
                        ...(step.dim_outside === true && !plate.offscreen
                            ? { width: 112, height: 112, round: true }
                            : {}),
                    };
                }
                return fallbackAnchor(step, tutorial);
            }
            if (
                guide.target === "rankings_second" &&
                Boolean((guideFacts || hud?.tutorial?.facts)?.rankings_second_clicked)
            ) {
                return null;
            }
            const isRequestAction =
                guide.target === "alliance_accept" ||
                guide.target === "resource_request_reject" ||
                guide.target === "resource_request_card";
            const requestFactionId = isRequestAction
                ? step.campaign_offer_alliance_on_enter?.faction_id ||
                  step.campaign_offer_resource_request_on_enter?.faction_id ||
                  step.trigger?.target
                : null;
            const requestPlayer = requestFactionId ? campaignPlayer(hud ?? null, requestFactionId) : null;
            if (requestFactionId && !requestPlayer) return null;
            const lookupFacts =
                requestPlayer && Number.isFinite(Number(requestPlayer.id))
                    ? { ...(guideFacts || hud?.tutorial?.facts || {}), request_target_player_id: Number(requestPlayer.id) }
                    : guideFacts || hud?.tutorial?.facts;
            const source = window.SOWCampaignView.resolveUiTarget(
                guide.target,
                document,
                runtime.episodeId || undefined,
                lookupFacts,
            );
            if (!source || source.matches(":disabled") || source.getClientRects().length === 0) {
                if (
                    guide.target === "alliance_accept" &&
                    document.querySelector("#sow-hud-inbox.hidden")
                ) {
                    const inboxBtn = window.SOWCampaignView.resolveUiTarget("hud_inbox", document);
                    if (inboxBtn && !inboxBtn.matches(":disabled") && inboxBtn.getClientRects().length > 0) {
                        return {
                            ...window.SOWCampaignView.resolveUiAnchor(inboxBtn),
                            control: inboxBtn,
                            instruction: tr("tutorial.campaign_deploy_ffa_inbox_open_action"),
                        };
                    }
                }
                if (
                    guide.target === "resource_request_card" &&
                    (guideFacts || hud?.tutorial?.facts)?.guide_focus === "requests" &&
                    document.querySelector("#sow-hud-inbox.hidden")
                ) {
                    const inboxBtn = window.SOWCampaignView.resolveUiTarget("hud_inbox", document);
                    if (inboxBtn && !inboxBtn.matches(":disabled") && inboxBtn.getClientRects().length > 0) {
                        return {
                            ...window.SOWCampaignView.resolveUiAnchor(inboxBtn),
                            control: inboxBtn,
                            instruction: tr("tutorial.campaign_deploy_ffa_inbox_open_action"),
                        };
                    }
                }
                // If a choice lost its panel, guide the player back through its toolbar button.
                const reopen = guide.target.startsWith("hud_council_") ? "hud_council"
                    : guide.target === "rankings_second" && document.querySelector("#sow-hud-leaderboard.hidden")
                      ? "rankings" : null;
                const button = reopen ? window.SOWCampaignView.resolveUiTarget(reopen, document) : source;
                if (reopen && button && !button.matches(":disabled") && button.getClientRects().length)
                    return {
                        ...window.SOWCampaignView.resolveUiAnchor(button),
                        control: button,
                        instruction: tr("tutorial.hand_" + (zoomMode() === "pinch" ? "tap" : "click")),
                        hintOverride: tr(reopen === "rankings" ? "tutorial.campaign_deploy_ffa_rankings_open_hint"
                            : "tutorial.campaign_deploy_ffa_automator_basics_open_hint"),
                    };
                const panelKind = BUILDING_PANEL_TARGETS[guide.target];
                const menu = hud?.map_menu;
                // A disabled action on the right building won't improve by reopening it.
                if (panelKind && menu?.open && menu.building?.kind === panelKind) return null;
                // Compact HUDs hide entire toolbars. A different building card also
                // blocks the camera from framing the one the player needs.
                const toolbar = button?.closest(".sow-hud__left-rail, .sow-hud__right-rail, .sow-hud__operations");
                if ((toolbar && !toolbar.getClientRects().length && toolbar.closest('[data-overlay-open="true"]')) ||
                    (panelKind && menu?.open)) {
                    return panelCloseAnchor(document.querySelector(
                        ":is(.sow-hud__sheet, .sow-hud__transfer, .sow-hud__map-menu):not(.hidden, .is-closing, [hidden])",
                    ));
                }
                const panelBuilding = panelKind && mapGuideAnchor(
                    tutorial.upgrade_buildings?.[panelKind] ?? tutorial.upgrading_buildings?.[panelKind],
                );
                // The sheet is closed: the tap is on the building, so the labels say that, not the sheet's action.
                if (panelBuilding) {
                    const hint = stepTextKey(step, "_building_hint");
                    const instruction = tapBuildingLabel(panelKind, zoomMode());
                    return {
                        ...panelBuilding,
                        instruction,
                        hintOverride: hasText(hint) ? tr(hint) : instruction,
                    };
                }
                return null;
            }
            const isTransferSpotlight =
                guide.target === "transfer_send" || guide.target === "transfer_request";
            const spotlightPanel = isTransferSpotlight && source.closest
                ? (source.closest("#sow-hud-transfer") as HTMLElement | null)
                : isRequestAction && source.closest
                  ? (source.closest(".sow-hud__request-card") as HTMLElement | null)
                  : null;
            if (
                isTransferSpotlight &&
                (!spotlightPanel || spotlightPanel.getClientRects().length === 0)
            )
                return fallbackAnchor(step, tutorial);
            revealGuidedUiTarget(step, source);
            const scrolledAway = scrolledAwayAnchor(source);
            if (scrolledAway) return scrolledAway;
            const handTarget = guide.target === "resource_request_card"
                ? source.querySelector<HTMLElement>(".sow-hud__request-actions") || source
                : source;
            result = window.SOWCampaignView.resolveUiAnchor(handTarget, spotlightPanel);

            if (
                guide.target === "attack_ratio" &&
                step.trigger &&
                step.trigger.type === "ui" &&
                step.trigger.action === "attack_ratio" &&
                source.tagName === "INPUT" &&
                (source as HTMLInputElement).type === "range"
            ) {
                const slider = source as HTMLInputElement;
                const ratioTarget = Number(step.trigger.value) * 100;
                result = window.SOWCampaignView.resolveUiRangeGuideAnchor(
                    slider,
                    Number(slider.value),
                    ratioTarget,
                );
                if (!result) return null;
            }
            result.control = source;
        }
        if (guide.gesture === "drag" && guide.to) {
            if (guide.kind === "world") {
                const worldDestination = tutorial[guide.to];
                if (
                    !worldDestination ||
                    !Number.isFinite(Number(worldDestination.x)) ||
                    !Number.isFinite(Number(worldDestination.y))
                ) {
                    // Keep the hand on the active objective when its optional drag path is missing.
                } else {
                    result.toX = Number(worldDestination.x);
                    result.toY = Number(worldDestination.y);
                }
            } else {
                const destination = window.SOWCampaignView.resolveUiTarget(
                    guide.to,
                    document,
                    runtime.episodeId || undefined,
                );
                if (destination && !destination.matches(":disabled") && destination.getClientRects().length) {
                    const targetAnchor = window.SOWCampaignView.resolveUiAnchor(destination);
                    result.toX = targetAnchor.x;
                    result.toY = targetAnchor.y;
                }
            }
        }
        return result;
    }

    // The nearest panel that scrolls the control, and which way the control lies when its center
    // is outside the panel's visible area (null while it is in view).
    function scrollClip(control: HTMLElement) {
        for (let node = control.parentElement; node && node !== document.body; node = node.parentElement) {
            const style = window.getComputedStyle(node);
            const vertical = /(auto|scroll)/.test(style.overflowY) && node.scrollHeight > node.clientHeight + 1;
            const horizontal = /(auto|scroll)/.test(style.overflowX) && node.scrollWidth > node.clientWidth + 1;
            if (!vertical && !horizontal) continue;
            const box = node.getBoundingClientRect();
            const rect = control.getBoundingClientRect();
            const x = rect.left + rect.width / 2, y = rect.top + rect.height / 2;
            const direction = vertical && y > box.bottom ? "down" : vertical && y < box.top ? "up"
                : horizontal && x > box.right ? "right" : horizontal && x < box.left ? "left" : null;
            return { container: node, box, rect, direction };
        }
        return null;
    }

    // Scrolls the guided control into its panel once per step. A panel still opening is not
    // measured yet, so the reveal waits for it instead of giving up.
    function revealGuidedUiTarget(step: CampaignStep, control?: HTMLElement, scrollKey = step.id) {
        if (
            !step ||
            !step.guide ||
            (!control && (step.guide.kind !== "ui" || BUILDING_PICK_TARGETS[step.guide.target])) ||
            runtime.guidedScrollStepId === scrollKey ||
            !window.SOWCampaignView ||
            typeof window.SOWCampaignView.resolveUiTarget !== "function"
        )
            return;
        const target = control || window.SOWCampaignView.resolveUiTarget(
            step.guide.target,
            document,
            runtime.episodeId || undefined,
        );
        if (!target || target.matches(":disabled") || !target.getClientRects().length) return;
        if (target.closest(".is-entering, .is-closing")) return;
        const clip = scrollClip(target);
        if (clip?.direction) target.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "instant" });
        runtime.guidedScrollStepId = scrollKey;
    }

    // A control scrolled out of its panel: the hand swipes on the panel's edge toward it.
    function scrolledAwayAnchor(control: HTMLElement): TutorialAnchor | null {
        const clip = scrollClip(control);
        if (!clip?.direction) return null;
        const { box, rect, direction } = clip;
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
            instruction: tr("tutorial.campaign_deploy_ffa_recover_hint"),
        };
    }

    function syncTransferGuide(step: CampaignStep | null) {
        const guideTarget = step && step.guide && step.guide.kind === "ui" ? step.guide.target : null;
        const isSendOrRequest =
            guideTarget === "transfer_send" || guideTarget === "transfer_request";
        let target =
            [
                "transfer_troops",
                "transfer_gold",
                "transfer_dir_troops",
                "transfer_dir_gold",
                "transfer_send",
                "transfer_request",
            ].includes(guideTarget) &&
            window.SOWCampaignView &&
            typeof window.SOWCampaignView.resolveUiTarget === "function"
                ? window.SOWCampaignView.resolveUiTarget(
                      guideTarget,
                      document,
                      runtime.episodeId || undefined,
                  )
                : null;
        let amountControls: HTMLElement[] = [];
        if (
            isSendOrRequest &&
            window.SOWCampaignView &&
            typeof window.SOWCampaignView.resolveUiTarget === "function"
        ) {
            const extraTargets =
                target && target.hidden
                    ? [
                          "transfer_troops",
                          "transfer_gold",
                          "transfer_dir_troops",
                          "transfer_dir_gold",
                      ]
                    : ["transfer_troops", "transfer_gold"];
            amountControls = extraTargets
                .map(function (key) {
                    return window.SOWCampaignView.resolveUiTarget(
                        key,
                        document,
                        runtime.episodeId || undefined,
                    );
                })
                .filter((input): input is HTMLElement => input !== null);
            if (target && target.hidden) target = null;
        }
        runtime.guidedAmountControls.forEach(function (input) {
            if (!amountControls.includes(input)) input.classList.remove("sow-tutorial-guide-target");
        });
        amountControls.forEach(function (input) {
            input.classList.add("sow-tutorial-guide-target");
        });
        runtime.guidedAmountControls = amountControls;
        if (runtime.guidedControl !== target) {
            if (runtime.guidedControl) runtime.guidedControl.classList.remove("sow-tutorial-guide-target");
            runtime.guidedControl = target;
        }
        if (target) target.classList.add("sow-tutorial-guide-target");
    }

    function campaignPlayer(hud: CampaignRecord | null, factionId: string) {
        if (!hud) return null;
        return targetPlayer({ marker: { target: factionId } }, hud);
    }

    function onMap(player: CampaignRecord | null) {
        return Boolean(
            player &&
            player.is_alive === true &&
            Number.isFinite(Number(player.centroid_x)) &&
            Number.isFinite(Number(player.centroid_y)),
        );
    }

    // The hand rides the boat in flight and says how long the crossing takes.
    function boatAnchor(tutorial: CampaignRecord, step: CampaignStep) {
        const boat = tutorial.active_boat ? mapGuideAnchor(tutorial.active_boat) : null;
        if (!boat) return null;
        const eta = Number(tutorial.facts?.boat_eta_seconds);
        return {
            ...boat,
            mover: "boat",
            instruction:
                Number.isFinite(eta) && eta > 0
                    ? metricText("tutorial.campaign_deploy_ffa_cross_eta", { seconds: eta })
                    : tr(step.title_key),
        };
    }

    function markerTargetFor(step: CampaignStep) {
        const facts =
            (runtime.latestHud && runtime.latestHud.tutorial && runtime.latestHud.tutorial.facts) || {};
        const eliminated = facts.eliminated_faction_ids || [];
        if (step.trigger && Array.isArray(step.trigger.targets)) {
            const observed = step.trigger.type === "contact"
                ? (step.trigger.live ? facts.bordering_faction_ids : facts.contact_faction_ids) || []
                : step.trigger.type === "eliminated" ? eliminated : facts.defeated_faction_ids || [];
            const remaining = step.trigger.targets.find(function (target: string) {
                return !observed.includes(target) && !eliminated.includes(target);
            });
            if (remaining) return remaining;
            return null;
        }
        if (
            step.trigger &&
            ["attack", "contact", "alliance", "defeated", "fleet", "resource_transfer", "resource_request"].includes(
                step.trigger.type,
            )
        ) {
            const targetFaction = step.trigger.target || step.trigger.recipient;
            if (targetFaction && targetFaction !== "player")
                return eliminated.includes(targetFaction) ? null : targetFaction;
        }
        if (
            step.guide &&
            step.guide.kind === "world" &&
            step.guide.target === "target_action" &&
            step.trigger &&
            step.trigger.target
        ) {
            return eliminated.includes(step.trigger.target) ? null : step.trigger.target;
        }
        if (
            step.trigger &&
            ["camera_target", "hover", "zoom_in_complete"].includes(step.trigger.type) &&
            step.trigger.target
        ) {
            return eliminated.includes(step.trigger.target) ? null : step.trigger.target;
        }
        return step.marker && !eliminated.includes(step.marker.target) ? step.marker.target : null;
    }
    return {
        targetPlayer,
        targetMapMenuOpen,
        cameraTargetDistance,
        cameraTargetAnchor,
        renderContext,
        anchorFor,
        revealGuidedUiTarget,
        syncTransferGuide,
        campaignPlayer,
        onMap,
        markerTargetFor,
    };
}
