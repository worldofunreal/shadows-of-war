import { describe, expect, test } from "bun:test";
import { resolveFfaExitView } from "./ffa-exit-view.ts";

const translate = (
  key: string,
  vars?: Record<string, string | number>,
): string => {
  const catalog: Record<string, string> = {
    "endgame.leave": "LEAVE",
    "endgame.leave_tutorial": "SKIP",
    "endgame.leave_place_badge": "IF YOU LEAVE",
    "endgame.leave_place_locked": "FINAL PLACE",
    "endgame.leave_ffa_note":
      "Anyone still on the map finishes ahead of you. Hold on if someone else folds first.",
    "endgame.leave_ffa_top_note": "Nobody stands ahead of you on the map.",
    "endgame.reason_ffa_eliminated": "Your run ended · The match continues",
    "endgame.leave_at_place": "{leave} · #{place}",
    "hud.ffa_place_banner": "#{place} OF {total}",
  };
  let text = catalog[key] ?? key;
  if (vars) {
    for (const [name, value] of Object.entries(vars)) {
      text = text.replaceAll(`{${name}}`, String(value));
    }
  }
  return text;
};

describe("resolveFfaExitView", () => {
  test("stays inactive for non-FFA matches and tutorials", () => {
    const nonFfa = resolveFfaExitView(
      { ffa_placement_mode: false, exit_placement: 2, total_contenders: 2 },
      false,
      translate,
    );
    expect(nonFfa.active).toBe(false);
    expect(nonFfa.actionLabel).toBe("LEAVE");

    const tutorial = resolveFfaExitView(
      { ffa_placement_mode: true, exit_placement: 5, total_contenders: 8 },
      true,
      translate,
    );
    expect(tutorial.active).toBe(false);
    expect(tutorial.actionLabel).toBe("SKIP");
  });

  test("prefers live exit_placement over territory placement while alive and flips tiers cleanly", () => {
    const sixth = resolveFfaExitView(
      {
        ffa_placement_mode: true,
        player_placement: 1,
        exit_placement: 6,
        total_contenders: 16,
        player_alive: true,
      },
      false,
      translate,
    );
    expect(sixth).toEqual({
      active: true,
      place: 6,
      total: 16,
      tier: "placement",
      live: true,
      badgeText: "IF YOU LEAVE",
      placeText: "#6 OF 16",
      noteText:
        "Anyone still on the map finishes ahead of you. Hold on if someone else folds first.",
      actionLabel: "LEAVE · #6",
    });

    const fourth = resolveFfaExitView(
      {
        ffa_placement_mode: true,
        player_placement: 1,
        exit_placement: 4,
        total_contenders: 16,
        player_alive: true,
      },
      false,
      translate,
    );
    expect(fourth.tier).toBe("podium");
    expect(fourth.placeText).toBe("#4 OF 16");
    expect(fourth.actionLabel).toBe("LEAVE · #4");
  });

  test("marks already-eliminated contenders as locked instead of live", () => {
    const eliminated = resolveFfaExitView(
      {
        ffa_placement_mode: true,
        exit_placement: 9,
        total_contenders: 16,
        player_alive: false,
      },
      false,
      translate,
    );
    expect(eliminated.live).toBe(false);
    expect(eliminated.badgeText).toBe("FINAL PLACE");
    expect(eliminated.noteText).toBe("Your run ended · The match continues");
  });
});
