import type { StageView, TrackerView, VariantStageProgress } from "./types";

export type BoardColumn = "locked" | "todo" | "doing" | "done";

export const BOARD_COLUMNS: { id: BoardColumn; label: string }[] = [
  { id: "locked", label: "Locked" },
  { id: "todo", label: "Not started" },
  { id: "doing", label: "In progress" },
  { id: "done", label: "Done" },
];

/** Where a stage's card goes: locked wins, then done, then any progress. */
export function columnOf(cell: VariantStageProgress): BoardColumn {
  if (cell.locked) return "locked";
  if (cell.progress.done === cell.progress.total) return "done";
  if (cell.started) return "doing";
  return "todo";
}

/** A kanban tracker's stages by column, in pack order. Uses its one (internal) variant. */
export function groupStages(view: TrackerView): Record<BoardColumn, StageView[]> {
  const groups: Record<BoardColumn, StageView[]> = { locked: [], todo: [], doing: [], done: [] };
  for (const stage of view.stages) {
    const cell = stage.perVariant[0];
    if (cell) groups[columnOf(cell)].push(stage);
  }
  return groups;
}
