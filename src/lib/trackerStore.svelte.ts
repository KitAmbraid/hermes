import {
  completeStage as completeStageApi,
  getTrackerView,
  reorderVariants,
  setGroupOpen as setGroupOpenApi,
  setObjective,
  setStageNote,
} from "./api";
import type { TrackerView } from "./types";
import { withVariantOrder } from "./variantOrder";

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

  async function completeStage(variantId: string, stageId: string, groupId: string | null = null) {
    if (!view) return;

    error = null;
    try {
      view = await completeStageApi(trackerId, variantId, stageId, groupId);
    } catch (e) {
      error = String(e);
    }
  }

  async function setNote(stageId: string, text: string) {
    if (!view) return;

    error = null;
    try {
      view = await setStageNote(trackerId, stageId, text);
    } catch (e) {
      error = String(e);
    }
  }

  async function setGroupOpen(variantId: string, stageId: string, groupId: string, open: boolean) {
    if (!view) return;

    const previous = view;
    error = null;
    // Open or close right away; the server's copy replaces it once saved.
    view = {
      ...view,
      stages: view.stages.map((s) =>
        s.id !== stageId
          ? s
          : {
              ...s,
              perVariant: s.perVariant.map((c) => {
                if (c.variantId !== variantId) return c;
                const rest = c.openGroups.filter((g) => g !== groupId);
                return { ...c, openGroups: open ? [...rest, groupId] : rest };
              }),
            },
      ),
    };
    try {
      view = await setGroupOpenApi(trackerId, variantId, stageId, groupId, open);
    } catch (e) {
      view = previous;
      error = String(e);
    }
  }

  async function reorder(variantIds: string[]) {
    if (!view) return;

    const previous = view;
    error = null;
    // Show the new order right away; the server's copy replaces it once saved.
    view = withVariantOrder(view, variantIds);
    try {
      view = await reorderVariants(trackerId, variantIds);
    } catch (e) {
      view = previous;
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
    completeStage,
    setNote,
    setGroupOpen,
    reorder,
  };
}
