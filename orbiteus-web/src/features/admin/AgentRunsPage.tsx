import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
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
  const qc = useQueryClient();
  const q = useQuery({
    queryKey: ["admin", "agent-runs"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/agent-runs?all=true")).json()),
  });
  const cancel = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/agent-runs/${id}/cancel`, { method: "POST", body: "{}" });
      if (!r.ok) throw new Error("cancel failed");
    },
    onSuccess: () => {
      toast.success("Run cancelled");
      void qc.invalidateQueries({ queryKey: ["admin", "agent-runs"] });
    },
    onError: () => toast.error("Could not cancel run"),
  });
  return (
    <div>
      <PageHeader title="Agent runs" description="Recent chat and scheduled agent executions." />
      <QueryTable
        query={q}
        empty="No runs yet."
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
            cell: (r) =>
              r.status === "queued" || r.status === "running" ? (
                <Button size="sm" variant="outline" onClick={() => cancel.mutate(r.id)}>
                  Cancel
                </Button>
              ) : null,
          },
        ]}
      />
    </div>
  );
}
