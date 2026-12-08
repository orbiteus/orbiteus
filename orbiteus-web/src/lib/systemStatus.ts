export type ComponentStatus = "ok" | "degraded" | "skipped" | "unknown" | "down";

export type SystemComponent = {
  id: string;
  name: string;
  group: string;
  status: ComponentStatus | string;
  message: string;
  latency_ms?: number | null;
};

export type SystemStatusPayload = {
  status?: ComponentStatus | string;
  version?: string;
  checked_at?: string;
  components?: SystemComponent[];
  modules?: { name: string; version: string }[];
};

export const GROUP_LABELS: Record<string, string> = {
  runtime: "Runtime",
  persistence: "Persistence & ORM",
  data: "Data services",
  engine: "Engine",
  ai: "AI layer",
  async: "Async & queues",
  infra: "Infrastructure",
  frontend: "Frontends",
};

export const GROUP_ORDER = [
  "runtime",
  "persistence",
  "data",
  "engine",
  "ai",
  "async",
  "infra",
  "frontend",
] as const;

export function statusLabel(status: string): string {
  switch (status) {
    case "ok":
      return "Healthy";
    case "degraded":
      return "Degraded";
    case "down":
      return "Down";
    case "skipped":
      return "Not used";
    case "unknown":
      return "Unknown";
    default:
      return status;
  }
}

export function statusClass(status: string): string {
  switch (status) {
    case "ok":
      return "bg-emerald-50 text-emerald-800";
    case "degraded":
    case "down":
      return "bg-red-50 text-red-800";
    case "skipped":
      return "bg-zinc-100 text-zinc-600";
    default:
      return "bg-amber-50 text-amber-800";
  }
}

export function iconTint(id: string): string {
  const map: Record<string, string> = {
    orbiteus: "bg-zinc-900 text-white",
    rust: "bg-orange-50 text-orange-700",
    axum: "bg-teal-50 text-teal-700",
    tokio: "bg-cyan-50 text-cyan-700",
    seaorm: "bg-indigo-50 text-indigo-700",
    sqlx: "bg-blue-50 text-blue-700",
    sea_orm_migration: "bg-violet-50 text-violet-700",
    serde: "bg-pink-50 text-pink-700",
    postgres: "bg-sky-50 text-sky-700",
    pgvector: "bg-fuchsia-50 text-fuchsia-700",
    redis: "bg-red-50 text-red-700",
    cache: "bg-orange-50 text-orange-700",
    module_registry: "bg-zinc-100 text-zinc-800",
    rbac: "bg-amber-50 text-amber-800",
    audit: "bg-zinc-100 text-zinc-700",
    event_bus: "bg-lime-50 text-lime-800",
    realtime: "bg-teal-50 text-teal-700",
    auth: "bg-violet-50 text-violet-700",
    prometheus: "bg-orange-50 text-orange-700",
    ai_module_config: "bg-pink-50 text-pink-700",
    ai_action_palette: "bg-violet-50 text-violet-700",
    ai_agents: "bg-indigo-50 text-indigo-700",
    ai_credentials: "bg-cyan-50 text-cyan-700",
    ai_secret_key: "bg-amber-50 text-amber-800",
    ai_embeddings: "bg-teal-50 text-teal-700",
    ai_agent_runs: "bg-indigo-50 text-indigo-700",
    ai_providers: "bg-blue-50 text-blue-700",
    ai_tooling: "bg-pink-50 text-pink-700",
    outbox: "bg-orange-50 text-orange-700",
    kernel_worker: "bg-violet-50 text-violet-700",
    scheduler: "bg-fuchsia-50 text-fuchsia-700",
    nginx: "bg-emerald-50 text-emerald-800",
    docker: "bg-sky-50 text-sky-700",
    vite: "bg-yellow-50 text-yellow-800",
    react: "bg-cyan-50 text-cyan-700",
    react_router: "bg-red-50 text-red-700",
    shadcn: "bg-zinc-100 text-zinc-800",
    admin_ui: "bg-zinc-900 text-white",
    portal_ui: "bg-cyan-50 text-cyan-800",
    i18n_pack: "bg-violet-50 text-violet-700",
  };
  return map[id] ?? "bg-zinc-100 text-zinc-700";
}

export function groupComponents(components: SystemComponent[]): Map<string, SystemComponent[]> {
  const map = new Map<string, SystemComponent[]>();
  for (const comp of components) {
    const list = map.get(comp.group) ?? [];
    list.push(comp);
    map.set(comp.group, list);
  }
  return map;
}

export const FRONTEND_TILES: SystemComponent[] = [
  {
    id: "react",
    name: "React",
    group: "frontend",
    status: "ok",
    message: "v19.2.1 · UI runtime",
  },
  {
    id: "react_router",
    name: "React Router",
    group: "frontend",
    status: "ok",
    message: "v7.12 · source routes",
  },
  {
    id: "shadcn",
    name: "Tailwind + shadcn",
    group: "frontend",
    status: "ok",
    message: "Tailwind 4.1 · Radix · lucide",
  },
  {
    id: "i18n_pack",
    name: "i18next",
    group: "frontend",
    status: "ok",
    message: "v27.2 · en / pl catalogs",
  },
  {
    id: "admin_ui",
    name: "Admin",
    group: "frontend",
    status: "ok",
    message: "Workplace routes · TanStack Query v5.108",
  },
  {
    id: "portal_ui",
    name: "Portal",
    group: "frontend",
    status: "ok",
    message: "Same SPA · portal RBAC scope",
  },
];
