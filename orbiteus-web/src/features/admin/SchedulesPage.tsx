import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { StatusBadge } from "@/components/admin/StatusBadge";
import { Button } from "@/components/ui/button";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = {
  schedule_id: string;
  action?: string;
  cron?: string;
  timezone?: string;
  enabled?: boolean;
  last_status?: string | null;
  cron_override?: string | null;
};

export function SchedulesPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const q = useQuery({
    queryKey: ["admin", "schedules"],
    queryFn: async () => asItems<Row>(await (await apiFetch("/api/v2/admin/schedules")).json()),
  });
  const patch = useMutation({
    mutationFn: async (p: { id: string; enabled: boolean }) => {
      const r = await apiFetch(`/api/v2/admin/schedules/${encodeURIComponent(p.id)}`, {
        method: "PATCH",
        body: JSON.stringify({ enabled: p.enabled }),
      });
      if (!r.ok) throw new Error("patch");
    },
    onSuccess: () => void qc.invalidateQueries({ queryKey: ["admin", "schedules"] }),
    onError: () => toast.error(t("error")),
  });
  const run = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/admin/schedules/${encodeURIComponent(id)}/run`, {
        method: "POST",
        body: "{}",
      });
      if (!r.ok) throw new Error("run");
    },
    onSuccess: () => toast.success(t("schedules.runQueued")),
    onError: () => toast.error(t("error")),
  });
  return (
    <div>
      <PageHeader title={t("nav.schedules")} description={t("schedules.body")} />
      <QueryTable
        query={q}
        empty={t("schedules.empty")}
        rowKey={(r) => r.schedule_id}
        columns={[
          { key: "id", header: t("schedules.id"), cell: (r) => <code className="text-xs">{r.schedule_id}</code> },
          { key: "a", header: t("schedules.action"), cell: (r) => r.action ?? "—" },
          { key: "c", header: t("schedules.cron"), cell: (r) => r.cron_override || r.cron || "—" },
          { key: "tz", header: t("schedules.tz"), cell: (r) => r.timezone ?? "—" },
          {
            key: "on",
            header: t("schedules.enabled"),
            cell: (r) => (
              <StatusBadge status={r.enabled === false ? "disabled" : "enabled"} />
            ),
          },
          { key: "st", header: t("schedules.last"), cell: (r) => r.last_status ?? "—" },
          {
            key: "x",
            header: "",
            className: "w-48",
            cell: (r) => (
              <div className="flex gap-1">
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => patch.mutate({ id: r.schedule_id, enabled: r.enabled === false })}
                >
                  {r.enabled === false ? t("schedules.enable") : t("schedules.disable")}
                </Button>
                <Button type="button" size="sm" onClick={() => run.mutate(r.schedule_id)}>
                  {t("schedules.runNow")}
                </Button>
              </div>
            ),
          },
        ]}
      />
    </div>
  );
}
