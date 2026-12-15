import { beforeEach, describe, expect, it, vi } from "vitest";
import { useReaderStore } from "./reading";
import type { Entry, ReaderBackend } from "../lib/models";

const entry: Entry = {
  id: 7,
  feedId: 1,
  feedTitle: "Feed",
  categoryId: 2,
  categoryTitle: "Category",
  title: "Test entry",
  url: "https://example.org/7",
  contentHtml: "<p>Hello</p>",
  status: "unread",
  starred: false,
  readingTime: 2,
  publishedAt: "2026-12-01T00:00:00Z",
};

function makeBackend(overrides: Partial<ReaderBackend> = {}): ReaderBackend {
  return {
    listEntries: vi.fn(async () => [entry]),
    updateEntries: vi.fn(async () => undefined),
    syncNow: vi.fn(async () => undefined),
    getSettings: vi.fn(async () => ({
      baseUrl: "https://example.com",
      apiKey: "token",
      allowInvalidCerts: false,
    })),
    testConnection: vi.fn(async (settings) => ({
      baseUrl: settings.baseUrl,
      username: "tester",
      version: "2.0.0",
    })),
    saveSettings: vi.fn(async (settings) => ({
      baseUrl: settings.baseUrl,
      username: "tester",
      version: "2.0.0",
    })),
    ...overrides,
  };
}

describe("reader store", () => {
  beforeEach(() => {
    useReaderStore.setState({
      entries: [],
      filter: { view: "all", feedId: null, categoryId: null, search: "" },
      selectedId: null,
      loading: false,
      error: null,
      syncStatus: "idle",
    });
  });

  it("loads entries and selects the first visible entry", async () => {
    const backend = makeBackend();
    await useReaderStore.getState().init(backend);
    const state = useReaderStore.getState();
    expect(state.entries).toHaveLength(1);
    expect(state.selectedId).toBe(7);
    expect(backend.listEntries).toHaveBeenCalledOnce();
  });

  it("optimistically updates read status and rolls back on failure", async () => {
    const backend = makeBackend({
      updateEntries: vi.fn(async () => {
        throw new Error("network down");
      }),
    });
    await useReaderStore.getState().init(backend);
    await useReaderStore.getState().setEntryStatus([7], "read");
    expect(useReaderStore.getState().entries[0].status).toBe("unread");
    expect(useReaderStore.getState().error).toBe("network down");
  });

  it("toggles starred state optimistically", async () => {
    const backend = makeBackend();
    await useReaderStore.getState().init(backend);
    await useReaderStore.getState().toggleStarred(7);
    expect(useReaderStore.getState().entries[0].starred).toBe(true);
    expect(backend.updateEntries).toHaveBeenCalledWith([7], { starred: true });
  });

  it("switches view and selects a visible entry", async () => {
    await useReaderStore.getState().init(makeBackend());
    useReaderStore.getState().setFilter({ view: "starred" });
    expect(useReaderStore.getState().selectedId).toBeNull();
  });
});
