import { useEffect, useMemo, useRef, useState } from "react";
import { SettingsDialog } from "./components/SettingsDialog";
import { filterEntries } from "./lib/filter";
import type { ReaderAction } from "./lib/shortcuts";
import { resolveShortcut } from "./lib/shortcuts";
import type { Entry, ReaderBackend } from "./lib/models";
import { useReaderStore } from "./stores/reading";

function EntryList({
  entries,
  selectedId,
  onSelect,
}: {
  entries: Entry[];
  selectedId: number | null;
  onSelect: (id: number) => void;
}) {
  if (entries.length === 0) {
    return <p className="p-4 text-sm text-slate-500">没有匹配的文章</p>;
  }
  return (
    <ul aria-label="文章列表" className="divide-y divide-slate-200">
      {entries.map((entry) => (
        <li key={entry.id}>
          <button
            type="button"
            onClick={() => onSelect(entry.id)}
            className={`w-full px-4 py-3 text-left ${entry.id === selectedId ? "bg-slate-100" : "hover:bg-slate-50"}`}
          >
            <div className="flex items-start gap-2">
              <span
                aria-label={entry.status === "unread" ? "未读" : "已读"}
                className={`mt-1.5 h-2 w-2 shrink-0 rounded-full ${entry.status === "unread" ? "bg-blue-600" : "bg-transparent"}`}
              />
              <div className="min-w-0">
                <p className="truncate font-medium text-slate-900">{entry.title}</p>
                <p className="mt-1 truncate text-xs text-slate-500">
                  {entry.feedTitle} · {entry.readingTime} 分钟
                  {entry.starred ? " · ★" : ""}
                </p>
              </div>
            </div>
          </button>
        </li>
      ))}
    </ul>
  );
}

