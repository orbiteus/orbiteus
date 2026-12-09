import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter, Route, Routes } from "react-router";
import { vi } from "vitest";

import { CompaniesPage, CompanyFormPage } from "@/features/admin/CompaniesPage";
import { createQueryClient } from "@/lib/query";
import i18n from "@/lib/i18n";

void i18n;

const fetchMock = vi.fn();

vi.mock("@/lib/http", () => ({
  apiFetch: (...args: unknown[]) => fetchMock(...args),
}));

function renderCompanies() {
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <MemoryRouter initialEntries={["/admin/companies"]}>
        <Routes>
          <Route path="/admin/companies" element={<CompaniesPage />} />
          <Route path="/admin/companies/new" element={<CompanyFormPage />} />
        </Routes>
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

describe("CompaniesPage", () => {
  it("lists, opens new, creates, and deletes a company", async () => {
    let rows = [{ id: "1", name: "Acme", tax_id: "PL1", country: "PL", currency: "PLN" }];
    fetchMock.mockImplementation(async (path: string, init?: RequestInit) => {
      const method = init?.method ?? "GET";
      if (String(path).endsWith("/objects/base/company") && method === "GET") {
        return { ok: true, status: 200, json: async () => ({ items: rows }) };
      }
      if (String(path).endsWith("/objects/base/company") && method === "POST") {
        const created = { id: "2", name: "Beta", tax_id: "", country: "PL", currency: "PLN" };
        rows = [...rows, created];
        return { ok: true, status: 201, json: async () => created };
      }
      if (String(path).includes("/objects/base/company/") && method === "DELETE") {
        rows = rows.filter((r) => !String(path).includes(r.id));
        return { ok: true, status: 204, json: async () => ({}) };
      }
      return { ok: true, status: 200, json: async () => ({}) };
    });
    renderCompanies();
    expect(await screen.findByText("Acme")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("link", { name: "New" }));
    await userEvent.type(screen.getByLabelText("Name"), "Beta");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(fetchMock).toHaveBeenCalledWith(
      "/api/v2/objects/base/company",
      expect.objectContaining({ method: "POST" }),
    );
    expect(await screen.findByText("Acme")).toBeInTheDocument();
    await userEvent.click(screen.getAllByRole("button", { name: "Delete" })[0]);
    await userEvent.click(screen.getByRole("button", { name: "Confirm" }));
    expect(fetchMock).toHaveBeenCalledWith(
      "/api/v2/objects/base/company/1",
      expect.objectContaining({ method: "DELETE" }),
    );
  });
});
