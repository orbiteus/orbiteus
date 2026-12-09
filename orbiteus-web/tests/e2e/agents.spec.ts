import { expect, test } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.route("**/api/v2/**", async (route) => {
    const url = route.request().url();
    const method = route.request().method();
    if (url.includes("/auth/me")) {
      await route.fulfill({
        json: {
          id: "1",
          email: "ada@acme.test",
          name: "Ada",
          roles: [],
          is_superadmin: false,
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
    if (url.includes("/api/v2/agents") && method === "GET" && !url.includes("runs")) {
      await route.fulfill({
        json: { items: [{ id: "1", code: "desk", name: "Desk", active: true }] },
      });
      return;
    }
    if (url.endsWith("/api/v2/agents") && method === "POST") {
      await route.fulfill({ status: 201, json: { id: "2", code: "night", name: "Night" } });
      return;
    }
    await route.fulfill({ json: { items: [] } });
  });
});

test("staff My agents lists and opens New without a canvas", async ({ page }) => {
  await page.goto("/agents");
  await expect(page.getByRole("heading", { name: "Agents" })).toBeVisible();
  await expect(page.getByRole("cell", { name: "Desk", exact: true })).toBeVisible();
  await expect(page.getByText(/canvas/i)).toHaveCount(0);
  await page.getByRole("link", { name: "New" }).click();
  await expect(page.getByLabel("Code")).toBeVisible();
  await expect(page.getByLabel("Name")).toBeVisible();
});
