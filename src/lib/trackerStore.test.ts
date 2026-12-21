import { describe, expect, test, vi, beforeEach } from "vitest";
import { createTrackerStore } from "./trackerStore.svelte";
import * as api from "./api";
import type { TrackerView, StageView } from "./types";

const baseView: TrackerView = {
  id: "t1",
  packId: "test-variants",
  packType: "variants",
  notes: {},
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
          skipped: false, missing: [], started: false, openGroups: [],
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
          skipped: false, missing: [], started: false, openGroups: [],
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
          skipped: false, missing: [], started: false, openGroups: [],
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

  test("completeStage() replaces the view with the server response", async () => {
    vi.spyOn(api, "getTrackerView").mockResolvedValue(baseView);
    const updatedView: TrackerView = { ...baseView, stages: [...baseView.stages].reverse() };
    const complete = vi.spyOn(api, "completeStage").mockResolvedValue(updatedView);

    const store = createTrackerStore("t1");
    await store.load();
    await store.completeStage("PLD", "relic");

    expect(complete).toHaveBeenCalledWith("t1", "PLD", "relic", null);
    expect(store.view).toEqual(updatedView);
    expect(store.error).toBeNull();
  });

  test("completeStage() with a group completes only that group", async () => {
    vi.spyOn(api, "getTrackerView").mockResolvedValue(baseView);
    const complete = vi.spyOn(api, "completeStage").mockResolvedValue(baseView);

    const store = createTrackerStore("t1");
    await store.load();
    await store.completeStage("PLD", "animus", "skyfall_i");

    expect(complete).toHaveBeenCalledWith("t1", "PLD", "animus", "skyfall_i");
  });

  test("completeStage() keeps the view and shows the error when it fails", async () => {
    vi.spyOn(api, "getTrackerView").mockResolvedValue(baseView);
    vi.spyOn(api, "completeStage").mockRejectedValue("boom");

    const store = createTrackerStore("t1");
    await store.load();
    await store.completeStage("PLD", "relic");

    expect(store.view).toEqual(baseView);
    expect(store.error).toContain("boom");
  });

  test("reorder() shows the new order at once and keeps the server's view", async () => {
    const twoVariants: TrackerView = {
      ...baseView,
      variants: [
        { id: "PLD", label: "PLD" },
        { id: "WAR", label: "WAR" },
      ],
      stages: baseView.stages.map((s) => ({
        ...s,
        perVariant: [...s.perVariant, { ...s.perVariant[0], variantId: "WAR" }],
      })),
    };
    vi.spyOn(api, "getTrackerView").mockResolvedValue(twoVariants);
    let resolve!: (v: TrackerView) => void;
    const saved = vi.spyOn(api, "reorderVariants").mockReturnValue(new Promise((r) => (resolve = r)));

    const store = createTrackerStore("t1");
    await store.load();
    const pending = store.reorder(["WAR", "PLD"]);

    expect(saved).toHaveBeenCalledWith("t1", ["WAR", "PLD"]);
    expect(store.view?.variants.map((v) => v.id)).toEqual(["WAR", "PLD"]);
    expect(store.view?.stages[0].perVariant.map((p) => p.variantId)).toEqual(["WAR", "PLD"]);

    const serverView = { ...twoVariants, variants: [...twoVariants.variants].reverse() };
    resolve(serverView);
    await pending;
    expect(store.view).toEqual(serverView);
    expect(store.error).toBeNull();
  });

  test("setGroupOpen() opens the group at once and keeps the server's view", async () => {
    vi.spyOn(api, "getTrackerView").mockResolvedValue(baseView);
    let resolve!: (v: TrackerView) => void;
    const saved = vi.spyOn(api, "setGroupOpen").mockReturnValue(new Promise((r) => (resolve = r)));

    const store = createTrackerStore("t1");
    await store.load();
    const pending = store.setGroupOpen("PLD", "relic", "g1", true);

    expect(saved).toHaveBeenCalledWith("t1", "PLD", "relic", "g1", true);
    expect(store.view?.stages[0].perVariant[0].openGroups).toEqual(["g1"]);

    resolve(baseView);
    await pending;
    expect(store.view).toEqual(baseView);
  });

  test("setGroupOpen() closes the group at once", async () => {
    const opened: TrackerView = {
      ...baseView,
      stages: baseView.stages.map((s) => ({
        ...s,
        perVariant: s.perVariant.map((c) => ({ ...c, openGroups: ["g1", "g2"] })),
      })),
    };
    vi.spyOn(api, "getTrackerView").mockResolvedValue(opened);
    vi.spyOn(api, "setGroupOpen").mockReturnValue(new Promise(() => {}));

    const store = createTrackerStore("t1");
    await store.load();
    void store.setGroupOpen("PLD", "relic", "g1", false);

    expect(store.view?.stages[0].perVariant[0].openGroups).toEqual(["g2"]);
  });

  test("setGroupOpen() puts the old state back if saving fails", async () => {
    vi.spyOn(api, "getTrackerView").mockResolvedValue(baseView);
    vi.spyOn(api, "setGroupOpen").mockRejectedValue("boom");

    const store = createTrackerStore("t1");
    await store.load();
    await store.setGroupOpen("PLD", "relic", "g1", true);

    expect(store.view).toEqual(baseView);
    expect(store.error).toContain("boom");
  });

  test("setNote replaces the view with the server's", async () => {
    vi.spyOn(api, "getTrackerView").mockResolvedValue(baseView);
    const updated: TrackerView = { ...baseView, notes: { relic: "chest 2" } };
    const save = vi.spyOn(api, "setStageNote").mockResolvedValue(updated);
    const store = createTrackerStore("t1");
    await store.load();

    await store.setNote("relic", "chest 2");

    expect(save).toHaveBeenCalledWith("t1", "relic", "chest 2");
    expect(store.view).toEqual(updated);
    expect(store.error).toBeNull();
  });

  test("setNote keeps the view and shows the error when it fails", async () => {
    vi.spyOn(api, "getTrackerView").mockResolvedValue(baseView);
    vi.spyOn(api, "setStageNote").mockRejectedValue("boom");
    const store = createTrackerStore("t1");
    await store.load();

    await store.setNote("relic", "chest 2");

    expect(store.view).toEqual(baseView);
    expect(store.error).toBe("boom");
  });

  test("reorder() puts the old order back if saving fails", async () => {
    vi.spyOn(api, "getTrackerView").mockResolvedValue(baseView);
    vi.spyOn(api, "reorderVariants").mockRejectedValue("database is locked");

    const store = createTrackerStore("t1");
    await store.load();
    await store.reorder(["PLD"]);

    expect(store.view).toEqual(baseView);
    expect(store.error).toContain("database is locked");
  });
});
