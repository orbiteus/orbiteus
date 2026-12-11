import { Link } from "react-router";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { BrandLogo } from "@/components/branding/BrandLogo";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { applyBranding, useBranding } from "@/lib/branding";

const BUILD_CARDS = ["erp", "ssot", "attention"] as const;
const PILLARS = ["workplace", "agents"] as const;

type ReadyJson = { status?: string };

export function WelcomePage() {
  const branding = useBranding();
  const { t } = useTranslation();
  const [health, setHealth] = useState<ReadyJson | null>(null);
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
        const j = (await r.json()) as ReadyJson;
        if (!cancelled) setHealth(j);
      } catch {
        if (!cancelled) setHealthErr(true);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const name = branding.data?.name ?? "";
  return (
    <div className="min-h-screen bg-zinc-50 px-6 py-10 text-zinc-900">
      <div className="mx-auto flex w-full max-w-5xl flex-col gap-10">
        <header className="flex flex-col items-start gap-3 border-b border-zinc-200 pb-6">
          <BrandLogo
            mark
            src={branding.data?.mark_url ?? "/branding/mark.svg"}
            alt=""
            className="h-14 w-14"
          />
          <p className="max-w-3xl text-sm leading-relaxed text-zinc-600">
            {t("welcome.tagline")}
          </p>
        </header>

        <section className="flex flex-col items-start gap-4">
          <h1 className="text-3xl font-semibold tracking-tight sm:text-4xl">
            {t("welcome.title", { name })}
          </h1>
          <p className="max-w-3xl text-base leading-relaxed text-zinc-600">
            {t("welcome.body")}
          </p>
          <Button asChild>
            <Link to="/login">{t("login.submit")}</Link>
          </Button>
        </section>

        <section>
          <h2 className="mb-4 text-lg font-semibold">{t("welcome.whatYouCanBuild")}</h2>
          <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
            {BUILD_CARDS.map((key) => (
              <Card key={key} className="flex h-full flex-col gap-2 p-6">
                <h3 className="text-base font-semibold">{t(`welcome.build.${key}.title`)}</h3>
                <p className="text-sm text-zinc-600">{t(`welcome.build.${key}.blurb`)}</p>
              </Card>
            ))}
          </div>
        </section>

        <section>
          <h2 className="mb-4 text-lg font-semibold">{t("welcome.whatShips")}</h2>
          <div className="grid gap-4 md:grid-cols-2">
            {PILLARS.map((key) => (
              <Card key={key} className="flex h-full flex-col gap-2 p-6">
                <h3 className="text-base font-semibold">{t(`welcome.pillar.${key}.title`)}</h3>
                <p className="text-sm text-zinc-600">{t(`welcome.pillar.${key}.blurb`)}</p>
              </Card>
            ))}
          </div>
        </section>

        <section className="flex flex-col gap-3">
          <h2 className="text-lg font-semibold">{t("welcome.liveStatus")}</h2>
          <div className="flex flex-wrap items-center gap-3 text-sm">
            <span
              className={
                healthErr
                  ? "rounded-full bg-red-100 px-3 py-1 font-medium text-red-800"
                  : "rounded-full bg-emerald-100 px-3 py-1 font-medium text-emerald-800"
              }
            >
              {healthErr
                ? t("welcome.backendUnreachable")
                : health
                  ? t("welcome.backendStatus", { status: "ready" })
                  : t("welcome.pingingBackend")}
            </span>
            <a className="underline-offset-4 hover:underline" href="/health/ready">
              /health/ready
            </a>
            <a
              className="underline-offset-4 hover:underline"
              href="/api/v2/docs"
              rel="noreferrer"
              target="_blank"
            >
              {t("welcome.openapiDocs")}
            </a>
          </div>
        </section>
      </div>
    </div>
  );
}
