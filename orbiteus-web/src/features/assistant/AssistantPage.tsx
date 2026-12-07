import { useMutation, useQuery } from "@tanstack/react-query";
import { useState } from "react";

import { apiFetch } from "@/lib/http";

export function AssistantPage() {
  const [prompt, setPrompt] = useState("");
  const runs = useQuery({
    queryKey: ["agent-runs"],
    queryFn: async () => {
      const r = await apiFetch("/api/v2/agent-runs");
      if (!r.ok) return { items: [] as { id: string; prompt: string; output?: string }[] };
      return r.json();
    },
  });
  const start = useMutation({
    mutationFn: async (text: string) => {
      const r = await apiFetch("/api/v2/agents/assistant/runs", {
        method: "POST",
        body: JSON.stringify({ prompt: text }),
      });
      return r.json();
    },
    onSuccess: () => runs.refetch(),
  });
  const items = (runs.data?.items ?? []) as { id: string; prompt: string; output?: string }[];
  return (
    <div>
      <h1 className="mb-4 text-xl font-semibold">Agent Console</h1>
      <form
        className="mb-6 flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (prompt.trim()) start.mutate(prompt.trim());
        }}
      >
        <input
          className="flex-1 rounded border border-zinc-300 px-2 py-1 text-sm"
          value={prompt}
          onChange={(e) => setPrompt(e.target.value)}
          placeholder="Ask the assistant…"
        />
        <button className="rounded bg-zinc-900 px-3 py-1 text-sm text-white" type="submit">
          Send
        </button>
      </form>
      <ul className="space-y-3 text-sm">
        {items.map((row) => (
          <li key={row.id} className="rounded border border-zinc-200 p-3">
            <p className="font-medium">{row.prompt}</p>
            {row.output ? <p className="mt-1 text-zinc-600">{row.output}</p> : null}
          </li>
        ))}
      </ul>
    </div>
  );
}
