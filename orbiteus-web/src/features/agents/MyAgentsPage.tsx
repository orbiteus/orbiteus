import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, useNavigate, useParams } from "react-router";
import { toast } from "sonner";

import { ConfirmDelete } from "@/components/admin/ConfirmDelete";
import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { RecordFormShell } from "@/components/admin/RecordFormShell";
import { StatusBadge } from "@/components/admin/StatusBadge";
import { WorkplaceToolbar } from "@/components/admin/WorkplaceToolbar";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { matchesQuery } from "@/lib/filter";
import { apiFetch } from "@/lib/http";
import { asItems, asRecord } from "@/lib/json";

export type StaffAgent = {
  id: string;
  code: string;
  name: string;
  instructions?: string;
  active?: boolean;
  is_system?: boolean;
  allowed_actions?: string[];
  allowed_tools?: string[];
  schedule_cron?: string | null;
  visibility?: string;
};

const emptyForm = () => ({
  code: "",
  name: "",
  instructions: "You are my workplace assistant. Use tools to answer from tenant data.",
  schedule_cron: "",
  allowed_tools: "orbiteus__search_objects, orbiteus__get_object, orbiteus__search_knowledge",
  allowed_actions: "",
});

export function MyAgentsPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const nav = useNavigate();
  const [qtext, setQtext] = useState("");

  const q = useQuery({
    queryKey: ["my", "agents"],
    queryFn: async () => asItems<StaffAgent>(await (await apiFetch("/api/v2/agents")).json()),
  });

  const rows = useMemo(
    () => (q.data ?? []).filter((r) => matchesQuery([r.code, r.name, r.visibility], qtext)),
    [q.data, qtext],
  );

  const remove = useMutation({
    mutationFn: async (code: string) => {
      const r = await apiFetch(`/api/v2/agents/${code}`, { method: "DELETE" });
      if (!r.ok && r.status !== 204) throw new Error("delete failed");
    },
    onSuccess: () => {
      toast.success(t("ui.deleted"));
      void qc.invalidateQueries({ queryKey: ["my", "agents"] });
    },
    onError: () => toast.error(t("ui.couldNotDelete")),
  });

  return (
    <div>
      <PageHeader
        title={t("nav.agents")}
        description="Agents you may use. Visibility is enforced by the kernel, not a second menu."
      />
      <WorkplaceToolbar query={qtext} onQuery={setQtext} placeholder="Search…" count={q.isLoading ? undefined : rows.length}>
        <Button asChild>
          <Link to="/agents/new">
            <Plus className="h-4 w-4" />
            New
          </Link>
        </Button>
      </WorkplaceToolbar>
      <QueryTable
        query={q}
        rows={rows}
        empty={t("empty")}
        rowKey={(r) => r.id}
        onRowClick={(r) => nav(`/agents/${r.code}`)}
        columns={[
          { key: "code", header: "Code", cell: (r) => <span className="font-mono text-xs">{r.code}</span> },
          { key: "name", header: "Name", cell: (r) => r.name },
          { key: "vis", header: "Visibility", cell: (r) => r.visibility ?? "—" },
          {
            key: "on",
            header: "Active",
            cell: (r) => (
              <StatusBadge
                status={r.active === false ? "disabled" : "ok"}
                label={r.active === false ? "Inactive" : "Active"}
              />
            ),
          },
          { key: "cron", header: "Schedule", cell: (r) => r.schedule_cron || "—" },
          {
            key: "del",
            header: "",
            className: "w-16",
            cell: (r) =>
              r.is_system ? null : <ConfirmDelete onConfirm={() => remove.mutate(r.code)} />,
          },
        ]}
      />
    </div>
  );
}

