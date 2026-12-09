import { mkdirSync } from "node:fs";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";

import { chromium, type FullConfig } from "@playwright/test";

import { E2E_EMAIL, E2E_PASSWORD } from "./helpers";

const authFile = fileURLToPath(new URL("./.auth/admin.json", import.meta.url));

async function waitForEngine(baseURL: string): Promise<void> {
  const deadline = Date.now() + 90_000;
  let last = "";
  while (Date.now() < deadline) {
    try {
      const r = await fetch(`${baseURL}/api/v2/branding`);
      if (r.ok) return;
      last = `${r.status} ${r.statusText}`;
    } catch (e) {
      last = e instanceof Error ? e.message : String(e);
    }
    await new Promise((resolve) => setTimeout(resolve, 1000));
  }
  throw new Error(
    `Engine not reachable at ${baseURL} (${last}). Start docker compose -f docker-compose.v2.yml --env-file .env.host up -d`,
  );
}

export default async function globalSetup(config: FullConfig): Promise<void> {
  const baseURL = config.projects[0]?.use.baseURL ?? "http://127.0.0.1:18080";
  await waitForEngine(baseURL);
  mkdirSync(dirname(authFile), { recursive: true });
  const browser = await chromium.launch();
  const page = await browser.newPage({ baseURL });
  await page.goto("/login");
  await page.getByLabel(/email/i).fill(E2E_EMAIL);
  await page.getByLabel(/^password$/i).fill(E2E_PASSWORD);
  await page.getByRole("button", { name: /sign in/i }).click();
  await page.getByRole("navigation", { name: "Workplace" }).waitFor({ timeout: 20_000 });
  await page.context().storageState({ path: authFile });
  await browser.close();
}
