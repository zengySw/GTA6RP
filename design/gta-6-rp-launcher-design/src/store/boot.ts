import { BASE_VERSION, HOTFIX, INSTALL_PATH, SERVERS } from "../data";
import { SNAP } from "../snapshot";
import type { Interrupt, ModalState, Phase, Settings, TaskKind } from "../types";

/* Initial state, derived from snapshot params so every still is internally consistent. */

export const ACTIVE_PHASES: Phase[] = ["detecting", "verifying", "downloading", "installing", "moving", "launching"];
export const TASK_MB: Record<TaskKind | "move", number> = { install: 41472, update: HOTFIX.sizeMb, repair: 212, move: 41472 };
export const ERROR_CODE = { code: "DR-1042", time: "21:04" };

export const DEFAULT_SETTINGS: Settings = {
  installPath: INSTALL_PATH,
  autoUpdate: true,
  backgroundDownload: true,
  startWithWindows: false,
  minimizeToTray: true,
  hideOnLaunch: true,
  language: "ru",
  speedLimit: "0",
  channel: "stable",
  startPage: "home",
  notifyNews: true,
  notifyUpdates: true,
  notifyEvents: true,
  notifySound: true,
};

/** Deterministic speed curve so stills look plausible without randomness. */
export const demoSpeedHistory = () => Array.from({ length: 48 }, (_, i) => 44 + 9 * Math.sin(i / 3.1) + 4 * Math.sin(i / 1.3) + i * 0.12);
export const flatHistory = () => Array<number>(48).fill(0);

export interface Boot {
  phase: Phase;
  paused: boolean;
  interrupt: Interrupt | null;
  progress: number;
  task: TaskKind;
  installed: string;
  latest: string;
  optional: boolean;
  queuePos: number;
  serverId: string;
  settings: Settings;
}

const DEFAULT_PROGRESS: Partial<Record<Phase, number>> = { verifying: 0.34, downloading: 0.48, installing: 0.62, launching: 0.55, moving: 0.31 };

export function bootState(): Boot {
  const wanted = SNAP.phase ?? "ready";
  const phase: Phase = wanted === "paused" ? "downloading" : wanted === "queue" ? "launching" : wanted;
  const interrupt = phase === "downloading" ? SNAP.interrupt : null;
  const task: TaskKind = SNAP.task ?? (phase === "repair" ? "repair" : "update");
  const fresh = phase === "notInstalled" || phase === "notFound" || phase === "detecting" || task === "install";
  const updating = (phase === "update" || phase === "downloading" || phase === "installing") && task === "update";
  const queue = wanted === "queue";
  const serverId = SERVERS.some((s) => s.id === SNAP.server) ? (SNAP.server as string) : queue ? "harbor" : "sunset";
  return {
    phase,
    paused: wanted === "paused" || interrupt === "restart",
    interrupt: interrupt === "restart" ? null : interrupt,
    progress: queue ? 1 : (SNAP.progress ?? DEFAULT_PROGRESS[phase] ?? 0),
    task,
    installed: fresh ? "" : BASE_VERSION,
    latest: updating ? HOTFIX.version : BASE_VERSION,
    optional: SNAP.optionalUpdate,
    queuePos: queue ? 9 : 0,
    serverId,
    /* A mandatory update only waits for the player when auto-update is off. */
    settings: { ...DEFAULT_SETTINGS, autoUpdate: phase !== "update" },
  };
}

/** Set when the launcher found a partial download on start-up (Paused visual, own copy). */
export const RESUMED_ON_START = SNAP.interrupt === "restart";

export function bootModal(): ModalState {
  switch (SNAP.modal) {
    case null:
      return null;
    case "article":
      return { type: "article", id: "neon-tide" };
    case "whitelist":
      return { type: "whitelist", id: "mangrove" };
    case "support":
      return { type: "support", attach: true };
    default:
      return { type: SNAP.modal };
  }
}
