import { describe, expect, it } from "vitest";
import { checkPubkey, checkVersions, extractNotes } from "./release-notes";

const changelog = `# Changelog

Intro text.

## [Unreleased]

- Not released yet.

## [0.4.0] - 2026-12-22

### Added

- Automatic updates.

## [0.3.0] - 2026-12-14

### Fixed

- Old fix.
`;

describe("extractNotes", () => {
  it("returns the version's section without its heading", () => {
    expect(extractNotes(changelog, "0.4.0")).toBe("### Added\n\n- Automatic updates.");
  });

  it("extracts the last section, which has no following heading", () => {
    expect(extractNotes(changelog, "0.3.0")).toBe("### Fixed\n\n- Old fix.");
  });

  it("throws when the section is missing", () => {
    expect(() => extractNotes(changelog, "0.9.9")).toThrow("No ## [0.9.9] section");
  });

  it("throws when the section is empty", () => {
    const empty = "## [1.0.0] - 2026-12-30\n\n## [0.4.0]\n\n- x\n";
    expect(() => extractNotes(empty, "1.0.0")).toThrow("is empty");
  });

  it("never matches Unreleased", () => {
    expect(() => extractNotes(changelog, "Unreleased")).toThrow();
  });

  it("does not treat dots in the version as wildcards", () => {
    expect(() => extractNotes("## [0x4y0]\n\n- x\n", "0.4.0")).toThrow("No ## [0.4.0] section");
  });
});

describe("checkVersions", () => {
  const ok = { tauri: "0.4.0", cargo: "0.4.0", pkg: "0.4.0" };

  it("accepts a tag matching all three files", () => {
    expect(() => checkVersions("v0.4.0", ok)).not.toThrow();
  });

  it("names Cargo.toml when it lags", () => {
    expect(() => checkVersions("v0.4.0", { ...ok, cargo: "0.3.0" })).toThrow("Cargo.toml");
  });

  it("rejects a prerelease suffix that differs from the tag", () => {
    expect(() => checkVersions("v0.4.0", { ...ok, tauri: "0.4.0-rc" })).toThrow("tauri.conf.json");
  });

  it("rejects a tag without the v prefix", () => {
    expect(() => checkVersions("0.4.0", ok)).toThrow("must look like v");
  });
});

describe("checkPubkey", () => {
  it("rejects the placeholder", () => {
    expect(() => checkPubkey("REPLACE_WITH_PUBKEY")).toThrow("updater public key");
  });

  it("rejects a missing key", () => {
    expect(() => checkPubkey(undefined)).toThrow("updater public key");
  });

  it("accepts a real-looking key", () => {
    expect(() => checkPubkey("dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk=")).not.toThrow();
  });
});
