const EXPANDED_KEY = "orb.sidebar.expanded.v1";
const RAIL_KEY = "orb.sidebar.open.v1";

export const COLLAPSED_BY_DEFAULT = new Set(["Technical"]);

export function readRailOpen(): boolean {
  if (typeof window === "undefined") return true;
  const raw = window.localStorage.getItem(RAIL_KEY);
  if (raw === null) return true;
  return raw === "1";
}

export function writeRailOpen(open: boolean): void {
  window.localStorage.setItem(RAIL_KEY, open ? "1" : "0");
}

export function readExpandedSections(sectionLabels: string[]): Set<string> {
  if (typeof window === "undefined") {
    return new Set(sectionLabels.filter((id) => !COLLAPSED_BY_DEFAULT.has(id)));
  }
  const raw = window.localStorage.getItem(EXPANDED_KEY);
  if (!raw) {
    return new Set(sectionLabels.filter((id) => !COLLAPSED_BY_DEFAULT.has(id)));
  }
  try {
    const parsed = JSON.parse(raw) as unknown;
    if (!Array.isArray(parsed)) {
      return new Set(sectionLabels.filter((id) => !COLLAPSED_BY_DEFAULT.has(id)));
    }
    return new Set(parsed.filter((id): id is string => typeof id === "string"));
  } catch {
    return new Set(sectionLabels.filter((id) => !COLLAPSED_BY_DEFAULT.has(id)));
  }
}

export function writeExpandedSections(ids: Set<string>): void {
  window.localStorage.setItem(EXPANDED_KEY, JSON.stringify([...ids]));
}
