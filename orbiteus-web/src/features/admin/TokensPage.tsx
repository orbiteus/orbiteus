import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { EmptyState, ErrorState, LoadingState } from "@/components/common/EmptyState";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { api } from "@/lib/api";
import { toProblem } from "@/lib/problem";

export function TokensPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const [name, setName] = useState("ci");
  const [once, setOnce] = useState<string | null>(null);
  const list = useQuery({
    queryKey: ["auth", "tokens"],
    queryFn: async () => {
      const { data, error } = await api.GET("/api/v2/auth/tokens");
      if (error) throw toProblem(error);
      return data ?? [];
    },
  });
  const create = useMutation({
    mutationFn: async () => {
      const { data, error } = await api.POST("/api/v2/auth/tokens", {
        body: { name },
      });
      if (error) throw toProblem(error);
      return data;
    },
    onSuccess: (data) => {
      setOnce(data?.token ?? null);
      void qc.invalidateQueries({ queryKey: ["auth", "tokens"] });
    },
  });
  const grants = useQuery({
    queryKey: ["auth", "oauth-grants"],
    queryFn: async () => {
      const { data, error } = await api.GET("/api/v2/auth/oauth-grants");
      if (error) throw toProblem(error);
      return data ?? [];
    },
  });
  const revokeGrant = useMutation({
    mutationFn: async (id: string) => {
      const { error } = await api.DELETE("/api/v2/auth/oauth-grants/{id}", {
        params: { path: { id } },
      });
      if (error) throw toProblem(error);
    },
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: ["auth", "oauth-grants"] });
    },
  });
  return (
    <div className="max-w-lg space-y-4">
      <h1 className="text-xl font-semibold">Personal access tokens</h1>
      {list.isLoading ? <LoadingState message={t("loading")} /> : null}
      {list.error ? <ErrorState message={t("error")} /> : null}
      <form
        className="flex items-end gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          create.mutate();
        }}
      >
        <div className="flex-1">
          <Label htmlFor="tok-name">Name</Label>
          <Input id="tok-name" value={name} onChange={(e) => setName(e.target.value)} />
        </div>
        <Button type="submit">{t("create")}</Button>
      </form>
      {once ? (
        <div className="rounded border border-amber-300 bg-amber-50 p-3 text-sm">
          <p>{t("patOnce")}</p>
          <code className="mt-2 block break-all">{once}</code>
        </div>
      ) : null}
      {(list.data ?? []).length === 0 ? (
        <EmptyState message={t("empty")} />
      ) : (
        <ul className="text-sm">
          {(list.data ?? []).map((tok) => (
            <li key={tok.id}>
              {tok.name} — {tok.prefix}
            </li>
          ))}
        </ul>
      )}
      <h2 className="pt-4 text-lg font-semibold">Connected apps</h2>
      {(grants.data ?? []).length === 0 ? (
        <EmptyState message={t("empty")} />
      ) : (
        <ul className="space-y-2 text-sm">
          {(grants.data ?? []).map((g) => (
            <li key={g.id} className="flex items-center justify-between gap-2">
              <span>
                {g.client_name} ({g.client_id})
              </span>
              <Button
                variant="outline"
                size="sm"
                onClick={() => revokeGrant.mutate(g.id ?? "")}
              >
                Revoke
              </Button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
