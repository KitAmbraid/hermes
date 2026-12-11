import { describe, expect, test, vi, beforeEach } from "vitest";
import { createTrackerStore } from "./trackerStore.svelte";
import * as api from "./api";
import type { TrackerView, StageView } from "./types";

const baseView: TrackerView = {
  id: "t1",
  packId: "ffxiv-zodiac",
  variants: [{ id: "PLD", label: "PLD" }],
  stages: [
    {
      id: "relic",
      label: "Relic",
      locked: false,
      perVariant: [
        {
          variantId: "PLD",
          locked: false,
          progress: { done: 0, total: 1 },
          objectives: [
            {
              id: "broken_weapon",
              label: "Recover the broken weapon",
              kind: "check",
              value: 0,
              target: null,
              source: null,
              note: null,
              costs: [],
              groupId: null,
              groupLabel: null,
            },
          ],
        },
      ],
      materials: [],
    },
    {
      id: "zenith",
      label: "Zenith",
      locked: true,
      perVariant: [
        {
          variantId: "PLD",
          locked: true,
          progress: { done: 0, total: 1 },
          objectives: [
            {
              id: "zenith_weapon",
              label: "Upgrade to Zenith",
              kind: "check",
              value: 0,
              target: null,
              source: null,
              note: null,
              costs: [],
              groupId: null,
              groupLabel: null,
            },
          ],
        },
      ],
      materials: [],
    },
  ],
};

beforeEach(() => {
  vi.restoreAllMocks();
});

describe("createTrackerStore", () => {
  test("load() populates view from getTrackerView", async () => {
    vi.spyOn(api, "getTrackerView").mockResolvedValue(baseView);

    const store = createTrackerStore("t1");
    await store.load();

    expect(store.view).toEqual(baseView);
    expect(store.error).toBeNull();
  });

  test("update() replaces the view with the server response, including unlocked stages", async () => {
    vi.spyOn(api, "getTrackerView").mockResolvedValue(baseView);
    const relicDone: StageView = {
      ...baseView.stages[0],
      perVariant: [
        {
          variantId: "PLD",
          locked: false,
          progress: { done: 1, total: 1 },
          objectives: [{ ...baseView.stages[0].perVariant[0].objectives[0], value: 1 }],
        },
      ],
    };
    const zenithUnlocked: StageView = {
      ...baseView.stages[1],
      locked: false,
      perVariant: [{ ...baseView.stages[1].perVariant[0], locked: false }],
    };
    const updatedView: TrackerView = { ...baseView, stages: [relicDone, zenithUnlocked] };
    vi.spyOn(api, "setObjective").mockResolvedValue(updatedView);

    const store = createTrackerStore("t1");
    await store.load();
    await store.update("PLD", "relic", null, "broken_weapon", 1);

    expect(store.view).toEqual(updatedView);
    expect(store.view?.stages[1].perVariant[0].locked).toBe(false);
    expect(store.error).toBeNull();
  });

  test("update() surfaces a rejected setObjective as an error", async () => {
    vi.spyOn(api, "getTrackerView").mockResolvedValue(baseView);
    vi.spyOn(api, "setObjective").mockRejectedValue("value 2 exceeds target 1");

    const store = createTrackerStore("t1");
    await store.load();
    expect(store.view).toEqual(baseView);

    await store.update("PLD", "relic", null, "broken_weapon", 2);

    expect(store.error).toContain("exceeds target");
  });
});
