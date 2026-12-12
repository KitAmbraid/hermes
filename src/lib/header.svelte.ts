import type { TrackerView } from "./types";

/**
 * What the app header shows beyond the brand. A page sets these while it is open
 * and clears them when it closes; the layout's header reads them.
 */
export const header = $state<{
  /** Name of the open tracker, shown in the context chip. */
  title: string | null;
  /** The open tracker's view, for the legend and overall progress. */
  view: TrackerView | null;
}>({ title: null, view: null });
