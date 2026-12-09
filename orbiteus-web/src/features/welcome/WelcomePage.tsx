import { Link } from "react-router";
import { useEffect } from "react";
import { useTranslation } from "react-i18next";

import { BrandLogo } from "@/components/branding/BrandLogo";
import { Button } from "@/components/ui/button";
import { applyBranding, useBranding } from "@/lib/branding";

export function WelcomePage() {
  const branding = useBranding();
  const { t } = useTranslation();
  useEffect(() => {
    if (branding.data) applyBranding(branding.data);
  }, [branding.data]);
  const name = branding.data?.name ?? "";
  return (
    <div className="flex min-h-screen flex-col items-center justify-center bg-zinc-50 p-8">
      <BrandLogo
        mark
        src={branding.data?.mark_url ?? "/branding/mark.svg"}
        alt=""
        className="mb-6 h-14 w-14"
      />
      <h1 className="text-2xl font-semibold tracking-tight">
        {t("welcome.title", { name })}
      </h1>
      <p className="mt-3 max-w-lg text-center text-zinc-600">{t("welcome.body")}</p>
      <div className="mt-8 flex flex-wrap items-center justify-center gap-3">
        <Button asChild>
          <Link to="/login">{t("login.submit")}</Link>
        </Button>
        <a
          className="text-sm font-medium text-zinc-600 underline-offset-4 hover:underline"
          href="/api/v2/docs"
          rel="noreferrer"
          target="_blank"
        >
          {t("welcome.openapiDocs")}
        </a>
      </div>
    </div>
  );
}
