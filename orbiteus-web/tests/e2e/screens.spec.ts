import { expect, test } from "@playwright/test";

const HREFS = [
  "/",
  "/admin/ai",
  "/assistant",
  "/admin/agents",
  "/admin/agent-runs",
  "/admin/users",
  "/admin/roles",
  "/admin/access",
  "/admin/mail",
  "/admin/webhooks",
  "/admin/modules",
  "/admin/tokens",
  "/admin/connectors",
  "/admin/system",
  "/admin/attachments",
  "/admin/objects",
  "/admin/rules",
  "/admin/parameters",
  "/admin/audit",
  "/settings/languages",
  "/admin/sequences",
  "/admin/companies",
  "/knowledge",
  "/inbound",
  "/welcome",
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
      await route.fulfill({ status: 404, body: "" });
      return;
    }
    if (url.includes("/admin/users") || url.includes("/auth/tokens")) {
      await route.fulfill({ json: [] });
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
