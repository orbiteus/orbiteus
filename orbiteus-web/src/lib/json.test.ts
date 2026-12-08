import { asItems, asRecord } from "@/lib/json";

describe("asItems", () => {
  it("unwraps items, data, or a bare array", () => {
    expect(asItems({ items: [{ a: 1 }] })).toEqual([{ a: 1 }]);
    expect(asItems({ data: [{ a: 2 }] })).toEqual([{ a: 2 }]);
    expect(asItems([{ a: 3 }])).toEqual([{ a: 3 }]);
    expect(asItems(null)).toEqual([]);
  });
});

describe("asRecord", () => {
  it("returns objects only", () => {
    expect(asRecord({ host: "smtp" })).toEqual({ host: "smtp" });
    expect(asRecord([])).toEqual({});
  });
});
