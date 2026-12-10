import { QueryClient } from "@tanstack/react-query";
import { describe, expect, it, vi } from "vitest";

import { applyObjectEvent, queryKeysForObject } from "@/lib/realtime";

describe("queryKeysForObject", () => {
  it("maps module objects to list prefixes and audit", () => {
    expect(queryKeysForObject("base.company")).toEqual([
      ["admin", "audit"],
      ["base", "company"],
    ]);
  });

  it("maps kernel admin objects onto admin query keys", () => {
    expect(queryKeysForObject("kernel.webhook")).toEqual([
      ["admin", "audit"],
      ["admin", "webhooks"],
    ]);
    expect(queryKeysForObject("kernel.user")).toEqual([
      ["admin", "audit"],
      ["kernel", "user"],
    ]);
    expect(queryKeysForObject("kernel.agent")).toEqual([
      ["admin", "audit"],
      ["admin", "agents"],
      ["my", "agents"],
      ["agents"],
    ]);
    expect(queryKeysForObject("kernel.agent_run")).toEqual([
      ["admin", "audit"],
      ["admin", "agent-runs"],
      ["agent-runs"],
    ]);
    expect(queryKeysForObject("knowledge.document")[0]).toEqual(["admin", "audit"]);
    expect(queryKeysForObject("knowledge.document")).toContainEqual(["knowledge"]);
  });
});

describe("applyObjectEvent", () => {
  it("debounces the same object under 2s and invalidates after", () => {
    const qc = new QueryClient();
    const spy = vi.spyOn(qc, "invalidateQueries");
    const last = new Map<string, number>();
    expect(applyObjectEvent(qc, "base.company", last, 1_000, 2_000)).toBe(true);
    expect(applyObjectEvent(qc, "base.company", last, 1_500, 2_000)).toBe(false);
    expect(applyObjectEvent(qc, "base.company", last, 3_100, 2_000)).toBe(true);
    expect(spy).toHaveBeenCalledTimes(4);
  });
});
