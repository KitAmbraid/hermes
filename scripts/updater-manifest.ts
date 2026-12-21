// Builds the updater manifest (latest.json) from the built packages and
// their .sig files. Only self-updating packages are listed: the AppImage and
// the two Windows installers. .deb/.rpm are left out so those installs never
// update in place.
//
//   bun scripts/updater-manifest.ts <version> <notes file> <download base url> <dist dir>
//
// Prints the manifest to stdout.

export type PlatformEntry = { url: string; signature: string };
export type Manifest = {
  version: string;
  notes: string;
  pub_date: string;
  platforms: Record<string, PlatformEntry>;
};

export type ManifestInput = {
  version: string;
  notes: string;
  pubDate: string;
  /** e.g. https://github.com/OWNER/REPO/releases/download/vX.Y.Z */
  downloadBase: string;
  /** Every file path in the dist folder. */
  files: string[];
  /** Contents of a .sig file, or undefined if it can't be read. */
  readSig: (path: string) => string | undefined;
};

const PACKAGES: { label: string; match: (f: string) => boolean; keys: string[] }[] = [
  { label: "AppImage", match: (f) => f.endsWith(".AppImage"), keys: ["linux-x86_64", "linux-x86_64-appimage"] },
  { label: "NSIS installer", match: (f) => f.endsWith("-setup.exe"), keys: ["windows-x86_64", "windows-x86_64-nsis"] },
  { label: "MSI", match: (f) => f.endsWith(".msi"), keys: ["windows-x86_64-msi"] },
];

function baseName(path: string): string {
  return path.split(/[\\/]/).pop()!;
}

export function buildManifest(input: ManifestInput): Manifest {
  const platforms: Record<string, PlatformEntry> = {};
  for (const pkg of PACKAGES) {
    const file = input.files.find(pkg.match);
    if (!file) throw new Error(`No ${pkg.label} among the built packages`);
    const sigPath = `${file}.sig`;
    const signature = input.files.includes(sigPath) ? input.readSig(sigPath)?.trim() : undefined;
    if (!signature) throw new Error(`${baseName(file)} has no signature (${baseName(sigPath)})`);
    const entry = { url: `${input.downloadBase}/${baseName(file)}`, signature };
    for (const key of pkg.keys) platforms[key] = entry;
  }
  return { version: input.version, notes: input.notes, pub_date: input.pubDate, platforms };
}

async function main(args: string[]): Promise<void> {
  const [version, notesFile, downloadBase, distDir] = args;
  if (!distDir) {
    throw new Error("usage: bun scripts/updater-manifest.ts <version> <notes file> <download base> <dist dir>");
  }
  const { readFileSync, readdirSync } = await import("node:fs");
  const { join } = await import("node:path");
  const files = (readdirSync(distDir, { recursive: true }) as string[]).map((f) => join(distDir, f));
  const manifest = buildManifest({
    version,
    notes: readFileSync(notesFile, "utf8").trim(),
    pubDate: new Date().toISOString(),
    downloadBase,
    files,
    readSig: (p) => readFileSync(p, "utf8"),
  });
  process.stdout.write(JSON.stringify(manifest, null, 2) + "\n");
}

if (import.meta.main) {
  main(process.argv.slice(2)).catch((e: Error) => {
    console.error(e.message);
    process.exit(1);
  });
}
