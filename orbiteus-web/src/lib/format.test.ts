import { describe, expect, it } from "vitest";

import { formatBytes, formatWhen } from "./format";

describe("format", () => {
  it("formatWhen empty", () => {
    expect(formatWhen(null)).toBe("—");
    expect(formatWhen("not-a-date")).toBe("not-a-date");
  });

  it("formatBytes", () => {
    expect(formatBytes(500)).toBe("500 B");
    expect(formatBytes(2048)).toBe("2.0 KB");
  });
});
