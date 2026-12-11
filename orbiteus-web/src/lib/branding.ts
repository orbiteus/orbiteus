import { useQuery } from "@tanstack/react-query";

import { api } from "@/lib/api";
import { toProblem } from "@/lib/problem";

export type Branding = {
  name: string;
  slug: string;
  accent: string;
  show_engine_badge: boolean;
  logo_url: string;
  mark_url?: string;
  mcp_url?: string;
  demo_email?: string;
  demo_password?: string;
};

export const brandingQuery = {
  queryKey: ["branding"] as const,
  queryFn: async (): Promise<Branding> => {
    const { data, error } = await api.GET("/api/v2/branding");
    if (error) throw toProblem(error);
    if (!data) throw toProblem({ status: 500, title: "branding missing" });
    return data as Branding;
  },
  staleTime: 60_000,
};

export function useBranding() {
  return useQuery(brandingQuery);
}

export function applyBranding(b: Branding) {
  document.title = b.name;
  let link = document.querySelector<HTMLLinkElement>("link[rel='icon']");
  if (!link) {
    link = document.createElement("link");
    link.rel = "icon";
    document.head.appendChild(link);
  }
  link.href = b.mark_url ?? b.logo_url;
}
