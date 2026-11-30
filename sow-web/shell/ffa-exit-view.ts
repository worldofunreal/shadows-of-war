import type { MenuHudPayload } from "./main_menu.state.ts";

export interface FfaExitViewModel {
  active: boolean;
  place: number;
  total: number;
  tier: "podium" | "placement" | "";
  live: boolean;
  badgeText: string;
  placeText: string;
  noteText: string;
  actionLabel: string;
}

export type FfaExitTranslator = (
  key: string,
  vars?: Record<string, string | number>,
) => string;

/**
 * Derive the live FFA placement callout for the leave confirmation modal.
 * Only active in multi-contender FFA matches outside tutorials when totals are known.
 */
export function resolveFfaExitView(
  hud: Partial<MenuHudPayload> | null | undefined,
  tutorialActive: boolean,
  translate: FfaExitTranslator,
): FfaExitViewModel {
  const ffaMode = Boolean(hud?.ffa_placement_mode);
  const total = Math.max(0, Math.floor(Number(hud?.total_contenders || 0)));
  const place = Math.max(
    0,
    Math.floor(Number(hud?.exit_placement || hud?.player_placement || 0)),
  );
  if (tutorialActive || !ffaMode || place <= 0 || total <= 0) {
    return {
      active: false,
      place: 0,
      total: 0,
      tier: "",
      live: false,
      badgeText: "",
      placeText: "",
      noteText: "",
      actionLabel: tutorialActive
        ? translate("endgame.leave_tutorial")
        : translate("endgame.leave"),
    };
  }

  const alive = hud?.player_alive !== false;
  const tier = place <= 4 ? "podium" : "placement";
  const badgeText = alive
    ? translate("endgame.leave_place_badge")
    : translate("endgame.leave_place_locked");
  const placeText = translate("hud.ffa_place_banner", { place, total });
  const noteText = !alive
    ? translate("endgame.reason_ffa_eliminated")
    : place === 1
      ? translate("endgame.leave_ffa_top_note")
      : translate("endgame.leave_ffa_note");
  const actionLabel = translate("endgame.leave_at_place", {
    leave: translate("endgame.leave"),
    place,
  });

  return {
    active: true,
    place,
    total,
    tier,
    live: alive,
    badgeText,
    placeText,
    noteText,
    actionLabel,
  };
}
