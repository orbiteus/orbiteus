import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { vi } from "vitest";

import { UserEditForm } from "@/features/admin/UserEditForm";
import { CONFLICT_MESSAGE } from "@/lib/problem";
import { createQueryClient } from "@/lib/query";
import "@/lib/i18n";

vi.mock("@/lib/http", () => ({
  apiFetch: vi.fn(async (path: string) => {
    if (String(path).includes("/roles") && !String(path).includes("/users/")) {
      return { ok: true, json: async () => ({ items: [] }) };
    }
    if (String(path).includes("/admin/roles")) {
      return { ok: true, json: async () => ({ items: [] }) };
    }
    if (String(path).includes("/objects/base/company")) {
      return { ok: true, json: async () => ({ items: [] }) };
    }
    return { ok: false, status: 412 };
  }),
}));

describe("UserEditForm", () => {
  it("shows the 412 conflict message", async () => {
    const qc = createQueryClient();
    render(
      <QueryClientProvider client={qc}>
        <UserEditForm user={{ id: "u1", email: "ada@acme.test", name: "Ada", etag: '"1"' }} />
      </QueryClientProvider>,
    );
    await userEvent.click(screen.getByRole("button", { name: /save/i }));
    expect(await screen.findByRole("alert")).toHaveTextContent(CONFLICT_MESSAGE);
  });
});
