import { expect, test } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.route("**/api/v2/**", async (route) => {
    const url = route.request().url();
    const method = route.request().method();
    if (url.includes("/auth/me")) {
      await route.fulfill({
        json: {
          id: "1",
          email: "ada@acme.test",
          name: "Ada",
          roles: ["kernel.admin"],
          is_superadmin: true,
          language: "en",
          timezone: "UTC",
          tenant: { id: "t", slug: "acme", name: "Acme" },
        },
      });
      return;
    }
    if (url.includes("/branding") && !url.includes("logo")) {
      await route.fulfill({
        json: {
          name: "Acme Ops",
          slug: "acme-ops",
          accent: "zinc",
          show_engine_badge: false,
          logo_url: "/api/v2/branding/logo",
        },
      });
      return;
    }
    if (url.includes("/branding/logo")) {
      await route.fulfill({ status: 404, body: "" });
      return;
    }
    if (url.includes("/api/v2/agents") && method === "GET" && !url.includes("runs")) {
      await route.fulfill({
        json: { items: [{ code: "assistant", name: "Assistant" }] },
      });
      return;
    }
    if (url.includes("/agents/assistant/runs") && method === "POST") {
      await route.fulfill({
        status: 201,
        json: {
          id: "run-1",
          status: "succeeded",
          conversation_id: "c1",
          output: `Pipeline\n\`\`\`orbiteus-chart\n{"type":"bar","title":"Pipeline","categories":["A","B"],"series":[{"name":"V","data":[1,2]}]}\n\`\`\``,
        },
      });
      return;
    }
    if (url.includes("/agent-runs")) {
      await route.fulfill({
        json: {
          items: [
            {
              id: "run-1",
              status: "succeeded",
              prompt: "show pipeline",
              conversation_id: "c1",
              output: `Pipeline\n\`\`\`orbiteus-chart\n{"type":"bar","title":"Pipeline","categories":["A","B"],"series":[{"name":"V","data":[1,2]}]}\n\`\`\``,
              messages: [{ role: "assistant", content: "ok" }],
            },
          ],
        },
      });
      return;
    }
    await route.fulfill({ json: { items: [] } });
  });
});

test("agent console lists conversations and renders a chart fence", async ({ page }) => {
  await page.goto("/assistant");
  await expect(page.getByRole("heading", { name: "Agent Console" })).toBeVisible();
  await expect(page.getByRole("button", { name: "New" })).toBeVisible();
  await expect(page.getByText("Pipeline", { exact: true }).first()).toBeVisible();
  await expect(page.locator("svg").first()).toBeVisible();
  await page.getByPlaceholder("Ask the assistant…").fill("what is short today?");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByLabel("Agent", { exact: true })).toBeVisible();
});
