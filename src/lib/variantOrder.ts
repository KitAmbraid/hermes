import type { TrackerView } from "./types";

/** The view with its variants (columns) rearranged to follow `variantIds`. */
export function withVariantOrder(view: TrackerView, variantIds: string[]): TrackerView {
  const rank = new Map(variantIds.map((id, i) => [id, i]));
  const byRank = (id: string) => rank.get(id) ?? Number.MAX_SAFE_INTEGER;
  return {
    ...view,
    variants: [...view.variants].sort((a, b) => byRank(a.id) - byRank(b.id)),
    stages: view.stages.map((stage) => ({
      ...stage,
      perVariant: [...stage.perVariant].sort((a, b) => byRank(a.variantId) - byRank(b.variantId)),
    })),
  };
}

/** `ids` with `id` moved to position `to`. */
export function moveTo(ids: string[], id: string, to: number): string[] {
  const rest = ids.filter((x) => x !== id);
  const at = Math.max(0, Math.min(to, rest.length));
  return [...rest.slice(0, at), id, ...rest.slice(at)];
}
