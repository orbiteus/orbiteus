import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { toast } from "sonner";

import { ErrorState, LoadingState } from "@/components/common/EmptyState";
import { PageHeader } from "@/components/admin/PageHeader";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { apiFetch } from "@/lib/http";
import { asRecord } from "@/lib/json";

export function MailPage() {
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

  const save = useMutation({
    mutationFn: async () => {
      const r = await apiFetch("/api/v2/admin/mail", {
        method: "PUT",
        body: JSON.stringify({
          host,
          port: Number(port) || 587,
          username,
          from,
          starttls,
          ...(password ? { password } : {}),
        }),
      });
      if (!r.ok) throw new Error("save failed");
    },
    onSuccess: () => {
      setPassword("");
      toast.success("Mail settings saved");
      void qc.invalidateQueries({ queryKey: ["admin", "mail"] });
    },
    onError: () => toast.error("Could not save mail settings"),
  });

  const test = useMutation({
    mutationFn: async () => {
      const r = await apiFetch("/api/v2/admin/mail/test", {
        method: "POST",
        body: JSON.stringify({ to: testTo || undefined }),
      });
      if (!r.ok) throw new Error("test failed");
      return r.json();
    },
    onSuccess: () => toast.success("Test send queued"),
    onError: () => toast.error("Test send failed"),
  });

  return (
    <div className="max-w-xl space-y-6">
      <PageHeader
        title="Mail"
        description="Outbound SMTP for password reset and notifications. Password is write-only."
      />
      {q.isLoading ? <LoadingState message="Loading mail settings…" /> : null}
      {q.isError ? <ErrorState message="Could not load mail settings." /> : null}
      <Card className="space-y-4">
        <p className="text-xs text-zinc-500">
          {q.data?.password_set ? "A password is stored." : "No password stored yet."}
        </p>
        <div className="grid gap-3 sm:grid-cols-2">
          <div className="sm:col-span-2">
            <Label htmlFor="smtp-host">Host</Label>
            <Input id="smtp-host" value={host} onChange={(e) => setHost(e.target.value)} />
          </div>
          <div>
            <Label htmlFor="smtp-port">Port</Label>
            <Input id="smtp-port" type="number" value={port} onChange={(e) => setPort(e.target.value)} />
          </div>
          <div className="flex items-end gap-2 pb-1">
            <input
              id="smtp-tls"
              type="checkbox"
              checked={starttls}
              onChange={(e) => setStarttls(e.target.checked)}
            />
            <Label htmlFor="smtp-tls">STARTTLS</Label>
          </div>
          <div className="sm:col-span-2">
            <Label htmlFor="smtp-user">Username</Label>
            <Input id="smtp-user" value={username} onChange={(e) => setUsername(e.target.value)} />
          </div>
          <div className="sm:col-span-2">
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
            <Input id="smtp-from" value={from} onChange={(e) => setFrom(e.target.value)} />
          </div>
          <div className="sm:col-span-2">
            <Label htmlFor="smtp-to">Test recipient</Label>
            <Input
              id="smtp-to"
              type="email"
              value={testTo}
              onChange={(e) => setTestTo(e.target.value)}
              placeholder="you@company.com"
            />
          </div>
        </div>
        <div className="flex gap-2">
          <Button type="button" onClick={() => save.mutate()} disabled={save.isPending}>
            Save
          </Button>
          <Button type="button" variant="outline" onClick={() => test.mutate()} disabled={test.isPending}>
            Send test
          </Button>
        </div>
      </Card>
    </div>
  );
}
