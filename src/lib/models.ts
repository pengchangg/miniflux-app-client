export type EntryStatus = "read" | "unread";

export interface Entry {
  id: number;
  feedId: number;
  feedTitle: string;
  categoryId: number;
  categoryTitle: string;
  title: string;
  url: string;
  contentHtml: string;
  author?: string;
  publishedAt?: string;
  changedAt?: string;
  status: EntryStatus;
  starred: boolean;
  readingTime: number;
}

export type ReaderView = "all" | "unread" | "starred";

export interface EntryFilter {
  view: ReaderView;
  feedId: number | null;
  categoryId: number | null;
  search: string;
}

export interface EntryQuery {
  status?: EntryStatus;
  starred?: boolean;
  feedId?: number;
  categoryId?: number;
  search?: string;
  limit?: number;
  offset?: number;
}

export interface EntryChanges {
  status?: EntryStatus;
  starred?: boolean;
}

export interface ReaderSettings {
  baseUrl: string;
  apiKey: string;
  allowInvalidCerts: boolean;
}

export interface ConnectionInfo {
  baseUrl: string;
  username: string;
  version: string;
}

export interface ReaderBackend {
  listEntries(query?: EntryQuery): Promise<Entry[]>;
  updateEntries(entryIds: number[], changes: EntryChanges): Promise<void>;
  syncNow(): Promise<void>;
  getSettings(): Promise<ReaderSettings>;
  testConnection(settings: ReaderSettings): Promise<ConnectionInfo>;
  saveSettings(settings: ReaderSettings): Promise<ConnectionInfo>;
}
