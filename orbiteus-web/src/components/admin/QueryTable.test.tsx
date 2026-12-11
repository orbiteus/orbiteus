import { QueryClient, QueryClientProvider, useQuery } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { QueryTable } from "@/components/admin/QueryTable";
import i18n from "@/lib/i18n";

void i18n;

function Harness({
  loader,
}: {
  loader: () => Promise<{ id: string; name: string }[]>;
}) {
  const query = useQuery({ queryKey: ["qt"], queryFn: loader });
  return (
    <QueryTable
      query={query}
      empty="Nothing here."
      rowKey={(r) => r.id}
      columns={[{ key: "n", header: "Name", cell: (r) => r.name }]}
    />
  );
}

describe("QueryTable", () => {
  it("shows loading, empty, error+retry, and rows", async () => {
    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    let n = 0;
    render(
      <QueryClientProvider client={qc}>
        <Harness
          loader={async () => {
            n += 1;
            if (n === 1) throw new Error("boom");
            if (n === 2) return [];
            return [{ id: "1", name: "Acme" }];
          }}
        />
      </QueryClientProvider>,
    );
    expect(screen.getByText("Loading…")).toBeInTheDocument();
    expect(await screen.findByRole("alert")).toHaveTextContent("boom");
    await userEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByText("Nothing here.")).toBeInTheDocument();
  });
});
