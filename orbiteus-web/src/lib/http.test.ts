import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/api", () => ({
  readCookie: () => "csrf",
}));

import { apiFetch } from "@/lib/http";

describe("apiFetch", () => {
  beforeEach(() => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => new Response("{}", { status: 200 })),
    );
  });

  it("does not force JSON content-type on FormData", async () => {
    const body = new FormData();
    body.append("file", new Blob(["x"]), "a.txt");
    await apiFetch("/api/v2/objects/base/company/1/attachments", { method: "POST", body });
    const init = vi.mocked(fetch).mock.calls[0]?.[1] as RequestInit;
    const headers = new Headers(init.headers);
    expect(headers.get("content-type")).toBeNull();
    expect(headers.get("X-CSRF-Token")).toBe("csrf");
  });
});
