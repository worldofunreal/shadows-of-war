import { describe, expect, test } from "bun:test";
import {
  resolveBuildingHudHotkey,
  sortCityDistrictsForDisplay,
  visibleNuclearIndices,
} from "./hud-hotkeys.ts";

describe("resolveBuildingHudHotkey", () => {
  const baseEvent = {
    code: "",
    shiftKey: false,
    ctrlKey: false,
    metaKey: false,
    altKey: false,
    isComposing: false,
    defaultPrevented: false,
  };

  test("resolves U / Shift+U for max upgrade and + for a single level", () => {
    expect(resolveBuildingHudHotkey({ ...baseEvent, code: "KeyU" })).toBe(
      "upgrade_max",
    );
    expect(
      resolveBuildingHudHotkey({ ...baseEvent, code: "KeyU", shiftKey: true }),
    ).toBe("upgrade_max");
    expect(
      resolveBuildingHudHotkey({ ...baseEvent, code: "NumpadAdd" }),
    ).toBe("upgrade_next");
    expect(resolveBuildingHudHotkey({ ...baseEvent, code: "Equal" })).toBe(
      "upgrade_next",
    );
    expect(
      resolveBuildingHudHotkey({ ...baseEvent, code: "Equal", shiftKey: true }),
    ).toBe("upgrade_next");
  });

  test("resolves C / Shift+C for cycling cities forward and backward", () => {
    expect(resolveBuildingHudHotkey({ ...baseEvent, code: "KeyC" })).toBe(
      "next_city",
    );
    expect(
      resolveBuildingHudHotkey({ ...baseEvent, code: "KeyC", shiftKey: true }),
    ).toBe("prev_city");
  });

  test("ignores modified, composing, prevented, or unrelated keys", () => {
    expect(
      resolveBuildingHudHotkey({ ...baseEvent, code: "KeyU", ctrlKey: true }),
    ).toBeNull();
    expect(
      resolveBuildingHudHotkey({ ...baseEvent, code: "KeyC", metaKey: true }),
    ).toBeNull();
    expect(
      resolveBuildingHudHotkey({ ...baseEvent, code: "KeyU", altKey: true }),
    ).toBeNull();
    expect(
      resolveBuildingHudHotkey({
        ...baseEvent,
        code: "KeyU",
        isComposing: true,
      }),
    ).toBeNull();
    expect(
      resolveBuildingHudHotkey({
        ...baseEvent,
        code: "KeyC",
        defaultPrevented: true,
      }),
    ).toBeNull();
    expect(resolveBuildingHudHotkey({ ...baseEvent, code: "KeyW" })).toBeNull();
  });
});

describe("visibleNuclearIndices", () => {
  test("hides all bombs during deployment or when none are unlocked", () => {
    expect(visibleNuclearIndices([true, true, true], true)).toEqual([]);
    expect(visibleNuclearIndices([false, false, false], false)).toEqual([]);
    expect(visibleNuclearIndices(null, false)).toEqual([]);
  });

  test("reveals only tiers supported by active launch infrastructure", () => {
    expect(visibleNuclearIndices([true, false, false], false)).toEqual([0]);
    expect(visibleNuclearIndices([true, true, false], false)).toEqual([0, 1]);
    expect(visibleNuclearIndices([true, true, true], false)).toEqual([0, 1, 2]);
  });
});

describe("sortCityDistrictsForDisplay", () => {
  test("orders upgradable first, then under construction, capped, and maxed without shifting on affordability", () => {
    const lowGold = [
      { building_id: 10, under_construction: false, city_capped: false, upgrade: null },
      { building_id: 12, under_construction: true, city_capped: false, upgrade: null },
      { building_id: 11, under_construction: false, city_capped: true, upgrade: null },
      { building_id: 14, under_construction: false, upgrade: { enabled: false } },
      { building_id: 13, under_construction: false, upgrade: { enabled: false } },
    ];
    const highGold = lowGold.map((d) =>
      d.building_id === 14
        ? { ...d, upgrade: { enabled: true } }
        : d,
    );

    expect(sortCityDistrictsForDisplay(lowGold).map((d) => d.building_id)).toEqual([
      13, 14, 12, 11, 10,
    ]);
    expect(sortCityDistrictsForDisplay(highGold).map((d) => d.building_id)).toEqual([
      13, 14, 12, 11, 10,
    ]);
  });
});
