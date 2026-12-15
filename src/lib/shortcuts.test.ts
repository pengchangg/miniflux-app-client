import { describe, expect, it } from "vitest";
import { resolveShortcut } from "./shortcuts";

describe("resolveShortcut", () => {
  it("maps single-key reader shortcuts", () => {
    expect(resolveShortcut("j")).toEqual({ action: "next", pendingPrefix: false });
    expect(resolveShortcut("K")).toEqual({ action: "previous", pendingPrefix: false });
    expect(resolveShortcut("m")).toEqual({ action: "toggle-read", pendingPrefix: false });
    expect(resolveShortcut("s")).toEqual({ action: "toggle-starred", pendingPrefix: false });
    expect(resolveShortcut("Enter")).toEqual({ action: "open", pendingPrefix: false });
    expect(resolveShortcut("?")).toEqual({ action: "show-help", pendingPrefix: false });
  });

  it("handles g-prefixed navigation", () => {
    expect(resolveShortcut("g")).toEqual({ action: null, pendingPrefix: true });
    expect(resolveShortcut("u", true)).toEqual({ action: "go-unread", pendingPrefix: false });
    expect(resolveShortcut("s", true)).toEqual({ action: "go-starred", pendingPrefix: false });
    expect(resolveShortcut("x", true)).toEqual({ action: null, pendingPrefix: false });
  });

  it("ignores unknown keys", () => {
    expect(resolveShortcut("z")).toEqual({ action: null, pendingPrefix: false });
  });
});
