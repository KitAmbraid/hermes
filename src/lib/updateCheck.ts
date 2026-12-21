import { invoke } from "@tauri-apps/api/core";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { Marked } from "marked";

/** How this copy was installed, from the `install_kind` command. */
export type InstallKind = "deb" | "rpm" | "appimage" | "nsis" | "msi" | "unknown";

export type FoundUpdate = { update: Update; kind: InstallKind };

/** Installs that update in place; everything else is sent to the release page. */
export const SELF_UPDATING: readonly string[] = ["appimage", "nsis", "msi"];

export function releaseUrl(version: string): string {
  return `https://github.com/KitAmbraid/hermes/releases/tag/v${version}`;
}

/**
 * Asks the update server whether a newer version exists. Never throws:
 * any failure (offline, no manifest yet) is logged and treated as "no update".
 */
export async function checkForUpdate(enabled = import.meta.env.PROD): Promise<FoundUpdate | null> {
  if (!enabled) return null;
  try {
    const update = await check();
    if (!update) return null;
    const kind = await invoke<InstallKind>("install_kind");
    return { update, kind };
  } catch (e) {
    console.error("update check failed:", e);
    return null;
  }
}

function escapeHtml(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

const notesMarked = new Marked({
  async: false,
  renderer: {
    html: ({ text }) => escapeHtml(text),
  },
  walkTokens(token) {
    if ((token.type === "link" || token.type === "image") && !/^https?:\/\//i.test(token.href)) {
      token.href = "#";
    }
  },
});

/** Release notes Markdown as HTML. Raw HTML is shown as text, never run. */
export function renderNotes(markdown: string): string {
  return notesMarked.parse(markdown) as string;
}
