import { matchesQuery } from "@/lib/filter";

describe("matchesQuery", () => {
  it("matches any haystack field", () => {
    expect(matchesQuery(["Acme Ops", "PL123"], "ops")).toBe(true);
    expect(matchesQuery(["Acme Ops", "PL123"], "zz")).toBe(false);
    expect(matchesQuery(["Acme"], "")).toBe(true);
  });
});
