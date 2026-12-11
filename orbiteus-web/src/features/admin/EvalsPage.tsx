import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, useNavigate, useParams } from "react-router";
import { toast } from "sonner";

import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { RecordFormShell } from "@/components/admin/RecordFormShell";
import { StatusBadge } from "@/components/admin/StatusBadge";
import { WorkplaceToolbar } from "@/components/admin/WorkplaceToolbar";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Suite = { id: string; name: string; agent_code: string };
type Case = { id: string; prompt: string; expected_tools: string[]; must_not_call: string[]; source: string };

export function EvalsPage() {
  const { t } = useTranslation();
  const nav = useNavigate();
  const [qtext, setQtext] = useState("");
  const q = useQuery({
    queryKey: ["admin", "evals"],
    queryFn: async () => asItems<Suite>(await (await apiFetch("/api/v2/admin/evals")).json()),
  });
  return (
    <div>
      <PageHeader title={t("nav.evals")} description="Replay traces. Writes are never auto-invoked." />
      <WorkplaceToolbar query={qtext} onQuery={setQtext} count={q.data?.length}>
        <Button asChild>
          <Link to="/admin/evals/new">
            <Plus className="h-4 w-4" />
            New
          </Link>
        </Button>
      </WorkplaceToolbar>
      <QueryTable
        query={q}
        empty={t("empty")}
        rowKey={(r) => r.id}
        onRowClick={(r) => nav(`/admin/evals/${r.id}`)}
        columns={[
          { key: "n", header: "Name", cell: (r) => r.name },
          { key: "a", header: "Agent", cell: (r) => r.agent_code },
        ]}
      />
    </div>
  );
}

export function EvalFormPage() {
  const { t } = useTranslation();
  const nav = useNavigate();
  const qc = useQueryClient();
  const [name, setName] = useState("");
  const [agent, setAgent] = useState("assistant");
  const save = useMutation({
    mutationFn: async () => {
      const r = await apiFetch("/api/v2/admin/evals", {
        method: "POST",
        body: JSON.stringify({ name, agent_code: agent }),
      });
      if (!r.ok) throw new Error("create failed");
      return r.json() as Promise<{ id: string }>;
    },
    onSuccess: (row) => {
      void qc.invalidateQueries({ queryKey: ["admin", "evals"] });
      nav(`/admin/evals/${row.id}`);
    },
    onError: () => toast.error(t("ui.couldNotCreate")),
  });
  return (
    <RecordFormShell title={t("pages.newEval")} backHref="/admin/evals">
      <form
        className="max-w-xl space-y-3"
        onSubmit={(e) => {
          e.preventDefault();
          save.mutate();
        }}
      >
        <Label htmlFor="ev-name">Name</Label>
        <Input id="ev-name" value={name} onChange={(e) => setName(e.target.value)} required />
        <Label htmlFor="ev-agent">Agent code</Label>
        <Input id="ev-agent" value={agent} onChange={(e) => setAgent(e.target.value)} />
        <Button type="submit" disabled={!name.trim() || save.isPending}>
          Save
        </Button>
      </form>
    </RecordFormShell>
  );
}

export function EvalDetailPage() {
  const { t } = useTranslation();
  const { id } = useParams();
  const qc = useQueryClient();
  const [prompt, setPrompt] = useState("");
  const [mustNot, setMustNot] = useState("");
  const cases = useQuery({
    queryKey: ["admin", "evals", id, "cases"],
    enabled: Boolean(id),
    queryFn: async () =>
      asItems<Case>(await (await apiFetch(`/api/v2/admin/evals/${id}/cases`)).json()),
  });
  const results = useQuery({
    queryKey: ["admin", "evals", id, "results"],
    enabled: Boolean(id),
    queryFn: async () => {
      const r = await apiFetch(`/api/v2/admin/evals/${id}/results`);
      if (r.status === 404) return null;
      if (!r.ok) throw new Error("results");
      return r.json() as Promise<{ passed: boolean; report: unknown }>;
    },
  });
  const add = useMutation({
    mutationFn: async () => {
      const r = await apiFetch(`/api/v2/admin/evals/${id}/cases`, {
        method: "POST",
        body: JSON.stringify({
          prompt,
          must_not_call: mustNot
            .split(",")
            .map((s) => s.trim())
            .filter(Boolean),
          source: "manual",
        }),
      });
      if (!r.ok) throw new Error("case");
    },
    onSuccess: () => {
      setPrompt("");
      void qc.invalidateQueries({ queryKey: ["admin", "evals", id, "cases"] });
    },
  });
  const run = useMutation({
    mutationFn: async () => {
      const r = await apiFetch(`/api/v2/admin/evals/${id}/run`, { method: "POST", body: "{}" });
      if (!r.ok) throw new Error("run");
      return r.json();
    },
    onSuccess: () => {
      toast.success(t("ui.suiteScored"));
      void qc.invalidateQueries({ queryKey: ["admin", "evals", id] });
    },
    onError: () => toast.error(t("ui.couldNotRun")),
  });
  return (
    <div className="space-y-6">
      <PageHeader title={t("pages.evalSuite")} description={t("pages.evalBody")} />
      <Button type="button" variant="outline" asChild>
        <Link to="/admin/evals">Back</Link>
      </Button>
      {results.data ? (
        <StatusBadge status={results.data.passed ? "ok" : "error"} label={results.data.passed ? "Passed" : "Failed"} />
      ) : null}
      <Button type="button" onClick={() => run.mutate()} disabled={run.isPending}>
        Run suite
      </Button>
      <QueryTable
        query={cases}
        empty={t("ui.emptyCases")}
        rowKey={(r) => r.id}
        columns={[
          { key: "p", header: "Prompt", cell: (r) => r.prompt },
          { key: "s", header: "Source", cell: (r) => r.source },
          { key: "x", header: "Must not", cell: (r) => (r.must_not_call ?? []).join(", ") || "—" },
        ]}
      />
      <Card className="max-w-xl space-y-2">
        <p className="text-sm font-medium">Add case</p>
        <Label htmlFor="c-p">Prompt</Label>
        <Input id="c-p" value={prompt} onChange={(e) => setPrompt(e.target.value)} />
        <Label htmlFor="c-m">Must not call (comma-separated tool names)</Label>
        <Input id="c-m" value={mustNot} onChange={(e) => setMustNot(e.target.value)} />
        <Button type="button" disabled={!prompt.trim() || add.isPending} onClick={() => add.mutate()}>
          Add
        </Button>
      </Card>
    </div>
  );
}
