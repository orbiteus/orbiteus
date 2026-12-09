import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { vi } from "vitest";

import { AgentRunsPage } from "@/features/admin/AgentRunsPage";
import { createQueryClient } from "@/lib/query";
import i18n from "@/lib/i18n";

void i18n;

const fetchMock = vi.fn();

vi.mock("@/lib/http", () => ({
  apiFetch: (...args: unknown[]) => fetchMock(...args),
}));

describe("AgentRunsPage", () => {
  it("loads runs the kernel returns and marks a run as eval", async () => {
    fetchMock.mockImplementation(async (path: string, init?: RequestInit) => {
      const method = init?.method ?? "GET";
      if (String(path).includes("/agent-runs") && method === "GET") {
        return {
          ok: true,
          status: 200,
          json: async () => ({
            items: [{ id: "run-1", status: "succeeded", prompt: "weekly nag", output: "nope" }],
          }),
        };
      }
      if (String(path).includes("eval-draft") && method === "POST") {
        return { ok: true, status: 201, json: async () => ({ suite_id: "s1" }) };
      }
      return { ok: true, status: 200, json: async () => ({}) };
    });
    render(
      <QueryClientProvider client={createQueryClient()}>
        <AgentRunsPage />
      </QueryClientProvider>,
    );
    expect(await screen.findByText("weekly nag")).toBeInTheDocument();
    expect(fetchMock).toHaveBeenCalledWith("/api/v2/agent-runs");
    await userEvent.click(screen.getByRole("button", { name: "Mark as eval" }));
    expect(fetchMock).toHaveBeenCalledWith(
      "/api/v2/agent-runs/run-1/eval-draft",
      expect.objectContaining({ method: "POST" }),
    );
  });
});
