import { describe, expect, test } from "vitest";
import { BOARD_COLUMNS, columnOf, groupStages } from "./boardColumns";
import type { StageView, TrackerView, VariantStageProgress } from "./types";

function cell(over: Partial<VariantStageProgress> = {}): VariantStageProgress {
  return {
    variantId: "_",
    locked: false,
    missing: [],
    started: false,
    skipped: false,
    progress: { done: 0, total: 3 },
    objectives: [],
    openGroups: [],
    ...over,
  };
}

function stage(id: string, over: Partial<VariantStageProgress> = {}): StageView {
  const c = cell(over);
  return { id, label: id, locked: c.locked, perVariant: [c], materials: [] };
}

function view(stages: StageView[]): TrackerView {
  return {
    id: "t",
    packId: "p",
    packType: "kanban",
    variants: [{ id: "_", label: "_" }],
    stages,
    notes: {},
  };
}

describe("columnOf", () => {
  test("locked wins over progress", () => {
    expect(columnOf(cell({ locked: true, started: true, progress: { done: 1, total: 1 } }))).toBe("locked");
  });

  test("all complete is done", () => {
    expect(columnOf(cell({ started: true, progress: { done: 3, total: 3 } }))).toBe("done");
  });

  test("any value above zero is in progress", () => {
    expect(columnOf(cell({ started: true, progress: { done: 0, total: 3 } }))).toBe("doing");
  });

  test("nothing entered is not started", () => {
    expect(columnOf(cell())).toBe("todo");
  });

  test("empty stage is done once unlocked", () => {
    expect(columnOf(cell({ progress: { done: 0, total: 0 } }))).toBe("done");
  });
});

describe("groupStages", () => {
  test("columns are Locked, Not started, In progress, Done", () => {
    expect(BOARD_COLUMNS.map((c) => c.label)).toEqual(["Locked", "Not started", "In progress", "Done"]);
  });

  test("groupStages keeps pack order inside a column", () => {
    const groups = groupStages(
      view([
        stage("a"),
        stage("b", { locked: true }),
        stage("c"),
        stage("d", { started: true }),
        stage("e", { progress: { done: 3, total: 3 }, started: true }),
        stage("f"),
      ]),
    );
    expect(groups.todo.map((s) => s.id)).toEqual(["a", "c", "f"]);
    expect(groups.locked.map((s) => s.id)).toEqual(["b"]);
    expect(groups.doing.map((s) => s.id)).toEqual(["d"]);
    expect(groups.done.map((s) => s.id)).toEqual(["e"]);
  });
});
