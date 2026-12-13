import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, useNavigate, useSearchParams } from "react-router";

import { BrandLogo } from "@/components/branding/BrandLogo";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { api } from "@/lib/api";
import { meQuery } from "@/lib/auth";
import { applyBranding, useBranding } from "@/lib/branding";
import { toProblem } from "@/lib/problem";

export function LoginPage() {
  const branding = useBranding();
  const { t } = useTranslation();
  const nav = useNavigate();
  const qc = useQueryClient();
  const [params] = useSearchParams();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [totp, setTotp] = useState("");
  const [needsTotp, setNeedsTotp] = useState(false);
  const [sso, setSso] = useState(false);
  const [ssoLabel, setSsoLabel] = useState("");
  const [error, setError] = useState<string | null>(null);
  const next = params.get("next") || "/home";

  useEffect(() => {
    if (branding.data) applyBranding(branding.data);
  }, [branding.data]);

  useEffect(() => {
    void fetch("/api/v2/auth/oidc/config")
      .then((r) => r.json())
      .then((j: { enabled?: boolean; label?: string }) => {
        setSso(Boolean(j.enabled));
        setSsoLabel(j.label ?? "");
      })
      .catch(() => setSso(false));
  }, []);

  async function submit(withTotp: boolean) {
    setError(null);
    const { data, error: err } = await api.POST("/api/v2/auth/login", {
      body: {
        email,
        password,
        totp_code: withTotp ? totp : undefined,
      },
    });
    if (err) {
      setError(toProblem(err).detail ?? t("login.failed"));
      return;
    }
    if (data?.requires_totp) {
      setNeedsTotp(true);
      return;
    }
    if (data?.user) {
      qc.setQueryData(meQuery.queryKey, data.user);
    }
    void qc.invalidateQueries({ queryKey: meQuery.queryKey });
    nav(next);
  }

  const heading = branding.data?.name ?? "";
  const demoEmail = branding.data?.demo_email;
  const demoPassword = branding.data?.demo_password;
  const oidcErr = params.get("error");
  const oidcMsg =
    oidcErr === "auth.oidc_state"
      ? t("oidc.state")
      : oidcErr === "auth.oidc_domain"
        ? t("oidc.domain")
        : oidcErr === "auth.oidc_email_unverified"
          ? t("oidc.unverified")
          : oidcErr === "auth.oidc_no_account"
            ? t("oidc.noAccount")
            : oidcErr
              ? t("oidc.failed")
              : null;

  return (
    <div className="flex min-h-screen items-center justify-center bg-zinc-50 p-6">
      <Card className="w-full max-w-sm space-y-6 p-8 shadow-md">
        <div className="flex flex-col items-center gap-3 text-center">
          <BrandLogo
            mark
            src={branding.data?.mark_url ?? "/branding/mark.svg"}
            alt=""
            className="h-12 w-12"
          />
          <h1 className="text-xl font-semibold tracking-tight">{heading}</h1>
          <p className="text-sm text-zinc-500">{t("login.signInWithAccount")}</p>
        </div>
        {demoEmail && demoPassword ? (
          <div className="rounded-lg border border-zinc-200 bg-zinc-50 p-3 text-left text-sm">
            <p className="font-medium text-zinc-800">{t("login.demoAccount")}</p>
            <p className="mt-2 font-mono text-xs break-all text-zinc-700">
              {demoEmail}
            </p>
            <p className="mt-1 font-mono text-xs break-all text-zinc-700">{demoPassword}</p>
            <Button
              type="button"
              variant="outline"
              className="mt-3 w-full"
              onClick={() => {
                setEmail(demoEmail);
                setPassword(demoPassword);
              }}
            >
              {t("login.useDemo")}
            </Button>
          </div>
        ) : null}
        {oidcMsg ? (
          <p role="alert" className="text-sm text-red-600">
            {oidcMsg}
          </p>
        ) : null}
        <form
          className="flex flex-col gap-3"
          onSubmit={(e) => {
            e.preventDefault();
            void submit(needsTotp);
          }}
        >
          <Label htmlFor="email">{t("login.email")}</Label>
          <Input
            id="email"
            type="email"
            autoComplete="username"
            value={email}
            onChange={(e) => setEmail(e.target.value)}
          />
          <Label htmlFor="password">{t("login.password")}</Label>
          <Input
            id="password"
            type="password"
            autoComplete="current-password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
          />
          {needsTotp ? (
            <>
              <Label htmlFor="totp">{t("login.totp")}</Label>
              <Input
                id="totp"
                inputMode="numeric"
                value={totp}
                onChange={(e) => setTotp(e.target.value)}
              />
            </>
          ) : null}
          {error ? (
            <p role="alert" className="text-sm text-red-600">
              {error}
            </p>
          ) : null}
          <Button type="submit">{needsTotp ? t("login.totpSubmit") : t("login.submit")}</Button>
          <Link className="text-center text-sm text-zinc-600 underline" to="/forgot-password">
            {t("login.forgot")}
          </Link>
        </form>
        {sso ? (
          <Button
            variant="outline"
            className="w-full"
            onClick={() => {
              window.location.assign(
                `/api/v2/auth/oidc/start?next=${encodeURIComponent(next)}`,
              );
            }}
          >
            {ssoLabel || t("login.sso")}
          </Button>
        ) : null}
        {branding.data?.show_engine_badge ? (
          <p className="text-center text-xs text-zinc-400">{t("login.poweredBy")}</p>
        ) : null}
      </Card>
    </div>
  );
}
