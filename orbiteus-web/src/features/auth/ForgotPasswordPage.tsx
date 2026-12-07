import { useState } from "react";
import { Link } from "react-router";

import { apiFetch } from "@/lib/http";

export function ForgotPasswordPage() {
  const [email, setEmail] = useState("");
  const [done, setDone] = useState(false);
  return (
    <div className="mx-auto mt-24 max-w-sm">
      <h1 className="mb-4 text-xl font-semibold">Forgot password</h1>
      {done ? (
        <p className="text-sm">If the account exists, we sent a reset link.</p>
      ) : (
        <form
          onSubmit={async (e) => {
            e.preventDefault();
            await apiFetch("/api/v2/auth/password/forgot", {
              method: "POST",
              body: JSON.stringify({ email }),
            });
            setDone(true);
          }}
        >
          <input
            className="mb-3 w-full rounded border px-2 py-1"
            type="email"
            value={email}
            onChange={(e) => setEmail(e.target.value)}
            required
          />
          <button className="rounded bg-zinc-900 px-3 py-1 text-white" type="submit">
            Send link
          </button>
        </form>
      )}
      <Link className="mt-4 inline-block text-sm underline" to="/login">
        Back to login
      </Link>
    </div>
  );
}
