import { fireEvent, render, screen, waitFor } from "@testing-library/react";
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

function makeBackend(overrides: Partial<ReaderBackend> = {}): ReaderBackend {
  return {
    listEntries: vi.fn(async () => entries),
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

  it("auto-opens settings when not configured and saves credentials", async () => {
    useReaderStore.setState({
      entries: [],
      filter: { view: "all", feedId: null, categoryId: null, search: "" },
      selectedId: null,
      loading: false,
      error: null,
      syncStatus: "idle",
    });
    const backend = makeBackend({
      getSettings: vi.fn(async () => ({ baseUrl: "", apiKey: "", allowInvalidCerts: false })),
      saveSettings: vi.fn(async (settings) => ({
        baseUrl: settings.baseUrl,
        username: "alice",
        version: "2.1.0",
      })),
    });
    render(<App backend={backend} />);

    expect(await screen.findByRole("dialog", { name: "Miniflux 设置" })).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Miniflux 服务器地址"), {
      target: { value: "https://reader.example.com" },
    });
    fireEvent.change(screen.getByLabelText("API Key"), {
      target: { value: "secret-key" },
    });
    fireEvent.click(screen.getByLabelText(/忽略 TLS 证书校验/));
    fireEvent.click(screen.getByRole("button", { name: "保存" }));

    await waitFor(() =>
      expect(backend.saveSettings).toHaveBeenCalledWith({
        baseUrl: "https://reader.example.com",
        apiKey: "secret-key",
        allowInvalidCerts: true,
      }),
    );
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: "Miniflux 设置" })).not.toBeInTheDocument(),
    );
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
