import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type LinkRow = { id: string; label?: string | null; revoked?: boolean; expires_at?: string };

export function SharePanel({ object, recordId }: { object: string; recordId: string }) {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const [once, setOnce] = useState<string | null>(null);
  const [moduleName, obj] = object.split(".");
  const q = useQuery({
    queryKey: ["share-links", object, recordId],
    enabled: Boolean(recordId),
    queryFn: async () =>
      asItems<LinkRow>(
        await (await apiFetch(`/api/v2/objects/${moduleName}/${obj}/${recordId}/share-links`)).json(),
      ),
  });
  const create = useMutation({
    mutationFn: async () => {
      const r = await apiFetch("/api/v2/share-links", {
        method: "POST",
        body: JSON.stringify({
          object,
          record_id: recordId,
          permissions: ["read", "comment", "upload"],
          ttl_days: 7,
        }),
      });
      if (!r.ok) throw new Error("share");
      return r.json() as Promise<{ url?: string }>;
    },
    onSuccess: (data) => {
      setOnce(data.url ?? null);
      void qc.invalidateQueries({ queryKey: ["share-links", object, recordId] });
    },
    onError: () => toast.error(t("error")),
  });
  const revoke = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/share-links/${id}`, { method: "DELETE" });
      if (!r.ok && r.status !== 204) throw new Error("revoke");
    },
    onSuccess: () => void qc.invalidateQueries({ queryKey: ["share-links", object, recordId] }),
  });
  return (
    <Card className="space-y-3 p-4 sm:col-span-2">
      <p className="text-sm font-semibold">{t("share.title")}</p>
      {once ? (
        <p className="break-all rounded bg-zinc-50 p-2 font-mono text-xs">{once}</p>
      ) : null}
      <Button type="button" variant="outline" size="sm" onClick={() => create.mutate()}>
        {t("share.create")}
      </Button>
      <ul className="space-y-1 text-sm">
        {(q.data ?? []).map((l) => (
          <li key={l.id} className="flex items-center justify-between gap-2">
            <span className={l.revoked ? "text-zinc-400 line-through" : ""}>
              {l.label || l.id.slice(0, 8)}
            </span>
            {!l.revoked ? (
              <Button type="button" size="sm" variant="ghost" onClick={() => revoke.mutate(l.id)}>
                {t("share.revoke")}
              </Button>
            ) : null}
          </li>
        ))}
      </ul>
    </Card>
  );
}
