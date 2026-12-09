import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Link } from "react-router";
import { toast } from "sonner";

import { ConfirmDelete } from "@/components/admin/ConfirmDelete";
import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { StatusBadge } from "@/components/admin/StatusBadge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = {
  id: string;
  code: string;
  name: string;
  instructions?: string;
  active?: boolean;
  is_system: boolean;
  allowed_actions?: string[];
  allowed_tools?: string[];
  schedule_cron?: string | null;
  schedule_prompt?: string | null;
  model?: string | null;
  run_as_user_id?: string | null;
  can_delegate_to?: string[];
};

type UserOpt = { id: string; email?: string; name?: string };

export function AgentsPage() {
  const qc = useQueryClient();
  const [code, setCode] = useState("");
  const [name, setName] = useState("");
  const [instructions, setInstructions] = useState("You are a tenant assistant. Use tools to answer from data.");
  const [selected, setSelected] = useState<Row | null>(null);

  const q = useQuery({
    queryKey: ["admin", "agents"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/admin/agents")).json()),
  });
  const users = useQuery({
    queryKey: ["kernel", "user", "list"],
    queryFn: async () => asItems<UserOpt>(await (await apiFetch("/api/v2/admin/users")).json()),
  });

  const create = useMutation({
    mutationFn: async () => {
      const r = await apiFetch("/api/v2/admin/agents", {
        method: "POST",
        body: JSON.stringify({ code, name, instructions, visibility: "tenant" }),
      });
      if (!r.ok) throw new Error("create failed");
      return r.json() as Promise<Row>;
    },
    onSuccess: (row) => {
      setCode("");
      setName("");
      toast.success("Agent created");
      setSelected(row);
      void qc.invalidateQueries({ queryKey: ["admin", "agents"] });
    },
    onError: () => toast.error("Could not create agent"),
  });

  const save = useMutation({
    mutationFn: async () => {
      if (!selected) return;
      const r = await apiFetch(`/api/v2/agents/${selected.code}`, {
        method: "PATCH",
        body: JSON.stringify({
          name: selected.name,
          instructions: selected.instructions,
          active: selected.active !== false,
          allowed_actions: selected.allowed_actions ?? [],
          allowed_tools: selected.allowed_tools ?? [],
          schedule_cron: selected.schedule_cron || null,
          schedule_prompt: selected.schedule_prompt || null,
          model: selected.model || null,
          run_as_user_id: selected.run_as_user_id || null,
          can_delegate_to: selected.can_delegate_to ?? [],
        }),
      });
      if (!r.ok) throw new Error("patch failed");
    },
    onSuccess: () => {
      toast.success("Agent saved");
      void qc.invalidateQueries({ queryKey: ["admin", "agents"] });
    },
    onError: () => toast.error("Could not save agent"),
  });

  const remove = useMutation({
    mutationFn: async (agentCode: string) => {
      const r = await apiFetch(`/api/v2/agents/${agentCode}`, { method: "DELETE" });
      if (!r.ok && r.status !== 204) throw new Error("delete failed");
    },
    onSuccess: (_, agentCode) => {
      if (selected?.code === agentCode) setSelected(null);
      toast.success("Agent deleted");
      void qc.invalidateQueries({ queryKey: ["admin", "agents"] });
    },
    onError: () => toast.error("System agents cannot be deleted"),
  });

  return (
    <div className="space-y-6">
      <PageHeader
        title="Agents"
        description="Tenant catalogue. Staff personal agents live under My agents. Not a visual workflow canvas."
      />
      <Card className="max-w-xl space-y-3">
        <p className="text-sm font-medium">Create</p>
        <div>
          <Label htmlFor="ag-code">Code</Label>
          <Input
            id="ag-code"
            value={code}
            onChange={(e) => setCode(e.target.value)}
            placeholder="support"
          />
        </div>
        <div>
          <Label htmlFor="ag-name">Name</Label>
          <Input id="ag-name" value={name} onChange={(e) => setName(e.target.value)} />
        </div>
        <div>
          <Label htmlFor="ag-inst">Instructions</Label>
          <textarea
            id="ag-inst"
            className="mt-1 min-h-24 w-full rounded-md border border-zinc-200 px-2 py-1 text-sm"
            value={instructions}
            onChange={(e) => setInstructions(e.target.value)}
          />
        </div>
        <Button
          type="button"
          disabled={!code.trim() || !name.trim() || create.isPending}
          onClick={() => create.mutate()}
        >
          Create agent
        </Button>
      </Card>
      <div className="grid gap-8 lg:grid-cols-2">
        <QueryTable
          query={q}
          empty="No agents."
          rowKey={(r) => r.id}
          columns={[
            {
              key: "code",
              header: "Code",
              cell: (r) => (
                <button className="font-mono text-xs underline" type="button" onClick={() => setSelected(r)}>
                  {r.code}
                </button>
              ),
            },
            { key: "name", header: "Name", cell: (r) => r.name },
            {
              key: "sys",
              header: "System",
              cell: (r) => (r.is_system ? <StatusBadge status="ok" label="System" /> : "—"),
            },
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
            {
              key: "run",
              header: "",
              cell: () => (
                <Link className="text-sm underline" to="/assistant">
                  Open console
                </Link>
              ),
            },
          ]}
        />
        {selected ? (
          <Card className="space-y-3">
            <p className="text-sm font-medium">Edit {selected.code}</p>
            <Label htmlFor="ea-name">Name</Label>
            <Input
              id="ea-name"
              value={selected.name}
              onChange={(e) => setSelected({ ...selected, name: e.target.value })}
            />
            <Label htmlFor="ea-inst">Instructions</Label>
            <textarea
              id="ea-inst"
              className="min-h-24 w-full rounded-md border border-zinc-200 px-2 py-1 text-sm"
              value={selected.instructions ?? ""}
              onChange={(e) => setSelected({ ...selected, instructions: e.target.value })}
            />
            <Label htmlFor="ea-actions">Allowed actions (comma-separated ids; empty = no writes)</Label>
            <Input
              id="ea-actions"
              value={(selected.allowed_actions ?? []).join(", ")}
              onChange={(e) =>
                setSelected({
                  ...selected,
                  allowed_actions: e.target.value
                    .split(",")
                    .map((s) => s.trim())
                    .filter(Boolean),
                })
              }
            />
            <Label htmlFor="ea-tools">Allowed tools</Label>
            <Input
              id="ea-tools"
              value={(selected.allowed_tools ?? []).join(", ")}
              onChange={(e) =>
                setSelected({
                  ...selected,
                  allowed_tools: e.target.value
                    .split(",")
                    .map((s) => s.trim())
                    .filter(Boolean),
                })
              }
            />
            <Label htmlFor="ea-cron">Schedule cron (five fields)</Label>
            <Input
              id="ea-cron"
              value={selected.schedule_cron ?? ""}
              onChange={(e) => setSelected({ ...selected, schedule_cron: e.target.value })}
              placeholder="0 7 * * 1-5"
            />
            <Label htmlFor="ea-runas">Run as user (required for cron)</Label>
            <select
              id="ea-runas"
              className="h-9 w-full rounded-md border border-zinc-200 px-2 text-sm"
              value={selected.run_as_user_id ?? ""}
              onChange={(e) => setSelected({ ...selected, run_as_user_id: e.target.value || null })}
            >
              <option value="">—</option>
              {(users.data ?? []).map((u) => (
                <option key={u.id} value={u.id}>
                  {u.email ?? u.name ?? u.id}
                </option>
              ))}
            </select>
            <Label htmlFor="ea-del">Delegate to (agent codes)</Label>
            <Input
              id="ea-del"
              value={(selected.can_delegate_to ?? []).join(", ")}
              onChange={(e) =>
                setSelected({
                  ...selected,
                  can_delegate_to: e.target.value
                    .split(",")
                    .map((s) => s.trim())
                    .filter(Boolean),
                })
              }
            />
            <Label htmlFor="ea-sp">Schedule prompt</Label>
            <Input
              id="ea-sp"
              value={selected.schedule_prompt ?? ""}
              onChange={(e) => setSelected({ ...selected, schedule_prompt: e.target.value })}
            />
            <label className="flex items-center gap-2 text-sm">
              <input
                type="checkbox"
                checked={selected.active !== false}
                onChange={(e) => setSelected({ ...selected, active: e.target.checked })}
              />
              Active
            </label>
            <div className="flex gap-2">
              <Button type="button" disabled={save.isPending} onClick={() => save.mutate()}>
                Save
              </Button>
              {selected.is_system ? null : <ConfirmDelete onConfirm={() => remove.mutate(selected.code)} />}
            </div>
          </Card>
        ) : null}
      </div>
    </div>
  );
}
