import { beforeEach, describe, expect, test, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/svelte";
import { relaunch } from "@tauri-apps/plugin-process";
import { openUrl } from "@tauri-apps/plugin-opener";
import UpdateDialog from "./UpdateDialog.svelte";

vi.mock("@tauri-apps/plugin-process");
vi.mock("@tauri-apps/plugin-opener");

type Ev = { event: string; data?: Record<string, number> };

function fakeUpdate(body: string | undefined, install?: (cb: (e: Ev) => void) => Promise<void>) {
  return {
    version: "0.4.0",
    currentVersion: "0.3.0",
    body,
    downloadAndInstall: vi.fn(install ?? (async () => {})),
  };
}

function setup(update = fakeUpdate("### Added\n\n- Collapsible groups"), kind = "appimage") {
  const onClose = vi.fn();
  render(UpdateDialog, { props: { update: update as never, kind, onClose } });
  return { onClose, update };
}

beforeEach(() => vi.resetAllMocks());

describe("UpdateDialog", () => {
  test("says which version is out and which one you have", () => {
    setup();
    expect(screen.getByText("Hermes 0.4.0 is out (you have 0.3.0).")).toBeInTheDocument();
  });

  test("renders the notes as markdown", () => {
    setup();
    expect(screen.getByRole("heading", { name: "Added" })).toBeInTheDocument();
    expect(screen.getByText("Collapsible groups")).toBeInTheDocument();
  });

  test("shows a script tag in the notes as text", () => {
    setup(fakeUpdate("<script>alert(1)</script>"));
    expect(document.querySelector(".notes script")).toBeNull();
    expect(screen.getByText("<script>alert(1)</script>")).toBeInTheDocument();
  });

  test("with empty notes only the release link shows", () => {
    setup(fakeUpdate(""));
    expect(document.querySelector(".notes")).toBeNull();
    expect(screen.getByRole("button", { name: /Full release notes/ })).toBeInTheDocument();
  });

  test("the release link opens the release page in the browser", async () => {
    setup();
    await fireEvent.click(screen.getByRole("button", { name: /Full release notes/ }));
    expect(openUrl).toHaveBeenCalledWith("https://github.com/KitAmbraid/hermes/releases/tag/v0.4.0");
  });

  test("links inside the notes open in the browser, not in the app", async () => {
    setup(fakeUpdate("See [docs](https://example.com/docs)"));
    const link = screen.getByRole("link", { name: "docs" });
    const event = new MouseEvent("click", { bubbles: true, cancelable: true });
    link.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(true);
    expect(openUrl).toHaveBeenCalledWith("https://example.com/docs");
  });

  test("Later closes", async () => {
    const { onClose } = setup();
    await fireEvent.click(screen.getByRole("button", { name: "Later" }));
    expect(onClose).toHaveBeenCalled();
  });

  test("Escape closes", async () => {
    const { onClose } = setup();
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(onClose).toHaveBeenCalled();
  });

  test("Update & restart installs then relaunches", async () => {
    const { update } = setup();
    await fireEvent.click(screen.getByRole("button", { name: "Update & restart" }));
    await vi.waitFor(() => expect(relaunch).toHaveBeenCalled());
    expect(update.downloadAndInstall).toHaveBeenCalled();
  });

  test("shows download progress", async () => {
    let release!: () => void;
    const update = fakeUpdate("x", (cb) => {
      cb({ event: "Started", data: { contentLength: 200 } });
      cb({ event: "Progress", data: { chunkLength: 50 } });
      return new Promise<void>((r) => (release = r));
    });
    setup(update);
    await fireEvent.click(screen.getByRole("button", { name: "Update & restart" }));
    const bar = await screen.findByRole("progressbar");
    expect(bar).toHaveAttribute("aria-valuenow", "25");
    expect(screen.getByRole("button", { name: "Later" })).toBeDisabled();
    release();
  });

  test("a failed download shows the error and re-enables the buttons", async () => {
    setup(fakeUpdate("x", async () => Promise.reject("signature mismatch")));
    await fireEvent.click(screen.getByRole("button", { name: "Update & restart" }));
    expect(await screen.findByText(/signature mismatch/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Update & restart" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Later" })).toBeEnabled();
    expect(relaunch).not.toHaveBeenCalled();
  });

  test.each(["deb", "rpm", "unknown"])("a %s install gets Download, which opens the release page", async (kind) => {
    const { update } = setup(undefined, kind);
    expect(screen.queryByRole("button", { name: "Update & restart" })).toBeNull();
    await fireEvent.click(screen.getByRole("button", { name: "Download" }));
    expect(openUrl).toHaveBeenCalledWith("https://github.com/KitAmbraid/hermes/releases/tag/v0.4.0");
    expect(update.downloadAndInstall).not.toHaveBeenCalled();
  });
});
