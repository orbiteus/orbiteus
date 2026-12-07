import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { MemoryRouter } from "react-router";
import { beforeEach, vi } from "vitest";

import { LoginPage } from "@/features/auth/LoginPage";
import "@/lib/i18n";
import { createQueryClient } from "@/lib/query";

vi.mock("@/lib/api", () => ({
  api: {
    GET: vi.fn(async (path: string) => {
      if (path === "/api/v2/branding") {
        return {
          data: {
            name: "Acme Ops",
            slug: "acme-ops",
            accent: "zinc",
            show_engine_badge: true,
            logo_url: "/api/v2/branding/logo",
          },
          error: undefined,
        };
      }
      return { data: undefined, error: { status: 404 } };
    }),
    POST: vi.fn(),
  },
  readCookie: () => undefined,
}));

function wrap(ui: ReactNode) {
  const qc = createQueryClient();
  return render(
    <QueryClientProvider client={qc}>
      <MemoryRouter>{ui}</MemoryRouter>
    </QueryClientProvider>,
  );
}

describe("LoginPage", () => {
  beforeEach(() => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = input instanceof Request ? input.url : String(input);
        if (url.includes("/oidc/config")) {
          return new Response(JSON.stringify({ enabled: false }), { status: 200 });
        }
        return new Response("{}", { status: 404 });
      }),
    );
  });

  it("uses branding name as the heading, not a hardcoded engine string", async () => {
    wrap(<LoginPage />);
    await waitFor(() => {
      expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Acme Ops");
    });
    expect(screen.queryByRole("heading", { name: /^Orbiteus$/ })).toBeNull();
  });
});
