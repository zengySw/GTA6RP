/* Snapshot hooks: URL params that put the prototype into a given state on load.
   Documented at the top of scripts/snap.sh. Parsed once; never used at runtime otherwise. */
import { AUTH_ERRORS, AUTH_VIEWS, INTERRUPTS, MENUS, MODALS, PAGES, PHASES, PICKS, SECTIONS } from "./types";

const params = new URLSearchParams(window.location.search);

const pick = <T extends string>(key: string, allowed: readonly T[]): T | null => {
  const v = params.get(key);
  return v && (allowed as readonly string[]).includes(v) ? (v as T) : null;
};

const alias = <T extends string>(key: string, map: Record<string, T>): T | null => {
  const v = params.get(key);
  return v && v in map ? map[v] : null;
};

const num = (key: string, lo: number, hi: number): number | null => {
  const raw = Number(params.get(key));
  return params.has(key) && Number.isFinite(raw) ? Math.min(hi, Math.max(lo, raw)) : null;
};

/* Extra phase names that are flags on a real phase. */
const PHASE_ALIASES = ["paused", "queue"] as const;

export const SNAP = {
  /** ?still — freeze animations, timers and live jitter. */
  still: params.has("still"),
  /** ?dev — show the demo-states menu (never shipped, never ported to Slint). */
  dev: params.has("dev"),
  page: alias("page", { updates: "downloads" as const }) ?? pick("page", PAGES),
  phase: pick("phase", [...PHASES, ...PHASE_ALIASES]),
  interrupt: pick("interrupt", INTERRUPTS),
  progress: num("progress", 0, 1),
  task: pick("task", ["install", "update", "repair"] as const),
  optionalUpdate: params.get("update") === "optional",
  retries: num("retries", 0, 9) ?? 0,
  modal: alias("modal", { folder: "move" as const }) ?? pick("modal", MODALS),
  menu: pick("menu", MENUS),
  auth: pick("auth", AUTH_VIEWS),
  authError: pick("autherr", AUTH_ERRORS),
  toast: pick("toast", ["info", "success", "warn", "error"] as const),
  server: params.get("server"),
  focus: params.get("focus"),
  offline: params.get("net") === "offline",
  loading: params.has("loading"),
  query: params.get("q"),
  filter: pick("filter", ["all", "fav", "chars", "open"] as const),
  section: pick("section", SECTIONS),
  pick: pick("pick", PICKS),
  selfUpdate: params.has("selfupdate"),
  whitelistPending: params.get("wl") === "pending",
  packagesOpen: params.get("packages") === "open",
  allRead: params.get("read") === "all",
} as const;
