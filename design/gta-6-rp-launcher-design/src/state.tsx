import { createContext, useContext, useMemo, useState, useEffect, type ReactNode } from "react";
import { LAUNCHER, NEWS, SERVERS, type GameServer } from "./data";
import { SNAP } from "./snapshot";
import { DEFAULT_SETTINGS, bootModal, bootState } from "./store/boot";
import { useTask, type TaskApi } from "./store/useTask";
import { useToasts } from "./store/toasts";
import type { AuthError, AuthView, Menu, ModalState, Page, Settings, Toast } from "./types";

export type { Page, Phase, TaskKind, ToastTone, Menu, ModalState } from "./types";
export { TASK_MB } from "./store/boot";

interface Ctx extends TaskApi {
  page: Page;
  go: (p: Page) => void;
  servers: GameServer[];
  selected: GameServer;
  selectServer: (id: string, silent?: boolean) => void;
  /** Server changes are blocked only while the game starts or runs. */
  serverLocked: boolean;
  favorites: string[];
  toggleFavorite: (id: string) => void;
  /** Whitelist applications under review. */
  pending: string[];

  settings: Settings;
  setSetting: <K extends keyof Settings>(k: K, v: Settings[K]) => void;
  cacheMb: number;
  clearCache: () => void;

  toasts: Toast[];
  notify: (t: Omit<Toast, "id">) => void;
  dismiss: (id: number) => void;
  holdToast: (t: Toast, held: boolean) => void;

  modal: ModalState;
  openModal: (m: ModalState) => void;
  closeModal: () => void;
  menu: Menu;
  setMenu: (m: Menu) => void;

  readNews: string[];
  markRead: (id: string) => void;
  notesRead: boolean;
  readAllNotes: () => void;
  reminder: boolean;
  setReminder: (v: boolean) => void;

  signedIn: boolean;
  signIn: () => void;
  signOut: () => void;
  authView: AuthView;
  setAuthView: (v: AuthView) => void;
  authError: AuthError;
  setAuthError: (e: AuthError) => void;
  twoFa: boolean;
  setTwoFa: (v: boolean) => void;

  offline: boolean;
  setOffline: (v: boolean) => void;
  loading: boolean;

  launcherUpdate: boolean;
  checkingLauncher: boolean;
  checkLauncher: () => void;
  restartLauncher: () => void;
  postponeLauncher: () => void;
}

const LauncherContext = createContext<Ctx | null>(null);

export function useLauncher() {
  const ctx = useContext(LauncherContext);
  if (!ctx) throw new Error("useLauncher outside provider");
  return ctx;
}

