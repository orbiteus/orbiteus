import { useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { apiFetch } from "@/lib/http";

type Hit = { document_title?: string; content?: string; score?: number };

export function KnowledgePage() {
  const { t } = useTranslation("knowledge");
  const [q, setQ] = useState("");
  const [hits, setHits] = useState<Hit[]>([]);
  const [mode, setMode] = useState("");

  async function runSearch() {
    const res = await apiFetch("/api/v2/knowledge/search", {
      method: "POST",
      body: JSON.stringify({ query: q, limit: 8 }),
    });
    const j = (await res.json()) as { mode?: string; results?: Hit[] };
    setMode(j.mode ?? "");
    setHits(j.results ?? []);
  }

  return (
    <div className="space-y-4">
      <h1 className="text-xl font-semibold">{t("title")}</h1>
      <div className="flex gap-2">
        <Input value={q} onChange={(e) => setQ(e.target.value)} placeholder={t("query")} />
        <Button onClick={() => void runSearch()}>{t("search")}</Button>
      </div>
      {mode ? <p className="text-xs text-zinc-500">{mode}</p> : null}
      <ul className="space-y-2 text-sm">
        {hits.map((h, i) => (
          <li key={i} className="rounded border p-2">
            <p className="font-medium">{h.document_title}</p>
            <p className="text-zinc-600">{h.content}</p>
          </li>
        ))}
      </ul>
    </div>
  );
}
