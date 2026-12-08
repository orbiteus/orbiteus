import { describe, expect, it } from "vitest";

import { FRONTEND_TILES, GROUP_ORDER, groupComponents, statusLabel } from "./systemStatus";

describe("systemStatus", () => {
  it("groups runtime before frontend", () => {
    const grouped = groupComponents([
      { id: "vite", name: "Vite", group: "frontend", status: "ok", message: "bundler" },
      { id: "rust", name: "Rust", group: "runtime", status: "ok", message: "stable" },
    ]);
    expect([...grouped.keys()]).toEqual(["frontend", "runtime"]);
    expect(GROUP_ORDER[0]).toBe("runtime");
    expect(GROUP_ORDER.at(-1)).toBe("frontend");
  });

  it("labels statuses", () => {
    expect(statusLabel("ok")).toBe("Healthy");
    expect(statusLabel("skipped")).toBe("Not used");
  });

  it("frontend tiles never name a Python host", () => {
    const blob = JSON.stringify(FRONTEND_TILES).toLowerCase();
    expect(blob).not.toContain("python");
    expect(blob).not.toContain("nextjs");
  });
});
