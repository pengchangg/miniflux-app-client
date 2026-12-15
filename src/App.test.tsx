import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import App from "./App";
import type { Entry, ReaderBackend } from "./lib/models";
import { useReaderStore } from "./stores/reading";

const entries: Entry[] = [
  {
    id: 1,
    feedId: 10,
    feedTitle: "Rust Blog",
    categoryId: 1,
    categoryTitle: "Engineering",
    title: "First entry",
    url: "https://example.org/1",
    contentHtml: "<p>First body</p>",
    status: "unread",
    starred: false,
    readingTime: 3,
    publishedAt: "2026-12-01T00:00:00Z",
  },
  {
    id: 2,
    feedId: 10,
    feedTitle: "Rust Blog",
    categoryId: 1,
    categoryTitle: "Engineering",
    title: "Second entry",
    url: "https://example.org/2",
    contentHtml: "<p>Second body</p>",
    status: "unread",
    starred: true,
    readingTime: 4,
    publishedAt: "2026-12-02T00:00:00Z",
  },
];

function makeBackend(): ReaderBackend {
  return {
    listEntries: vi.fn(async () => entries),
    updateEntries: vi.fn(async () => undefined),
    syncNow: vi.fn(async () => undefined),
  };
}

describe("App", () => {
  it("renders fetched entries and toggles read status", async () => {
    useReaderStore.setState({
      entries: [],
      filter: { view: "all", feedId: null, categoryId: null, search: "" },
      selectedId: null,
      loading: false,
      error: null,
      syncStatus: "idle",
    });
    const backend = makeBackend();
    render(<App backend={backend} />);

    expect(await screen.findByRole("heading", { name: "Second entry" })).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: /Second entry/ })).toHaveLength(1);

    fireEvent.click(screen.getByRole("button", { name: "标为已读" }));
    expect(await screen.findByRole("button", { name: "标为未读" })).toBeInTheDocument();
    expect(backend.updateEntries).toHaveBeenCalledWith([2], { status: "read" });
  });

  it("filters to starred entries from the sidebar", async () => {
    useReaderStore.setState({
      entries: [],
      filter: { view: "all", feedId: null, categoryId: null, search: "" },
      selectedId: null,
      loading: false,
      error: null,
      syncStatus: "idle",
    });
    render(<App backend={makeBackend()} />);
    await screen.findByRole("heading", { name: "Second entry" });
    fireEvent.click(screen.getByRole("button", { name: "收藏" }));
    expect(await screen.findByRole("heading", { name: "Second entry" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "First entry" })).not.toBeInTheDocument();
  });
});
