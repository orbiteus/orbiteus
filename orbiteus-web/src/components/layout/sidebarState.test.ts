import { describe, expect, it } from "vitest";

import { COLLAPSED_BY_DEFAULT, readExpandedSections } from "./sidebarState";

describe("sidebar expansion defaults", () => {
  it("collapses Technical on first visit", () => {
    expect(COLLAPSED_BY_DEFAULT.has("Technical")).toBe(true);
    const next = readExpandedSections(["AI", "Settings", "Technical"]);
    expect(next.has("AI")).toBe(true);
    expect(next.has("Settings")).toBe(true);
    expect(next.has("Technical")).toBe(false);
  });
});
