import { useQuery } from "@tanstack/react-query";

import { api } from "@/lib/api";
import { toProblem } from "@/lib/problem";

export type Me = {
  id: string;
  email: string;
  name: string;
  roles: string[];
  is_superadmin: boolean;
  language: string;
  timezone: string;
  tenant: { id: string; slug: string; name: string };
};

export const meQuery = {
  queryKey: ["auth", "me"] as const,
  queryFn: async (): Promise<Me | null> => {
    const { data, error, response } = await api.GET("/api/v2/auth/me");
    if (response.status === 401) return null;
    if (error) throw toProblem(error);
    return (data ?? null) as Me | null;
  },
};

export async function fetchMe(): Promise<Me | null> {
  return meQuery.queryFn();
}

export function useMe() {
  return useQuery(meQuery);
}

export function isAdmin(me: Me | null | undefined): boolean {
  return Boolean(me?.is_superadmin || me?.roles.includes("kernel.admin"));
}

export async function logoutRequest() {
  await api.POST("/api/v2/auth/logout");
}
