import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { EmptyState, ErrorState, LoadingState } from "@/components/common/EmptyState";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { api } from "@/lib/api";
import { apiFetch } from "@/lib/http";
import { toProblem } from "@/lib/problem";

export function CompaniesPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const [name, setName] = useState("");
  const [formErr, setFormErr] = useState<string | null>(null);
  const q = useQuery({
    queryKey: ["base", "company", "list"],
    queryFn: async () => {
      const { data, error, response } = await api.GET("/api/v2/objects/{module}/{object}", {
        params: { path: { module: "base", object: "company" } },
      });
      if (response.status === 404) return { data: [], total: 0 };
      if (error) throw toProblem(error);
      return data ?? { data: [], total: 0 };
    },
  });
  if (q.isLoading) return <LoadingState message={t("loading")} />;
  if (q.error) return <ErrorState message={t("error")} />;
  const rows = (q.data?.data as Record<string, unknown>[] | undefined) ?? [];
  return (
    <div className="space-y-6">
      <h1 className="text-xl font-semibold">{t("dash.companies")}</h1>
      <form
        className="flex max-w-md items-end gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          setFormErr(null);
          void apiFetch("/api/v2/objects/base/company", {
            method: "POST",
            body: JSON.stringify({ name }),
          }).then(async (r) => {
            if (!r.ok) {
              setFormErr(t("empty"));
              return;
            }
            setName("");
            await qc.invalidateQueries({ queryKey: ["base", "company", "list"] });
          });
        }}
      >
        <div className="flex-1">
          <Label htmlFor="co-name">Name</Label>
          <Input id="co-name" value={name} onChange={(e) => setName(e.target.value)} />
        </div>
        <Button type="submit">{t("create")}</Button>
      </form>
      {formErr ? <ErrorState message={formErr} /> : null}
      {rows.length === 0 ? (
        <EmptyState message={t("empty")} />
      ) : (
        <table className="w-full text-left text-sm">
          <thead>
            <tr>
              <th className="border-b py-2">id</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => (
              <tr key={String(row.id)}>
                <td className="py-2">{String(row.id)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
