import type { PackEntry, TrackerSummary } from "./types";

export type MissingBanner = {
  packId: string;
  trackerIds: string[];
  action: { kind: "add" } | { kind: "seePacks"; fileName: string | null };
};

/** One banner per pack id that has trackers with a missing pack. */
export function missingPackBanners(trackers: TrackerSummary[], entries: PackEntry[]): MissingBanner[] {
  const failed = entries.flatMap((e) => (e.status === "failed" ? [e] : []));
  const byPack = new Map<string, string[]>();
  for (const t of trackers) {
    if (!t.packMissing) continue;
    byPack.set(t.packId, [...(byPack.get(t.packId) ?? []), t.id]);
  }
  return [...byPack].map(([packId, trackerIds]) => {
    const declared = failed.find((e) => e.declaredId === packId);
    const unreadable = failed.some((e) => e.declaredId === null);
    const action: MissingBanner["action"] = declared
      ? { kind: "seePacks", fileName: declared.fileName }
      : unreadable
        ? { kind: "seePacks", fileName: null }
        : { kind: "add" };
    return { packId, trackerIds, action };
  });
}

/** Where a missing-pack banner's action goes, and what its button says. */
export function bannerLink(action: MissingBanner["action"]): { label: string; href: string } {
  return action.kind === "add"
    ? { label: "Add pack", href: "/packs?add=1" }
    : { label: "See Packs", href: "/packs" };
}
