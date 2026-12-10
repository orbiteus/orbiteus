import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { Button } from "@/components/ui/button";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = {
  id: string;
  action_id: string;
  status: string;
  input?: unknown;
};

export function ConfirmsPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const q = useQuery({
    queryKey: ["action-runs", "awaiting"],
    queryFn: async () =>
      asItems<Row>(
        await (await apiFetch("/api/v2/action-runs?status=awaiting_confirmation")).json(),
      ),
  });
  const reject = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/action-runs/${id}/reject`, { method: "POST", body: "{}" });
      if (!r.ok) throw new Error("reject failed");
    },
    onSuccess: () => {
      toast.success("Rejected — eval case seeded");
      void qc.invalidateQueries({ queryKey: ["action-runs"] });
    },
    onError: () => toast.error("Could not reject"),
  });
  return (
    <div>
      <PageHeader
        title={t("nav.confirms")}
        description={t("pages.confirmsBody")}
      />
      <QueryTable
        query={q}
        empty="Nothing awaiting confirmation."
        rowKey={(r) => r.id}
        columns={[
          { key: "a", header: "Action", cell: (r) => r.action_id },
          { key: "s", header: "Status", cell: (r) => r.status },
          {
            key: "r",
            header: "",
            cell: (r) => (
              <Button size="sm" variant="outline" onClick={() => reject.mutate(r.id)}>
                Reject
              </Button>
            ),
          },
        ]}
      />
    </div>
  );
}
