import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { PageHeader } from "@/components/admin/PageHeader";
import { ErrorState, LoadingState } from "@/components/common/EmptyState";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { apiFetch } from "@/lib/http";
import { asRecord } from "@/lib/json";

export function BrandingPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const q = useQuery({
    queryKey: ["admin", "branding"],
    queryFn: async () => asRecord(await (await apiFetch("/api/v2/admin/branding")).json()),
  });
  const [name, setName] = useState("");
  const [accent, setAccent] = useState("zinc");
  const [badge, setBadge] = useState(true);

  useEffect(() => {
    if (!q.data) return;
    setName(String(q.data.name ?? ""));
    setAccent(String(q.data.accent ?? "zinc"));
    setBadge(q.data.show_engine_badge !== false);
  }, [q.data]);

  const save = useMutation({
    mutationFn: async () => {
      const r = await apiFetch("/api/v2/admin/branding", {
        method: "PUT",
        body: JSON.stringify({ name, accent, show_engine_badge: badge }),
      });
      if (!r.ok) throw new Error("save");
    },
    onSuccess: () => {
      toast.success(t("branding.saved"));
      void qc.invalidateQueries({ queryKey: ["admin", "branding"] });
      void qc.invalidateQueries({ queryKey: ["branding"] });
    },
    onError: () => toast.error(t("error")),
  });

  if (q.isLoading) return <LoadingState message={t("loading")} />;
  if (q.isError) return <ErrorState message={t("error")} />;

  return (
    <div className="max-w-xl space-y-6">
      <PageHeader title={t("nav.branding")} description={t("branding.body")} />
      <Card className="space-y-4 p-4">
        <div>
          <Label htmlFor="br-name">{t("branding.name")}</Label>
          <Input id="br-name" value={name} onChange={(e) => setName(e.target.value)} />
        </div>
        <div>
          <Label htmlFor="br-accent">{t("branding.accent")}</Label>
          <Input id="br-accent" value={accent} onChange={(e) => setAccent(e.target.value)} />
        </div>
        <label className="flex items-center gap-2 text-sm">
          <input type="checkbox" checked={badge} onChange={(e) => setBadge(e.target.checked)} />
          {t("branding.badge")}
        </label>
        <Button type="button" onClick={() => save.mutate()} disabled={save.isPending}>
          {t("save")}
        </Button>
      </Card>
    </div>
  );
}
