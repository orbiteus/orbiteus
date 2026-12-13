import { expect, test } from "@playwright/test";

const SCREENS: { href: string; heading: string | RegExp }[] = [
  { href: "/home", heading: "Dashboard" },
  { href: "/settings/security", heading: "Security" },
  { href: "/settings/languages", heading: "Languages" },
  { href: "/assistant", heading: "Agent Console" },
  { href: "/agents", heading: "Agents" },
  { href: "/agents/new", heading: "New agent" },
  { href: "/agents/runs", heading: "Runs" },
  { href: "/agents/confirms", heading: "Confirmations" },
  { href: "/admin/companies", heading: "Companies" },
  { href: "/admin/companies/new", heading: /Create Companies/ },
  { href: "/admin/users", heading: "Users" },
  { href: "/admin/users/new", heading: "Create user" },
  { href: "/admin/modules", heading: "Module catalog" },
  { href: "/admin/audit", heading: "Audit log" },
  { href: "/admin/system", heading: "System status" },
  { href: "/admin/ai", heading: "AI Integration" },
  { href: "/admin/evals", heading: "Evals" },
  { href: "/admin/evals/new", heading: "New eval suite" },
  { href: "/admin/roles", heading: "Roles" },
  { href: "/admin/access", heading: "Access rights" },
  { href: "/admin/mail", heading: "Mail" },
  { href: "/admin/webhooks", heading: "Webhooks" },
  { href: "/admin/webhooks/new", heading: "Create Webhook" },
  { href: "/admin/attachments", heading: "Attachments" },
  { href: "/admin/objects", heading: "Models" },
  { href: "/admin/rules", heading: "Rules" },
  { href: "/admin/parameters", heading: "Parameters" },
  { href: "/admin/tokens", heading: "Personal access tokens" },
  { href: "/admin/connectors", heading: "Connectors" },
  { href: "/admin/sequences", heading: "Sequences" },
  { href: "/admin/schedules", heading: "Schedules" },
  { href: "/admin/partners", heading: "Partners" },
  { href: "/admin/branding", heading: "Branding" },
  { href: "/knowledge", heading: "Knowledge" },
];

for (const screen of SCREENS) {
  test(`live ${screen.href} renders ${screen.heading}`, async ({ page }) => {
    await page.goto(screen.href);
    await expect(page.locator("h1").first()).toHaveText(screen.heading);
  });
}

test("admin agent aliases redirect to unified lists", async ({ page }) => {
  await page.goto("/admin/agents");
  await expect(page).toHaveURL(/\/agents$/);
  await expect(page.getByRole("heading", { name: "Agents" })).toBeVisible();
  await page.goto("/admin/agent-runs");
  await expect(page).toHaveURL(/\/agents\/runs$/);
  await expect(page.getByRole("heading", { name: "Runs" })).toBeVisible();
});
