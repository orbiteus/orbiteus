import { expect, type Page } from "@playwright/test";


export const E2E_EMAIL = process.env.E2E_EMAIL ?? "admin@example.com";
export const E2E_PASSWORD = process.env.E2E_PASSWORD ?? "change-me-in-dev-16chars";

export function unique(prefix: string): string {
  return `${prefix}-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

export async function signIn(page: Page, email = E2E_EMAIL, password = E2E_PASSWORD): Promise<void> {
  await page.goto("/login");
  await page.getByLabel(/email/i).fill(email);
  await page.getByLabel(/^password$/i).fill(password);
  await page.getByRole("button", { name: /sign in/i }).click();
  await expect(page.getByRole("navigation", { name: "Workplace" })).toBeVisible();
}

export async function openCommandPalette(page: Page): Promise<void> {
  await page.getByRole("button", { name: /search/i }).click();
  await expect(page.getByRole("textbox", { name: "Search", exact: true })).toBeVisible();
}
