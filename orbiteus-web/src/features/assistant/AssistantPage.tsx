import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { useSearchParams } from "react-router";

import { PageHeader } from "@/components/admin/PageHeader";
import { EmptyState, ErrorState, LoadingState } from "@/components/common/EmptyState";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { AgentOutput } from "@/features/assistant/AgentOutput";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Run = {
  id: string;
  prompt: string;
  output?: string;
  status?: string;
  conversation_id?: string;
  messages?: { role?: string; content?: string; name?: string; tool_calls?: unknown[] }[];
};

type Agent = { code: string; name: string };

function ToolSteps({ run }: { run: Run }) {
  const { t } = useTranslation();
  const tools = (run.messages ?? []).filter((m) => m.role === "tool" || (m.tool_calls && m.tool_calls.length));
  if (tools.length === 0) return null;
  return (
    <details className="mt-2 text-xs text-zinc-500">
      <summary>{t("ui.toolSteps")}</summary>
      <ul className="mt-1 space-y-1">
        {tools.map((m, i) => (
          <li key={i} className="font-mono">
            {m.name ?? m.role}: {typeof m.content === "string" ? m.content.slice(0, 240) : ""}
          </li>
        ))}
      </ul>
    </details>
  );
}

export function AssistantPage() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const [params] = useSearchParams();
  const [prompt, setPrompt] = useState("");
  const [conv, setConv] = useState<string | null>(null);
  const [agent, setAgent] = useState("assistant");
  const [liveId, setLiveId] = useState<string | null>(null);

  useEffect(() => {
    const q = params.get("q");
    if (q) setPrompt(q);
  }, [params]);

  const agents = useQuery({
    queryKey: ["admin", "agents"],
    queryFn: async () => asItems<Agent>(await (await apiFetch("/api/v2/agents")).json()),
  });
  const runs = useQuery({
    queryKey: ["agent-runs", conv],
    queryFn: async () => {
      const q = conv ? `?conversation_id=${conv}` : "";
      return asItems<Run>(await (await apiFetch(`/api/v2/agent-runs${q}`)).json());
    },
  });

  const conversations = useMemo(() => {
    const ids = new Map<string, string>();
    for (const r of runs.data ?? []) {
      const id = r.conversation_id ?? r.id;
      if (!ids.has(id)) ids.set(id, r.prompt);
    }
    return [...ids.entries()];
  }, [runs.data]);

  useEffect(() => {
    if (!liveId) return;
    const es = new EventSource(
      `/api/v2/realtime/sse?topics=${encodeURIComponent(`agent-run:${liveId}`)}`,
      { withCredentials: true },
    );
    const onUp = () => {
      void qc.invalidateQueries({ queryKey: ["agent-runs"] });
    };
    es.addEventListener("agent-run.updated", onUp);
    es.onmessage = onUp;
    return () => es.close();
  }, [liveId, qc]);

  const start = useMutation({
    mutationFn: async (text: string) => {
      const r = await apiFetch(`/api/v2/agents/${agent}/runs`, {
        method: "POST",
        body: JSON.stringify({ prompt: text, conversation_id: conv }),
      });
      return r.json() as Promise<Run & { conversation_id?: string; id: string; status?: string }>;
    },
    onSuccess: (row) => {
      setPrompt("");
      if (row.conversation_id) setConv(row.conversation_id);
      if (row.status === "queued" || row.status === "running") setLiveId(row.id);
      else setLiveId(null);
      void qc.invalidateQueries({ queryKey: ["agent-runs"] });
    },
  });

  const thread = (runs.data ?? []).slice().reverse();

  return (
    <div>
      <PageHeader
        title={t("nav.agentConsole")}
        description={t("pages.consoleBody")}
      />
      <div className="grid gap-6 lg:grid-cols-[14rem_1fr]">
        <aside className="space-y-2">
          <p className="text-xs font-medium uppercase text-zinc-500">Conversations</p>
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => {
              setConv(null);
              setLiveId(null);
            }}
          >
            New
          </Button>
          <ul className="space-y-1">
            {conversations.map(([id, title]) => (
              <li key={id}>
                <button
                  type="button"
                  className={`w-full truncate text-left text-sm ${conv === id ? "font-medium underline" : ""}`}
                  onClick={() => setConv(id)}
                >
                  {title}
                </button>
              </li>
            ))}
          </ul>
        </aside>
        <div>
          <div className="mb-3 flex max-w-2xl gap-2">
            <select
              className="h-9 rounded-md border border-zinc-200 px-2 text-sm"
              value={agent}
              onChange={(e) => setAgent(e.target.value)}
              aria-label="Agent"
            >
              {(agents.data ?? [{ code: "assistant", name: "Assistant" }]).map((a) => (
                <option key={a.code} value={a.code}>
                  {a.name}
                </option>
              ))}
            </select>
          </div>
          <form
            className="mb-6 flex max-w-2xl gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              if (prompt.trim()) start.mutate(prompt.trim());
            }}
          >
            <Input
              value={prompt}
              onChange={(e) => setPrompt(e.target.value)}
              placeholder={t("ui.askAssistant")}
            />
            <Button type="submit" disabled={start.isPending}>
              {t("ui.send")}
            </Button>
          </form>
          {start.isPending ? <p className="text-sm text-zinc-500">{t("ui.streaming")}</p> : null}
          {runs.isLoading ? <LoadingState message={t("ui.loadingRuns")} /> : null}
          {runs.isError ? <ErrorState message={t("ui.loadRunsFailed")} /> : null}
          {runs.isSuccess && thread.length === 0 ? (
            <EmptyState message={t("ui.emptyAssistant")} />
          ) : null}
          <ul className="max-w-2xl space-y-3">
            {thread.map((row) => (
              <li key={row.id}>
                <Card>
                  <p className="text-xs uppercase text-zinc-500">{row.status ?? "run"}</p>
                  <p className="font-medium">{row.prompt}</p>
                  {row.output ? (
                    <div className="mt-2">
                      <AgentOutput text={row.output} />
                    </div>
                  ) : null}
                  <ToolSteps run={row} />
                </Card>
              </li>
            ))}
          </ul>
        </div>
      </div>
    </div>
  );
}
