export type NavItem = {
  label: string;
  href: string;
};

export type NavGroup = {
  label: string;
  children: { label: string; items: NavItem[] }[];
};

/** SYSTEM information architecture from docs/43. */
export const SYSTEM_NAV: NavGroup = {
  label: "SYSTEM",
  children: [
    {
      label: "AI",
      items: [
        { label: "AI Integration", href: "/admin/ai" },
        { label: "Agent Console", href: "/assistant" },
        { label: "Agents", href: "/admin/agents" },
        { label: "Agent runs", href: "/admin/agent-runs" },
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
      ],
    },
  ],
};

export const DASHBOARD_ITEM: NavItem = { label: "Dashboard", href: "/" };

export const INBOUND_ITEM: NavItem = { label: "Inbound", href: "/inbound" };

export const KNOWLEDGE_ITEM: NavItem = { label: "Knowledge", href: "/knowledge" };
