import { readCookie } from "./api";

describe("readCookie", () => {
  it("reads orb_csrf", () => {
    Object.defineProperty(document, "cookie", {
      configurable: true,
      get: () => "orb_at=x; orb_csrf=token-1",
    });
    expect(readCookie("orb_csrf")).toBe("token-1");
  });
});
