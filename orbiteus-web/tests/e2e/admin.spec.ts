import { expect, test } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.route("**/api/v2/branding/logo", async (route) => {
    await route.fulfill({ status: 404, body: "" });
  });
  await page.route("**/api/v2/branding", async (route) => {
    await route.fulfill({
      json: {
        name: "Acme Ops",
        slug: "acme-ops",
        accent: "zinc",
        show_engine_badge: false,
        logo_url: "/api/v2/branding/logo",
      },
    });
  });
  await page.route("**/api/v2/auth/me", async (route) => {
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
  });
  await page.route("**/api/v2/auth/tokens", async (route) => {
    if (route.request().method() === "POST") {
      await route.fulfill({
        status: 201,
        json: { id: "tok", token: "orb_pat_ONCEONLY", prefix: "orb_pat_ONC" },
      });
      return;
    }
    await route.fulfill({ json: [{ id: "tok", name: "ci", prefix: "orb_pat_ONC" }] });
  });
  await page.route("**/api/v2/admin/users", async (route) => {
    await route.fulfill({
      json: [{ id: "u1", email: "ada@acme.test", name: "Ada", etag: '"99"' }],
    });
  });
  await page.route("**/api/v2/admin/users/*", async (route) => {
    if (route.request().method() === "PATCH") {
      await route.fulfill({
        status: 412,
        json: { status: 412, code: "precondition.failed", title: "Precondition failed" },
      });
      return;
    }
    await route.fulfill({ json: { id: "u1", email: "ada@acme.test", name: "Ada", etag: '"99"' } });
  });
  await page.route("**/api/v2/admin/modules**", async (route) => {
    await route.fulfill({ json: {} });
  });
});

test("PAT is shown once; user edit surfaces 412", async ({ page }) => {
  await page.goto("/admin/tokens");
  await page.getByRole("button", { name: "New token" }).click();
  await page.getByLabel("Name").fill("ci");
  await page.getByRole("button", { name: /create/i }).click();
  await expect(page.getByText(/will not be shown again/i)).toBeVisible();
  await expect(page.getByText("orb_pat_ONCEONLY")).toBeVisible();

  await page.goto("/admin/users");
  await page.getByText("ada@acme.test").click();
  await page.getByRole("button", { name: /save/i }).click();
  await expect(page.getByRole("alert")).toHaveText(/changed by someone else/i);

  await page.goto("/admin/modules");
  await expect(page.getByRole("heading", { name: "Base" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Locales" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Authentication" })).toBeVisible();
});