export function MyAgentFormPage() {
  const { t } = useTranslation();
  const { code } = useParams();
  const isNew = !code || code === "new";
  const nav = useNavigate();
  const qc = useQueryClient();
  const [edit, setEdit] = useState<ReturnType<typeof emptyForm> | null>(null);

  const loaded = useQuery({
    queryKey: ["my", "agents", code],
    enabled: !isNew,
    queryFn: async () => {
      const r = await apiFetch(`/api/v2/agents/${code}`);
      if (!r.ok) throw new Error("Could not load agent");
      return asRecord(await r.json()) as StaffAgent;
    },
  });

  const form = edit
    ?? (loaded.data
      ? {
          code: loaded.data.code,
          name: loaded.data.name,
          instructions: loaded.data.instructions ?? "",
          schedule_cron: loaded.data.schedule_cron ?? "",
          allowed_tools: (loaded.data.allowed_tools ?? []).join(", "),
          allowed_actions: (loaded.data.allowed_actions ?? []).join(", "),
        }
      : emptyForm());
  const setForm = (next: ReturnType<typeof emptyForm>) => setEdit(next);

  const split = (s: string) =>
    s
      .split(",")
      .map((x) => x.trim())
      .filter(Boolean);

  const save = useMutation({
    mutationFn: async () => {
      const payload = {
        name: form.name,
        instructions: form.instructions,
        schedule_cron: form.schedule_cron || null,
        allowed_tools: split(form.allowed_tools),
        allowed_actions: split(form.allowed_actions),
      };
      if (isNew) {
        const r = await apiFetch("/api/v2/agents", {
          method: "POST",
          body: JSON.stringify({ ...payload, code: form.code }),
        });
        if (!r.ok) throw new Error("create failed");
        return;
      }
      const r = await apiFetch(`/api/v2/agents/${code}`, {
        method: "PATCH",
        body: JSON.stringify(payload),
      });
      if (!r.ok) throw new Error("patch failed");
    },
    onSuccess: () => {
      toast.success(isNew ? t("ui.created") : t("ui.saved"));
      void qc.invalidateQueries({ queryKey: ["my", "agents"] });
      nav("/agents");
    },
    onError: () => toast.error(t("ui.couldNotSave")),
  });

  return (
    <RecordFormShell title={isNew ? "New agent" : `Edit ${form.code}`} backHref="/agents">
      <form
        className="grid max-w-xl gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          save.mutate();
        }}
      >
        {isNew ? (
          <div>
            <Label htmlFor="ag-code">Code</Label>
            <Input
              id="ag-code"
              value={form.code}
              onChange={(e) => setForm({ ...form, code: e.target.value })}
              required
            />
          </div>
        ) : null}
        <div>
          <Label htmlFor="ag-name">Name</Label>
          <Input
            id="ag-name"
            value={form.name}
            onChange={(e) => setForm({ ...form, name: e.target.value })}
            required
          />
        </div>
        <div>
          <Label htmlFor="ag-inst">Instructions</Label>
          <textarea
            id="ag-inst"
            className="mt-1 min-h-24 w-full rounded-md border border-zinc-200 px-2 py-1 text-sm"
            value={form.instructions}
            onChange={(e) => setForm({ ...form, instructions: e.target.value })}
          />
        </div>
        <div>
          <Label htmlFor="ag-tools">Allowed tools (comma-separated)</Label>
          <Input
            id="ag-tools"
            value={form.allowed_tools}
            onChange={(e) => setForm({ ...form, allowed_tools: e.target.value })}
          />
        </div>
        <div>
          <Label htmlFor="ag-act">Allowed actions (empty = no writes)</Label>
          <Input
            id="ag-act"
            value={form.allowed_actions}
            onChange={(e) => setForm({ ...form, allowed_actions: e.target.value })}
          />
        </div>
        <div>
          <Label htmlFor="ag-cron">Schedule cron (optional; always runs as you)</Label>
          <Input
            id="ag-cron"
            value={form.schedule_cron}
            onChange={(e) => setForm({ ...form, schedule_cron: e.target.value })}
            placeholder="0 7 * * 1-5"
          />
        </div>
        <p className="text-xs text-zinc-500">This agent always runs as you. Connect MCP stays on AI Integration.</p>
        <div className="flex gap-2">
          <Button type="submit" disabled={save.isPending || !form.name.trim() || (isNew && !form.code.trim())}>
            Save
          </Button>
          {!isNew ? (
            <Button type="button" variant="outline" asChild>
              <Link to={`/assistant?agent=${form.code}`}>Run in console</Link>
            </Button>
          ) : null}
        </div>
      </form>
    </RecordFormShell>
  );
}
