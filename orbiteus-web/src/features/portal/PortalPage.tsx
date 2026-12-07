import { useEffect, useState } from "react";
import { useParams } from "react-router";

import { apiFetch } from "@/lib/http";

export function ShareLandingPage() {
  const { token } = useParams();
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    if (!token) return;
    void (async () => {
      const r = await apiFetch("/api/v2/portal/exchange", {
        method: "POST",
        body: JSON.stringify({ token }),
      });
      if (r.ok) window.location.replace("/portal");
      else setErr("This share link is invalid or expired.");
    })();
  }, [token]);
  return <p className="p-8">{err ?? "Opening shared record…"}</p>;
}

export function PortalPage() {
  const [data, setData] = useState<unknown>(null);
  useEffect(() => {
    void apiFetch("/api/v2/portal/record")
      .then((r) => r.json())
      .then(setData);
  }, []);
  return (
    <div className="mx-auto max-w-xl p-8">
      <h1 className="mb-4 text-xl font-semibold">Shared record</h1>
      <pre className="overflow-auto rounded border p-3 text-xs">{JSON.stringify(data, null, 2)}</pre>
    </div>
  );
}
