import type { PackSummary, TrackerSummary } from "./types";

export interface GameGroup {
  game: string;
  trackers: TrackerSummary[];
}

export interface TrackerGroups {
  missing: TrackerSummary[];
  games: GameGroup[];
}

/** Game used for a tracker whose pack is installed but not (yet) in the pack list. */
export const OTHER_GAME = "Other";

/**
 * Splits trackers into a "pack missing" list and one group per game. Games
 * are sorted alphabetically with "Other" last; trackers keep their order.
 */
export function groupTrackers(trackers: TrackerSummary[], packs: PackSummary[]): TrackerGroups {
  const gameByPack = new Map(packs.map((p) => [p.id, p.game]));
  const missing: TrackerSummary[] = [];
  const byGame = new Map<string, TrackerSummary[]>();
  for (const t of trackers) {
    if (t.packMissing) {
      missing.push(t);
      continue;
    }
    const game = gameByPack.get(t.packId) ?? OTHER_GAME;
    const list = byGame.get(game);
    if (list) list.push(t);
    else byGame.set(game, [t]);
  }
  const games = [...byGame.entries()]
    .map(([game, list]) => ({ game, trackers: list }))
    .sort((a, b) => {
      if (a.game === OTHER_GAME) return 1;
      if (b.game === OTHER_GAME) return -1;
      return a.game.localeCompare(b.game);
    });
  return { missing, games };
}
