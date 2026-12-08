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
        show_engine_badge: true,
        logo_url: "/api/v2/branding/logo",
      },
    });
  });
  await page.route("**/api/v2/auth/oidc/config", async (route) => {
    await route.fulfill({ json: { enabled: false } });
  });
  await page.route("**/api/v2/auth/login", async (route) => {
    const body = route.request().postDataJSON() as { totp_code?: string; email?: string };
    if (!body.totp_code) {
      await route.fulfill({ json: { requires_totp: true } });
      return;
    }
    await route.fulfill({
      json: {
        requires_totp: false,
        user: {
          id: "1",
          email: body.email,
          name: "Ada",
          roles: ["kernel.admin"],
          is_superadmin: true,
          language: "en",
          timezone: "UTC",
          tenant: { id: "t", slug: "acme", name: "Acme" },
        },
      },
    });
  });
  await page.route("**/api/v2/auth/me", async (route) => {
    if (route.request().method() === "GET") {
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
    await route.fulfill({ json: {} });
  });
  await page.route("**/api/v2/auth/logout", async (route) => {
    await route.fulfill({ status: 204, body: "" });
  });
  await page.route("**/api/v2/auth/refresh", async (route) => {
    await route.fulfill({ status: 204, body: "" });
  });
});

test("login heading is instance name, then TOTP, then shell, then logout", async ({ page }) => {
  await page.goto("/login");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Acme Ops");
  await page.getByLabel(/email/i).fill("ada@acme.test");
  await page.getByLabel(/password/i).fill("correct-horse");
  await page.getByRole("button", { name: /sign in/i }).click();
  await expect(page.getByLabel(/authenticator/i)).toBeVisible();
  await page.getByLabel(/authenticator/i).fill("123456");
  await page.getByRole("button", { name: /verify/i }).click();
  await expect(page.getByRole("navigation", { name: "Workplace" }).getByRole("link", { name: "Dashboard" })).toBeVisible();
  await expect(page.getByText("SYSTEM", { exact: true })).toBeVisible();
  await expect(page.getByText("Settings", { exact: true })).toBeVisible();
  await expect(page.getByText("Technical", { exact: true })).toBeVisible();
  await expect(page.getByText("AI", { exact: true }).first()).toBeVisible();
  await expect(page.getByRole("heading", { name: "Companies" })).toBeVisible();
  await page.getByRole("button", { name: "ada@acme.test" }).click();
  await page.getByRole("button", { name: /log out/i }).click();
  await expect(page).toHaveURL(/\/login/);
});
