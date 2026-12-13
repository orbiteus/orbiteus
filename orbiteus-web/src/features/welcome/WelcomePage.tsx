import { Link } from "react-router";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { WelcomeHeroLoop } from "@/features/welcome/WelcomeHeroLoop";
import { applyBranding, useBranding } from "@/lib/branding";

const SITE = "https://orbiteus.com";

const TOC = [
  ["what-it-is", "What it is"],
  ["why", "Why"],
  ["what-you-can-build", "What you can build"],
  ["how-to-use-it", "How to use it"],
  ["screenshots", "Screenshots"],
  ["engine-matrix", "Engine matrix"],
] as const;

const PILLS = [
  "v2.0.0",
  "MIT",
  "100% Rust",
  "React + Vite",
  "PostgreSQL 16 + pgvector",
  "Redis",
  "CRM ready",
  "ERP ready",
  "Single source of truth",
  "Machine attention",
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

function Figure({ src, alt }: { src: string; alt: string }) {
  return (
    <figure className="overflow-hidden rounded-2xl border border-zinc-200 bg-zinc-950 shadow-sm">
      <img src={src} alt={alt} className="block h-auto w-full" />
    </figure>
  );
}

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
    <div className="min-h-screen bg-white text-zinc-900">
      <header className="sticky top-0 z-20 border-b border-zinc-200/80 bg-white/90 backdrop-blur">
        <div className="mx-auto flex h-16 max-w-6xl items-center justify-between gap-4 px-4">
          <a href="#top" className="flex items-center gap-2.5">
            <img src="/welcome/symbol-readme.svg" alt="" className="h-8 w-8 rounded-lg" />
            <span className="text-sm font-semibold tracking-tight">{name}</span>
          </a>
          <nav className="hidden items-center gap-5 text-sm text-zinc-600 xl:flex">
            {TOC.slice(0, 3).map(([id, label]) => (
              <a key={id} className="hover:text-zinc-900" href={`#${id}`}>
                {label}
              </a>
            ))}
          </nav>
          <Button asChild size="sm">
            <Link to="/login">{t("welcome.loginToDemo")}</Link>
          </Button>
        </div>
      </header>

      <main id="top">
        <section className="border-b border-zinc-100">
          <div className="mx-auto grid max-w-6xl items-center gap-8 px-4 py-10 md:grid-cols-2">
            <div>
              <p className="text-xs font-semibold uppercase tracking-[0.18em] text-zinc-400">
                {t("welcome.demoEyebrow")}
              </p>
              <h1 className="mt-3 text-3xl font-semibold tracking-tight sm:text-4xl">{name}</h1>
              <p className="mt-3 text-base leading-snug text-zinc-600">{t("welcome.tagline")}</p>
              <p className="mt-3 text-sm leading-relaxed text-zinc-500">{t("welcome.demoHint")}</p>
              <div className="mt-6 flex flex-wrap gap-3">
                <Button asChild className="h-11 rounded-lg px-6 text-base">
                  <Link to="/login">{t("welcome.loginToDemo")}</Link>
                </Button>
                <Button asChild variant="outline" className="h-11 rounded-lg px-6 text-base">
                  <a href={SITE}>{t("welcome.startBuildingNow")}</a>
                </Button>
              </div>
              <ul className="mt-6 flex flex-wrap gap-2">
                {PILLS.map((pill) => (
                  <li
                    key={pill}
                    className="rounded-full border border-zinc-200 bg-zinc-50 px-3 py-1 text-xs font-medium text-zinc-600"
                  >
                    {pill}
                  </li>
                ))}
              </ul>
            </div>
            <WelcomeHeroLoop />
          </div>
        </section>

        <section id="what-it-is" className="border-t border-zinc-100 bg-zinc-50 py-12">
          <div className="mx-auto max-w-6xl px-4">
            <p className="text-xs font-semibold uppercase tracking-[0.16em] text-zinc-400">
              {t("welcome.contents")}
            </p>
            <h2 className="mt-2 max-w-3xl text-2xl font-semibold tracking-tight">{t("welcome.whatItIs")}</h2>
            <div className="mt-6 max-w-3xl rounded-md border border-blue-200 border-l-4 border-l-[#2563eb] bg-[#eff6ff] px-4 py-3">
              <ul className="list-disc space-y-2 pl-5 text-base font-semibold leading-snug text-[#2563eb]">
                <li>{t("welcome.whatItIsPoint1")}</li>
                <li>{t("welcome.whatItIsPoint2")}</li>
                <li>{t("welcome.whatItIsPoint3")}</li>
              </ul>
            </div>
            <p className="mt-8 max-w-3xl text-base leading-relaxed text-zinc-600">{t("welcome.whatItIsBody")}</p>
          </div>
        </section>

        <section id="why" className="py-12">
          <div className="mx-auto max-w-6xl px-4">
            <h2 className="max-w-3xl text-2xl font-semibold tracking-tight">{t("welcome.why")}</h2>
            <div className="mt-6 max-w-3xl rounded-md border border-violet-200 border-l-4 border-l-[#6200ff] bg-[#f5f3ff] px-4 py-3">
              <ul className="list-disc space-y-2 pl-5 text-base font-semibold leading-snug text-[#6200ff]">
                <li>{t("welcome.whyPoint1")}</li>
                <li>{t("welcome.whyPoint2")}</li>
                <li>{t("welcome.whyPoint3")}</li>
              </ul>
            </div>
            <p className="mt-8 max-w-3xl text-base leading-relaxed text-zinc-600">{t("welcome.whyLead")}</p>
            <p className="mt-4 max-w-3xl text-base leading-relaxed text-zinc-600">{t("welcome.whyRust")}</p>
            <p className="mt-4 max-w-3xl text-base leading-relaxed text-zinc-600">{t("welcome.whyReact")}</p>
          </div>
        </section>

        <section id="what-you-can-build" className="border-t border-zinc-100 py-12">
          <div className="mx-auto max-w-6xl space-y-12 px-4">
            <div className="max-w-3xl">
              <h2 className="text-3xl font-semibold tracking-tight">{t("welcome.whatYouCanBuild")}</h2>
              <p className="mt-4 text-base leading-relaxed text-zinc-600">
                {t("welcome.whatYouCanBuildLead")}
              </p>
            </div>

            <article className="space-y-6">
              <div className="max-w-3xl">
                <p className="text-xs font-semibold uppercase tracking-[0.16em] text-zinc-400">01</p>
                <h3 className="mt-2 text-2xl font-semibold tracking-tight">{t("welcome.build.erp.title")}</h3>
                <p className="mt-3 text-base leading-relaxed text-zinc-600">{t("welcome.build.erp.blurb")}</p>
              </div>
              <Figure src="/welcome/fig-erp-crm.svg" alt={t("welcome.build.erp.title")} />
            </article>

            <article className="space-y-6">
              <div className="max-w-3xl">
                <p className="text-xs font-semibold uppercase tracking-[0.16em] text-zinc-400">02</p>
                <h3 className="mt-2 text-2xl font-semibold tracking-tight">{t("welcome.build.ssot.title")}</h3>
                <p className="mt-3 text-base leading-relaxed text-zinc-600">{t("welcome.build.ssot.blurb")}</p>
              </div>
              <Figure src="/welcome/fig-ssot-violet.svg" alt={t("welcome.build.ssot.title")} />
            </article>

            <article className="space-y-6">
              <div className="max-w-3xl">
                <p className="text-xs font-semibold uppercase tracking-[0.16em] text-zinc-400">03</p>
                <h3 className="mt-2 text-2xl font-semibold tracking-tight">
                  {t("welcome.build.attention.title")}
                </h3>
                <p className="mt-3 text-base leading-relaxed text-zinc-600">
                  {t("welcome.build.attention.blurb")}
                </p>
              </div>
              <Figure src="/welcome/fig-attention.svg" alt={t("welcome.build.attention.title")} />
            </article>
          </div>
        </section>

        <section id="how-to-use-it" className="border-y border-zinc-100 bg-zinc-50 py-12">
          <div className="mx-auto max-w-6xl px-4">
            <h2 className="text-2xl font-semibold tracking-tight">{t("welcome.howToUse")}</h2>
            <p className="mt-4 max-w-3xl text-lg font-medium leading-snug text-zinc-800">{t("welcome.howToUseLead")}</p>
            <p className="mt-3 max-w-3xl text-base leading-relaxed text-zinc-600">{t("welcome.howToUseBody")}</p>
            <div className="mt-6">
              <Button asChild className="h-11 rounded-lg px-6 text-base">
                <Link to="/login">{t("welcome.loginToDemo")}</Link>
              </Button>
            </div>
          </div>
        </section>

        <section id="screenshots" className="py-12">
          <div className="mx-auto max-w-6xl px-4">
            <h2 className="text-3xl font-semibold tracking-tight">{t("welcome.screenshots")}</h2>
            <figure className="mt-8 overflow-hidden rounded-2xl border border-zinc-200 bg-white shadow-sm">
              <img
                src="/welcome/system-status.png"
                alt={t("systemStatus.title")}
                className="block h-auto w-full"
              />
              <figcaption className="border-t border-zinc-100 px-5 py-3 text-sm text-zinc-500">
                {t("systemStatus.title")}
              </figcaption>
            </figure>
          </div>
        </section>

        <section id="engine-matrix" className="border-t border-zinc-100 bg-zinc-50 py-12">
          <div className="mx-auto max-w-6xl space-y-12 px-4">
            <div>
              <h2 className="text-3xl font-semibold tracking-tight">{t("welcome.engineMatrix")}</h2>
              <p className="mt-3 text-base text-zinc-600">{t("welcome.engineMatrixLead")}</p>
            </div>
            {MATRIX.map((block) => (
              <div key={block.heading}>
                <h3 className="mb-5 text-lg font-semibold tracking-tight">{block.heading}</h3>
                <div className="grid gap-4 sm:grid-cols-3">
                  {block.items.map((item) => (
                    <div
                      key={item.title}
                      className="rounded-2xl border border-zinc-200 bg-white p-6 shadow-sm"
                    >
                      <img src={item.icon} alt="" className="h-10 w-10" />
                      <p className="mt-4 font-semibold tracking-tight">{item.title}</p>
                      <p className="mt-2 text-sm leading-relaxed text-zinc-500">{item.body}</p>
                    </div>
                  ))}
                </div>
              </div>
            ))}
          </div>
        </section>
      </main>

      <footer className="border-t border-zinc-200 bg-white">
        <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-3 px-4 py-6 text-sm text-zinc-500">
          <span
            className={
              healthErr
                ? "rounded-full bg-red-50 px-3 py-1 font-medium text-red-700"
                : "rounded-full bg-emerald-50 px-3 py-1 font-medium text-emerald-800"
            }
          >
            {healthErr
              ? t("welcome.backendUnreachable")
              : health
                ? t("welcome.backendStatus", { status: "ready" })
                : t("welcome.pingingBackend")}
          </span>
          <div className="flex flex-wrap gap-4">
            <a className="hover:text-zinc-900" href="/health/ready">
              /health/ready
            </a>
            <a className="hover:text-zinc-900" href="/api/v2/docs" rel="noreferrer" target="_blank">
              {t("welcome.openapiDocs")}
            </a>
            <a className="hover:text-zinc-900" href={SITE}>
              {t("welcome.startBuildingNow")}
            </a>
          </div>
        </div>
      </footer>
    </div>
  );
}
