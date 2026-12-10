import { invoke } from "@tauri-apps/api/core";
import type {
  PackSummary,
  VariantOption,
  TrackerSummary,
  TrackerView,
  StageView,
} from "./types";

export function listPacks(): Promise<PackSummary[]> {
  return invoke("list_packs");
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
): Promise<StageView> {
  return invoke("set_objective", {
    trackerId,
    variantId,
    stageId,
    groupId,
    objectiveId,
    value,
  });
}
