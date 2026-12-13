import type { TrackerSummary } from "./types";

/** The tracker list's one-line summary; kanban trackers have no variants to count. */
export function trackerMeta(tracker: TrackerSummary): string {
  const done = `${tracker.percentDone ?? 0}% done`;
  return tracker.packType === "kanban" ? done : `${tracker.variantCount} variants · ${done}`;
}
