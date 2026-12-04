export type BuildingHudHotkey =
  | "upgrade_next"
  | "upgrade_max"
  | "next_city"
  | "prev_city";

export interface HudHotkeyEventLike {
  code: string;
  shiftKey: boolean;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
  isComposing?: boolean;
  defaultPrevented?: boolean;
}

export interface CityDistrictSortable {
  building_id: number;
  under_construction: boolean;
  city_capped?: boolean;
  upgrade?: { enabled: boolean } | null;
}

export function resolveBuildingHudHotkey(
  event: HudHotkeyEventLike,
): BuildingHudHotkey | null {
  if (
    event.defaultPrevented ||
    event.isComposing ||
    event.ctrlKey ||
    event.metaKey ||
    event.altKey
  ) {
    return null;
  }
  if (event.code === "KeyU") {
    // Max is the priority; Shift+U stays an alias.
    return "upgrade_max";
  }
  if (event.code === "NumpadAdd" || event.code === "Equal") {
    // US layouts reach "+" through Shift+=; accept Equal with or without shift.
    return "upgrade_next";
  }
  if (event.code === "KeyC") {
    return event.shiftKey ? "prev_city" : "next_city";
  }
  return null;
}

export function visibleNuclearIndices(
  nuclearUnlocked: boolean[] | null | undefined,
  isDeploying: boolean,
): number[] {
  if (isDeploying || !Array.isArray(nuclearUnlocked)) {
    return [];
  }
  const indices: number[] = [];
  for (let i = 0; i < 3; i++) {
    if (nuclearUnlocked[i]) {
      indices.push(i);
    }
  }
  return indices;
}

function districtDisplayBucket(district: CityDistrictSortable): number {
  // Ordered strictly by structural state (never affordability) so ticking gold does not reorder rows.
  if (district.upgrade != null) return 0;
  if (district.under_construction) return 1;
  if (district.city_capped) return 2;
  return 3;
}

export function sortCityDistrictsForDisplay<T extends CityDistrictSortable>(
  districts: readonly T[],
): T[] {
  return [...districts].sort((a, b) => {
    const bucketDiff = districtDisplayBucket(a) - districtDisplayBucket(b);
    if (bucketDiff !== 0) return bucketDiff;
    return Number(a.building_id) - Number(b.building_id);
  });
}
