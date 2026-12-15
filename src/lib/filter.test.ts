import { describe, expect, it } from "vitest";
import { filterEntries } from "./filter";
import type { Entry, EntryFilter } from "./models";

const makeEntry = (overrides: Partial<Entry>): Entry => ({
  id: 1,
  feedId: 1,
  feedTitle: "Feed",
  categoryId: 1,
  categoryTitle: "Category",
  title: "Title",
  url: "https://example.org",
  contentHtml: "<p>Content</p>",
  status: "unread",
  starred: false,
  readingTime: 1,
  publishedAt: "2026-12-01T00:00:00Z",
  ...overrides,
});

const baseFilter: EntryFilter = {
  view: "all",
  feedId: null,
  categoryId: null,
  search: "",
};

describe("filterEntries", () => {
  const entries = [
    makeEntry({ id: 1, title: "Rust async", publishedAt: "2026-12-01T00:00:00Z" }),
    makeEntry({
      id: 2,
      title: "Miniflux sync",
      status: "read",
      starred: true,
      publishedAt: "2026-12-03T00:00:00Z",
    }),
    makeEntry({ id: 3, title: "Cooking", feedId: 2, contentHtml: "pasta" }),
  ];

  it("sorts newest first by default", () => {
    expect(filterEntries(entries, baseFilter).map((entry) => entry.id)).toEqual([2, 1, 3]);
  });

  it("filters unread and starred views", () => {
    expect(filterEntries(entries, { ...baseFilter, view: "unread" }).map((e) => e.id)).toEqual([
      1, 3,
    ]);
    expect(filterEntries(entries, { ...baseFilter, view: "starred" }).map((e) => e.id)).toEqual([
      2,
    ]);
  });

  it("filters by feed, category and case-insensitive search", () => {
    expect(filterEntries(entries, { ...baseFilter, feedId: 2 }).map((e) => e.id)).toEqual([3]);
    expect(filterEntries(entries, { ...baseFilter, categoryId: 99 })).toEqual([]);
    expect(filterEntries(entries, { ...baseFilter, search: "PASTA" }).map((e) => e.id)).toEqual([
      3,
    ]);
  });
});
