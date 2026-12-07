import { useState } from "react";
import { Link, useParams } from "react-router";

import { apiFetch } from "@/lib/http";

export function ResetPasswordPage() {
  const { token } = useParams();
  const [password, setPassword] = useState("");
  const [ok, setOk] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  return (
    <div className="mx-auto mt-24 max-w-sm">
      <h1 className="mb-4 text-xl font-semibold">Reset password</h1>
      {ok ? (
        <p>
          Password updated. <Link to="/login">Sign in</Link>
        </p>
      ) : (
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            const r = await apiFetch("/api/v2/auth/password/reset", {
              method: "POST",
              body: JSON.stringify({ token, password }),
            });
            if (r.ok) setOk(true);
            else setErr("Invalid or expired token");
          }}
        >
          <input
            className="mb-3 w-full rounded border px-2 py-1"
            type="password"
            minLength={12}
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            required
          />
          {err ? <p className="mb-2 text-sm text-red-600">{err}</p> : null}
          <button className="rounded bg-zinc-900 px-3 py-1 text-white" type="submit">
            Set password
          </button>
        </form>
      )}
    </div>
  );
}
