// Release preflight: checks a tag against the app's version files and prints
// that version's CHANGELOG.md section, which CI uses as the release notes.
//
//   bun scripts/release-notes.ts v0.4.0

function escapeRegExp(s: string): string {
  return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/** The body of `## [version]` in a Keep a Changelog file, heading excluded. */
export function extractNotes(changelog: string, version: string): string {
  if (version === "Unreleased") throw new Error("Unreleased is not a version");
  const heading = new RegExp(`^## \\[${escapeRegExp(version)}\\].*$`, "m");
  const match = heading.exec(changelog);
  if (!match) throw new Error(`No ## [${version}] section in CHANGELOG.md`);
  const rest = changelog.slice(match.index + match[0].length);
  const next = rest.search(/^## /m);
  const body = (next === -1 ? rest : rest.slice(0, next)).trim();
  if (!body) throw new Error(`The ## [${version}] section in CHANGELOG.md is empty`);
  return body;
}

export type Versions = { tauri: string; cargo: string; pkg: string };

/** Throws unless `tag` is `v` + the version in all three files. */
export function checkVersions(tag: string, versions: Versions): void {
  if (!tag.startsWith("v")) throw new Error(`Tag ${tag} must look like v1.2.3`);
  const version = tag.slice(1);
  const files: [string, string][] = [
    ["src-tauri/tauri.conf.json", versions.tauri],
    ["src-tauri/Cargo.toml", versions.cargo],
    ["package.json", versions.pkg],
  ];
  const wrong = files.filter(([, v]) => v !== version);
  if (wrong.length) {
    const list = wrong.map(([file, v]) => `${file} has ${v}`).join(", ");
    throw new Error(`Tag ${tag} doesn't match: ${list}`);
  }
}

async function main(tag: string | undefined): Promise<void> {
  if (!tag) throw new Error("usage: bun scripts/release-notes.ts vX.Y.Z");
  const { readFileSync } = await import("node:fs");
  const read = (path: string) => readFileSync(path, "utf8");
  const cargo = /^\[package\][^[]*?^version\s*=\s*"([^"]+)"/m.exec(read("src-tauri/Cargo.toml"));
  checkVersions(tag, {
    tauri: JSON.parse(read("src-tauri/tauri.conf.json")).version,
    cargo: cargo?.[1] ?? "(none)",
    pkg: JSON.parse(read("package.json")).version,
  });
  process.stdout.write(extractNotes(read("CHANGELOG.md"), tag.slice(1)) + "\n");
}

if (import.meta.main) {
  main(process.argv[2]).catch((e: Error) => {
    console.error(e.message);
    process.exit(1);
  });
}
