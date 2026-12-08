import { DASHBOARD_ITEM, SYSTEM_NAV } from "./nav";

describe("SYSTEM nav IA", () => {
  it("has AI, Settings, Technical with 1.x labels", () => {
    expect(DASHBOARD_ITEM.href).toBe("/");
    const labels = SYSTEM_NAV.children.map((c) => c.label);
    expect(labels).toEqual(["AI", "Settings", "Technical"]);
    const hrefs = SYSTEM_NAV.children.flatMap((c) => c.items.map((i) => i.href));
    expect(hrefs).toContain("/admin/users");
    expect(hrefs).toContain("/admin/system");
    expect(hrefs).toContain("/assistant");
    expect(hrefs).toContain("/admin/partners");
  });
});
