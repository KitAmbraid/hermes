import { expect, test } from "vitest";
import { bannerLink, missingPackBanners } from "./missingPacks";
import type { PackEntry, TrackerSummary } from "./types";

function tracker(id: string, packId: string, packMissing: boolean): TrackerSummary {
  return { id, packId, name: id, createdAt: "2026-01-01", variantCount: 1, percentDone: 0, packMissing, packType: "variants" };
}
function failed(fileName: string, declaredId: string | null): PackEntry {
  return { status: "failed", fileName, problems: [], declaredId };
}

test("no banners when nothing is missing", () => {
  expect(missingPackBanners([tracker("t1", "a", false)], [])).toEqual([]);
});

test("groups missing trackers by pack id", () => {
  const banners = missingPackBanners(
    [tracker("t1", "a", true), tracker("t2", "b", true), tracker("t3", "a", true), tracker("t4", "c", false)],
    [],
  );
  expect(banners).toEqual([
    { packId: "a", trackerIds: ["t1", "t3"], action: { kind: "add" } },
    { packId: "b", trackerIds: ["t2"], action: { kind: "add" } },
  ]);
});

test("seePacks with the file name when a failed file declares the id", () => {
  const banners = missingPackBanners([tracker("t1", "a", true)], [failed("other.yaml", null), failed("a.yaml", "a")]);
  expect(banners[0].action).toEqual({ kind: "seePacks", fileName: "a.yaml" });
});

test("seePacks with null when an unreadable failed file exists", () => {
  const banners = missingPackBanners([tracker("t1", "a", true)], [failed("bad.yaml", null), failed("z.yaml", "z")]);
  expect(banners[0].action).toEqual({ kind: "seePacks", fileName: null });
});

test("add when failed files declare other ids only", () => {
  const banners = missingPackBanners([tracker("t1", "a", true)], [failed("z.yaml", "z")]);
  expect(banners[0].action).toEqual({ kind: "add" });
});

test("bannerLink: Add pack opens the add flow, See Packs opens the page", () => {
  expect(bannerLink({ kind: "add" })).toEqual({ label: "Add pack", href: "/packs?add=1" });
  expect(bannerLink({ kind: "seePacks", fileName: null })).toEqual({ label: "See Packs", href: "/packs" });
});
