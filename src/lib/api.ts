import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AddPreview,
  PackLibrary,
  ReloadOutcome,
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

/**
 * Marks every step of a stage done for one variant (only the group's steps when
 * `groupId` is given) and returns the updated view.
 */
export function completeStage(
  trackerId: string,
  variantId: string,
  stageId: string,
  groupId: string | null,
): Promise<TrackerView> {
  return invoke("complete_stage", { trackerId, variantId, stageId, groupId });
}

/** Remembers whether a group is open for one variant and returns the updated view. */
export function setGroupOpen(
  trackerId: string,
  variantId: string,
  stageId: string,
  groupId: string,
  open: boolean,
): Promise<TrackerView> {
  return invoke("set_group_open", { trackerId, variantId, stageId, groupId, open });
}

/** Stores a new column order for the tracker's variants and returns the updated view. */
export function reorderVariants(trackerId: string, variantIds: string[]): Promise<TrackerView> {
  return invoke("reorder_variants", { trackerId, variantIds });
}

/** Saves a stage's note (blank text deletes it) and returns the updated view. */
export function setStageNote(trackerId: string, stageId: string, text: string): Promise<TrackerView> {
  return invoke("set_stage_note", { trackerId, stageId, text });
}

export function listPackEntries(): Promise<PackLibrary> {
  return invoke("list_pack_entries");
}

export function reloadPacks(): Promise<ReloadOutcome> {
  return invoke("reload_packs");
}

export function previewAdd(path: string): Promise<AddPreview> {
  return invoke("preview_add", { path });
}

/** Rejects with the plain string "stale" when the folder changed since the preview. */
export function applyPending(token: string): Promise<void> {
  return invoke("apply_pending", { token });
}

export function cancelPending(): Promise<void> {
  return invoke("cancel_pending");
}

/** Rejects with "trash_unavailable" when the system trash can't be used. */
export function removePack(
  packId: string,
  deleteTrackers: boolean,
  permanent: boolean,
): Promise<void> {
  return invoke("remove_pack", { packId, deleteTrackers, permanent });
}

/** Rejects with "trash_unavailable" when the system trash can't be used. */
export function removeFailedFile(fileName: string, permanent: boolean): Promise<void> {
  return invoke("remove_failed_file", { fileName, permanent });
}

export function revealPackFile(fileName: string): Promise<void> {
  return invoke("reveal_pack_file", { fileName });
}

export function openPacksDir(): Promise<void> {
  return invoke("open_packs_dir");
}

export async function choosePackFile(): Promise<string | null> {
  return open({ filters: [{ name: "Pack", extensions: ["yaml", "yml"] }] });
}
