import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { vi } from "vitest";

import { KnowledgePage } from "@/features/knowledge/KnowledgePage";
import { apiFetch } from "@/lib/http";
import { createQueryClient } from "@/lib/query";
import i18n from "@/lib/i18n";

void i18n;

vi.mock("@/lib/http", () => ({
  apiFetch: vi.fn(async (path: string, init?: RequestInit) => {
    if (String(path).includes("/knowledge/search")) {
      return {
        ok: true,
        json: async () => ({
          mode: "full_text",
          results: [{ document_title: "Returns", content: "photograph pallets" }],
        }),
      };
    }
    if (String(path).includes("/knowledge/collection") && init?.method === "POST") {
      return { ok: true, json: async () => ({ id: "c1", name: "General" }) };
    }
    if (String(path).includes("/knowledge/collection")) {
      return { ok: true, json: async () => ({ items: [{ id: "c1", name: "General" }] }) };
    }
    if (String(path).includes("/knowledge/document")) {
      return { ok: true, json: async () => ({ items: [] }) };
    }
    return { ok: true, json: async () => ({ items: [] }) };
  }),
}));

describe("KnowledgePage", () => {
  it("renders search hits from the mocked API", async () => {
    render(
      <QueryClientProvider client={createQueryClient()}>
        <KnowledgePage />
      </QueryClientProvider>,
    );
    await userEvent.type(screen.getByPlaceholderText(/query|search|szuk/i), "pallets");
    await userEvent.click(screen.getByRole("button", { name: /search/i }));
    expect(await screen.findByText("Returns")).toBeInTheDocument();
  });

  it("does not POST readonly source_type on inline documents", async () => {
    render(
      <QueryClientProvider client={createQueryClient()}>
        <KnowledgePage />
      </QueryClientProvider>,
    );
    await userEvent.type(await screen.findByLabelText(/^title$/i), "Doc");
    await userEvent.type(screen.getByLabelText(/^text$/i), "hello");
    await userEvent.click(screen.getByRole("button", { name: /create document/i }));
    const posted = vi
      .mocked(apiFetch)
      .mock.calls.filter(([path, init]) => String(path).includes("/knowledge/document") && init?.method === "POST");
    expect(posted.length).toBeGreaterThan(0);
    const body = JSON.parse(String(posted[0]?.[1]?.body)) as Record<string, unknown>;
    expect(body).not.toHaveProperty("source_type");
    expect(body.content_text).toBe("hello");
  });
});
