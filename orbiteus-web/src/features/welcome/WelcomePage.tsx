import { Link } from "react-router";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { applyBranding, useBranding } from "@/lib/branding";

const TOC = [
  ["what-it-is", "What it is"],
  ["what-you-can-build", "What you can build"],
  ["how-to-use-it", "How to use it"],
  ["screenshots", "Screenshots"],
  ["engine-matrix", "Engine matrix"],
] as const;

const BADGES: { label: string; value: string; color: string }[] = [
  { label: "version", value: "v2.0.0", color: "#4c6ef5" },
  { label: "license", value: "MIT", color: "#40c057" },
  { label: "backend", value: "100% Rust", color: "#ffa94d" },
  { label: "frontend", value: "React + Vite", color: "#22b8cf" },
  { label: "db", value: "PostgreSQL 16 + pgvector", color: "#339af0" },
  { label: "cache", value: "Redis", color: "#ff6b6b" },
  { label: "CRM", value: "ready", color: "#f06595" },
  { label: "ERP", value: "ready", color: "#845ef7" },
  { label: "single source of truth", value: "", color: "#20c997" },
  { label: "machine attention", value: "", color: "#fcc419" },
];

const MATRIX: { heading: string; items: { icon: string; title: string; body: string }[] }[] = [
  {
    heading: "Backend",
    items: [
      {
        icon: "/welcome/emx/backend-postgres.svg",
        title: "PostgreSQL + pgvector",
        body: "Tenant-scoped data, embeddings, migrations from your models.",
      },
      {
        icon: "/welcome/emx/backend-fastapi.svg",
        title: "100% Rust HTTP",
        body: "REST + OpenAPI, structured logs, cookies, the same process for API and background work.",
      },
      {
        icon: "/welcome/emx/backend-redis-jobs.svg",
        title: "Redis + workers",
        body: "Cache, rate limits, outbox, scheduled jobs, signed webhooks, live updates.",
      },
    ],
  },
  {
    heading: "Workplace (React)",
    items: [
      {
        icon: "/welcome/emx/frontend-shell.svg",
        title: "React + Vite",
        body: "Internal workplace, cookie session, white-label chrome.",
      },
      {
        icon: "/welcome/emx/frontend-views.svg",
        title: "Hand-built screens",
        body: "List, form, and domain pages you (or your agent) write — not generic field-loop forms.",
      },
      {
        icon: "/welcome/emx/frontend-command.svg",
        title: "Command palette",
        body: "⌘K wired to engine actions.",
      },
    ],
  },
  {
    heading: "Portal",
    items: [
      {
        icon: "/welcome/emx/portal-external.svg",
        title: "Partner-facing access",
        body: "Same app, portal scope for external users.",
      },
      {
        icon: "/welcome/emx/portal-share.svg",
        title: "Share links",
        body: "Scoped access for customers or vendors.",
      },
      {
        icon: "/welcome/emx/portal-api.svg",
        title: "Same-origin API",
        body: "Browser talks to /api on the same host — no CORS theatre.",
      },
    ],
  },
  {
    heading: "Built-in AI layer",
    items: [
      {
        icon: "/welcome/emx/ai-byok.svg",
        title: "Bring your own keys",
        body: "Your provider, encrypted credentials, model + budget in admin.",
      },
      {
        icon: "/welcome/emx/ai-tools.svg",
        title: "Tools under the same rules",
        body: "Agents call actions with the same permissions and audit as people.",
      },
      {
        icon: "/welcome/emx/ai-stream.svg",
        title: "Chat + retrieval",
        body: "Streaming assistant, knowledge, embeddings when you attach a provider.",
      },
    ],
  },
];

