import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter, Route, Routes } from "react-router";
import { vi } from "vitest";

import { MyAgentFormPage, MyAgentsPage } from "@/features/agents/MyAgentsPage";
import { createQueryClient } from "@/lib/query";
import i18n from "@/lib/i18n";

void i18n;

const fetchMock = vi.fn();

vi.mock("@/lib/http", () => ({
  apiFetch: (...args: unknown[]) => fetchMock(...args),
}));

function renderMine() {
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <MemoryRouter initialEntries={["/agents"]}>
        <Routes>
          <Route path="/agents" element={<MyAgentsPage />} />
          <Route path="/agents/new" element={<MyAgentFormPage />} />
        </Routes>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

describe("MyAgentsPage", () => {
  it("lists and opens New form without canvas copy", async () => {
    fetchMock.mockImplementation(async (path: string, init?: RequestInit) => {
      const method = init?.method ?? "GET";
      if (String(path) === "/api/v2/agents" && method === "GET") {
        return {
          ok: true,
          status: 200,
          json: async () => ({ items: [{ id: "1", code: "desk", name: "Desk", active: true }] }),
        };
      }
      if (String(path) === "/api/v2/agents" && method === "POST") {
        return { ok: true, status: 201, json: async () => ({ id: "2", code: "night" }) };
      }
      return { ok: true, status: 200, json: async () => ({}) };
    });
    renderMine();
    expect(await screen.findByText("Desk")).toBeInTheDocument();
    expect(screen.queryByText(/canvas/i)).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("link", { name: "New" }));
    await userEvent.type(screen.getByLabelText("Code"), "night");
    await userEvent.type(screen.getByLabelText("Name"), "Night");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(fetchMock).toHaveBeenCalledWith(
      "/api/v2/agents",
      expect.objectContaining({ method: "POST" }),
    );
  });
});
