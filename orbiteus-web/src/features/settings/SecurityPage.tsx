import { useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { api } from "@/lib/api";
import { toProblem } from "@/lib/problem";

export function SecurityPage() {
  const { t } = useTranslation();
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState("");
  const [msg, setMsg] = useState<string | null>(null);
  const [secret, setSecret] = useState<string | null>(null);
  const [code, setCode] = useState("");

  async function changePw() {
    setMsg(null);
    const { error } = await api.POST("/api/v2/auth/password", {
      body: { current_password: current, new_password: next },
    });
    if (error) {
      setMsg(toProblem(error).detail ?? t("error"));
      return;
    }
    setMsg("ok");
  }

  async function enroll() {
    const { data, error } = await api.POST("/api/v2/auth/totp/enroll");
    if (error) {
      setMsg(toProblem(error).detail ?? t("error"));
      return;
    }
    setSecret(data?.secret_base32 ?? null);
  }

  async function confirm() {
    const { error } = await api.POST("/api/v2/auth/totp/confirm", {
      body: { code },
    });
    if (error) {
      setMsg(toProblem(error).detail ?? t("error"));
      return;
    }
    setMsg("totp-ok");
  }

  return (
    <div className="max-w-md space-y-8">
      <h1 className="text-xl font-semibold">{t("shell.security")}</h1>
      <form
        className="flex flex-col gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          void changePw();
        }}
      >
        <Label htmlFor="cur">{t("login.password")}</Label>
        <Input
          id="cur"
          type="password"
          value={current}
          onChange={(e) => setCurrent(e.target.value)}
        />
        <Label htmlFor="nw">New</Label>
        <Input id="nw" type="password" value={next} onChange={(e) => setNext(e.target.value)} />
        <Button type="submit">{t("save")}</Button>
      </form>
      <div className="space-y-2">
        <Button type="button" variant="outline" onClick={() => void enroll()}>
          TOTP
        </Button>
        {secret ? <code className="block text-xs">{secret}</code> : null}
        <Input value={code} onChange={(e) => setCode(e.target.value)} placeholder="code" />
        <Button type="button" onClick={() => void confirm()}>
          {t("login.totpSubmit")}
        </Button>
      </div>
      {msg ? <p className="text-sm">{msg}</p> : null}
    </div>
  );
}
