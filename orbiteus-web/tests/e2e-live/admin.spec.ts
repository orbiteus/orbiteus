import { expect, test } from "@playwright/test";

import { unique } from "./helpers";

test("PAT is shown once from the tokens screen", async ({ page }) => {
  const name = unique("pat");
  await page.goto("/admin/tokens");
  await page.getByRole("button", { name: "New token" }).click();
  await page.getByLabel("Name").fill(name);
  await page.getByRole("button", { name: "Create" }).click();
  await expect(page.getByText(/will not be shown again/i)).toBeVisible();
  await expect(page.getByText(/orb_pat_[A-Za-z0-9_-]{20,}/)).toBeVisible();
});

test("create a webhook subscriber", async ({ page }) => {
  const name = unique("hook");
  await page.goto("/admin/webhooks/new");
  await page.getByLabel("Name").fill(name);
  await page.getByLabel("URL").fill("https://example.com/orbiteus-e2e");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText(/HMAC secret/i)).toBeVisible();
  await page.goto("/admin/webhooks");
  await expect(page.getByText(name)).toBeVisible();
});

test("create a connector row", async ({ page }) => {
  const name = unique("conn");
  await page.goto("/admin/connectors");
  await page.getByLabel("Name").fill(name);
  await page.getByLabel("Base URL").fill("https://example.com");
  await page.getByRole("button", { name: "Create http_json" }).click();
  await expect(page.getByText(name)).toBeVisible();
});

test("module catalog shows core cards", async ({ page }) => {
  await page.goto("/admin/modules");
  await expect(page.getByRole("heading", { name: "Base" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Locales" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Authentication" })).toBeVisible();
});

test("system status reports overall health", async ({ page }) => {
  await page.goto("/admin/system");
  await expect(page.getByText(/Overall:/)).toBeVisible();
});

test("audit log lists kernel events", async ({ page }) => {
  await page.goto("/admin/audit");
  await expect(page.getByRole("heading", { name: "Audit log" })).toBeVisible();
  await expect(page.getByText(/auth\.|object\.|admin\.|login|No /i).first()).toBeVisible();
});

test("create eval suite", async ({ page }) => {
  const name = unique("eval");
  await page.goto("/admin/evals/new");
  await page.getByLabel("Name").fill(name);
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("heading", { name: "Eval suite" })).toBeVisible();
});
