import type { LucideIcon } from "lucide-react";
import {
  Activity,
  Bot,
  Boxes,
  Building2,
  ClipboardList,
  Cpu,
  Filter,
  Globe,
  Hash,
  History,
  KeyRound,
  Languages,
  LayoutDashboard,
  Link2,
  Mail,
  Paperclip,
  Plug,
  Settings,
  Shield,
  ShieldCheck,
  Sparkles,
  Table,
  Users,
  Webhook,
} from "lucide-react";

export const SECTION_ICONS: Record<string, LucideIcon> = {
  AI: Cpu,
  Settings: Settings,
  Technical: Shield,
};

export const HREF_ICONS: Record<string, LucideIcon> = {
  "/": LayoutDashboard,
  "/inbound": Mail,
  "/knowledge": ClipboardList,
  "/admin/ai": Sparkles,
  "/assistant": Bot,
  "/admin/agents": Bot,
  "/admin/agent-runs": History,
  "/admin/users": Users,
  "/admin/roles": Shield,
  "/admin/access": ShieldCheck,
  "/admin/mail": Mail,
  "/admin/webhooks": Webhook,
  "/admin/modules": Boxes,
  "/admin/tokens": KeyRound,
  "/admin/connectors": Plug,
  "/admin/companies": Building2,
  "/admin/partners": Globe,
  "/admin/system": Activity,
  "/admin/attachments": Paperclip,
  "/admin/objects": Table,
  "/admin/rules": Filter,
  "/admin/parameters": Settings,
  "/admin/audit": ClipboardList,
  "/settings/languages": Languages,
  "/admin/sequences": Hash,
  "/settings/security": ShieldCheck,
};

export function iconForHref(href: string): LucideIcon {
  return HREF_ICONS[href] ?? Link2;
}
