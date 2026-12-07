import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { EmptyState, ErrorState, LoadingState } from "@/components/common/EmptyState";
import { UserEditForm, type UserRow } from "@/features/admin/UserEditForm";
import { api } from "@/lib/api";
import { toProblem } from "@/lib/problem";

export function UsersPage() {
  const { t } = useTranslation();
  const [selected, setSelected] = useState<UserRow | null>(null);
  const q = useQuery({
    queryKey: ["kernel", "user", "list"],
    queryFn: async () => {
      const { data, error } = await api.GET("/api/v2/admin/users");
      if (error) throw toProblem(error);
      return (data ?? []) as UserRow[];
    },
  });
  if (q.isLoading) return <LoadingState message={t("loading")} />;
  if (q.error) return <ErrorState message={t("error")} />;
  const rows = q.data ?? [];
  return (
    <div className="grid gap-8 md:grid-cols-2">
      <div>
        <h1 className="mb-4 text-xl font-semibold">{t("dash.users")}</h1>
        {rows.length === 0 ? (
          <EmptyState message={t("empty")} />
        ) : (
          <ul className="space-y-1 text-sm">
            {rows.map((u) => (
              <li key={u.id}>
                <button className="underline" type="button" onClick={() => setSelected(u)}>
                  {u.email}
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
      {selected ? (
        <UserEditForm
          key={selected.id + (selected.etag ?? "")}
          user={selected}
          onSaved={() => {
            void q.refetch().then((r) => {
              const next = r.data?.find((u) => u.id === selected.id);
              setSelected(next ?? null);
            });
          }}
        />
      ) : null}
    </div>
  );
}
