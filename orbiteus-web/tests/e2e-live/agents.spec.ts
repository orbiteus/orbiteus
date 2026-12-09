import { expect, test } from "@playwright/test";

import { unique } from "./helpers";

test("create a personal agent without a canvas", async ({ page }) => {
  const code = unique("ag").replace(/[^a-z0-9_]/gi, "").slice(0, 24).toLowerCase();
  const name = `Desk ${code}`;
  await page.goto("/agents/new");
  await expect(page.getByText(/canvas/i)).toHaveCount(0);
  await page.getByLabel("Code").fill(code);
  await page.getByLabel("Name").fill(name);
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page).toHaveURL(/\/agents$/);
  await expect(page.getByText(name)).toBeVisible();
  await page.getByText(name).click();
  await expect(page.getByRole("heading", { name: `Edit ${code}` })).toBeVisible();
});

test("agent console is a chat, not a canvas", async ({ page }) => {
  await page.goto("/assistant");
  await expect(page.getByRole("heading", { name: "Agent Console" })).toBeVisible();
  await expect(page.getByText(/canvas/i)).toHaveCount(0);
  await expect(page.getByPlaceholder(/ask the assistant/i)).toBeVisible();
});
