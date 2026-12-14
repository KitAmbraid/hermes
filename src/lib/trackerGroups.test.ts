import { expect, test } from "vitest";
import { groupTrackers } from "./trackerGroups";
import type { PackSummary, TrackerSummary } from "./types";

function tracker(id: string, packId: string, extra: Partial<TrackerSummary> = {}): TrackerSummary {
  return {
    id,
    packId,
    name: id,
    createdAt: "2026-01-01",
    variantCount: 1,
    percentDone: 0,
    packMissing: false,
    packType: "variants",
    ...extra,
  };
}

function pack(id: string, game: string): PackSummary {
  return { id, name: id, game, version: 1, packType: "variants" };
}

const packs = [pack("z", "Final Fantasy XIV"), pack("r", "Diablo II")];

test("groups by game alphabetically", () => {
  const t1 = tracker("t1", "z");
  const t2 = tracker("t2", "r");
  const t3 = tracker("t3", "z");
  expect(groupTrackers([t1, t2, t3], packs)).toEqual({
    missing: [],
    games: [
      { game: "Diablo II", trackers: [t2] },
      { game: "Final Fantasy XIV", trackers: [t1, t3] },
    ],
  });
});

test("missing-pack trackers are separate", () => {
  const gone = tracker("gone", "z", { packMissing: true, packType: null });
  const t1 = tracker("t1", "r");
  expect(groupTrackers([gone, t1], packs)).toEqual({
    missing: [gone],
    games: [{ game: "Diablo II", trackers: [t1] }],
  });
});

test("unknown pack goes to Other", () => {
  const lost = tracker("lost", "nope");
  expect(groupTrackers([lost], packs)).toEqual({
    missing: [],
    games: [{ game: "Other", trackers: [lost] }],
  });
});

test("Other sorts after the named games", () => {
  const lost = tracker("lost", "nope");
  const t1 = tracker("t1", "z");
  expect(groupTrackers([lost, t1], packs).games.map((g) => g.game)).toEqual([
    "Final Fantasy XIV",
    "Other",
  ]);
});

test("no trackers", () => {
  expect(groupTrackers([], packs)).toEqual({ missing: [], games: [] });
});
