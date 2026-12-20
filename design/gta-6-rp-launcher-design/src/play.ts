import { ArrowLeftRight, Download, FolderOpen, HardDrive, Info, LoaderCircle, Pause, Play, RotateCcw, ShieldCheck, Square, Stethoscope, Wrench, X, type LucideIcon } from "lucide-react";
import { HOTFIX, characterOn } from "./data";
import { RESUMED_ON_START, TASK_MB } from "./store/boot";
import { useLauncher } from "./state";
import type { Interrupt } from "./types";
import type { Tone } from "./tokens";
import { fmtClock, fmtEta, fmtSize } from "./utils/format";

/* One view-model per play state. The dock, the Downloads page and the top-bar badge all
   render from this, so the Slint port can expose the same struct from the app bridge.

   Rules: the primary label is ≤ 12 characters (it sits in a fixed-width D-button);
   cancel/stop is always a labelled ghost button left of «⋯»; live numbers go in `meter`. */

export type PrimaryKind = "brand" | "neutral" | "busy" | "live";
export type HorizonTone = "brand" | "paused" | "warn" | "bad";

export interface PlayAction {
  label: string;
  icon: LucideIcon;
  run?: () => void;
  disabled?: boolean;
}

export interface PlayView {
  /** State id incl. variants, e.g. `downloading`, `paused`, `interrupt:net`, `queue`. */
  key: string;
  tone: Tone;
  /** Short state name for chips and the nav badge, e.g. «Загрузка». */
  label: string;
  title: string;
  detail: string;
  /** 0..1, "scan" for indeterminate, null when there is no progress. */
  progress: number | "scan" | null;
  horizon: HorizonTone;
  /** Live number in the fixed 96px slot (JetBrains Mono): percent, queue place, session. */
  meter: { value: string; unit: string } | null;
  primary: PlayAction & { kind: PrimaryKind };
  secondary: PlayAction[];
  /** Download / install / verify / move: shows the percentage in the nav. */
  transfer: boolean;
}

const pctMeter = (p: number) => ({ value: String(Math.round(p * 100)), unit: "%" });