export default function App({ backend }: { backend?: ReaderBackend }) {
  const storeBackend = useReaderStore((state) => state.backend);
  const activeBackend = backend ?? storeBackend;
  const [settingsOpen, setSettingsOpen] = useState(false);
  const entries = useReaderStore((state) => state.entries);
  const filter = useReaderStore((state) => state.filter);
  const selectedId = useReaderStore((state) => state.selectedId);
  const loading = useReaderStore((state) => state.loading);
  const error = useReaderStore((state) => state.error);
  const syncStatus = useReaderStore((state) => state.syncStatus);
  const init = useReaderStore((state) => state.init);
  const setFilter = useReaderStore((state) => state.setFilter);
  const select = useReaderStore((state) => state.select);
  const selectNext = useReaderStore((state) => state.selectNext);
  const selectPrevious = useReaderStore((state) => state.selectPrevious);
  const setEntryStatus = useReaderStore((state) => state.setEntryStatus);
  const toggleStarred = useReaderStore((state) => state.toggleStarred);
  const refresh = useReaderStore((state) => state.refresh);
  const searchRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    void init(backend);
  }, [backend, init]);

  useEffect(() => {
    let cancelled = false;
    void activeBackend
      .getSettings()
      .then((settings) => {
        if (!cancelled && (!settings.baseUrl.trim() || !settings.apiKey.trim())) {
          setSettingsOpen(true);
        }
      })
      .catch(() => {
        if (!cancelled) setSettingsOpen(true);
      });
    return () => {
      cancelled = true;
    };
  }, [activeBackend]);

  const visible = useMemo(() => filterEntries(entries, filter), [entries, filter]);
  const selected = visible.find((entry) => entry.id === selectedId) ?? null;

  useEffect(() => {
    function runAction(action: ReaderAction | null) {
      if (!action) return;
      switch (action) {
        case "next":
          selectNext();
          break;
        case "previous":
          selectPrevious();
          break;
        case "toggle-read":
          if (selected) {
            void setEntryStatus([selected.id], selected.status === "read" ? "unread" : "read");
          }
          break;
        case "mark-unread":
          if (selected) void setEntryStatus([selected.id], "unread");
          break;
        case "toggle-starred":
          if (selected) void toggleStarred(selected.id);
          break;
        case "open":
        case "open-original":
          if (selected) select(selected.id);
          break;
        case "go-unread":
          setFilter({ view: "unread" });
          break;
        case "go-starred":
          setFilter({ view: "starred" });
          break;
        case "focus-search":
          searchRef.current?.focus();
          break;
        case "refresh":
          void refresh();
          break;
        case "show-help":
          break;
      }
    }

    let pendingG = false;
    function onKeyDown(event: KeyboardEvent) {
      const target = event.target as HTMLElement | null;
      if (target && ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName)) return;
      if (event.metaKey || event.ctrlKey || event.altKey) return;
      const result = resolveShortcut(event.key, pendingG);
      pendingG = result.pendingPrefix;
      if (result.action) {
        event.preventDefault();
        runAction(result.action);
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    selected,
    select,
    setEntryStatus,
    toggleStarred,
    setFilter,
    refresh,
    selectNext,
    selectPrevious,
  ]);

  return (
    <div className="flex h-screen flex-col bg-white text-slate-900">
      <header className="flex items-center gap-3 border-b border-slate-200 px-4 py-2">
        <h1 className="font-semibold">Miniflux Reader</h1>
        <input
          ref={searchRef}
          aria-label="搜索文章"
          placeholder="搜索（/）"
          value={filter.search}
          onChange={(event) => setFilter({ search: event.target.value })}
          className="w-64 rounded border border-slate-300 px-2 py-1 text-sm"
        />
        <span className="ml-auto text-xs text-slate-500" data-testid="sync-status">
          {syncStatus === "syncing" ? "同步中…" : syncStatus === "error" ? "同步失败" : "已同步"}
        </span>
        <button
          type="button"
          onClick={() => setSettingsOpen(true)}
          className="rounded border border-slate-300 px-2 py-1 text-sm hover:bg-slate-50"
        >
          设置
        </button>
        <button
          type="button"
          onClick={() => void refresh()}
          className="rounded border border-slate-300 px-2 py-1 text-sm hover:bg-slate-50"
        >
          刷新
        </button>
      </header>

      {error ? (
        <div role="alert" className="bg-red-50 px-4 py-2 text-sm text-red-700">
          {error}
        </div>
      ) : null}

      <div className="grid min-h-0 flex-1 grid-cols-[180px_360px_1fr]">
        <nav aria-label="视图" className="border-r border-slate-200 p-3 text-sm">
          {(
            [
              ["all", "全部"],
              ["unread", "未读"],
              ["starred", "收藏"],
            ] as const
          ).map(([view, label]) => (
            <button
              key={view}
              type="button"
              aria-pressed={filter.view === view}
              onClick={() => setFilter({ view })}
              className={`block w-full rounded px-2 py-1.5 text-left ${filter.view === view ? "bg-slate-100 font-medium" : "hover:bg-slate-50"}`}
            >
              {label}
            </button>
          ))}
        </nav>

        <section aria-label="文章" className="min-h-0 overflow-auto border-r border-slate-200">
          {loading ? (
            <p className="p-4 text-sm text-slate-500">加载中…</p>
          ) : (
            <EntryList entries={visible} selectedId={selectedId} onSelect={select} />
          )}
        </section>

        <article aria-label="阅读面板" className="min-h-0 overflow-auto p-6">
          {selected ? (
            <div>
              <div className="mb-4 flex items-center gap-2">
                <h2 className="text-xl font-semibold">{selected.title}</h2>
                {selected.starred ? <span aria-label="已收藏">★</span> : null}
              </div>
              <p className="mb-4 text-xs text-slate-500">
                {selected.feedTitle} · {selected.author ?? "未知作者"}
              </p>
              <div className="mb-4 flex gap-2">
                <button
                  type="button"
                  onClick={() =>
                    void setEntryStatus(
                      [selected.id],
                      selected.status === "read" ? "unread" : "read",
                    )
                  }
                  className="rounded border border-slate-300 px-2 py-1 text-sm"
                >
                  {selected.status === "read" ? "标为未读" : "标为已读"}
                </button>
                <button
                  type="button"
                  onClick={() => void toggleStarred(selected.id)}
                  className="rounded border border-slate-300 px-2 py-1 text-sm"
                >
                  {selected.starred ? "取消收藏" : "收藏"}
                </button>
              </div>
              <div
                className="prose max-w-none"
                // The real app sanitizes server HTML with DOMPurify before rendering.
                dangerouslySetInnerHTML={{ __html: selected.contentHtml }}
              />
            </div>
          ) : (
            <p className="text-sm text-slate-500">选择一篇文章开始阅读</p>
          )}
        </article>
      </div>

      <SettingsDialog
        open={settingsOpen}
        backend={activeBackend}
        onClose={() => setSettingsOpen(false)}
        onSaved={() => {
          setSettingsOpen(false);
          void init(backend);
        }}
      />
    </div>
  );
}
