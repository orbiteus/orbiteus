import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { EmptyState, ErrorState, LoadingState } from "@/components/common/EmptyState";
import { api } from "@/lib/api";
import { toProblem } from "@/lib/problem";

export function ConnectorsPage() {
  const { t } = useTranslation();
  const q = useQuery({
    queryKey: ["admin", "connectors"],
    queryFn: async () => {
      const { data, error } = await api.GET("/api/v2/admin/connectors");
      if (error) throw toProblem(error);
      return data ?? [];
    },
  });
  if (q.isLoading) return <LoadingState message={t("loading")} />;
  if (q.error) return <ErrorState message={t("error")} />;
  const rows = (q.data ?? []) as { id: string; name?: string }[];
  return (
    <div>
      <h1 className="mb-4 text-xl font-semibold">Connectors</h1>
      {rows.length === 0 ? (
        <EmptyState message={t("empty")} />
      ) : (
        <ul className="text-sm">
          {rows.map((r) => (
            <li key={r.id}>{r.name ?? r.id}</li>
          ))}
        </ul>
      )}
    </div>
  );
}
