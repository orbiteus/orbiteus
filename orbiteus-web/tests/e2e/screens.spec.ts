import { expect, test } from "@playwright/test";

const HREFS = [
  "/",
  "/welcome",
  "/home",
  "/forgot-password",
  "/reset/demo-token",
  "/s/demo-token",
  "/portal",
  "/settings/security",
  "/settings/languages",
  "/admin/ai",
  "/assistant",
  "/agents",
  "/agents/new",
  "/agents/runs",
  "/agents/confirms",
  "/admin/agents",
  "/admin/agent-runs",
  "/admin/evals",
  "/admin/evals/new",
  "/admin/users",
  "/admin/users/new",
  "/admin/roles",
  "/admin/access",
  "/admin/mail",
  "/admin/webhooks",
  "/admin/webhooks/new",
  "/admin/modules",
  "/admin/system",
  "/admin/attachments",
  "/admin/objects",
  "/admin/rules",
  "/admin/parameters",
  "/admin/audit",
  "/admin/companies",
  "/admin/companies/new",
  "/admin/tokens",
  "/admin/connectors",
  "/admin/sequences",
  "/admin/schedules",
  "/admin/partners",
  "/admin/branding",
  "/knowledge",
];

test.beforeEach(async ({ page }) => {
  await page.route("**/api/v2/**", async (route) => {
    const url = route.request().url();
    if (url.includes("/auth/me")) {
      await route.fulfill({
        json: {
          id: "1",
          email: "ada@acme.test",
          name: "Ada",
          roles: ["kernel.admin"],
          is_superadmin: true,
          language: "en",
          timezone: "UTC",
          tenant: { id: "t", slug: "acme", name: "Acme" },
        },
      });
      return;
    }
    if (url.includes("/branding") && !url.includes("logo")) {
      await route.fulfill({
        json: {
          name: "Acme Ops",
          slug: "acme-ops",
          accent: "zinc",
          show_engine_badge: false,
          logo_url: "/api/v2/branding/logo",
        },
      });
      return;
    }
    if (url.includes("/branding/logo")) {
      await route.fulfill({
        contentType: "image/svg+xml",
        body: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><circle cx="16" cy="16" r="14" fill="#18181b"/></svg>`,
      });
      return;
    }
    if (url.includes("/admin/users") || url.includes("/auth/tokens")) {
      await route.fulfill({ json: [] });
      return;
    }
    if (url.includes("/system/status")) {
      await route.fulfill({
        json: {
          status: "ok",
          version: "2.0.0-dev",
          checked_at: "2026-12-07T21:00:00Z",
          modules: [{ name: "base", version: "0.1.0" }],
          components: [
            {
              id: "rust",
              name: "Rust",
              group: "runtime",
              status: "ok",
              message: "stable · rust-toolchain.toml",
            },
          ],
        },
      });
      return;
    }
    await route.fulfill({ json: { items: [] } });
  });
});

for (const href of HREFS) {
  test(`renders ${href}`, async ({ page }) => {
    await page.goto(href);
    await expect(page.locator("h1").first()).toBeVisible();
  });
}

test("module catalog three core cards", async ({ page }) => {
  await page.goto("/admin/modules");
  await expect(page.getByRole("heading", { name: "Base" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Locales" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Authentication" })).toBeVisible();
});

test("sidebar has SYSTEM AI Settings Technical", async ({ page }) => {
  await page.goto("/home");
  const nav = page.getByRole("navigation", { name: "Workplace" });
  await expect(nav.getByText("SYSTEM")).toBeVisible();
  await expect(nav.getByText("AI", { exact: true })).toBeVisible();
  await expect(nav.getByText("Settings", { exact: true })).toBeVisible();
  await expect(nav.getByText("Technical", { exact: true })).toBeVisible();
  await expect(nav.getByRole("link", { name: "Users" })).toBeVisible();
  await expect(nav.getByRole("link", { name: "Mail" })).toBeVisible();
});
