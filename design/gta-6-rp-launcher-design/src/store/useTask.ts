import { useEffect, useRef, useState } from "react";
import { BASE_VERSION, HOTFIX, PICKED_PATH, type GameServer } from "../data";
import { SNAP } from "../snapshot";
import type { Interrupt, Phase, Settings, TaskKind, Toast } from "../types";
import { fmtDec } from "../utils/format";
import { ACTIVE_PHASES, TASK_MB, bootState, demoSpeedHistory, flatHistory } from "./boot";

/* The task engine: one play state at a time, a bounded ticker (≤ 6 updates/s as PLAN.md
   asks) and the transitions between states. UI callbacks only flip state here; in the
   Slint port these become app-bridge commands answered by background tasks. */

export type DemoState = Phase | "paused" | "queue" | "updateOptional" | `interrupt:${Interrupt}`;

interface Deps {
  boot: ReturnType<typeof bootState>;
  selected: GameServer;
  settings: Settings;
  setSetting: <K extends keyof Settings>(k: K, v: Settings[K]) => void;
  notify: (t: Omit<Toast, "id">) => void;
  offline: boolean;
}

const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v));

export function useTask({ boot, selected, settings, setSetting, notify, offline }: Deps) {
  const [phase, setPhase] = useState<Phase>(boot.phase);
  const [task, setTask] = useState<TaskKind>(boot.task);
  const [progress, setProgress] = useState(boot.progress);
  const [paused, setPaused] = useState(boot.paused);
  const [interrupt, setInterrupt] = useState<Interrupt | null>(boot.interrupt);
  const [speed, setSpeed] = useState(46.2);
  const [speedHistory, setSpeedHistory] = useState<number[]>(() => (boot.phase === "downloading" ? demoSpeedHistory() : flatHistory()));
  const [checking, setChecking] = useState(false);
  const [installedVersion, setInstalledVersion] = useState(boot.installed);
  const [latestVersion, setLatestVersion] = useState(boot.latest);
  const [optionalUpdate, setOptionalUpdate] = useState(boot.optional);
  const [lastVerified, setLastVerified] = useState("сегодня в 09:41");
  const [sessionSeconds, setSessionSeconds] = useState(boot.phase === "running" ? 2533 : 0);
  const [queuePos, setQueuePos] = useState(boot.queuePos);
  const [retries, setRetries] = useState(SNAP.retries);
  const [movingTo, setMovingTo] = useState(PICKED_PATH);
  const [lookedIn, setLookedIn] = useState(PICKED_PATH);
  const failNextLaunch = useRef(boot.phase === "error");
  const locateAttempts = useRef(0);
  const speedRef = useRef(46.2);

  const busy = ACTIVE_PHASES.includes(phase);
  const stalled = phase === "downloading" && (paused || interrupt !== null || offline);
  const pendingUpdate = installedVersion !== "" && installedVersion !== latestVersion;

  /* ── ticker ── */
  useEffect(() => {
    if (SNAP.still || !busy || stalled || queuePos > 0) return;
    const iv = window.setInterval(() => {
      if (phase === "downloading") {
        const ns = clamp(speedRef.current + (Math.random() - 0.5) * 11, 26, 71);
        speedRef.current = ns;
        setSpeed(ns);
        setSpeedHistory((h) => [...h.slice(1), ns]);
        setProgress((p) => Math.min(1, p + (ns * 0.16) / Math.min(TASK_MB[task], 900)));
      } else {
        const rate = { detecting: 0.05, verifying: 0.024, installing: 0.03, moving: 0.02, launching: 0.04 }[phase as string] ?? 0.04;
        setProgress((p) => Math.min(1, p + rate * (0.5 + Math.random())));
      }
    }, 160);
    return () => window.clearInterval(iv);
  }, [phase, busy, stalled, task, queuePos]);

  /* ── queue: one place every 1.5 s ── */
  useEffect(() => {
    if (SNAP.still || queuePos <= 0) return;
    const t = window.setTimeout(() => {
      if (queuePos === 1) {
        setQueuePos(0);
        setSessionSeconds(0);
        setPhase("running");
      } else setQueuePos(queuePos - 1);
    }, 1500);
    return () => window.clearTimeout(t);
  }, [queuePos]);

  /* ── session timer ── */
  useEffect(() => {
    if (SNAP.still || phase !== "running") return;
    const iv = window.setInterval(() => setSessionSeconds((s) => s + 1), 1000);
    return () => window.clearInterval(iv);
  }, [phase]);

  /* ── transitions on completion ── */
  useEffect(() => {
    if (progress < 1 || queuePos > 0 || SNAP.still) return;
    setProgress(0);
    if (phase === "detecting") {
      locateAttempts.current += 1;
      if (locateAttempts.current % 2 === 1) {
        setPhase("notFound");
        return;
      }
      setSetting("installPath", lookedIn);
      setInstalledVersion(BASE_VERSION);
      setLatestVersion(BASE_VERSION);
      setPhase("ready");
      notify({ tone: "success", title: "Клиент найден", text: `${lookedIn} · версия ${BASE_VERSION}` });
    } else if (phase === "verifying") {
      setLastVerified("только что");
      setPhase(pendingUpdate ? "update" : "ready");
      notify({ tone: "success", title: "Файлы в порядке", text: "48 211 файлов проверено, повреждений нет." });
    } else if (phase === "downloading") {
      setPhase("installing");
    } else if (phase === "installing") {
      setInstalledVersion(latestVersion);
      setPhase("ready");
      setSpeedHistory(flatHistory());
      setRetries(0);
      const done = { install: "Клиент установлен", update: `Обновлено до ${latestVersion}`, repair: "Файлы восстановлены" }[task];
      notify({ tone: "success", title: done, text: task === "install" ? "Выберите сервер и нажмите «Играть»." : "Можно возвращаться в город." });
    } else if (phase === "moving") {
      setSetting("installPath", movingTo);
      setPhase("ready");
      notify({ tone: "success", title: "Клиент перенесён", text: `${movingTo} · файлы проверены` });
    } else if (phase === "launching") {
      if (failNextLaunch.current && retries < 2) {
        setRetries((r) => r + 1);
        setPhase("error");
      } else if (selected.queue) {
        setQueuePos(Math.min(selected.queue, 9));
      } else {
        failNextLaunch.current = false;
        setSessionSeconds(0);
        setPhase("running");
      }
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [progress, phase]);

  /* ── actions ── */
  const begin = (p: Phase, from = 0) => {
    setPaused(false);
    setInterrupt(null);
    setProgress(from);
    setPhase(p);
  };

  const download = (kind: TaskKind) => {
    setTask(kind);
    if (kind === "update") setLatestVersion(HOTFIX.version);
    if (kind === "install") setLatestVersion(BASE_VERSION);
    setSpeedHistory(demoSpeedHistory());
    begin("downloading");
  };

  const install = (path: string) => {
    setSetting("installPath", path);
    download("install");
  };
  /** The native folder dialog returns a path; we then run Detecting on it. */
  const locate = () => {
    setLookedIn(PICKED_PATH);
    begin("detecting");
  };
  const startUpdate = () => !busy && download("update");
  const startRepair = () => !busy && download("repair");

  const launch = () => {
    if (busy || phase === "running") return;
    if (selected.status === "maintenance") return;
    begin("launching");
  };

  const verify = () => {
    if (busy || phase === "running" || phase === "notInstalled") return;
    if (phase === "error") failNextLaunch.current = false;
    begin("verifying");
  };

  const checkUpdates = () => {
    if (busy || checking) return;
    setChecking(true);
    window.setTimeout(() => {
      setChecking(false);
      if (installedVersion !== HOTFIX.version && phase !== "running") {
        setLatestVersion(HOTFIX.version);
        setTask("update");
        if (settings.autoUpdate) {
          download("update");
          notify({ tone: "info", title: "Обновление началось автоматически", text: `${HOTFIX.version} · ${HOTFIX.size}. Можно поставить на паузу внизу.` });
        } else {
          setPhase("update");
          notify({ tone: "warn", title: `Вышло обновление ${HOTFIX.version}`, text: `${HOTFIX.size}. Нужно для входа на серверы.`, action: { label: "Обновить", run: () => download("update") } });
        }
      } else {
        notify({ tone: "success", title: "Обновлений нет", text: `У вас последняя версия, ${installedVersion}.` });
      }
    }, 1400);
  };

  const togglePause = () => {
    setInterrupt(null);
    setPaused((p) => !p);
  };
  const retryDownload = () => {
    setInterrupt(null);
    setPaused(false);
  };

  /** Cancels anything except a download (downloads go through the confirm modal). */
  const cancelTask = () => {
    if (!busy || phase === "installing") return;
    const was = phase;
    setPaused(false);
    setInterrupt(null);
    setProgress(0);
    setQueuePos(0);
    if (was === "detecting") return setPhase("notInstalled");
    setPhase(pendingUpdate ? "update" : "ready");
    const titles: Partial<Record<Phase, string>> = { launching: "Запуск отменён", verifying: "Проверка остановлена", moving: "Перенос отменён" };
    notify({ tone: "info", title: titles[was] ?? "Отменено", text: was === "moving" ? `Клиент остался в ${settings.installPath}.` : undefined });
  };

  const cancelDownload = () => {
    const kept = fmtDec((progress * TASK_MB[task]) / 1024);
    setPaused(false);
    setInterrupt(null);
    setProgress(0);
    setSpeedHistory(flatHistory());
    setPhase(task === "install" ? "notInstalled" : task === "repair" ? "repair" : "update");
    notify({ tone: "info", title: "Загрузка отменена", text: `Удалено ${kept} ГБ скачанных файлов.` });
  };

  const leaveQueue = () => {
    setQueuePos(0);
    setProgress(0);
    setPhase("ready");
    notify({ tone: "info", title: "Вы покинули очередь", text: `${selected.name} · место в очереди не сохраняется.` });
  };

  const stopGame = () => {
    setPhase("ready");
    notify({ tone: "info", title: "Игра закрыта", text: "Игровое время сохранено в профиле." });
  };

  const moveClient = (path: string) => {
    setMovingTo(path);
    begin("moving");
  };

  const uninstall = () => {
    setInstalledVersion("");
    setLatestVersion(BASE_VERSION);
    setPhase("notInstalled");
    notify({ tone: "success", title: "Клиент удалён", text: `Папка ${settings.installPath} очищена, освобождено 40,5 ГБ.` });
  };

  const simulate = (s: DemoState) => {
    const isInterrupt = s.startsWith("interrupt:");
    const next: Phase = isInterrupt || s === "paused" ? "downloading" : s === "queue" ? "launching" : s === "updateOptional" ? "update" : (s as Phase);
    const kind: TaskKind = next === "repair" ? "repair" : "update";
    setTask(kind);
    setPaused(s === "paused" || s === "interrupt:restart");
    setInterrupt(isInterrupt && s !== "interrupt:restart" ? (s.slice(10) as Interrupt) : null);
    setOptionalUpdate(s === "updateOptional");
    setInstalledVersion(next === "notInstalled" || next === "notFound" ? "" : BASE_VERSION);
    setLatestVersion(["update", "downloading", "installing"].includes(next) ? HOTFIX.version : BASE_VERSION);
    setProgress(next === "downloading" ? 0.48 : next === "installing" ? 0.2 : s === "queue" ? 1 : 0);
    setQueuePos(s === "queue" ? 9 : 0);
    failNextLaunch.current = next === "error";
    setRetries(0);
    if (next === "downloading") setSpeedHistory(demoSpeedHistory());
    setPhase(next);
  };

  return {
    phase,
    task,
    progress,
    paused,
    interrupt,
    speed,
    speedHistory,
    checking,
    installedVersion,
    latestVersion,
    optionalUpdate,
    lastVerified,
    sessionSeconds,
    queuePos,
    retries,
    movingTo,
    lookedIn,
    busy,
    install,
    locate,
    launch,
    verify,
    checkUpdates,
    startUpdate,
    startRepair,
    togglePause,
    retryDownload,
    cancelTask,
    cancelDownload,
    leaveQueue,
    stopGame,
    moveClient,
    uninstall,
    simulate,
  };
}

export type TaskApi = ReturnType<typeof useTask>;
