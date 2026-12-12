import { invoke } from "@tauri-apps/api/core";
import type {
  PackSummary,
  VariantOption,
  TrackerSummary,
  TrackerView,
} from "./types";

export function listPacks(): Promise<PackSummary[]> {
  return invoke("list_packs");
}

export function getPacksDir(): Promise<string> {
  return invoke("get_packs_dir");
}

export function getPackVariants(packId: string): Promise<VariantOption[]> {
  return invoke("get_pack_variants", { packId });
}

export function createTracker(
  packId: string,
  name: string,
  variantIds: string[],
): Promise<string> {
  return invoke("create_tracker", { packId, name, variantIds });
}

export function listTrackers(): Promise<TrackerSummary[]> {
  return invoke("list_trackers");
}

export function deleteTracker(trackerId: string): Promise<void> {
  return invoke("delete_tracker", { trackerId });
}

export function getTrackerView(trackerId: string): Promise<TrackerView> {
  return invoke("get_tracker_view", { trackerId });
}

export function setObjective(
  trackerId: string,
  variantId: string,
  stageId: string,
  groupId: string | null,
  objectiveId: string,
  value: number,
): Promise<TrackerView> {
  return invoke("set_objective", {
    trackerId,
    variantId,
    stageId,
    groupId,
    objectiveId,
    value,
  });
}

/** Stores a new column order for the tracker's variants and returns the updated view. */
export function reorderVariants(trackerId: string, variantIds: string[]): Promise<TrackerView> {
  return invoke("reorder_variants", { trackerId, variantIds });
}
