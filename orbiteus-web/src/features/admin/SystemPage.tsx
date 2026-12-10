import { useQuery } from "@tanstack/react-query";
import {
  Activity,
  Boxes,
  Database,
  KeyRound,
  Layers,
  Lock,
  Radio,
  RefreshCw,
  Server,
  Shield,
  Sparkles,
  Workflow,
  type LucideIcon,
} from "lucide-react";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";

import { PageHeader } from "@/components/admin/PageHeader";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { formatWhen } from "@/lib/format";
import { apiFetch } from "@/lib/http";
import { asRecord } from "@/lib/json";
import {
  FRONTEND_TILES,
  GROUP_LABELS,
  GROUP_ORDER,
  groupComponents,
  iconTint,
  statusClass,
  statusLabel,
  type SystemComponent,
  type SystemStatusPayload,
} from "@/lib/systemStatus";

const ICONS: Record<string, LucideIcon> = {
  orbiteus: Activity,
  rust: Server,
  axum: Server,
  tokio: Workflow,
  seaorm: Database,
  sqlx: Database,
  sea_orm_migration: Layers,
  serde: Shield,
  postgres: Database,
  pgvector: Layers,
  redis: Layers,
  cache: Layers,
  module_registry: Boxes,
  rbac: Lock,
  audit: Layers,
  event_bus: Radio,
  realtime: Radio,
  auth: KeyRound,
  prometheus: Activity,
  ai_module_config: Sparkles,
  ai_action_palette: Sparkles,
  ai_agents: Sparkles,
  ai_credentials: KeyRound,
  ai_secret_key: Lock,
  ai_embeddings: Sparkles,
  ai_agent_runs: Workflow,
  ai_providers: Sparkles,
  ai_tooling: Sparkles,
  outbox: Layers,
  kernel_worker: Workflow,
  scheduler: Workflow,
  nginx: Server,
  docker: Boxes,
  vite: Activity,
  react: Activity,
  react_router: Activity,
  shadcn: Shield,
  admin_ui: Activity,
  portal_ui: Activity,
  i18n_pack: Layers,
};

function ComponentIcon({ id }: { id: string }) {
  const Icon = ICONS[id] ?? Activity;
  return <Icon className="h-5 w-5" />;
}

function StatusTile({ component }: { component: SystemComponent }) {
  return (
    <Card className="flex items-start justify-between gap-3">
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <p className="truncate text-sm font-semibold">{component.name}</p>
          <span className={`rounded-full px-2 py-0.5 text-[11px] font-medium ${statusClass(component.status)}`}>
            {statusLabel(component.status)}
          </span>
        </div>
        <p className="mt-1 line-clamp-2 text-sm text-zinc-500">{component.message}</p>
        {component.latency_ms != null ? (
          <p className="mt-1 font-mono text-xs text-zinc-400">{component.latency_ms} ms</p>
        ) : null}
      </div>
      <span className={`rounded-lg p-2 ${iconTint(component.id)}`}>
        <ComponentIcon id={component.id} />
      </span>
    </Card>
  );
}

export function SystemPage() {
  const { t } = useTranslation();
  const q = useQuery({
    queryKey: ["system", "status"],
    queryFn: async () => asRecord(await (await apiFetch("/api/v2/system/status")).json()) as SystemStatusPayload,
  });
  const grouped = useMemo(() => {
    const api = Array.isArray(q.data?.components) ? q.data.components : [];
    const byId = new Set(api.map((c) => c.id));
    const extra = FRONTEND_TILES.filter((t) => !byId.has(t.id));
    return groupComponents([...api, ...extra]);
  }, [q.data]);

  return (
    <div className="space-y-8">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <PageHeader
          title={t("systemStatus.title")}
          description={t("systemStatus.description")}
        />
        <div className="flex flex-wrap items-center gap-2">
          {q.data?.version ? (
            <span className="rounded-full border border-zinc-200 px-3 py-1 text-sm">v{q.data.version}</span>
          ) : null}
          {q.data?.status ? (
            <span className={`rounded-full px-3 py-1 text-sm font-medium ${statusClass(String(q.data.status))}`}>
              Overall: {statusLabel(String(q.data.status))}
            </span>
          ) : null}
          <Button type="button" variant="outline" size="sm" onClick={() => void q.refetch()} disabled={q.isFetching}>
            <RefreshCw className={`h-3.5 w-3.5 ${q.isFetching ? "animate-spin" : ""}`} />
            Refresh
          </Button>
        </div>
      </div>
      {q.data?.checked_at ? (
        <p className="text-xs text-zinc-500">
          Last checked {formatWhen(q.data.checked_at)} · use Refresh to probe again
        </p>
      ) : null}
      {GROUP_ORDER.map((groupId) => {
        const items = grouped.get(groupId);
        if (!items?.length) return null;
        return (
          <section key={groupId} className="space-y-3">
            <h2 className="text-xs font-bold uppercase tracking-wider text-zinc-400">
              {GROUP_LABELS[groupId] ?? groupId}
            </h2>
            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
              {items.map((comp) => (
                <StatusTile key={comp.id} component={comp} />
              ))}
            </div>
          </section>
        );
      })}
      {(q.data?.modules ?? []).length > 0 ? (
        <section>
          <h2 className="mb-3 text-xs font-bold uppercase tracking-wider text-zinc-400">Loaded modules</h2>
          <div className="flex flex-wrap gap-2">
            {(q.data?.modules ?? []).map((m) => (
              <span key={m.name} className="rounded-full border border-zinc-200 bg-zinc-50 px-3 py-1 text-sm">
                {m.name} <span className="text-zinc-500">v{m.version}</span>
              </span>
            ))}
          </div>
        </section>
      ) : null}
    </div>
  );
}
