import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Building2, Globe, Lock, Plug } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { ErrorState, LoadingState } from "@/components/common/EmptyState";
import { PageHeader } from "@/components/admin/PageHeader";
import { Card } from "@/components/ui/card";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Mod = {
  name: string;
  title?: string;
  version: string;
  enabled: boolean;
  core: boolean;
  depends_on?: string[];
};

const CORE_CARDS = [
  { nameKey: "modules.baseName", noteKey: "modules.baseNote", code: "base", Icon: Building2 },
  { nameKey: "modules.localesName", noteKey: "modules.localesNote", code: "locales", Icon: Globe },
  { nameKey: "modules.authName", noteKey: "modules.authNote", code: "auth", Icon: Lock },
];

export function ModulesPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const q = useQuery({
    queryKey: ["admin", "modules"],
    queryFn: async () => asItems<Mod>(await (await apiFetch("/api/v2/admin/modules")).json()),
  });
  const toggle = useMutation({
    mutationFn: async (p: { name: string; enabled: boolean }) => {
      const r = await apiFetch(`/api/v2/admin/modules/${p.name}`, {
        method: "PUT",
        body: JSON.stringify({ enabled: p.enabled }),
      });
      if (!r.ok) throw new Error("toggle failed");
    },
    onSuccess: () => void qc.invalidateQueries({ queryKey: ["admin", "modules"] }),
    onError: () => toast.error(t("ui.coreCannotDisable")),
  });

  const extras = (q.data ?? []).filter(
    (m) => !["base", "locales", "auth", "inbound"].includes(m.name),
  );

  return (
    <div className="space-y-8">
      <PageHeader
        title={t("nav.modules")}
        description={t("pages.modulesBody")}
      />
      {q.isLoading ? <LoadingState message={t("ui.loadingModules")} /> : null}
      {q.isError ? <ErrorState message={t("ui.loadModulesFailed")} /> : null}
      <div className="grid gap-4 md:grid-cols-3">
        {CORE_CARDS.map((c) => (
          <Card key={c.code} className="flex items-start justify-between">
            <div>
              <p className="text-xs font-semibold uppercase tracking-wide text-zinc-500">{t("ui.core")}</p>
              <h2 className="mt-1 text-lg font-semibold">{t(c.nameKey)}</h2>
              <p className="mt-1 text-sm text-zinc-500">{t(c.noteKey)}</p>
            </div>
            <c.Icon className="h-8 w-8 text-zinc-400" />
          </Card>
        ))}
      </div>
      {extras.length > 0 ? (
        <div className="grid gap-4 md:grid-cols-3">
          {extras.map((m) => (
            <Card key={m.name} className="flex items-start justify-between">
              <div>
              <p className="text-xs font-semibold uppercase tracking-wide text-zinc-500">
                {m.core ? t("ui.core") : t("ui.optional")} · v{m.version}
              </p>
              <h2 className="mt-1 text-lg font-semibold">{m.title ?? m.name}</h2>
              <p className="mt-1 font-mono text-xs text-zinc-500">{m.name}</p>
              {m.depends_on && m.depends_on.length > 0 ? (
                <p className="mt-1 text-xs text-zinc-500">{t("ui.depends")}: {m.depends_on.join(", ")}</p>
              ) : null}
              <label className="mt-3 flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  checked={m.enabled}
                  disabled={m.core}
                  onChange={(e) => toggle.mutate({ name: m.name, enabled: e.target.checked })}
                />
                {m.enabled ? t("ui.enabled") : t("ui.disabled")}
              </label>
              </div>
              <Plug className="h-8 w-8 text-zinc-400" />
            </Card>
          ))}
        </div>
      ) : null}
    </div>
  );
}