export function WelcomePage() {
  const branding = useBranding();
  const { t } = useTranslation();
  const [health, setHealth] = useState(false);
  const [healthErr, setHealthErr] = useState(false);

  useEffect(() => {
    if (branding.data) applyBranding(branding.data);
  }, [branding.data]);

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const r = await fetch("/health/ready");
        if (!r.ok) throw new Error("bad");
        if (!cancelled) setHealth(true);
      } catch {
        if (!cancelled) setHealthErr(true);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const name = branding.data?.name || "Orbiteus";

  return (
    <div className="min-h-screen bg-[#0d1117] px-4 py-12 text-[#e6edf3]">
      <div className="mx-auto flex w-full max-w-5xl flex-col gap-12">
        <header className="flex flex-col items-center text-center">
          <img
            src="/welcome/symbol-readme.svg"
            alt={name}
            className="mb-8 h-40 w-40 rounded-[1.75rem]"
          />
          <h1 className="text-5xl font-semibold tracking-tight">{name}</h1>
          <p className="mt-6 max-w-3xl text-2xl font-semibold leading-snug">
            {t("welcome.tagline")}
          </p>
          <hr className="my-8 w-full border-[#21262d]" />
          <p className="max-w-3xl text-base font-semibold leading-relaxed">
            {t("welcome.body")}
          </p>
          <div className="mt-6 flex max-w-3xl flex-wrap justify-center gap-2">
            {BADGES.map((b) => (
              <span
                key={b.label + b.value}
                className="inline-flex overflow-hidden rounded-md text-xs font-semibold text-white"
              >
                {b.value ? (
                  <>
                    <span className="bg-[#3d444d] px-2 py-1">{b.label}</span>
                    <span className="px-2 py-1" style={{ background: b.color }}>
                      {b.value}
                    </span>
                  </>
                ) : (
                  <span className="px-2 py-1" style={{ background: b.color }}>
                    {b.label}
                  </span>
                )}
              </span>
            ))}
          </div>
        </header>

        <p className="text-sm leading-relaxed text-[#8b949e]">
          <span className="font-semibold text-[#e6edf3]">Contents:</span>{" "}
          {TOC.map(([id, label], i) => (
            <span key={id}>
              {i > 0 ? " · " : null}
              <a className="text-[#58a6ff] hover:underline" href={`#${id}`}>
                {label}
              </a>
            </span>
          ))}
        </p>

        <p className="flex flex-col items-center gap-3">
          <Link to="/login" className="block w-full max-w-[560px]">
            <img
              src="/welcome/cta-start-building-now.svg"
              alt="START BUILDING NOW"
              className="h-auto w-full"
            />
          </Link>
          <Link className="text-sm text-[#58a6ff] hover:underline" to="/login">
            {t("login.submit")}
          </Link>
        </p>

        <section id="what-it-is" className="space-y-4">
          <h2 className="border-b border-[#21262d] pb-2 text-2xl font-semibold">{t("welcome.whatItIs")}</h2>
          <p className="max-w-3xl text-base leading-relaxed text-[#c9d1d9]">{t("welcome.whatItIsBody")}</p>
        </section>

        <section id="what-you-can-build" className="space-y-8">
          <h2 className="border-b border-[#21262d] pb-2 text-2xl font-semibold">
            {t("welcome.whatYouCanBuild")}
          </h2>
          <p className="max-w-3xl text-base leading-relaxed text-[#c9d1d9]">{t("welcome.whatYouCanBuildLead")}</p>

          <div className="space-y-3">
            <h3 className="text-xl font-semibold">1. {t("welcome.build.erp.title")}</h3>
            <p className="max-w-3xl text-base leading-relaxed text-[#c9d1d9]">{t("welcome.build.erp.blurb")}</p>
            <img
              src="/welcome/fig-erp-crm.svg"
              alt=""
              className="w-full rounded-xl border border-[#21262d]"
            />
          </div>
          <div className="space-y-3">
            <h3 className="text-xl font-semibold">2. {t("welcome.build.ssot.title")}</h3>
            <p className="max-w-3xl text-base leading-relaxed text-[#c9d1d9]">{t("welcome.build.ssot.blurb")}</p>
            <img
              src="/welcome/fig-ssot-violet.svg"
              alt=""
              className="w-full rounded-xl border border-[#21262d]"
            />
          </div>
          <div className="space-y-3">
            <h3 className="text-xl font-semibold">3. {t("welcome.build.attention.title")}</h3>
            <p className="max-w-3xl text-base leading-relaxed text-[#c9d1d9]">
              {t("welcome.build.attention.blurb")}
            </p>
            <img
              src="/welcome/fig-attention.svg"
              alt=""
              className="w-full rounded-xl border border-[#21262d]"
            />
          </div>
        </section>

        <section id="how-to-use-it" className="space-y-4">
          <h2 className="border-b border-[#21262d] pb-2 text-2xl font-semibold">{t("welcome.howToUse")}</h2>
          <p className="max-w-3xl text-base font-semibold leading-relaxed">{t("welcome.howToUseLead")}</p>
          <p className="max-w-3xl text-base leading-relaxed text-[#c9d1d9]">{t("welcome.howToUseBody")}</p>
        </section>

        <section id="screenshots" className="space-y-4">
          <h2 className="border-b border-[#21262d] pb-2 text-2xl font-semibold">{t("welcome.screenshots")}</h2>
          <img
            src="/welcome/system-status.png"
            alt="System status"
            className="w-full rounded-xl border border-[#21262d]"
          />
          <p className="text-center font-semibold">System status</p>
        </section>

        <section id="engine-matrix" className="space-y-8">
          <h2 className="border-b border-[#21262d] pb-2 text-2xl font-semibold">{t("welcome.engineMatrix")}</h2>
          <p className="text-[#c9d1d9]">{t("welcome.engineMatrixLead")}</p>
          {MATRIX.map((block) => (
            <div key={block.heading}>
              <h3 className="mb-4 text-lg font-semibold">{block.heading}</h3>
              <div className="grid gap-4 sm:grid-cols-3">
                {block.items.map((item) => (
                  <div
                    key={item.title}
                    className="flex flex-col items-center gap-3 rounded-xl border border-[#21262d] bg-[#161b22] p-5 text-center"
                  >
                    <img src={item.icon} alt="" className="h-12 w-12" />
                    <p className="font-semibold">{item.title}</p>
                    <p className="text-sm text-[#8b949e]">{item.body}</p>
                  </div>
                ))}
              </div>
            </div>
          ))}
        </section>

        <section className="flex flex-wrap items-center gap-3 border-t border-[#21262d] pt-6 text-sm">
          <span
            className={
              healthErr
                ? "rounded-full bg-red-950 px-3 py-1 font-medium text-red-300"
                : "rounded-full bg-emerald-950 px-3 py-1 font-medium text-emerald-300"
            }
          >
            {healthErr
              ? t("welcome.backendUnreachable")
              : health
                ? t("welcome.backendStatus", { status: "ready" })
                : t("welcome.pingingBackend")}
          </span>
          <a className="text-[#58a6ff] hover:underline" href="/health/ready">
            /health/ready
          </a>
          <a className="text-[#58a6ff] hover:underline" href="/api/v2/docs" rel="noreferrer" target="_blank">
            {t("welcome.openapiDocs")}
          </a>
        </section>
      </div>
    </div>
  );
}
