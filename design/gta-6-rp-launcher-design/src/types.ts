/* Shared types for the launcher state. They map 1:1 to the Slint app-bridge structs. */

export const PAGES = ["home", "servers", "news", "downloads", "profile", "settings", "diagnostics", "about", "rules", "support"] as const;
export type Page = (typeof PAGES)[number];

/** Play-control states (PLAN.md 5.1) plus the apply/move/not-found steps around them.
    Paused and Interrupted are flags on Downloading; Queue is a sub-step of Launching. */
export const PHASES = ["notInstalled", "detecting", "notFound", "verifying", "update", "downloading", "installing", "moving", "ready", "launching", "running", "repair", "error"] as const;
export type Phase = (typeof PHASES)[number];

/** Why a download stopped on its own. `restart` = partial download found on start-up. */
export const INTERRUPTS = ["net", "cdn", "disk", "signature", "restart"] as const;
export type Interrupt = (typeof INTERRUPTS)[number];

export type TaskKind = "install" | "update" | "repair";
export type ToastTone = "info" | "success" | "warn" | "error";

export const AUTH_VIEWS = ["welcome", "saved", "signin", "register", "twofa", "discord", "confirm", "forgot", "forgotSent"] as const;
export type AuthView = (typeof AUTH_VIEWS)[number];
export const AUTH_ERRORS = ["password", "locked", "offline", "register", "code"] as const;
export type AuthError = (typeof AUTH_ERRORS)[number] | null;

export const MENUS = ["server", "account", "notifications", "status", "launch", "demo"] as const;
export type Menu = (typeof MENUS)[number] | null;

export const SECTIONS = ["game", "downloads", "launcher", "notifications"] as const;
export type Section = (typeof SECTIONS)[number];

/** Result of the system folder dialog, validated by the launcher. */
export const PICKS = ["ok", "nospace", "readonly"] as const;
export type PickResult = (typeof PICKS)[number];

export interface Toast {
  id: number;
  tone: ToastTone;
  title: string;
  text?: string;
  action?: { label: string; run: () => void };
}

export const MODALS = ["article", "close", "error", "install", "move", "cache", "logout", "whitelist", "repair", "stopGame", "cancelDownload", "uninstall", "twofaOff", "support"] as const;
export type ModalId = (typeof MODALS)[number];

export type ModalState =
  | null
  | { type: "article"; id: string }
  | { type: "whitelist"; id: string }
  | { type: "support"; attach?: boolean }
  | { type: Exclude<ModalId, "article" | "whitelist" | "support"> };

export interface Settings {
  installPath: string;
  autoUpdate: boolean;
  backgroundDownload: boolean;
  startWithWindows: boolean;
  minimizeToTray: boolean;
  hideOnLaunch: boolean;
  language: string;
  speedLimit: string;
  channel: "stable" | "beta";
  startPage: "home" | "servers";
  notifyNews: boolean;
  notifyUpdates: boolean;
  notifyEvents: boolean;
  notifySound: boolean;
}
