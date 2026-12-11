import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, useNavigate, useParams } from "react-router";
import { toast } from "sonner";

import { ConfirmDelete } from "@/components/admin/ConfirmDelete";
import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { RecordFormShell } from "@/components/admin/RecordFormShell";
import { WorkplaceToolbar } from "@/components/admin/WorkplaceToolbar";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { matchesQuery } from "@/lib/filter";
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
  const { t } = useTranslation();
  const qc = useQueryClient();
  const nav = useNavigate();
  const q = useQuery({
    queryKey: ["admin", "webhooks"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/admin/webhooks")).json()),
  });
  const [qtext, setQtext] = useState("");
  const rows = useMemo(
    () => (q.data ?? []).filter((r) => matchesQuery([r.name, r.url, (r.events ?? []).join(" ")], qtext)),
    [q.data, qtext],
  );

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
    onSuccess: () => toast.success(t("ui.testDeliverySent")),
    onError: () => toast.error(t("ui.testDeliveryFailed")),
  });

  const remove = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/admin/webhooks/${id}`, { method: "DELETE" });
      if (!r.ok && r.status !== 204) throw new Error("delete failed");
    },
    onSuccess: () => {
      toast.success(t("ui.deleted"));
      void qc.invalidateQueries({ queryKey: ["admin", "webhooks"] });
    },
    onError: () => toast.error(t("ui.couldNotDelete")),
  });

  return (
    <div>
      <PageHeader title="Webhooks" />
      <WorkplaceToolbar
        query={qtext}
        onQuery={setQtext}
        placeholder="Search…"
        count={q.isLoading ? undefined : rows.length}
      >
        <Button asChild>
          <Link to="/admin/webhooks/new">
            <Plus className="h-4 w-4" />
            New
          </Link>
        </Button>
      </WorkplaceToolbar>
      <QueryTable
        query={q}
        rows={rows}
        empty={t("ui.emptyWebhooks")}
        rowKey={(r) => r.id}
        onRowClick={(r) => nav(`/admin/webhooks/${r.id}`)}
        columns={[
          { key: "name", header: "Name", cell: (r) => <span className="font-medium">{r.name}</span> },
          { key: "url", header: "URL", cell: (r) => r.url, className: "font-mono text-xs" },
          { key: "events", header: "Events", cell: (r) => (r.events ?? []).join(", ") },
          { key: "on", header: "Active", cell: (r) => (r.enabled ? "yes" : "no") },
          {
            key: "act",
            header: "",
            cell: (r) => (
              <div className="flex flex-wrap gap-1">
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

export function WebhookFormPage() {
  const { t } = useTranslation();
  const { id } = useParams();
  const isNew = !id || id === "new";
  const nav = useNavigate();
  const qc = useQueryClient();
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [events, setEvents] = useState<string[]>(["record.created", "record.updated", "record.deleted"]);
  const [secret, setSecret] = useState<string | null>(null);
  const [active, setActive] = useState(true);

  const list = useQuery({
    queryKey: ["admin", "webhooks"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/admin/webhooks")).json()),
  });

  useEffect(() => {
    if (isNew || !id) return;
    const row = (list.data ?? []).find((r) => r.id === id);
    if (!row) return;
    setName(row.name);
    setUrl(row.url);
    setEvents(row.events ?? []);
    setActive(row.enabled);
  }, [isNew, id, list.data]);

  const save = useMutation({
    mutationFn: async () => {
      if (isNew) {
        const r = await apiFetch("/api/v2/admin/webhooks", {
          method: "POST",
          body: JSON.stringify({ name, url, events, emit_on_sync: false }),
        });
        if (!r.ok) throw new Error("create failed");
        return r.json() as Promise<{ id: string; secret?: string }>;
      }
      const r = await apiFetch(`/api/v2/admin/webhooks/${id}`, {
        method: "PATCH",
        body: JSON.stringify({ name, url, events, enabled: active }),
      });
      if (!r.ok) throw new Error("patch failed");
      return { id: id! };
    },
    onSuccess: (data) => {
      if (data.secret) setSecret(data.secret);
      toast.success(isNew ? t("ui.created") : t("ui.saved"));
      void qc.invalidateQueries({ queryKey: ["admin", "webhooks"] });
      if (!data.secret) nav("/admin/webhooks");
    },
    onError: () => toast.error(t("ui.couldNotSave")),
  });

  const remove = useMutation({
    mutationFn: async () => {
      const r = await apiFetch(`/api/v2/admin/webhooks/${id}`, { method: "DELETE" });
      if (!r.ok && r.status !== 204) throw new Error("delete failed");
    },
    onSuccess: () => {
      toast.success(t("ui.deleted"));
      void qc.invalidateQueries({ queryKey: ["admin", "webhooks"] });
      nav("/admin/webhooks");
    },
  });

  return (
    <RecordFormShell title={isNew ? "Create Webhook" : "Edit Webhook"} backHref="/admin/webhooks">
      <form
        className="grid max-w-xl gap-3"
        onSubmit={(e) => {
          e.preventDefault();
          if (name.trim() && url.trim() && events.length) save.mutate();
        }}
      >
        <div>
          <Label htmlFor="wh-name">Name</Label>
          <Input id="wh-name" value={name} onChange={(e) => setName(e.target.value)} required />
        </div>
        <div>
          <Label htmlFor="wh-url">URL</Label>
          <Input id="wh-url" value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://" required />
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
        {!isNew ? (
          <label className="flex items-center gap-2 text-sm">
            <input type="checkbox" checked={active} onChange={(e) => setActive(e.target.checked)} />
            Active
          </label>
        ) : null}
        <div className="flex flex-wrap gap-2">
          <Button type="submit" disabled={!name.trim() || !url.trim() || events.length === 0}>
            Save
          </Button>
          {!isNew ? <ConfirmDelete onConfirm={() => remove.mutate()} /> : null}
        </div>
        {secret ? (
          <p className="break-all rounded border border-amber-300 bg-amber-50 p-2 text-xs">
            HMAC secret (copy now): <code>{secret}</code>
          </p>
        ) : null}
      </form>
    </RecordFormShell>
  );
}
