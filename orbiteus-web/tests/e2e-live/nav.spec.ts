import { expect, test } from "@playwright/test";

test("Runs is the only current item on /agents/runs", async ({ page }) => {
  await page.goto("/agents/runs");
  const nav = page.getByRole("navigation", { name: "Workplace" });
  await expect(nav.getByRole("link", { name: "Runs" })).toHaveAttribute("aria-current", "page");
  await expect(nav.getByRole("link", { name: "Agents" })).not.toHaveAttribute("aria-current");
  const current = nav.locator('[aria-current="page"]');
  await expect(current).toHaveCount(1);
});

test("command palette jumps to Knowledge", async ({ page }) => {
  await page.goto("/home");
  await page.getByRole("button", { name: /search/i }).click();
  await page.getByRole("textbox", { name: "Search", exact: true }).fill("Knowledge");
  await page.getByRole("button", { name: "Knowledge" }).first().click();
  await expect(page).toHaveURL(/\/knowledge/);
  await expect(page.getByRole("heading", { name: "Knowledge" })).toBeVisible();
});
