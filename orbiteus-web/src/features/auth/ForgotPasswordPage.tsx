import { useState } from "react";
import { Link } from "react-router";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { apiFetch } from "@/lib/http";

export function ForgotPasswordPage() {
  const { t } = useTranslation();
  const [email, setEmail] = useState("");
  const [done, setDone] = useState(false);
  return (
    <div className="flex min-h-screen items-center justify-center bg-zinc-50 p-6">
      <Card className="w-full max-w-sm space-y-4 p-8 shadow-md">
        <h1 className="text-xl font-semibold">{t("login.forgot")}</h1>
        {done ? (
          <p className="text-sm text-zinc-600">If the account exists, we sent a reset link.</p>
        ) : (
          <form
            className="space-y-3"
            onSubmit={async (e) => {
              e.preventDefault();
              await apiFetch("/api/v2/auth/password/forgot", {
                method: "POST",
                body: JSON.stringify({ email }),
              });
              setDone(true);
            }}
          >
            <Label htmlFor="forgot-email">{t("login.email")}</Label>
            <Input
              id="forgot-email"
              type="email"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              required
            />
            <Button type="submit">Send link</Button>
          </form>
        )}
        <Link className="inline-block text-sm underline" to="/login">
          {t("login.submit")}
        </Link>
      </Card>
    </div>
  );
}
