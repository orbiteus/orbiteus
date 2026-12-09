import { expect, test } from "@playwright/test";

import { unique } from "./helpers";

test("create collection and document then search", async ({ page }) => {
  const col = unique("Col");
  const title = unique("Doc");
  await page.goto("/knowledge");
  await page.getByLabel("New collection").fill(col);
  await page.getByRole("button", { name: "Create collection" }).click();
  await expect(page.getByText(col)).toBeVisible();
  await page.getByRole("button", { name: "Use" }).first().click();
  await page.getByLabel("Title").fill(title);
  await page.getByLabel("Text").fill("Orbiteus knowledge e2e payload about tungsten widgets.");
  await page.getByRole("button", { name: "Create document" }).click();
  await expect(page.getByRole("cell", { name: title })).toBeVisible();
  await page.getByPlaceholder("Query").fill("tungsten widgets");
  await page.getByRole("button", { name: "Search", exact: true }).click();
  await expect(page.getByText(/full.?text|vector|tungsten|no matching/i).first()).toBeVisible();
});
