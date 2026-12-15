import type { Entry, EntryFilter } from "./models";

export function filterEntries(entries: Entry[], filter: EntryFilter): Entry[] {
  const needle = filter.search.trim().toLowerCase();
  return entries
    .filter((entry) => {
      if (filter.view === "unread" && entry.status !== "unread") return false;
      if (filter.view === "starred" && !entry.starred) return false;
      if (filter.feedId !== null && entry.feedId !== filter.feedId) return false;
      if (filter.categoryId !== null && entry.categoryId !== filter.categoryId) return false;
      if (needle) {
        const haystack = `${entry.title}\n${entry.contentHtml}`.toLowerCase();
        if (!haystack.includes(needle)) return false;
      }
      return true;
    })
    .sort((a, b) => {
      const aTime = a.publishedAt ?? "";
      const bTime = b.publishedAt ?? "";
      return bTime.localeCompare(aTime);
    });
}
