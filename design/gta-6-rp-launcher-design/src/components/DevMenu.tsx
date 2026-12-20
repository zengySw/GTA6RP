import { useRef } from "react";
import { Check } from "lucide-react";
import { usePlayView } from "../play";
import { useLauncher } from "../state";
import type { DemoState } from "../store/useTask";
import { cn } from "../utils/cn";
import { popItem, popLabel, popPanel, useDismiss } from "./ui";

/* Prototype-only control panel. Rendered only with ?dev in the URL; never shipped and
   never ported to Slint. */
const GROUPS: { title: string; items: { state: DemoState; label: string }[] }[] = [
  {
    title: "Клиент",
    items: [
      { state: "notInstalled", label: "Не установлен" },
      { state: "detecting", label: "Поиск клиента" },
      { state: "notFound", label: "Клиент не найден" },
      { state: "verifying", label: "Проверка файлов" },
      { state: "update", label: "Обязательное обновление" },
      { state: "updateOptional", label: "Необязательное обновление" },
      { state: "repair", label: "Нужен ремонт" },
      { state: "moving", label: "Перенос клиента" },
    ],
  },
  {
    title: "Загрузка",
    items: [
      { state: "downloading", label: "Идёт" },
      { state: "paused", label: "Пауза" },
      { state: "interrupt:net", label: "Прервана: нет сети" },
      { state: "interrupt:cdn", label: "Прервана: сервер не отвечает" },
      { state: "interrupt:disk", label: "Прервана: нет места" },
      { state: "interrupt:signature", label: "Прервана: подпись" },
      { state: "interrupt:restart", label: "Продолжение после перезапуска" },
      { state: "installing", label: "Применение" },
    ],
  },
  {
    title: "Игра",
    items: [
      { state: "ready", label: "Готово" },
      { state: "launching", label: "Запуск" },
      { state: "queue", label: "Очередь" },
      { state: "running", label: "В игре" },
      { state: "error", label: "Ошибка запуска" },
    ],
  },
];

export function DevMenu() {
  const L = useLauncher();
  const view = usePlayView();
  const ref = useRef<HTMLDivElement>(null);
  const open = L.menu === "demo";
  useDismiss(ref, open, () => L.setMenu(null));
  if (!open) return null;
  return (
    <div ref={ref} className={cn(popPanel, "scroll-y absolute top-full right-[150px] mt-[18px] grid max-h-[calc(100vh-180px)] w-[620px] grid-cols-3 gap-x-1")}>
      {GROUPS.map((g) => (
        <div key={g.title}>
          <div className={popLabel}>{g.title}</div>
          {g.items.map((d) => (
            <button
              key={d.state}
              className={cn(popItem, "h-9 text-small")}
              onClick={() => {
                L.simulate(d.state);
                L.setMenu(null);
              }}
            >
              <span className="flex-1">{d.label}</span>
              {view.key === d.state && <Check size={14} className="text-coral" />}
            </button>
          ))}
        </div>
      ))}
      <div className="col-span-3 mt-1 flex gap-1 border-t border-line pt-1">
        <button className={cn(popItem, "h-9 text-small")} onClick={() => L.setOffline(!L.offline)}>
          <span className="flex-1">Нет сети</span>
          {L.offline && <Check size={14} className="text-coral" />}
        </button>
        <button className={cn(popItem, "h-9 text-small")} onClick={() => L.checkLauncher()}>
          Обновление лаунчера
        </button>
      </div>
    </div>
  );
}
