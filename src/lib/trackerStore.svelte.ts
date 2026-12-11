import { getTrackerView, setObjective } from "./api";
import type { TrackerView } from "./types";

export function createTrackerStore(trackerId: string) {
  let view = $state<TrackerView | null>(null);
  let error = $state<string | null>(null);

  async function load() {
    error = null;
    try {
      view = await getTrackerView(trackerId);
    } catch (e) {
      error = String(e);
    }
  }

  async function update(
    variantId: string,
    stageId: string,
    groupId: string | null,
    objectiveId: string,
    value: number,
  ) {
    if (!view) return;

    error = null;
    try {
      // The whole view comes back, since finishing a stage can unlock the next one.
      view = await setObjective(trackerId, variantId, stageId, groupId, objectiveId, value);
    } catch (e) {
      error = String(e);
    }
  }

  return {
    get view() {
      return view;
    },
    get error() {
      return error;
    },
    load,
    update,
  };
}
