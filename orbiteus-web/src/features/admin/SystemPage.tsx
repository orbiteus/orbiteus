import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

import { ErrorState, LoadingState } from "@/components/common/EmptyState";
import { Card } from "@/components/ui/card";
import { api } from "@/lib/api";
import { toProblem } from "@/lib/problem";

export function SystemPage() {
  const { t } = useTranslation();
  const q = useQuery({
    queryKey: ["system", "status"],
    queryFn: async () => {
      const { data, error } = await api.GET("/api/v2/system/status");
      if (error) throw toProblem(error);
      return data as {
        components?: { id: string; status: string }[];
        version?: string;
      };
    },
  });
  if (q.isLoading) return <LoadingState message={t("loading")} />;
  if (q.error) return <ErrorState message={t("error")} />;
  return (
    <div>
      <h1 className="mb-4 text-xl font-semibold">System status</h1>
      <p className="mb-4 text-sm text-zinc-500">{q.data?.version}</p>
      <div className="grid gap-3 md:grid-cols-3">
        {(q.data?.components ?? []).map((c) => (
          <Card key={c.id}>
            <p className="font-medium">{c.id}</p>
            <p className="text-sm">{c.status}</p>
          </Card>
        ))}
      </div>
    </div>
  );
}
