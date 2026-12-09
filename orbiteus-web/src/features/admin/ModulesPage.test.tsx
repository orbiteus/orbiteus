import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import { vi } from "vitest";

import { ModulesPage } from "@/features/admin/ModulesPage";
import { createQueryClient } from "@/lib/query";
import i18n from "@/lib/i18n";

void i18n;

vi.mock("@/lib/http", () => ({
  apiFetch: vi.fn(async () => ({
    ok: true,
    json: async () => ({
      items: [
        { name: "base", version: "0.1.0", title: "base", enabled: true, core: true },
        { name: "inbound", version: "0.1.0", title: "inbound", enabled: true, core: false },
        { name: "knowledge", version: "2.0.0", title: "knowledge", enabled: true, core: false },
      ],
    }),
  })),
}));

describe("ModulesPage", () => {
  it("never shows the inbound recipe module", async () => {
    render(
      <QueryClientProvider client={createQueryClient()}>
        <ModulesPage />
      </QueryClientProvider>,
    );
    expect(await screen.findByRole("heading", { name: "knowledge" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "inbound" })).not.toBeInTheDocument();
    expect(screen.queryByText("inbound")).not.toBeInTheDocument();
  });
});
