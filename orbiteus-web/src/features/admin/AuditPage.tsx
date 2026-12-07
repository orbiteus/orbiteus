import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { EmptyState, ErrorState, LoadingState } from "@/components/common/EmptyState";
import { api } from "@/lib/api";
import { toProblem } from "@/lib/problem";

export function AuditPage() {
  const { t } = useTranslation();
  const q = useQuery({
    queryKey: ["admin", "audit"],
    queryFn: async () => {
      const { data, error } = await api.GET("/api/v2/admin/audit", {
        params: { query: { limit: 50 } },
      });
      if (error) throw toProblem(error);
      return data as { items?: { id: string; operation?: string }[]; data?: { id: string; operation?: string }[] };
    },
  });
  if (q.isLoading) return <LoadingState message={t("loading")} />;
  if (q.error) return <ErrorState message={t("error")} />;
  const rows: { id: string; operation?: string }[] = q.data?.items ?? q.data?.data ?? [];
  return (
    <div>
      <h1 className="mb-4 text-xl font-semibold">Audit log</h1>
      {rows.length === 0 ? (
        <EmptyState message={t("empty")} />
      ) : (
        <ul className="text-sm">
          {rows.map((r) => (
            <li key={r.id}>{r.operation ?? r.id}</li>
          ))}
        </ul>
      )}
    </div>
  );
}
