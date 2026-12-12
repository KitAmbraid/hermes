import * as api from "$lib/api";
import type { AddPreview, PackChange, Problem } from "./types";

export type FlowDialog =
  | { kind: "error"; fileName: string; problems: Problem[] }
  | { kind: "review"; preview: Extract<AddPreview, { status: "new" }> }
  | { kind: "update"; preview: Extract<AddPreview, { status: "update" }> }
  | { kind: "reload"; token: string; changes: PackChange[] };

type Source = { type: "add"; path: string } | { type: "reload" };

function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
}

function appliedNotice(changes: PackChange[]): string {
  if (changes.length === 0) return "Reloaded. Nothing changed.";
  const names = (cs: PackChange[]) => cs.map((c) => c.name).join(", ");
  const failed = changes.filter((c) => c.kind === "broken" || c.kind === "failed");
  const loaded = changes.filter((c) => !failed.includes(c));
  const parts = [];
  if (loaded.length > 0) parts.push(`${names(loaded)} changed.`);
  if (failed.length > 0) parts.push(`${names(failed)} couldn't load.`);
  return `Reloaded: ${parts.join(" ")}`;
}

export function createPackFlow(onChanged: () => void) {
  let dialog = $state<FlowDialog | null>(null);
  let notice = $state<string | null>(null);
  let staleNote = $state(false);
  let busy = $state(false);
  // What opened the current dialog, so a stale apply can run it again.
  let source: Source | null = null;

  async function run(src: Source, stale: boolean) {
    source = src;
    try {
      if (src.type === "add") {
        const preview = await api.previewAdd(src.path);
        if (preview.status === "inFolder") return run({ type: "reload" }, stale);
        staleNote = stale;
        if (preview.status === "invalid") {
          dialog = { kind: "error", fileName: preview.fileName, problems: preview.problems };
        } else if (preview.status === "new") {
          dialog = { kind: "review", preview };
        } else {
          dialog = { kind: "update", preview };
        }
        return;
      }
      const outcome = await api.reloadPacks();
      if (outcome.status === "applied") {
        staleNote = false;
        dialog = null;
        onChanged();
        notice = appliedNotice(outcome.changes);
      } else {
        staleNote = stale;
        dialog = { kind: "reload", token: outcome.token, changes: outcome.changes };
      }
    } catch (e) {
      dialog = null;
      notice = errorText(e);
    }
  }

  async function guarded(fn: () => Promise<void>) {
    if (busy) return;
    busy = true;
    try {
      await fn();
    } finally {
      busy = false;
    }
  }

  return {
    get dialog() {
      return dialog;
    },
    get notice() {
      return notice;
    },
    get staleNote() {
      return staleNote;
    },
    get busy() {
      return busy;
    },
    add(path: string) {
      return guarded(() => run({ type: "add", path }, false));
    },
    reload() {
      return guarded(() => run({ type: "reload" }, false));
    },
    confirm() {
      const current = dialog;
      if (!current || current.kind === "error") return Promise.resolve();
      return guarded(async () => {
        const token = current.kind === "reload" ? current.token : current.preview.token;
        try {
          await api.applyPending(token);
        } catch (e) {
          if (errorText(e) === "stale" && source) {
            await run(source, true);
          } else {
            dialog = null;
            staleNote = false;
            notice = errorText(e);
          }
          return;
        }
        dialog = null;
        staleNote = false;
        onChanged();
        notice =
          current.kind === "review"
            ? `Installed ${current.preview.pack.name}`
            : current.kind === "update"
              ? `Updated ${current.preview.incoming.name} to v${current.preview.incoming.version}`
              : "Reloaded.";
      });
    },
    async cancel() {
      dialog = null;
      staleNote = false;
      await api.cancelPending();
    },
    dismissNotice() {
      notice = null;
    },
  };
}
