import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import { MemoryRouter } from "react-router";
import { vi } from "vitest";

import { NAV_CHILD_LIST, Sidebar } from "@/components/layout/Sidebar";
import "@/lib/i18n";
import { createQueryClient } from "@/lib/query";

vi.mock("@/lib/branding", () => ({
  useBranding: () => ({
    data: { name: "Acme Ops", mark_url: "/branding/mark.svg" },
  }),
}));

function renderSidebar(path = "/") {
  const qc = createQueryClient();
  return render(
    <QueryClientProvider client={qc}>
      <MemoryRouter initialEntries={[path]}>
        <Sidebar />
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

describe("Sidebar hierarchy", () => {
  it("indents SYSTEM sub-items under a nested list, not flush with section headers", () => {
    renderSidebar();
    const users = screen.getByRole("link", { name: "Users" });
    const nested = users.closest("ul");
    expect(nested).toBeTruthy();
    expect(nested?.className).toContain("ml-4");
    expect(nested?.className).toContain("border-l");
    expect(NAV_CHILD_LIST).toContain("ml-4");
    const settings = screen.getByRole("button", { name: "Settings" });
    expect(settings.compareDocumentPosition(users) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("marks only Runs current on /agents/runs, not Agents", () => {
    renderSidebar("/agents/runs");
    expect(screen.getByRole("link", { name: "Runs" })).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("link", { name: "Agents" })).not.toHaveAttribute("aria-current");
  });
});
