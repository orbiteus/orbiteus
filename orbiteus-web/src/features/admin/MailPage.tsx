import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Mail } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { ErrorState, LoadingState } from "@/components/common/EmptyState";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { apiFetch } from "@/lib/http";
import { asRecord } from "@/lib/json";

export function MailPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const q = useQuery({
    queryKey: ["admin", "mail"],
    queryFn: async () => asRecord(await (await apiFetch("/api/v2/admin/mail")).json()),
  });
  const [host, setHost] = useState("");
  const [port, setPort] = useState("587");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [from, setFrom] = useState("");
  const [starttls, setStarttls] = useState(true);
  const [testTo, setTestTo] = useState("");

  useEffect(() => {
    const d = q.data;
    if (!d) return;
    setHost(String(d.host ?? ""));
    setPort(String(d.port ?? 587));
    setUsername(String(d.username ?? d.user ?? ""));
    setFrom(String(d.from ?? d.from_address ?? ""));
    setStarttls(d.starttls !== false && d.use_tls !== false);
  }, [q.data]);

  const payload = (includePassword: boolean) => ({
    host,
    port: Number(port) || 587,
    username,
    from,
    starttls,
    ...(includePassword && password ? { password } : {}),
  });

  const save = useMutation({
    mutationFn: async () => {
      const r = await apiFetch("/api/v2/admin/mail", {
        method: "PUT",
        body: JSON.stringify(payload(true)),
      });
      if (!r.ok) throw new Error("save failed");
    },
    onSuccess: () => {
      setPassword("");
      toast.success(t("ui.saved"));
      void qc.invalidateQueries({ queryKey: ["admin", "mail"] });
    },
    onError: () => toast.error(t("ui.couldNotSave")),
  });

  const testSend = useMutation({
    mutationFn: async () => {
      const r = await apiFetch("/api/v2/admin/mail/test", {
        method: "POST",
        body: JSON.stringify({ ...payload(true), to: testTo || undefined }),
      });
      if (!r.ok) throw new Error("test failed");
      return r.json();
    },
    onSuccess: () => toast.success(t("ui.testQueued")),
    onError: () => toast.error(t("ui.testFailed")),
  });

  const configured = Boolean(q.data?.configured ?? q.data?.password_set ?? host);
  const source = String(q.data?.source ?? "environment");

  return (
    <div className="max-w-2xl space-y-6">
      <div className="flex items-start gap-3">
        <span className="rounded-md bg-zinc-100 p-2 text-zinc-800">
          <Mail className="h-5 w-5" />
        </span>
        <div>
          <h1 className="text-xl font-semibold tracking-tight">Mail</h1>
          <p className="mt-1 text-sm text-zinc-500">
            Outbound SMTP for password reset and notifications.
          </p>
        </div>
      </div>
      <div className="flex flex-wrap gap-2 text-xs">
        <span className="rounded-full bg-zinc-100 px-2.5 py-1">
          {configured ? "Saved in database" : "Not saved yet"}
        </span>
        <span className="rounded-full bg-zinc-100 px-2.5 py-1">Source: {source}</span>
        {q.data?.password_set ? (
          <span className="rounded-full bg-zinc-100 px-2.5 py-1">Password stored</span>
        ) : null}
      </div>
      {q.isLoading ? <LoadingState message={t("ui.loadingMail")} /> : null}
      {q.isError ? <ErrorState message={t("ui.loadMailFailed")} /> : null}
      <Card className="space-y-4">
        <p className="text-sm font-semibold">SMTP server</p>
        <div className="grid gap-3 sm:grid-cols-2">
          <div>
            <Label htmlFor="smtp-host">Host</Label>
            <Input
              id="smtp-host"
              value={host}
              onChange={(e) => setHost(e.target.value)}
              placeholder="smtp.example.com"
            />
          </div>
          <div>
            <Label htmlFor="smtp-port">Port</Label>
            <Input id="smtp-port" type="number" value={port} onChange={(e) => setPort(e.target.value)} />
          </div>
          <div>
            <Label htmlFor="smtp-user">Username</Label>
            <Input id="smtp-user" value={username} onChange={(e) => setUsername(e.target.value)} />
          </div>
          <div>
            <Label htmlFor="smtp-pass">Password</Label>
            <Input
              id="smtp-pass"
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder={q.data?.password_set ? "Leave blank to keep" : ""}
            />
          </div>
          <div className="sm:col-span-2">
            <Label htmlFor="smtp-from">From address</Label>
            <Input
              id="smtp-from"
              value={from}
              onChange={(e) => setFrom(e.target.value)}
              placeholder="no-reply@yourcompany.com"
            />
          </div>
          <label className="flex items-center gap-2 text-sm sm:col-span-2">
            <input
              id="smtp-tls"
              type="checkbox"
              checked={starttls}
              onChange={(e) => setStarttls(e.target.checked)}
            />
            Use STARTTLS
          </label>
        </div>
        <div className="flex gap-2">
          <Button type="button" onClick={() => save.mutate()} disabled={save.isPending}>
            Save settings
          </Button>
          <Button
            type="button"
            variant="outline"
            onClick={() => testSend.mutate()}
            disabled={testSend.isPending}
          >
            Test connection
          </Button>
        </div>
      </Card>
      <Card className="space-y-3">
        <p className="text-sm font-semibold">Send test email</p>
        <p className="text-sm text-zinc-500">Uses the settings above, including an unsaved password.</p>
        <div className="flex flex-wrap items-end gap-2">
          <div className="min-w-[16rem] flex-1">
            <Label htmlFor="smtp-to">Recipient</Label>
            <Input
              id="smtp-to"
              type="email"
              value={testTo}
              onChange={(e) => setTestTo(e.target.value)}
              placeholder="you@example.com"
            />
          </div>
          <Button type="button" variant="outline" onClick={() => testSend.mutate()} disabled={testSend.isPending}>
            Send test
          </Button>
        </div>
      </Card>
    </div>
  );
}
