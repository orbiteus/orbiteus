import { NavLink } from "react-router";

import { DASHBOARD_ITEM, INBOUND_ITEM, KNOWLEDGE_ITEM, SYSTEM_NAV } from "@/components/layout/nav";
import { useBranding } from "@/lib/branding";
import { cn } from "@/lib/utils";

export function Sidebar() {
  const branding = useBranding();
  const name = branding.data?.name ?? "";
  return (
    <aside className="flex w-64 shrink-0 flex-col border-r border-zinc-200 bg-zinc-50 p-4">
      <div className="mb-6 flex items-center gap-2">
        {branding.data?.logo_url ? (
          <img src={branding.data.logo_url} alt="" className="h-8 w-8 object-contain" />
        ) : null}
        <span className="text-sm font-semibold">{name}</span>
      </div>
      <NavLink
        to={DASHBOARD_ITEM.href}
        end
        className={({ isActive }) =>
          cn("rounded px-2 py-1 text-sm", isActive ? "bg-zinc-200 font-medium" : "hover:bg-zinc-100")
        }
      >
        {DASHBOARD_ITEM.label}
      </NavLink>
      <NavLink
        to={INBOUND_ITEM.href}
        className={({ isActive }) =>
          cn("mt-1 rounded px-2 py-1 text-sm", isActive ? "bg-zinc-200 font-medium" : "hover:bg-zinc-100")
        }
      >
        {INBOUND_ITEM.label}
      </NavLink>
      <NavLink
        to={KNOWLEDGE_ITEM.href}
        className={({ isActive }) =>
          cn("mt-1 rounded px-2 py-1 text-sm", isActive ? "bg-zinc-200 font-medium" : "hover:bg-zinc-100")
        }
      >
        {KNOWLEDGE_ITEM.label}
      </NavLink>
      <p className="mt-6 text-xs font-semibold tracking-wide text-zinc-500">{SYSTEM_NAV.label}</p>
      {SYSTEM_NAV.children.map((section) => (
        <div key={section.label} className="mt-3">
          <p className="px-2 text-xs font-semibold text-zinc-600">{section.label}</p>
          <ul className="mt-1 space-y-0.5">
            {section.items.map((item) => (
              <li key={item.href}>
                <NavLink
                  to={item.href}
                  className={({ isActive }) =>
                    cn(
                      "block rounded px-2 py-1 text-sm",
                      isActive ? "bg-zinc-200 font-medium" : "hover:bg-zinc-100",
                    )
                  }
                >
                  {item.label}
                </NavLink>
              </li>
            ))}
          </ul>
        </div>
      ))}
    </aside>
  );
}
