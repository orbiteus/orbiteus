import { expect, test } from "@playwright/test";

import { openCommandPalette, unique } from "./helpers";

test("search companies action returns the created row", async ({ page }) => {
  const name = unique("ActCo");
  await page.goto("/admin/companies/new");
  await page.getByLabel("Name").fill(name);
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText(name)).toBeVisible();

  await openCommandPalette(page);
  await page.getByRole("textbox", { name: "Search", exact: true }).fill("Search companies");
  await page.getByRole("button", { name: "Search companies" }).click();
  await expect(page.getByRole("heading", { name: "Search companies" })).toBeVisible();
  await page.getByLabel("Query").fill(name);
  await page.getByRole("button", { name: "Run" }).click();
  await expect(page.locator("pre")).toContainText(name);
});

test("flag company requires confirmation then writes", async ({ page }) => {
  const name = unique("FlagCo");
  await page.goto("/admin/companies/new");
  await page.getByLabel("Name").fill(name);
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText(name)).toBeVisible();

  await openCommandPalette(page);
  await page.getByRole("textbox", { name: "Search", exact: true }).fill("Flag company");
  await page.getByRole("button", { name: "Flag company for follow-up" }).click();
  await page.getByLabel("Record").selectOption({ label: name });
  await page.getByLabel("Needs follow-up").selectOption("true");
  await page.getByLabel("Note").fill("e2e follow-up");
  await page.getByRole("button", { name: "Run" }).click();
  await expect(page.getByRole("button", { name: "Confirm" })).toBeVisible();
  await page.getByRole("button", { name: "Confirm" }).click();
  await expect(page.locator("pre")).toBeVisible();

  await page.goto("/admin/companies");
  await page.getByText(name).click();
  await expect(page.locator("#co-note")).toHaveValue("e2e follow-up");
  await expect(page.locator('input[type="checkbox"]')).toBeChecked();
});
