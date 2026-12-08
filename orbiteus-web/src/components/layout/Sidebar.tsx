import { ChevronDown, PanelLeftClose, PanelLeftOpen } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { NavLink, useLocation } from "react-router";

import { BrandLogo } from "@/components/branding/BrandLogo";
import {
  DASHBOARD_ITEM,
  INBOUND_ITEM,
  KNOWLEDGE_ITEM,
  NAV_I18N,
  SYSTEM_NAV,
} from "@/components/layout/nav";
import { SECTION_ICONS, iconForHref } from "@/components/layout/navIcons";
import {
  readExpandedSections,
  readRailOpen,
  writeExpandedSections,
  writeRailOpen,
} from "@/components/layout/sidebarState";
import { useBranding } from "@/lib/branding";
import { cn } from "@/lib/utils";

/** Nested list: ~28px offset, same as 1.x `childrenOffset={28}`. */
export const NAV_CHILD_LIST = "ml-4 mt-0.5 space-y-0.5 border-l border-zinc-200 pl-2.5";

function Leaf({
  href,
  label,
  compact,
}: {
  href: string;
  label: string;
  compact: boolean;
}) {
  const Icon = iconForHref(href);
  return (
    <NavLink
      to={href}
      end={href === "/"}
      title={label}
      className={({ isActive }) =>
        cn(
          "flex items-center gap-2 rounded-md px-2 py-1.5 text-sm transition-colors",
          compact && "justify-center px-1",
          isActive
            ? "bg-zinc-900 font-medium text-white"
            : "text-zinc-700 hover:bg-zinc-100",
        )
      }
    >
      <Icon className="h-4 w-4 shrink-0 opacity-80" />
      {compact ? <span className="sr-only">{label}</span> : <span className="truncate">{label}</span>}
    </NavLink>
  );
}

export function Sidebar() {
  const { t } = useTranslation();
  const branding = useBranding();
  const loc = useLocation();
  const name = branding.data?.name ?? "";
  const sectionLabels = useMemo(() => SYSTEM_NAV.children.map((s) => s.label), []);
  const [open, setOpen] = useState(readRailOpen);
  const [expanded, setExpanded] = useState(() => readExpandedSections(sectionLabels));

  function labelFor(href: string, fallback: string) {
    const key = NAV_I18N[href];
    return key ? t(key, { defaultValue: fallback }) : fallback;
  }

  useEffect(() => {
    const active = SYSTEM_NAV.children.find((section) =>
      section.items.some((item) => loc.pathname === item.href || loc.pathname.startsWith(`${item.href}/`)),
    );
    if (!active) return;
    setExpanded((cur) => {
      if (cur.has(active.label)) return cur;
      const next = new Set(cur);
      next.add(active.label);
      writeExpandedSections(next);
      return next;
    });
  }, [loc.pathname]);

  function toggleSection(label: string) {
    setExpanded((cur) => {
      const next = new Set(cur);
      if (next.has(label)) next.delete(label);
      else next.add(label);
      writeExpandedSections(next);
      return next;
    });
  }

  function toggleRail() {
    setOpen((v) => {
      writeRailOpen(!v);
      return !v;
    });
  }

  return (
    <aside
      className={cn(
        "flex shrink-0 flex-col border-r border-zinc-200 bg-zinc-50",
        open ? "w-64" : "w-14",
      )}
    >
      <div
        className={cn(
          "flex h-[52px] items-center gap-2 border-b border-zinc-200 px-3",
          !open && "justify-center px-1",
        )}
      >
        <BrandLogo
          mark
          src={branding.data?.mark_url ?? "/branding/mark.svg"}
          alt={name}
          className="h-8 w-8 shrink-0"
        />
        {open ? <span className="truncate text-sm font-semibold tracking-tight">{name}</span> : null}
      </div>
      <nav className="flex-1 overflow-y-auto p-2" aria-label="Workplace">
        <Leaf href={DASHBOARD_ITEM.href} label={labelFor("/", t("nav.dashboard"))} compact={!open} />
        <Leaf href={INBOUND_ITEM.href} label={labelFor("/inbound", INBOUND_ITEM.label)} compact={!open} />
        <Leaf href={KNOWLEDGE_ITEM.href} label={labelFor("/knowledge", KNOWLEDGE_ITEM.label)} compact={!open} />
        {open ? (
          <p className="mt-5 mb-1 px-2 text-[11px] font-semibold tracking-wider text-zinc-400">
            {t("nav.system")}
          </p>
        ) : (
          <div className="my-3 h-px bg-zinc-200" />
        )}
        {SYSTEM_NAV.children.map((section) => {
          const SectionIcon = SECTION_ICONS[section.label] ?? iconForHref(section.items[0]?.href ?? "/");
          const isOpen = expanded.has(section.label);
          const childActive = section.items.some(
            (item) => loc.pathname === item.href || loc.pathname.startsWith(`${item.href}/`),
          );
          const sectionTitle =
            section.label === "AI"
              ? t("nav.ai")
              : section.label === "Settings"
                ? t("nav.settings")
                : t("nav.technical");
          return (
            <div key={section.label} className="mt-1">
              <button
                type="button"
                title={sectionTitle}
                aria-expanded={open ? isOpen : undefined}
                onClick={() => (open ? toggleSection(section.label) : undefined)}
                className={cn(
                  "flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-sm font-medium transition-colors",
                  childActive ? "bg-zinc-100 text-zinc-900" : "text-zinc-600 hover:bg-zinc-100 hover:text-zinc-900",
                  !open && "justify-center px-1",
                )}
              >
                <SectionIcon className="h-4 w-4 shrink-0 opacity-80" />
                {open ? (
                  <>
                    <span className="flex-1 truncate text-left">{sectionTitle}</span>
                    <ChevronDown
                      className={cn(
                        "h-4 w-4 shrink-0 text-zinc-400 transition-transform",
                        isOpen ? "rotate-0" : "-rotate-90",
                      )}
                    />
                  </>
                ) : (
                  <span className="sr-only">{sectionTitle}</span>
                )}
              </button>
              {(isOpen || !open) && (
                <ul className={cn(!open ? "mt-0.5 space-y-0.5" : NAV_CHILD_LIST)} data-nav-children={section.label}>
                  {section.items.map((item) => (
                    <li key={item.href}>
                      <Leaf href={item.href} label={labelFor(item.href, item.label)} compact={!open} />
                    </li>
                  ))}
                </ul>
              )}
            </div>
          );
        })}
      </nav>
      <div className="border-t border-zinc-200 p-2">
        <button
          type="button"
          className="flex w-full items-center justify-center gap-2 rounded-md px-2 py-1.5 text-sm text-zinc-600 hover:bg-zinc-100"
          onClick={toggleRail}
          aria-label={open ? t("shell.collapse") : t("shell.expand")}
        >
          {open ? <PanelLeftClose className="h-4 w-4" /> : <PanelLeftOpen className="h-4 w-4" />}
          {open ? <span>{t("shell.collapse")}</span> : null}
        </button>
      </div>
    </aside>
  );
}
