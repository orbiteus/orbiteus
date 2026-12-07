import { Navigate, useSearchParams } from "react-router";

import { Button } from "@/components/ui/button";
import { useMe } from "@/lib/auth";
import { apiFetch } from "@/lib/http";

export function ConsentPage() {
  const me = useMe();
  const [params] = useSearchParams();
  const client = params.get("client_id") ?? "";
  const redirect = params.get("redirect_uri") ?? "";
  const challenge = params.get("code_challenge") ?? "";
  const state = params.get("state") ?? "";

  async function decide(approve: boolean) {
    const res = await apiFetch("/oauth/authorize/decision", {
      method: "POST",
      redirect: "manual",
      body: JSON.stringify({
        approve,
        client_id: client,
        redirect_uri: redirect,
        code_challenge: challenge,
        state,
      }),
    });
    const loc = res.headers.get("Location");
    if (loc) {
      window.location.assign(loc);
    }
  }

  if (me.isLoading) return null;
  if (!me.data) {
    const next = `/oauth/consent?${params.toString()}`;
    return <Navigate to={`/login?next=${encodeURIComponent(next)}`} replace />;
  }

  return (
    <div className="mx-auto flex min-h-screen max-w-md flex-col justify-center gap-4 p-6">
      <h1 className="text-xl font-semibold">Connect an app</h1>
      <p className="text-sm text-zinc-600">
        Allow <code>{client}</code> to use your account through MCP?
      </p>
      <div className="flex gap-2">
        <Button onClick={() => void decide(true)}>Allow</Button>
        <Button variant="outline" onClick={() => void decide(false)}>
          Deny
        </Button>
      </div>
    </div>
  );
}
