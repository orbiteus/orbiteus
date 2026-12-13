import { expect, test } from "@playwright/test";

import { E2E_EMAIL, signIn } from "./helpers";

test("wrong password stays on login with an error", async ({ page }) => {
  await page.goto("/login");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await page.getByLabel(/email/i).fill(E2E_EMAIL);
  await page.getByLabel(/^password$/i).fill("definitely-not-the-password");
  await page.getByRole("button", { name: /sign in/i }).click();
  await expect(page.getByRole("alert")).toBeVisible();
  await expect(page).toHaveURL(/\/login/);
});

test("bootstrap admin signs in to dashboard and logs out", async ({ page }) => {
  await signIn(page);
  await expect(page.getByRole("heading", { name: "Dashboard" })).toBeVisible();
  await page.getByRole("button", { name: E2E_EMAIL }).click();
  await page.getByRole("button", { name: /log out/i }).click();
  await expect(page).toHaveURL(/\/login/);
  await page.goto("/");
  await expect(page.getByRole("heading", { name: /^why$/i })).toBeVisible();
  await expect(page).toHaveURL(/\/$/);
});
