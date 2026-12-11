import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { ConfirmDelete } from "@/components/admin/ConfirmDelete";
import { PageHeader } from "@/components/admin/PageHeader";
import { QueryTable } from "@/components/admin/QueryTable";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useBranding } from "@/lib/branding";
import { apiFetch } from "@/lib/http";
import { asItems } from "@/lib/json";

type Row = {
  id: string;
  provider: string;
  label: string;
  default_model: string;
  is_default: boolean;
  key_set: boolean;
  egress_class?: string;
  allow_vendor_train?: boolean;
};

const PROVIDERS = [
  { value: "anthropic", model: "claude-3-5-sonnet-latest" },
  { value: "openai", model: "gpt-4o-mini" },
  { value: "gemini", model: "gemini-2.0-flash" },
  { value: "ollama", model: "llama3.1" },
  { value: "openai_compatible", model: "local-model" },
];

export function AiCredentialsPage() {
  const { t } = useTranslation();
  const branding = useBranding();
  const mcpUrl = branding.data?.mcp_url ?? `${window.location.origin}/mcp`;
  const qc = useQueryClient();
  const q = useQuery({
    queryKey: ["admin", "ai-credentials"],
    queryFn: async () =>
      asItems<Row>(await (await apiFetch("/api/v2/admin/ai/credentials")).json()),
  });
  const [provider, setProvider] = useState("anthropic");
  const [label, setLabel] = useState("Default");
  const [model, setModel] = useState(PROVIDERS[0].model);
  const [apiKey, setApiKey] = useState("");
  const [baseUrl, setBaseUrl] = useState("");
  const [budget, setBudget] = useState("");
  const [egress, setEgress] = useState("cloud");
  const [vendorTrain, setVendorTrain] = useState(false);

  const save = useMutation({
    mutationFn: async () => {
      const r = await apiFetch("/api/v2/admin/ai/credentials", {
        method: "POST",
        body: JSON.stringify({
          provider,
          label,
          default_model: model,
          api_key: apiKey || undefined,
          base_url: baseUrl || undefined,
          egress_class: egress,
          allow_vendor_train: vendorTrain,
        }),
      });
      if (!r.ok) throw new Error("save failed");
    },
    onSuccess: () => {
      setApiKey("");
      toast.success(t("ui.credentialStored"));
      void qc.invalidateQueries({ queryKey: ["admin", "ai-credentials"] });
    },
    onError: () => toast.error(t("ui.couldNotStore")),
  });

  const test = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/admin/ai/credentials/${id}/test`, {
        method: "POST",
        body: "{}",
      });
      if (!r.ok) throw new Error("test failed");
    },
    onSuccess: () => toast.success(t("ui.providerResponded")),
    onError: () => toast.error(t("ui.providerTestFailed")),
  });

  const saveBudget = useMutation({
    mutationFn: async () => {
      const value = budget.trim() === "" ? null : Number(budget);
      const r = await apiFetch("/api/v2/admin/settings/ai.monthly_token_budget", {
        method: "PUT",
        body: JSON.stringify({ value }),
      });
      if (!r.ok) throw new Error("budget failed");
    },
    onSuccess: () => toast.success(t("ui.tokenBudgetSaved")),
    onError: () => toast.error(t("ui.couldNotSaveBudget")),
  });

  const remove = useMutation({
    mutationFn: async (id: string) => {
      const r = await apiFetch(`/api/v2/admin/ai/credentials/${id}`, { method: "DELETE" });
      if (!r.ok && r.status !== 204) throw new Error("delete failed");
    },
    onSuccess: () => {
      toast.success(t("ui.deleted"));
      void qc.invalidateQueries({ queryKey: ["admin", "ai-credentials"] });
    },
    onError: () => toast.error(t("ui.couldNotDelete")),
  });

  return (
    <div className="space-y-6">
      <PageHeader
        title={t("nav.aiIntegration")}
        description={t("pages.aiBody")}
      />
      <Card className="max-w-xl space-y-3">
        <p className="text-sm font-medium">Connect (MCP)</p>
        <p className="text-sm text-zinc-600">
          Point your own assistant at this URL with a personal access token. Tools are the same
          actions as REST, with your RBAC.
        </p>
        <Label htmlFor="mcp-url">MCP URL</Label>
        <Input id="mcp-url" readOnly value={mcpUrl} />
        <pre className="overflow-x-auto rounded-md bg-zinc-50 p-2 text-xs">
          {JSON.stringify(
            { mcpServers: { orbiteus: { url: mcpUrl, headers: { Authorization: "Bearer orb_pat_…" } } } },
            null,
            2,
          )}
        </pre>
        <p className="text-xs text-zinc-500">
          Use a personal access token (`orb_pat_`) in the Authorization header. Keep your client for
          Connect; use My agents when you need schedule-in-product.
        </p>
        <Button
          type="button"
          variant="outline"
          onClick={async () => {
            const r = await apiFetch("/api/v2/admin/intelligence/export", {
              method: "POST",
              body: "{}",
            });
            if (!r.ok) {
              toast.error(t("ui.exportFailed"));
              return;
            }
            toast.success(t("ui.exportReady"));
          }}
        >
          Export redacted traces
        </Button>
        <Label htmlFor="ai-budget">Monthly token budget (empty = unlimited)</Label>
        <div className="flex gap-2">
          <Input
            id="ai-budget"
            inputMode="numeric"
            value={budget}
            onChange={(e) => setBudget(e.target.value)}
            placeholder="e.g. 500000"
          />
          <Button type="button" variant="outline" onClick={() => saveBudget.mutate()}>
            Save budget
          </Button>
        </div>
      </Card>
      <Card className="max-w-xl space-y-3">
        <div>
          <Label htmlFor="ai-provider">Provider</Label>
          <select
            id="ai-provider"
            className="mt-1 h-9 w-full rounded-md border border-zinc-200 px-2 text-sm"
            value={provider}
            onChange={(e) => {
              const p = e.target.value;
              setProvider(p);
              setModel(PROVIDERS.find((x) => x.value === p)?.model ?? "");
            }}
          >
            {PROVIDERS.map((p) => (
              <option key={p.value} value={p.value}>
                {p.value}
              </option>
            ))}
          </select>
        </div>
        <div>
          <Label htmlFor="ai-label">Label</Label>
          <Input id="ai-label" value={label} onChange={(e) => setLabel(e.target.value)} />
        </div>
        <div>
          <Label htmlFor="ai-model">Default model</Label>
          <Input id="ai-model" value={model} onChange={(e) => setModel(e.target.value)} />
        </div>
        <div>
          <Label htmlFor="ai-base">Base URL (Ollama / compatible)</Label>
          <Input
            id="ai-base"
            value={baseUrl}
            onChange={(e) => setBaseUrl(e.target.value)}
            placeholder="http://127.0.0.1:11434"
          />
        </div>
        <div>
          <Label htmlFor="ai-egress">Egress class</Label>
          <select
            id="ai-egress"
            className="mt-1 h-9 w-full rounded-md border border-zinc-200 px-2 text-sm"
            value={egress}
            onChange={(e) => setEgress(e.target.value)}
          >
            <option value="cloud">cloud</option>
            <option value="private">private</option>
            <option value="local">local</option>
          </select>
        </div>
        <label className="flex items-center gap-2 text-sm">
          <input
            id="ai-vendor-train"
            type="checkbox"
            checked={vendorTrain}
            onChange={(e) => setVendorTrain(e.target.checked)}
          />
          Allow vendor training (off by default)
        </label>
        <div>
          <Label htmlFor="ai-key">API key</Label>
          <Input
            id="ai-key"
            type="password"
            value={apiKey}
            onChange={(e) => setApiKey(e.target.value)}
          />
        </div>
        <Button
          type="button"
          onClick={() => save.mutate()}
          disabled={provider !== "ollama" && !apiKey.trim()}
        >
          Save credential
        </Button>
      </Card>
      <QueryTable
        query={q}
        empty={t("ui.emptyProviders")}
        rowKey={(r) => r.id}
        columns={[
          { key: "p", header: "Provider", cell: (r) => r.provider },
          { key: "l", header: "Label", cell: (r) => r.label },
          { key: "m", header: "Model", cell: (r) => r.default_model },
          { key: "e", header: "Egress", cell: (r) => r.egress_class ?? "cloud" },
          { key: "k", header: "Key", cell: (r) => (r.key_set ? "set" : "missing") },
          {
            key: "t",
            header: "",
            cell: (r) => (
              <div className="flex gap-1">
                <Button size="sm" variant="outline" onClick={() => test.mutate(r.id)}>
                  Test
                </Button>
                <ConfirmDelete onConfirm={() => remove.mutate(r.id)} />
              </div>
            ),
          },
        ]}
      />
    </div>
  );
}