export function LauncherProvider({ children }: { children: ReactNode }) {
  const boot = useMemo(bootState, []);
  const [page, setPage] = useState<Page>(SNAP.page ?? "home");
  const [servers, setServers] = useState<GameServer[]>(SERVERS);
  const [selectedId, setSelectedId] = useState(boot.serverId);
  const [favorites, setFavorites] = useState<string[]>(["sunset", "coral"]);
  const [pending] = useState<string[]>(SNAP.whitelistPending ? ["mangrove"] : []);
  const [settings, setSettings] = useState<Settings>(boot.settings ?? DEFAULT_SETTINGS);
  const [cacheMb, setCacheMb] = useState(1384);
  const [modal, setModal] = useState<ModalState>(bootModal);
  const [menu, setMenu] = useState<Menu>(SNAP.menu);
  const [readNews, setReadNews] = useState<string[]>(SNAP.allRead ? NEWS.map((n) => n.id) : ["marina", "coral-open", "mangrove-exp", "police"]);
  const [notesRead, setNotesRead] = useState(SNAP.allRead);
  const [reminder, setReminder] = useState(false);
  const [signedIn, setSignedIn] = useState(!SNAP.auth);
  const [authView, setAuthView] = useState<AuthView>(SNAP.auth ?? "saved");
  const [authError, setAuthError] = useState<AuthError>(SNAP.authError);
  const [twoFa, setTwoFa] = useState(true);
  const [offline, setOffline] = useState(SNAP.offline);
  const [launcherUpdate, setLauncherUpdate] = useState(SNAP.selfUpdate);
  const [checkingLauncher, setCheckingLauncher] = useState(false);
  const { toasts, notify, dismiss, hold } = useToasts();

  const selected = servers.find((s) => s.id === selectedId) ?? servers[0];
  const setSetting = <K extends keyof Settings>(k: K, v: Settings[K]) => setSettings((s) => ({ ...s, [k]: v }));
  const taskApi = useTask({ boot, selected, settings, setSetting, notify, offline });
  const serverLocked = taskApi.phase === "launching" || taskApi.phase === "running";

  /* Live player counts (off in stills). */
  useEffect(() => {
    if (SNAP.still) return;
    const iv = window.setInterval(() => {
      setServers((list) =>
        list.map((s) => {
          if (s.status === "maintenance") return s;
          const online = Math.min(s.max - 20, Math.max(40, s.online + Math.round((Math.random() - 0.46) * 7)));
          const ping = Math.min(58, Math.max(18, s.ping + Math.round((Math.random() - 0.5) * 3)));
          return { ...s, online, ping };
        }),
      );
    }, 3200);
    return () => window.clearInterval(iv);
  }, []);

  const selectServer = (id: string, silent?: boolean) => {
    const s = servers.find((x) => x.id === id);
    if (!s || id === selectedId || serverLocked) return;
    setSelectedId(id);
    if (!silent) notify({ tone: "success", title: `Выбран сервер ${s.name}`, text: `${s.mode} · ${s.district}` });
  };

  const checkLauncher = () => {
    if (checkingLauncher) return;
    setCheckingLauncher(true);
    window.setTimeout(() => {
      setCheckingLauncher(false);
      setLauncherUpdate(true);
      notify({ tone: "info", title: `Готов лаунчер ${LAUNCHER.next}`, text: "Применим при перезапуске — это пара секунд." });
    }, 1200);
  };

  const value: Ctx = {
    ...taskApi,
    page,
    go: (p: Page) => {
      setMenu(null);
      setPage(p);
    },
    servers,
    selected,
    selectServer,
    serverLocked,
    favorites,
    toggleFavorite: (id) => setFavorites((f) => (f.includes(id) ? f.filter((x) => x !== id) : [...f, id])),
    pending,
    settings,
    setSetting,
    cacheMb,
    clearCache: () => {
      const freed = cacheMb;
      setCacheMb(0);
      notify({ tone: "success", title: "Кэш очищен", text: `Освобождено ${(freed / 1024).toFixed(2).replace(".", ",")} ГБ.` });
    },
    toasts,
    notify,
    dismiss,
    holdToast: hold,
    modal,
    openModal: (m) => {
      setMenu(null);
      setModal(m);
    },
    closeModal: () => setModal(null),
    menu,
    setMenu,
    readNews,
    markRead: (id) => setReadNews((r) => (r.includes(id) ? r : [...r, id])),
    notesRead,
    readAllNotes: () => {
      setNotesRead(true);
      setReadNews(NEWS.map((n) => n.id));
    },
    reminder,
    setReminder,
    signedIn,
    signIn: () => {
      setSignedIn(true);
      setAuthError(null);
      setPage(settings.startPage);
    },
    signOut: () => {
      setSignedIn(false);
      setAuthView("signin");
      setAuthError(null);
    },
    authView,
    setAuthView: (v) => {
      setAuthError(null);
      setAuthView(v);
    },
    authError,
    setAuthError,
    twoFa,
    setTwoFa,
    offline,
    setOffline,
    loading: SNAP.loading,
    launcherUpdate,
    checkingLauncher,
    checkLauncher,
    postponeLauncher: () => {
      setLauncherUpdate(false);
      notify({ tone: "info", title: `Лаунчер ${LAUNCHER.next} установится при следующем запуске` });
    },
    restartLauncher: () => {
      setLauncherUpdate(false);
      notify({ tone: "success", title: `Лаунчер обновлён до ${LAUNCHER.next}`, text: taskApi.busy ? "Загрузка продолжилась с того же места." : LAUNCHER.nextNotes + "." });
    },
  };

  return <LauncherContext.Provider value={value}>{children}</LauncherContext.Provider>;
}
