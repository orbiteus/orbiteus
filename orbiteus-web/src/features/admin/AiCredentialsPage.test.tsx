import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import { vi } from "vitest";

import { AiCredentialsPage } from "@/features/admin/AiCredentialsPage";
import { createQueryClient } from "@/lib/query";
import i18n from "@/lib/i18n";

void i18n;

const fetchMock = vi.fn();

vi.mock("@/lib/http", () => ({
  apiFetch: (...args: unknown[]) => fetchMock(...args),
}));

vi.mock("@/lib/branding", () => ({
  useBranding: () => ({ data: { mcp_url: "http://localhost/mcp" } }),
}));

describe("AiCredentialsPage", () => {
  it("shows egress class and MCP URL", async () => {
    fetchMock.mockResolvedValue({
      ok: true,
      status: 200,
      json: async () => ({ items: [] }),
    });
    render(
      <QueryClientProvider client={createQueryClient()}>
        <AiCredentialsPage />
      </QueryClientProvider>,
    );
    expect(await screen.findByLabelText("MCP URL")).toHaveValue("http://localhost/mcp");
    expect(screen.getByLabelText("Egress class")).toBeInTheDocument();
  });
});
