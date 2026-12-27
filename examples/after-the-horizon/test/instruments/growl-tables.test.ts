import { expect, it } from "vitest";
import { mawTable, pistonTable, razorTable } from "../../src/instruments/growl-tables.js";

it("generates normalized tables that change on every frame", () => {
  for (const [name, table] of Object.entries({ maw: mawTable(), razor: razorTable(), piston: pistonTable() })) {
    expect(table, name).toHaveLength(16);
    for (const [i, frame] of table.entries()) {
      expect(frame).toHaveLength(512);
      const peak = Math.max(...frame.map(Math.abs));
      expect(peak, `${name} ${i}`).toBeGreaterThan(0.5);
      expect(peak).toBeLessThanOrEqual(1);
      const next = table[i + 1];
      if (next) expect(Math.max(...frame.map((x, k) => Math.abs(x - next[k]!)))).toBeGreaterThan(0.05);
    }
    expect(table).toEqual({ maw: mawTable, razor: razorTable, piston: pistonTable }[name]!());
  }
});
