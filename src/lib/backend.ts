import { invoke } from "@tauri-apps/api/core";
import type { ConnectionInfo, Entry, EntryQuery, ReaderBackend, ReaderSettings } from "./models";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

const DEMO_ENTRIES: Entry[] = [
  {
    id: 1,
    feedId: 10,
    feedTitle: "Rust Blog",
    categoryId: 1,
    categoryTitle: "Engineering",
    title: "Tauri 2 桌面应用基础",
    url: "https://example.org/tauri",
    contentHtml: "<p>Tauri 2 使用系统 WebView，包体小、内存占用低。</p>",
    author: "Example",
    publishedAt: "2026-12-01T08:00:00Z",
    changedAt: "2026-12-01T08:00:00Z",
    status: "unread",
    starred: false,
    readingTime: 3,
  },
  {
    id: 2,
    feedId: 11,
    feedTitle: "Miniflux News",
    categoryId: 2,
    categoryTitle: "News",
    title: "Miniflux v1 API 同步策略",
    url: "https://example.org/miniflux",
    contentHtml: "<p>使用 changed_at 增量同步，并通过 outbox 推送期望状态。</p>",
    author: "Example",
    publishedAt: "2026-12-02T09:30:00Z",
    changedAt: "2026-12-02T09:30:00Z",
    status: "unread",
    starred: true,
    readingTime: 5,
  },
];

const demoBackend: ReaderBackend = {
  async listEntries(query?: EntryQuery) {
    if (!query) return DEMO_ENTRIES;
    return DEMO_ENTRIES.filter((entry) => {
      if (query.status && entry.status !== query.status) return false;
      if (query.starred !== undefined && entry.starred !== query.starred) return false;
      if (query.feedId !== undefined && entry.feedId !== query.feedId) return false;
      if (query.categoryId !== undefined && entry.categoryId !== query.categoryId) return false;
      if (query.search) {
        const needle = query.search.toLowerCase();
        return (
          entry.title.toLowerCase().includes(needle) ||
          entry.contentHtml.toLowerCase().includes(needle)
        );
      }
      return true;
    });
  },
  async updateEntries() {
    // The browser demo keeps state in the Zustand store; no persistence.
  },
  async syncNow() {
    // No-op in browser demo.
  },
  async getSettings() {
    return { baseUrl: "https://demo.miniflux.app", apiKey: "demo", allowInvalidCerts: false };
  },
  async testConnection(settings: ReaderSettings): Promise<ConnectionInfo> {
    return { baseUrl: settings.baseUrl, username: "demo", version: "demo" };
  },
  async saveSettings(settings: ReaderSettings): Promise<ConnectionInfo> {
    return { baseUrl: settings.baseUrl, username: "demo", version: "demo" };
  },
};

const tauriBackend: ReaderBackend = {
  listEntries(query?: EntryQuery) {
    return invoke<Entry[]>("list_entries", { query });
  },
  updateEntries(entryIds, changes) {
    return invoke<void>("update_entries", { entryIds, changes });
  },
  syncNow() {
    return invoke<void>("sync_now");
  },
  getSettings() {
    return invoke<ReaderSettings>("get_settings");
  },
  testConnection(settings) {
    return invoke<ConnectionInfo>("test_connection", { settings });
  },
  saveSettings(settings) {
    return invoke<ConnectionInfo>("save_settings", { settings });
  },
};

export function createDefaultBackend(): ReaderBackend {
  return isTauriRuntime() ? tauriBackend : demoBackend;
}
