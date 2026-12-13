import { expect, test } from "vitest";
import { trackerMeta } from "./trackerMeta";
import type { TrackerSummary } from "./types";

const base: TrackerSummary = {
  id: "t",
  packId: "p",
  name: "T",
  createdAt: "2026-01-01",
  variantCount: 3,
  percentDone: 40,
  packMissing: false,
  packType: "variants",
};

test("a variants tracker shows its variant count", () => {
  expect(trackerMeta(base)).toBe("3 variants · 40% done");
});

test("a kanban tracker shows only its progress", () => {
  expect(trackerMeta({ ...base, variantCount: 1, packType: "kanban" })).toBe("40% done");
});

test("a tracker with a missing pack still shows its variant count", () => {
  expect(trackerMeta({ ...base, packMissing: true, packType: null, percentDone: null })).toBe(
    "3 variants · 0% done",
  );
});
