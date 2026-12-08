import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { toast } from "sonner";

import { ConfirmDelete } from "@/components/admin/ConfirmDelete";
import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = {
  id: string;
  name: string;
  url: string;
  events: string[];
  enabled: boolean;
  emit_on_sync: boolean;
};

const EVENTS = ["record.created", "record.updated", "record.deleted"];

export function WebhooksPage() {
  const qc = useQueryClient();
  const q = useQuery({
    queryKey: ["admin", "webhooks"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/admin/webhooks")).json()),
  });
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [events, setEvents] = useState<string[]>(["record.created"]);
  const [secret, setSecret] = useState<string | null>(null);

  const create = useMutation({
    mutationFn: async () => {
      const r = await apiFetch("/api/v2/admin/webhooks", {
        method: "POST",
        body: JSON.stringify({ name, url, events, emit_on_sync: false }),
      });
      if (!r.ok) throw new Error("create failed");
      return r.json() as Promise<{ id: string; secret?: string }>;
    },
    onSuccess: (data) => {
      setSecret(data.secret ?? null);
      setName("");
      setUrl("");
      toast.success("Webhook created");
      void qc.invalidateQueries({ queryKey: ["admin", "webhooks"] });
    },
    onError: () => toast.error("Could not create webhook"),
  });

  const patch = useMutation({
    mutationFn: async (p: { id: string; enabled: boolean }) => {
      const r = await apiFetch(`/api/v2/admin/webhooks/${p.id}`, {
        method: "PATCH",
        body: JSON.stringify({ enabled: p.enabled }),
      });
      if (!r.ok) throw new Error("patch failed");
    },
    onSuccess: () => void qc.invalidateQueries({ queryKey: ["admin", "webhooks"] }),
  });

  const test = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/admin/webhooks/${id}/test`, { method: "POST", body: "{}" });
      if (!r.ok) throw new Error("test failed");
    },
    onSuccess: () => toast.success("Test delivery sent"),
    onError: () => toast.error("Test delivery failed"),
  });

  const remove = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/admin/webhooks/${id}`, { method: "DELETE" });
      if (!r.ok && r.status !== 204) throw new Error("delete failed");
    },
    onSuccess: () => void qc.invalidateQueries({ queryKey: ["admin", "webhooks"] }),
  });

  return (
    <div className="space-y-6">
      <PageHeader
        title="Webhooks"
        description="HMAC-signed outbound deliveries on record events. The signing secret is shown once."
      />
      <Card className="max-w-xl space-y-3">
        <div>
          <Label htmlFor="wh-name">Name</Label>
          <Input id="wh-name" value={name} onChange={(e) => setName(e.target.value)} />
        </div>
        <div>
          <Label htmlFor="wh-url">URL</Label>
          <Input id="wh-url" value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://" />
        </div>
        <fieldset className="space-y-1">
          <legend className="text-sm font-medium">Events</legend>
          {EVENTS.map((ev) => (
            <label key={ev} className="flex items-center gap-2 text-sm">
              <input
                type="checkbox"
                checked={events.includes(ev)}
                onChange={(e) =>
                  setEvents((cur) => (e.target.checked ? [...cur, ev] : cur.filter((x) => x !== ev)))
                }
              />
              {ev}
            </label>
          ))}
        </fieldset>
        <Button
          type="button"
          disabled={!name.trim() || !url.trim() || events.length === 0}
          onClick={() => create.mutate()}
        >
          Create subscriber
        </Button>
        {secret ? (
          <p className="break-all rounded border border-amber-300 bg-amber-50 p-2 text-xs">
            HMAC secret (copy now): <code>{secret}</code>
          </p>
        ) : null}
      </Card>
      <QueryTable
        query={q}
        empty="No webhook subscribers."
        rowKey={(r) => r.id}
        columns={[
          { key: "name", header: "Name", cell: (r) => r.name },
          { key: "url", header: "URL", cell: (r) => r.url, className: "font-mono text-xs" },
          { key: "events", header: "Events", cell: (r) => (r.events ?? []).join(", ") },
          { key: "on", header: "Enabled", cell: (r) => (r.enabled ? "yes" : "no") },
          {
            key: "act",
            header: "",
            cell: (r) => (
              <div className="flex gap-1">
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => patch.mutate({ id: r.id, enabled: !r.enabled })}
                >
                  {r.enabled ? "Disable" : "Enable"}
                </Button>
                <Button size="sm" variant="outline" onClick={() => test.mutate(r.id)}>
                  Test
                </Button>
                <ConfirmDelete onConfirm={() => remove.mutate(r.id)} />
              </div>
            ),
          },
        ]}
      />
    </div>
  );
}
