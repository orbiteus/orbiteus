export type NavItem = {
  label: string;
  href: string;
};

export type NavGroup = {
  label: string;
  children: { label: string; items: NavItem[] }[];
};

/** SYSTEM information architecture matching 1.x (docs/43). AI is the 2.0-expanded section. */
export const SYSTEM_NAV: NavGroup = {
  label: "SYSTEM",
  children: [
    {
      label: "AI",
      items: [
        { label: "AI Integration", href: "/admin/ai" },
        { label: "Agent Console", href: "/assistant" },
        { label: "Agents", href: "/agents" },
        { label: "Runs", href: "/agents/runs" },
        { label: "Confirmations", href: "/agents/confirms" },
        { label: "Evals", href: "/admin/evals" },
      ],
    },
    {
      label: "Settings",
      items: [
        { label: "Users", href: "/admin/users" },
        { label: "Roles", href: "/admin/roles" },
        { label: "Access rights", href: "/admin/access" },
        { label: "Mail", href: "/admin/mail" },
        { label: "Webhooks", href: "/admin/webhooks" },
        { label: "Module catalog", href: "/admin/modules" },
        { label: "Personal access tokens", href: "/admin/tokens" },
        { label: "Connectors", href: "/admin/connectors" },
        { label: "Partners", href: "/admin/partners" },
        { label: "Branding", href: "/admin/branding" },
      ],
    },
    {
      label: "Technical",
      items: [
        { label: "System status", href: "/admin/system" },
        { label: "Attachments", href: "/admin/attachments" },
        { label: "Models", href: "/admin/objects" },
        { label: "Rules", href: "/admin/rules" },
        { label: "Parameters", href: "/admin/parameters" },
        { label: "Audit log", href: "/admin/audit" },
        { label: "Languages", href: "/settings/languages" },
        { label: "Sequences", href: "/admin/sequences" },
        { label: "Schedules", href: "/admin/schedules" },
        { label: "Knowledge", href: "/knowledge" },
      ],
    },
  ],
};

export const DASHBOARD_ITEM: NavItem = { label: "Dashboard", href: "/" };

/** Every rail href (dashboard + SYSTEM). Must be unique. */
export const NAV_HREFS: string[] = [
  DASHBOARD_ITEM.href,
  ...SYSTEM_NAV.children.flatMap((g) => g.items.map((i) => i.href)),
];

/** Longest matching rail href wins so `/agents/runs` is not also `/agents`. */
export function navHrefActive(pathname: string, href: string, catalog: string[] = NAV_HREFS): boolean {
  const hits = catalog.filter(
    (h) => pathname === h || (h !== "/" && pathname.startsWith(`${h}/`)),
  );
  hits.sort((a, b) => b.length - a.length);
  return hits[0] === href;
}

/** i18n keys for chrome labels (English `label` stays the IA SSOT). */
export const NAV_I18N: Record<string, string> = {
  "/": "nav.dashboard",
  "/admin/ai": "nav.aiIntegration",
  "/assistant": "nav.agentConsole",
  "/agents": "nav.agents",
  "/agents/runs": "nav.agentRuns",
  "/agents/confirms": "nav.confirms",
  "/admin/evals": "nav.evals",
  "/admin/users": "dash.users",
  "/admin/roles": "nav.roles",
  "/admin/access": "nav.access",
  "/admin/mail": "nav.mail",
  "/admin/webhooks": "nav.webhooks",
  "/admin/modules": "nav.modules",
  "/admin/tokens": "nav.tokens",
  "/admin/connectors": "nav.connectors",
  "/admin/partners": "nav.partners",
  "/admin/branding": "nav.branding",
  "/knowledge": "nav.knowledge",
  "/admin/sequences": "nav.sequences",
  "/admin/schedules": "nav.schedules",
  "/admin/system": "nav.systemStatus",
  "/admin/attachments": "nav.attachments",
  "/admin/objects": "nav.models",
  "/admin/rules": "nav.rules",
  "/admin/parameters": "nav.parameters",
  "/admin/audit": "nav.audit",
  "/settings/languages": "nav.languages",
  "/settings/security": "shell.security",
  "/admin/companies": "dash.companies",
};
