/** The name a new tracker is saved under: the trimmed name, or the pack's name when blank. */
export function resolveTrackerName(name: string, packName: string): string {
  return name.trim() || packName;
}
