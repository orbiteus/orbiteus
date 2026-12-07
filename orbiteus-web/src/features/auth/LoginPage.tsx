import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, useNavigate, useSearchParams } from "react-router";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { api } from "@/lib/api";
import { applyBranding, useBranding } from "@/lib/branding";
import { toProblem } from "@/lib/problem";

export function LoginPage() {
  const branding = useBranding();
  const { t } = useTranslation();
  const nav = useNavigate();
  const [params] = useSearchParams();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [totp, setTotp] = useState("");
  const [needsTotp, setNeedsTotp] = useState(false);
  const [sso, setSso] = useState(false);
  const [ssoLabel, setSsoLabel] = useState("");
  const [error, setError] = useState<string | null>(null);
  const next = params.get("next") || "/";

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
    nav(next);
  }

  const heading = branding.data?.name ?? "";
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
    <div className="mx-auto flex min-h-screen max-w-sm flex-col justify-center gap-6 p-6">
      <h1 className="text-2xl font-semibold">{heading}</h1>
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
        <Link className="text-center text-sm underline" to="/forgot-password">
          Forgot password
        </Link>
      </form>
      {sso ? (
        <Button
          variant="outline"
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
        <p className="text-center text-xs text-zinc-500">{t("login.poweredBy")}</p>
      ) : null}
    </div>
  );
}
