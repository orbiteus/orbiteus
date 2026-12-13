import { expect, test } from "@playwright/test";

import { E2E_EMAIL } from "./helpers";

test("login shows the demo account", async ({ page }) => {
  await page.goto("/login");
  await expect(page.getByText(/demo account/i)).toBeVisible();
  await expect(page.getByText(E2E_EMAIL)).toBeVisible();
});

test("welcome hub is public", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveURL(/\/$/);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await expect(page.getByText(/high-performance, secure application framework/i)).toBeVisible();
  await expect(page.getByRole("link", { name: /login to demo/i }).first()).toBeVisible();
  await expect(page.getByRole("heading", { name: /^why$/i })).toBeVisible();
  await expect(page.getByText(/safest & fastest stack/i)).toBeVisible();
  await expect(page.getByRole("heading", { name: /what you can build/i })).toBeVisible();
});

test("legacy /welcome redirects to the root hub", async ({ page }) => {
  await page.goto("/welcome");
  await expect(page).toHaveURL(/\/$/);
  await expect(page.getByRole("heading", { name: /what you can build/i })).toBeVisible();
});

test("forgot password accepts an email without leaking existence", async ({ page }) => {
  await page.goto("/forgot-password");
  await expect(page.getByRole("heading", { name: "Forgot password" })).toBeVisible();
  await page.getByLabel(/email/i).fill("nobody@example.com");
  await page.getByRole("button", { name: /send link/i }).click();
  await expect(page.getByText(/if the account exists/i)).toBeVisible();
});

test("reset password form renders", async ({ page }) => {
  await page.goto("/reset/not-a-real-token");
  await expect(page.getByRole("heading", { name: "Reset password" })).toBeVisible();
});

test("invalid share link is rejected", async ({ page }) => {
  await page.goto("/s/not-a-real-share");
  await expect(page.getByText(/invalid or expired/i)).toBeVisible();
});

test("unauthenticated portal shows invalid", async ({ page }) => {
  await page.goto("/portal");
  await expect(page.getByRole("heading", { name: "Shared record" })).toBeVisible();
  await expect(page.getByText(/invalid or expired/i)).toBeVisible();
});
