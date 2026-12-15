export type ReaderAction =
  | "next"
  | "previous"
  | "toggle-read"
  | "toggle-starred"
  | "mark-unread"
  | "open"
  | "open-original"
  | "go-unread"
  | "go-starred"
  | "focus-search"
  | "refresh"
  | "show-help";

export interface ShortcutResult {
  action: ReaderAction | null;
  pendingPrefix: boolean;
}

const SINGLE_KEY_ACTIONS: Record<string, ReaderAction> = {
  j: "next",
  k: "previous",
  m: "toggle-read",
  s: "toggle-starred",
  u: "mark-unread",
  Enter: "open",
  o: "open",
  v: "open-original",
  "/": "focus-search",
  r: "refresh",
  "?": "show-help",
};

const G_PREFIX_ACTIONS: Record<string, ReaderAction> = {
  u: "go-unread",
  s: "go-starred",
};

export function resolveShortcut(key: string, pendingG = false): ShortcutResult {
  const normalized = key.length === 1 ? key.toLowerCase() : key;
  if (pendingG) {
    const action = G_PREFIX_ACTIONS[normalized];
    if (action) return { action, pendingPrefix: false };
    if (normalized === "g") return { action: null, pendingPrefix: true };
    return { action: null, pendingPrefix: false };
  }
  if (normalized === "g") {
    return { action: null, pendingPrefix: true };
  }
  return { action: SINGLE_KEY_ACTIONS[normalized] ?? null, pendingPrefix: false };
}
