import { useMutation } from "@tanstack/react-query";

import { api } from "@/lib/api";
import { toProblem } from "@/lib/problem";

export function useInvokeAction(actionId: string) {
  return useMutation({
    mutationFn: async (input: Record<string, unknown>) => {
      const { data, error } = await api.POST("/api/v2/actions/{action_id}", {
        params: { path: { action_id: actionId } },
        body: { input },
      });
      if (error) throw toProblem(error);
      return data as { output?: { items?: unknown[] } };
    },
  });
}
