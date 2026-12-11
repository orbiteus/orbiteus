import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { StatusBadge } from "@/components/admin/StatusBadge";
import { Button } from "@/components/ui/button";
import { formatWhen } from "@/lib/format";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = {
  id: string;
  status: string;
  prompt: string;
  output?: string;
  created_at?: string;
  tokens_in?: number;
  tokens_out?: number;
};

function runBadge(status: string) {
  if (status === "ok" || status === "done" || status === "succeeded") return "ok";
  if (status === "failed" || status === "error") return "error";
  return status;
}

export function AgentRunsPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const q = useQuery({
    queryKey: ["agent-runs"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/agent-runs")).json()),
  });
  const cancel = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/agent-runs/${id}/cancel`, { method: "POST", body: "{}" });
      if (!r.ok) throw new Error("cancel failed");
    },
    onSuccess: () => {
      toast.success(t("ui.runCancelled"));
      void qc.invalidateQueries({ queryKey: ["agent-runs"] });
    },
    onError: () => toast.error(t("ui.couldNotCancel")),
  });
  const markEval = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/agent-runs/${id}/eval-draft`, { method: "POST", body: "{}" });
      if (!r.ok) throw new Error("eval-draft failed");
    },
    onSuccess: () => {
      toast.success(t("ui.markedEvalDraft"));
      void qc.invalidateQueries({ queryKey: ["admin", "evals"] });
    },
    onError: () => toast.error(t("ui.couldNotMarkEval")),
  });
  return (
    <div>
      <PageHeader
        title={t("nav.agentRuns")}
        description="Executions you are allowed to see. Admins see the tenant; everyone else sees their own."
      />
      <QueryTable
        query={q}
        empty={t("ui.emptyRuns")}
        rowKey={(r) => r.id}
        columns={[
          {
            key: "st",
            header: "Status",
            cell: (r) => <StatusBadge status={runBadge(r.status)} label={r.status} />,
          },
          { key: "when", header: "When", cell: (r) => formatWhen(r.created_at) },
          { key: "p", header: "Prompt", cell: (r) => r.prompt },
          {
            key: "tok",
            header: "Tokens",
            cell: (r) => `${r.tokens_in ?? 0} / ${r.tokens_out ?? 0}`,
          },
          {
            key: "o",
            header: "Output",
            cell: (r) => <span className="line-clamp-2 text-zinc-600">{r.output ?? "—"}</span>,
          },
          {
            key: "c",
            header: "",
            cell: (r) => (
              <div className="flex gap-1">
                {r.status === "queued" || r.status === "running" ? (
                  <Button size="sm" variant="outline" onClick={() => cancel.mutate(r.id)}>
                    Cancel
                  </Button>
                ) : (
                  <Button size="sm" variant="outline" onClick={() => markEval.mutate(r.id)}>
                    Mark as eval
                  </Button>
                )}
              </div>
            ),
          },
        ]}
      />
    </div>
  );
}
