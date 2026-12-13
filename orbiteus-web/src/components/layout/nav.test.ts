import { DASHBOARD_ITEM, NAV_HREFS, SYSTEM_NAV, navHrefActive } from "./nav";

describe("SYSTEM nav IA", () => {
  it("matches Settings and Technical, keeping the AI section", () => {
    expect(DASHBOARD_ITEM.href).toBe("/home");
    const labels = SYSTEM_NAV.children.map((c) => c.label);
    expect(labels).toEqual(["AI", "Settings", "Technical"]);
    const hrefs = SYSTEM_NAV.children.flatMap((c) => c.items.map((i) => i.href));
    expect(hrefs).toEqual([
      "/admin/ai",
      "/assistant",
      "/agents",
      "/agents/runs",
      "/agents/confirms",
      "/admin/evals",
      "/admin/users",
      "/admin/roles",
      "/admin/access",
      "/admin/mail",
      "/admin/webhooks",
      "/admin/modules",
      "/admin/tokens",
      "/admin/connectors",
      "/admin/partners",
      "/admin/branding",
      "/admin/system",
      "/admin/attachments",
      "/admin/objects",
      "/admin/rules",
      "/admin/parameters",
      "/admin/audit",
      "/settings/languages",
      "/admin/sequences",
      "/admin/schedules",
      "/knowledge",
    ]);
    expect(hrefs).not.toContain("/inbound");
    expect(new Set(NAV_HREFS).size).toBe(NAV_HREFS.length);
  });

  it("highlights only the longest matching rail href", () => {
    expect(navHrefActive("/agents/runs", "/agents")).toBe(false);
    expect(navHrefActive("/agents/runs", "/agents/runs")).toBe(true);
    expect(navHrefActive("/agents/confirms", "/agents")).toBe(false);
    expect(navHrefActive("/agents/night", "/agents")).toBe(true);
    expect(navHrefActive("/admin/users/abc", "/admin/users")).toBe(true);
    expect(navHrefActive("/home", "/home")).toBe(true);
    expect(navHrefActive("/agents", "/home")).toBe(false);
  });
});
