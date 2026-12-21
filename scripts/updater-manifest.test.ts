import { describe, expect, it } from "vitest";
import { buildManifest } from "./updater-manifest";

const files = [
  "dist/appimage/hermes_0.4.0_amd64.AppImage",
  "dist/appimage/hermes_0.4.0_amd64.AppImage.sig",
  "dist/deb/hermes_0.4.0_amd64.deb",
  "dist/rpm/hermes-0.4.0-1.x86_64.rpm",
  "dist/nsis/hermes_0.4.0_x64-setup.exe",
  "dist/nsis/hermes_0.4.0_x64-setup.exe.sig",
  "dist/msi/hermes_0.4.0_x64_en-US.msi",
  "dist/msi/hermes_0.4.0_x64_en-US.msi.sig",
];
const sigs: Record<string, string> = {
  "dist/appimage/hermes_0.4.0_amd64.AppImage.sig": "SIG-APPIMAGE",
  "dist/nsis/hermes_0.4.0_x64-setup.exe.sig": "SIG-NSIS",
  "dist/msi/hermes_0.4.0_x64_en-US.msi.sig": "SIG-MSI",
};
const base = "https://github.com/KitAmbraid/hermes/releases/download/v0.4.0";

function build(list = files) {
  return buildManifest({
    version: "0.4.0",
    notes: "### Added\n\n- Updates",
    pubDate: "2026-12-22T10:00:00Z",
    downloadBase: base,
    files: list,
    readSig: (p) => sigs[p],
  });
}

describe("buildManifest", () => {
  it("carries version, notes and date", () => {
    const m = build();
    expect(m.version).toBe("0.4.0");
    expect(m.notes).toBe("### Added\n\n- Updates");
    expect(m.pub_date).toBe("2026-12-22T10:00:00Z");
  });

  it("points Linux at the AppImage", () => {
    const entry = { url: `${base}/hermes_0.4.0_amd64.AppImage`, signature: "SIG-APPIMAGE" };
    expect(build().platforms["linux-x86_64"]).toEqual(entry);
    expect(build().platforms["linux-x86_64-appimage"]).toEqual(entry);
  });

  it("points each Windows installer at itself, NSIS by default", () => {
    const p = build().platforms;
    const nsis = { url: `${base}/hermes_0.4.0_x64-setup.exe`, signature: "SIG-NSIS" };
    expect(p["windows-x86_64"]).toEqual(nsis);
    expect(p["windows-x86_64-nsis"]).toEqual(nsis);
    expect(p["windows-x86_64-msi"]).toEqual({ url: `${base}/hermes_0.4.0_x64_en-US.msi`, signature: "SIG-MSI" });
  });

  it("never lists deb or rpm", () => {
    const keys = Object.keys(build().platforms);
    expect(keys.some((k) => k.includes("deb") || k.includes("rpm"))).toBe(false);
  });

  it("fails when an updatable package has no signature", () => {
    const unsigned = files.filter((f) => !f.endsWith(".msi.sig"));
    expect(() => build(unsigned)).toThrow("hermes_0.4.0_x64_en-US.msi");
  });

  it("fails when a platform's package is missing", () => {
    const noLinux = files.filter((f) => !f.includes("AppImage"));
    expect(() => build(noLinux)).toThrow("AppImage");
  });
});
