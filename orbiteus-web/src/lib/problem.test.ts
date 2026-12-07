import { CONFLICT_MESSAGE, isConflict, toProblem } from "./problem";

describe("toProblem", () => {
  it("reads RFC 9457 fields", () => {
    const p = toProblem({
      status: 412,
      code: "precondition.failed",
      title: "Precondition failed",
      detail: "If-Match does not match the current ETag.",
    });
    expect(p.status).toBe(412);
    expect(isConflict(p)).toBe(true);
    expect(CONFLICT_MESSAGE).toContain("changed");
  });
});
