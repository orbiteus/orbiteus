import { describe, expect, it } from "vitest";

import { formatBytes, formatWhen } from "./format";

describe("format", () => {
  it("formatWhen empty", () => {
    expect(formatWhen(null)).toBe("—");
    expect(formatWhen("not-a-date")).toBe("not-a-date");
  });

  it("formatWhen uses document lang", () => {
    document.documentElement.lang = "pl";
    const s = formatWhen("2020-01-15T12:00:00.000Z");
    expect(s).not.toBe("—");
    expect(s.length).toBeGreaterThan(4);
  });

  it("formatBytes", () => {
    expect(formatBytes(500)).toBe("500 B");
    expect(formatBytes(2048)).toBe("2.0 KB");
  });
});
