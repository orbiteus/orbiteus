import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { vi } from "vitest";

import { ActionDialog } from "@/features/command/ActionDialog";
import { createQueryClient } from "@/lib/query";
import "@/lib/i18n";

vi.mock("@/lib/http", () => ({
  apiFetch: vi.fn(async (path: string) => {
    if (String(path).includes("/objects/base/company")) {
      return {
        status: 200,
        ok: true,
        json: async () => ({ items: [{ id: "c1", name: "Acme Co" }] }),
      };
    }
    return {
      status: 200,
      ok: true,
      json: async () => ({ ok: true, output: { follow_up: true } }),
    };
  }),
}));

describe("ActionDialog", () => {
  it("posts the action and shows the result", async () => {
    render(
      <QueryClientProvider client={createQueryClient()}>
        <ActionDialog
          action={{
            id: "base.ping",
            title: "Ping",
            input_schema: { properties: { note: { type: "string", title: "Note" } } },
          }}
          onClose={() => undefined}
        />
      </QueryClientProvider>,
    );
    await userEvent.type(screen.getByLabelText("Note"), "hello");
    await userEvent.click(screen.getByRole("button", { name: "Run" }));
    expect(await screen.findByText(/"ok": true/)).toBeTruthy();
  });

  it("renders a record picker for x-orbiteus-object", async () => {
    render(
      <QueryClientProvider client={createQueryClient()}>
        <ActionDialog
          action={{
            id: "base.get_company",
            title: "Get company",
            input_schema: {
              properties: {
                id: { type: "string", title: "Company", "x-orbiteus-object": "base.company" },
              },
            },
          }}
          onClose={() => undefined}
        />
      </QueryClientProvider>,
    );
    expect(await screen.findByRole("option", { name: "Acme Co" })).toBeTruthy();
  });
});