export function usePlayView(): PlayView {
  const L = useLauncher();
  const { phase, progress, paused, speed, selected, task, latestVersion, installedVersion } = L;
  const size = TASK_MB[task];
  const done = progress * size;
  const taskName = { install: "Установка DreamRP", update: `Обновление ${latestVersion}`, repair: "Восстановление файлов" }[task];
  const onDiag = L.page === "diagnostics";
  const diag: PlayAction[] = onDiag ? [] : [{ label: "Диагностика", icon: Stethoscope, run: () => L.go("diagnostics") }];
  const askCancel: PlayAction = { label: "Отменить", icon: X, run: () => L.openModal({ type: "cancelDownload" }) };
  const base = { transfer: false, meter: null, horizon: "brand" as HorizonTone };

  /* Offline overrides idle states: an online RP cannot be played without a connection. */
  if (L.offline && ["ready", "update", "notInstalled", "notFound", "repair", "error"].includes(phase)) {
    return {
      ...base,
      key: "offline",
      tone: "warn",
      label: "Нет сети",
      title: "Нет подключения к интернету",
      detail: "Без сети на сервер не попасть. Проверьте кабель или Wi-Fi.",
      progress: null,
      horizon: "warn",
      primary: { kind: "neutral", label: "Повторить", icon: RotateCcw, run: () => L.setOffline(false) },
      secondary: diag,
    };
  }

  switch (phase) {
    case "notInstalled":
      return {
        ...base,
        key: phase,
        tone: "brand",
        label: "Не установлено",
        title: "Клиент не установлен",
        detail: `${fmtSize(TASK_MB.install)} · ≈ 15 мин при 50 МБ/с`,
        progress: null,
        primary: { kind: "brand", label: "Установить", icon: Download, run: () => L.openModal({ type: "install" }) },
        secondary: [{ label: "Указать папку…", icon: FolderOpen, run: L.locate }],
      };
    case "detecting":
      return {
        ...base,
        key: phase,
        tone: "neutral",
        label: "Поиск",
        title: "Ищем клиент",
        detail: `Проверяем ${L.lookedIn}`,
        progress: "scan",
        primary: { kind: "busy", label: "Поиск…", icon: LoaderCircle, disabled: true },
        secondary: [{ label: "Отменить", icon: X, run: L.cancelTask }],
      };
    case "notFound":
      return {
        ...base,
        key: phase,
        tone: "warn",
        label: "Не найден",
        title: `Клиент не найден в ${L.lookedIn}`,
        detail: "Укажите другую папку или установите заново",
        progress: null,
        horizon: "warn",
        primary: { kind: "brand", label: "Установить", icon: Download, run: () => L.openModal({ type: "install" }) },
        secondary: [{ label: "Другая папка…", icon: FolderOpen, run: L.locate }],
      };
    case "verifying":
      return {
        ...base,
        key: phase,
        tone: "brand",
        label: "Проверка",
        title: "Проверяем файлы",
        detail: `Сверяем с подписанным манифестом · ${fmtEta((1 - progress) * 110)}`,
        progress,
        meter: pctMeter(progress),
        transfer: true,
        primary: { kind: "busy", label: "Проверка…", icon: LoaderCircle, disabled: true },
        secondary: [{ label: "Остановить", icon: X, run: L.cancelTask }],
      };
    case "update":
      return L.optionalUpdate
        ? {
            ...base,
            key: "updateOptional",
            tone: "info",
            label: "Обновление",
            title: `Доступно обновление ${latestVersion}`,
            detail: `${HOTFIX.size} · можно играть и на ${installedVersion}`,
            progress: null,
            primary: { kind: "brand", label: "Играть", icon: Play, run: L.launch },
            secondary: [{ label: "Обновить", icon: Download, run: L.startUpdate }],
          }
        : {
            ...base,
            key: phase,
            tone: "warn",
            label: "Обновление",
            title: `Вышло обновление ${latestVersion}`,
            detail: `${HOTFIX.size} · нужно для входа на серверы`,
            progress: null,
            horizon: "warn",
            primary: { kind: "brand", label: "Обновить", icon: Download, run: L.startUpdate },
            secondary: [],
          };
    case "downloading":
      return downloadingView();
    case "installing":
      return {
        ...base,
        key: phase,
        tone: "brand",
        label: task === "install" ? "Установка" : "Применяем",
        title: task === "install" ? "Распаковываем клиент" : "Применяем обновление",
        detail: progress < 0.4 ? "Распаковка архивов" : progress < 0.8 ? "Запись файлов на диск" : "Проверка результата",
        progress,
        meter: pctMeter(progress),
        transfer: true,
        primary: { kind: "busy", label: task === "install" ? "Установка…" : "Применяем…", icon: LoaderCircle, disabled: true },
        secondary: [],
      };
    case "moving":
      return {
        ...base,
        key: phase,
        tone: "brand",
        label: "Перенос",
        title: `Переносим клиент в ${L.movingTo}`,
        detail: `${fmtSize(progress * TASK_MB.move)} из ${fmtSize(TASK_MB.move)} · играть можно после переноса`,
        progress,
        meter: pctMeter(progress),
        transfer: true,
        primary: { kind: "busy", label: "Перенос…", icon: LoaderCircle, disabled: true },
        secondary: [{ label: "Отменить", icon: X, run: L.cancelTask }],
      };
    case "launching":
      if (L.queuePos > 0) {
        const total = selected.queue ?? 14;
        return {
          ...base,
          key: "queue",
          tone: "brand",
          label: "Очередь",
          title: `Очередь на ${selected.name}: вы ${L.queuePos}-й`,
          detail: `${fmtEta(L.queuePos * (selected.queuePace ?? 0.3) * 60)} · лаунчер можно свернуть, позовём`,
          progress: 1 - L.queuePos / (total + 1),
          meter: { value: String(L.queuePos), unit: "место" },
          primary: { kind: "busy", label: "В очереди", icon: LoaderCircle, disabled: true },
          secondary: [{ label: "Покинуть очередь", icon: X, run: L.leaveQueue }],
        };
      }
      return {
        ...base,
        key: phase,
        tone: "brand",
        label: "Запуск",
        title: `Запускаем игру · ${selected.name}`,
        detail: progress < 0.35 ? "Шаг 1 из 3 · проверка файлов" : progress < 0.7 ? "Шаг 2 из 3 · запуск клиента" : "Шаг 3 из 3 · подключение к серверу",
        progress,
        meter: pctMeter(progress),
        primary: { kind: "busy", label: "Запуск…", icon: LoaderCircle, disabled: true },
        secondary: [{ label: "Отменить", icon: X, run: L.cancelTask }],
      };
    case "running":
      return {
        ...base,
        key: phase,
        tone: "ok",
        label: "В игре",
        title: `Вы в игре · ${selected.name}`,
        detail: characterOn(selected.id) ? `${characterOn(selected.id)?.name} · лаунчер можно свернуть` : "Лаунчер можно свернуть",
        progress: null,
        meter: { value: fmtClock(L.sessionSeconds), unit: "сессия" },
        primary: { kind: "live", label: "В игре", icon: Play, disabled: true },
        secondary: [{ label: "Закрыть игру", icon: Square, run: () => L.openModal({ type: "stopGame" }) }],
      };
    case "repair":
      return {
        ...base,
        key: phase,
        tone: "warn",
        label: "Нужен ремонт",
        title: "Повреждены 3 файла клиента",
        detail: "Скачаем заново только их — 212 МБ",
        progress: null,
        horizon: "warn",
        primary: { kind: "brand", label: "Восстановить", icon: Wrench, run: L.startRepair },
        secondary: [{ label: "Подробнее", icon: Info, run: () => L.openModal({ type: "repair" }) }],
      };
    case "error":
      return L.retries >= 2
        ? {
            ...base,
            key: "errorRepeat",
            tone: "bad",
            label: "Ошибка",
            title: "Игра снова не запустилась",
            detail: "Проверим файлы клиента — это пара минут",
            progress: null,
            horizon: "bad",
            primary: { kind: "brand", label: "Проверить", icon: ShieldCheck, run: L.verify },
            secondary: [{ label: "Подробнее", icon: Info, run: () => L.openModal({ type: "error" }) }],
          }
        : {
            ...base,
            key: phase,
            tone: "bad",
            label: "Ошибка",
            title: "Игра не запустилась",
            detail: "Игровой клиент не ответил за 15 секунд · DR-1042",
            progress: null,
            horizon: "bad",
            primary: { kind: "brand", label: "Повторить", icon: RotateCcw, run: L.launch },
            secondary: [{ label: "Подробнее", icon: Info, run: () => L.openModal({ type: "error" }) }],
          };
    default:
      return readyView();
  }

  function readyView(): PlayView {
    if (selected.status === "maintenance")
      return {
        ...base,
        key: "maintenance",
        tone: "warn",
        label: "Техработы",
        title: `${selected.name}: техработы до ${selected.back}`,
        detail: "Выберите другой сервер, чтобы играть сейчас",
        progress: null,
        horizon: "warn",
        primary: { kind: "neutral", label: "Другой сервер", icon: ArrowLeftRight, run: () => L.setMenu("server") },
        secondary: [],
      };
    const queued = !!selected.queue;
    return {
      ...base,
      key: "ready",
      tone: queued ? "warn" : "ok",
      label: "Готово",
      title: "Всё готово к игре",
      detail: queued ? `${selected.name}: очередь ${selected.queue} игроков · ${fmtEta((selected.queue ?? 0) * (selected.queuePace ?? 0.3) * 60)}` : `Версия ${installedVersion} · проверено ${L.lastVerified}`,
      progress: null,
      primary: { kind: "brand", label: "Играть", icon: Play, run: L.launch },
      secondary: [],
    };
  }

  function downloadingView(): PlayView {
    const interrupt: Interrupt | null = L.offline && !paused ? "net" : L.interrupt;
    const saved = `${fmtSize(done)} из ${fmtSize(size)}`;
    const common = { ...base, progress, meter: pctMeter(progress), transfer: true };
    if (interrupt) {
      const v: Record<Exclude<Interrupt, "restart">, Pick<PlayView, "tone" | "title" | "detail" | "horizon"> & { primary: PlayView["primary"]; secondary: PlayAction[] }> = {
        net: {
          tone: "warn",
          horizon: "warn",
          title: "Загрузка прервана: нет сети",
          detail: `${saved} сохранено · продолжим сами, когда сеть вернётся`,
          primary: { kind: "brand", label: "Повторить", icon: RotateCcw, run: L.retryDownload },
          secondary: [{ label: "Пауза", icon: Pause, run: L.togglePause }],
        },
        cdn: {
          tone: "warn",
          horizon: "warn",
          title: "Сервер обновлений не отвечает",
          detail: `${saved} сохранено · повторим через 30 с`,
          primary: { kind: "brand", label: "Повторить", icon: RotateCcw, run: L.retryDownload },
          secondary: [{ label: "Пауза", icon: Pause, run: L.togglePause }],
        },
        disk: {
          tone: "bad",
          horizon: "bad",
          title: "Не хватает места на диске D:",
          detail: `Нужно ещё 6,2 ГБ · ${saved} сохранено`,
          primary: { kind: "brand", label: "Повторить", icon: RotateCcw, run: L.retryDownload },
          secondary: [{ label: "Освободить место", icon: HardDrive, run: () => L.go("settings") }],
        },
        signature: {
          tone: "bad",
          horizon: "bad",
          title: "Файлы не прошли проверку подлинности",
          detail: "Загрузка остановлена, ничего не установлено",
          primary: { kind: "brand", label: "Повторить", icon: RotateCcw, run: L.retryDownload },
          secondary: diag,
        },
      };
      const iv = v[interrupt as Exclude<Interrupt, "restart">];
      return { ...common, key: `interrupt:${interrupt}`, label: "Прервано", ...iv };
    }
    if (paused)
      return {
        ...common,
        key: "paused",
        tone: "neutral",
        label: "Пауза",
        horizon: "paused",
        title: RESUMED_ON_START ? `${taskName}: продолжим с ${Math.round(progress * 100)}%` : `${taskName} на паузе`,
        detail: RESUMED_ON_START ? `${saved} сохранено с прошлого запуска` : `${saved} · продолжим с того же места`,
        primary: { kind: "brand", label: "Продолжить", icon: Play, run: L.togglePause },
        secondary: [askCancel],
      };
    return {
      ...common,
      key: phase,
      tone: "brand",
      label: "Загрузка",
      title: taskName,
      detail: `${saved} · ${fmtEta((size - done) / Math.max(speed, 1))}`,
      primary: { kind: "neutral", label: "Пауза", icon: Pause, run: L.togglePause },
      secondary: [askCancel],
    };
  }
}
