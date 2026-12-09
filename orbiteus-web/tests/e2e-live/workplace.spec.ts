import { expect, test } from "@playwright/test";

import { unique } from "./helpers";

test.describe.configure({ mode: "serial" });

let companyName = "";
let partnerName = "";
let staffEmail = "";

test("create, edit, and list a company", async ({ page }) => {
  companyName = unique("Co");
  await page.goto("/admin/companies/new");
  await page.getByLabel("Name").fill(companyName);
  await page.getByLabel("VAT").fill("PL9999999999");
  await page.getByLabel("City").fill("Warsaw");
  await page.getByLabel("Country").fill("PL");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page).toHaveURL(/\/admin\/companies$/);
  await expect(page.getByText(companyName)).toBeVisible();
  await page.getByText(companyName).click();
  await expect(page.getByRole("heading", { name: /Edit Companies/ })).toBeVisible();
  await page.getByLabel("City").fill("Krakow");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText(companyName)).toBeVisible();
});

test("share link opens the partner portal", async ({ page, browser }) => {
  test.skip(!companyName, "company fixture missing");
  await page.goto("/admin/companies");
  await page.getByText(companyName).click();
  await page.getByRole("button", { name: "Create share link" }).click();
  const url = page.locator("p.font-mono, p.break-all").filter({ hasText: "/s/" });
  await expect(url).toBeVisible();
  const shareUrl = (await url.innerText()).trim();
  const guest = await browser.newContext();
  const portal = await guest.newPage();
  await portal.goto(shareUrl);
  await expect(portal.getByRole("heading", { name: "Shared record" })).toBeVisible();
  await expect(portal.getByText(companyName)).toBeVisible();
  await portal.getByPlaceholder(/write a comment/i).fill("Looks good");
  await portal.getByRole("button", { name: "Post" }).click();
  await expect(portal.getByText("Looks good")).toBeVisible();
  await guest.close();
});

test("create a partner", async ({ page }) => {
  partnerName = unique("Partner");
  await page.goto("/admin/partners");
  await page.getByRole("button", { name: "New partner" }).click();
  await page.getByLabel("Name").fill(partnerName);
  await page.getByRole("button", { name: "Create" }).click();
  await expect(page.getByText(partnerName)).toBeVisible();
});

test("create a staff user", async ({ page }) => {
  staffEmail = `${unique("staff")}@example.com`;
  await page.goto("/admin/users/new");
  await page.getByLabel("Email").fill(staffEmail);
  await page.getByLabel("Name").fill("Staff E2E");
  await page.getByLabel("Password").fill("staff-password-16");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page).toHaveURL(/\/admin\/users$/);
  await expect(page.getByText(staffEmail)).toBeVisible();
});
