import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { MemoryRouter, Route, Routes } from "react-router";
import { beforeEach, vi } from "vitest";

import { LoginPage } from "@/features/auth/LoginPage";
import { api } from "@/lib/api";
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

  it("invalidates a cached unauthenticated me so login can leave /login", async () => {
    const qc = createQueryClient();
    qc.setQueryData(["auth", "me"], null);
    vi.mocked(api.POST).mockResolvedValueOnce({
      data: {
        requires_totp: false,
        user: {
          id: "1",
          email: "ada@acme.test",
          name: "Ada",
          roles: [],
          is_superadmin: true,
          language: "en",
          timezone: "UTC",
          tenant: { id: "t", slug: "acme", name: "Acme" },
        },
      },
      error: undefined,
    } as never);
    render(
      <QueryClientProvider client={qc}>
        <MemoryRouter initialEntries={["/login?next=/home"]}>
          <Routes>
            <Route path="/login" element={<LoginPage />} />
            <Route path="/home" element={<h1>Dashboard</h1>} />
          </Routes>
        </MemoryRouter>
      </QueryClientProvider>,
    );
    await userEvent.type(screen.getByLabelText(/email/i), "ada@acme.test");
    await userEvent.type(screen.getByLabelText(/password/i), "change-me-in-dev-16chars");
    await userEvent.click(screen.getByRole("button", { name: /sign in/i }));
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Dashboard" })).toBeInTheDocument();
    });
    expect(qc.getQueryData(["auth", "me"])).toMatchObject({ email: "ada@acme.test" });
  });

  it("shows a public demo account and fills the form", async () => {
    vi.mocked(api.GET).mockImplementation(async (path: string) => {
      if (path === "/api/v2/branding") {
        return {
          data: {
            name: "Acme Ops",
            slug: "acme-ops",
            accent: "zinc",
            show_engine_badge: true,
            logo_url: "/api/v2/branding/logo",
            demo_email: "admin@demo.example.com",
            demo_password: "change-me-in-dev-16chars",
          },
          error: undefined,
        };
      }
      return { data: undefined, error: { status: 404 } };
    });
    wrap(<LoginPage />);
    await waitFor(() => {
      expect(screen.getByText("admin@demo.example.com")).toBeInTheDocument();
    });
    expect(screen.getByText("change-me-in-dev-16chars")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: /fill the form/i }));
    expect(screen.getByLabelText(/email/i)).toHaveValue("admin@demo.example.com");
    expect(screen.getByLabelText(/^password$/i)).toHaveValue("change-me-in-dev-16chars");
  });
});
