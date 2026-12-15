import { create } from "zustand";
import { createDefaultBackend } from "../lib/backend";
import { filterEntries } from "../lib/filter";
import type { Entry, EntryFilter, EntryStatus, ReaderBackend } from "../lib/models";

export interface LoadingState {
  entries: Entry[];
  filter: EntryFilter;
  selectedId: number | null;
  loading: boolean;
  error: string | null;
  syncStatus: "idle" | "syncing" | "error";
  backend: ReaderBackend;
  init: (backend?: ReaderBackend) => Promise<void>;
  refresh: () => Promise<void>;
  setFilter: (patch: Partial<EntryFilter>) => void;
  select: (id: number | null) => void;
  selectNext: () => void;
  selectPrevious: () => void;
  setEntryStatus: (ids: number[], status: EntryStatus) => Promise<void>;
  toggleStarred: (id: number) => Promise<void>;
}

const initialFilter: EntryFilter = {
  view: "all",
  feedId: null,
  categoryId: null,
  search: "",
};

function visibleEntries(state: Pick<LoadingState, "entries" | "filter">): Entry[] {
  return filterEntries(state.entries, state.filter);
}

export const useReaderStore = create<LoadingState>((set, get) => ({
  entries: [],
  filter: initialFilter,
  selectedId: null,
  loading: false,
  error: null,
  syncStatus: "idle",
  backend: createDefaultBackend(),

  async init(backend) {
    const activeBackend = backend ?? get().backend;
    set({ backend: activeBackend, loading: true, error: null });
    try {
      const entries = await activeBackend.listEntries();
      const visible = filterEntries(entries, get().filter);
      set({
        entries,
        loading: false,
        selectedId: get().selectedId ?? visible[0]?.id ?? null,
      });
    } catch (error) {
      set({ loading: false, error: error instanceof Error ? error.message : String(error) });
    }
  },

  async refresh() {
    const { backend } = get();
    set({ syncStatus: "syncing", error: null });
    try {
      await backend.syncNow();
      const entries = await backend.listEntries();
      set({
        entries,
        syncStatus: "idle",
        selectedId: get().selectedId ?? filterEntries(entries, get().filter)[0]?.id ?? null,
      });
    } catch (error) {
      set({
        syncStatus: "error",
        error: error instanceof Error ? error.message : String(error),
      });
    }
  },

  setFilter(patch) {
    set((state) => {
      const filter = { ...state.filter, ...patch };
      const visible = filterEntries(state.entries, filter);
      const selectedStillVisible = visible.some((entry) => entry.id === state.selectedId);
      return {
        filter,
        selectedId: selectedStillVisible ? state.selectedId : (visible[0]?.id ?? null),
      };
    });
  },

  select(id) {
    set({ selectedId: id });
  },

  selectNext() {
    const state = get();
    const visible = visibleEntries(state);
    if (visible.length === 0) return;
    const index = visible.findIndex((entry) => entry.id === state.selectedId);
    const next = visible[Math.min(index + 1, visible.length - 1)] ?? visible[0];
    set({ selectedId: next.id });
  },

  selectPrevious() {
    const state = get();
    const visible = visibleEntries(state);
    if (visible.length === 0) return;
    const index = visible.findIndex((entry) => entry.id === state.selectedId);
    const previous = visible[Math.max(index - 1, 0)] ?? visible[0];
    set({ selectedId: previous.id });
  },

  async setEntryStatus(ids, status) {
    if (ids.length === 0) return;
    const { backend } = get();
    const previous = get().entries;
    const idSet = new Set(ids);
    set({
      entries: previous.map((entry) => (idSet.has(entry.id) ? { ...entry, status } : entry)),
    });
    try {
      await backend.updateEntries(ids, { status });
    } catch (error) {
      set({
        entries: previous,
        error: error instanceof Error ? error.message : String(error),
      });
    }
  },

  async toggleStarred(id) {
    const { backend, entries } = get();
    const target = entries.find((entry) => entry.id === id);
    if (!target) return;
    const starred = !target.starred;
    const previous = entries;
    set({
      entries: entries.map((entry) => (entry.id === id ? { ...entry, starred } : entry)),
    });
    try {
      await backend.updateEntries([id], { starred });
    } catch (error) {
      set({
        entries: previous,
        error: error instanceof Error ? error.message : String(error),
      });
    }
  },
}));
