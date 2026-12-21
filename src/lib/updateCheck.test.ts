import { beforeEach, describe, expect, test, vi } from "vitest";
import { check } from "@tauri-apps/plugin-updater";
import { invoke } from "@tauri-apps/api/core";
import { checkForUpdate, releaseUrl, renderNotes } from "./updateCheck";

vi.mock("@tauri-apps/plugin-updater");
vi.mock("@tauri-apps/api/core");

beforeEach(() => {
  vi.resetAllMocks();
  vi.spyOn(console, "error").mockImplementation(() => {});
});

describe("releaseUrl", () => {
  test("points at the tagged release", () => {
    expect(releaseUrl("0.4.0")).toBe("https://github.com/KitAmbraid/hermes/releases/tag/v0.4.0");
  });
});

describe("checkForUpdate", () => {
  test("returns the update and install kind", async () => {
    const update = { version: "0.4.0" };
    vi.mocked(check).mockResolvedValue(update as never);
    vi.mocked(invoke).mockResolvedValue("deb");
    expect(await checkForUpdate(true)).toEqual({ update, kind: "deb" });
  });

  test("returns null when there is no update", async () => {
    vi.mocked(check).mockResolvedValue(null);
    expect(await checkForUpdate(true)).toBeNull();
  });

  test("returns null and logs when the check fails", async () => {
    vi.mocked(check).mockRejectedValue("network down");
    expect(await checkForUpdate(true)).toBeNull();
    expect(console.error).toHaveBeenCalled();
  });

  test("never checks outside production builds", async () => {
    expect(await checkForUpdate(false)).toBeNull();
    expect(check).not.toHaveBeenCalled();
  });
});

describe("renderNotes", () => {
  test("renders markdown headings and lists", () => {
    const html = renderNotes("### Added\n\n- Updates");
    expect(html).toContain("<h3");
    expect(html).toContain("<li>Updates</li>");
  });

  test("escapes raw HTML instead of passing it through", () => {
    const html = renderNotes('<script>alert(1)</script>\n\n<img src=x onerror="alert(2)">');
    expect(html).not.toContain("<script");
    expect(html).not.toContain("<img");
    expect(html).toContain("&lt;script&gt;");
  });

  test("escapes inline HTML inside a paragraph", () => {
    expect(renderNotes("hi <b onclick=x>there</b>")).not.toContain("<b ");
  });

  test("drops javascript: links", () => {
    expect(renderNotes("[x](javascript:alert(1))")).not.toContain("javascript:");
  });
});
