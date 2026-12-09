import { expect, test } from "@playwright/test";

test("live OpenAPI, branding, me, actions, objects, status", async ({ request }) => {
  const branding = await request.get("/api/v2/branding");
  expect(branding.ok()).toBeTruthy();
  const brand = (await branding.json()) as { name?: string };
  expect(brand.name).toBeTruthy();

  const me = await request.get("/api/v2/auth/me");
  expect(me.ok()).toBeTruthy();
  const user = (await me.json()) as { email?: string };
  expect(user.email).toMatch(/@/);

  const spec = await request.get("/api/v2/openapi.json");
  expect(spec.ok()).toBeTruthy();
  const doc = (await spec.json()) as { openapi?: string; paths?: Record<string, unknown> };
  expect(doc.openapi).toBe("3.1.0");
  expect(doc.paths?.["/api/v2/auth/login"]).toBeTruthy();
  expect(doc.paths?.["/api/v2/actions"]).toBeTruthy();
  expect(doc.paths?.["/api/v2/objects/base/company"]).toBeTruthy();

  const docs = await request.get("/api/v2/docs");
  expect(docs.ok()).toBeTruthy();
  expect(await docs.text()).toMatch(/swagger|openapi/i);

  const redoc = await request.get("/api/v2/redoc");
  expect(redoc.ok()).toBeTruthy();

  const actions = await request.get("/api/v2/actions");
  expect(actions.ok()).toBeTruthy();
  const listed = (await actions.json()) as { items?: { id: string }[] } | { id: string }[];
  const ids = Array.isArray(listed) ? listed.map((a) => a.id) : (listed.items ?? []).map((a) => a.id);
  expect(ids).toEqual(expect.arrayContaining(["base.search_companies", "base.flag_company"]));

  const companies = await request.get("/api/v2/objects/base/company");
  expect(companies.ok()).toBeTruthy();

  const partners = await request.get("/api/v2/objects/base/partner");
  expect(partners.ok()).toBeTruthy();

  const agents = await request.get("/api/v2/agents");
  expect(agents.ok()).toBeTruthy();

  const runs = await request.get("/api/v2/agent-runs");
  expect(runs.ok()).toBeTruthy();

  const status = await request.get("/api/v2/system/status");
  expect(status.ok()).toBeTruthy();
  const st = (await status.json()) as { status?: string };
  expect(st.status).toBeTruthy();
});

test("CSRF is required on cookie mutations", async ({ request }) => {
  const r = await request.post("/api/v2/objects/base/company", {
    headers: { "content-type": "application/json" },
    data: { name: "csrf-should-fail" },
  });
  expect(r.status()).toBe(403);
  const body = (await r.json()) as { code?: string };
  expect(body.code ?? "").toMatch(/csrf/i);
});
