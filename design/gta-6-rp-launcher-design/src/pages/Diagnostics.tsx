import { useState } from "react";
import { CircleAlert, CircleCheck, Copy, FileDown, FolderOpen, LifeBuoy, RefreshCw, ShieldCheck, TriangleAlert } from "lucide-react";
import { LAUNCHER, TOTAL_SIZE } from "../data";
import { ERROR_LOG } from "../components/modals/ErrorModals";
import { SystemLayout } from "../components/SystemLayout";
import { Button, Chip, GroupLabel, Progress, card } from "../components/ui";
import { ERROR_CODE } from "../store/boot";
import { useLauncher } from "../state";
import { TONE_HEX, alpha, type Tone } from "../tokens";
import { cn } from "../utils/cn";
import { fmtDec } from "../utils/format";

interface Check {
  name: string;
  value: string;
  note: string;
  tone: Tone;
}

function useChecks(): Check[] {
  const L = useLauncher();
  const off = L.offline;
  const failed = L.phase === "error";
  const na = (c: Check): Check => (off ? { ...c, value: "—", tone: "neutral" } : c);
  return [
    { name: "Интернет", value: off ? "Нет связи" : "18 мс", note: off ? "Проверьте кабель или Wi-Fi" : "Стабильно, без потерь", tone: off ? "bad" : "ok" },
    na({ name: "Вход DreamRP ID", value: "42 мс", note: "Сервер входа отвечает", tone: "ok" }),
    na({ name: "Сервер обновлений", value: "46 МБ/с", note: "Ближайший узел: Франкфурт", tone: "ok" }),
    na({ name: "Игровые серверы", value: "5 из 6", note: "Ember на техработах до 18:00", tone: "warn" }),
    {
      name: "Файлы клиента",
      value: L.phase === "repair" ? "3 с ошибкой" : L.installedVersion === "" ? "Нет клиента" : "В порядке",
      note: `Проверено ${L.lastVerified}`,
      tone: L.phase === "repair" ? "warn" : L.installedVersion === "" ? "neutral" : "ok",
    },
    { name: "Запуск игры", value: failed ? ERROR_CODE.code : "Без ошибок", note: failed ? `Сбой в ${ERROR_CODE.time}, клиент не ответил` : "Последний запуск — вчера", tone: failed ? "bad" : "ok" },
    { name: "Место на диске", value: "412 ГБ", note: "Свободно на диске D:", tone: "ok" },
    { name: "Лаунчер", value: L.launcherUpdate ? `${LAUNCHER.next} готов` : LAUNCHER.current, note: L.launcherUpdate ? "Применится при перезапуске" : "Последняя версия", tone: L.launcherUpdate ? "info" : "ok" },
  ];
}

/** [label, plain text, machine string rendered in mono] */
const SYSTEM = (path: string, client: string): [string, string, string?][] => [
  ["Система", "Windows 11 Pro 24H2 · x64"],
  ["Процессор", "8 ядер · 16 потоков"],
  ["Видеокарта", "12 ГБ · драйвер ", "566.36"],
  ["Память", "32 ГБ"],
  ["Лаунчер", "", `${LAUNCHER.current} (${LAUNCHER.build})`],
  ["Клиент", client ? "" : "не установлен", client || undefined],
  ["Папка клиента", "", path],
  ["Размер клиента", `${fmtDec(TOTAL_SIZE)} ГБ`],
];

const BASE_LOG: [string, "info" | "warn" | "error", string][] = [
  ["09:41:02", "info", "verify  48 211 files, 0 mismatches"],
  ["09:41:03", "info", "update  channel=stable latest=1.4.3"],
];

function LastError() {
  const L = useLauncher();
  return (
    <section className="mt-8 rounded-card border p-6" style={{ borderColor: alpha(TONE_HEX.bad, 0.3), background: alpha(TONE_HEX.bad, 0.06) }} role="alert">
      <div className="flex items-start gap-4">
        <CircleAlert size={22} className="mt-0.5 shrink-0 text-bad" />
        <div className="min-w-0 flex-1">
          <div className="text-h3 font-semibold">
            Последняя ошибка · <span className="font-mono">{ERROR_CODE.code}</span> · {ERROR_CODE.time}
          </div>
          <p className="mt-1 text-body text-fg-2">Игровой клиент не ответил за 15 секунд. Строки об этом подсвечены в журнале ниже.</p>
          <div className="mt-5 flex flex-wrap gap-2.5">
            <Button icon={<ShieldCheck size={16} />} onClick={L.verify}>
              Проверить файлы
            </Button>
            <Button variant="ghost" icon={<Copy size={15} />} onClick={() => L.notify({ tone: "success", title: "Отчёт скопирован" })}>
              Скопировать отчёт
            </Button>
            <Button variant="ghost" icon={<LifeBuoy size={16} />} onClick={() => L.openModal({ type: "support", attach: true })}>
              Написать в поддержку
            </Button>
          </div>
        </div>
      </div>
    </section>
  );
}

export function DiagnosticsPage() {
  const L = useLauncher();
  const checks = useChecks();
  const [running, setRunning] = useState(false);
  const issues = checks.filter((c) => c.tone === "warn" || c.tone === "bad");
  const failed = L.phase === "error";
  const summaryTone: Tone = checks.some((c) => c.tone === "bad") ? "bad" : issues.length ? "warn" : "ok";
  const title = L.offline ? "Нет связи с DreamRP" : failed ? "Игра не запускается" : summaryTone === "ok" ? "Всё работает" : `Почти всё в порядке · ${issues.length} ${issues.length === 1 ? "замечание" : "замечания"}`;
  const log = [...BASE_LOG, ...(failed ? ERROR_LOG : [["21:04:12", "info", "launch  session «Sunset» started"] as const]), ["21:06:40", "info", "net     servers 5/6 reachable"] as const];

  const run = () => {
    setRunning(true);
    window.setTimeout(() => {
      setRunning(false);
      L.notify({ tone: "success", title: "Проверка завершена", text: `${checks.length - issues.length} из ${checks.length} в порядке.` });
    }, 1600);
  };

  return (
    <SystemLayout active="diagnostics" title="Диагностика" sub="Связь, файлы и система. Отчёт поможет поддержке разобраться быстрее.">
      {failed && <LastError />}
      <section className={cn(card, "mt-8 overflow-hidden")}>
        <div className="flex items-center gap-4 border-b border-line px-6 py-5">
          {summaryTone === "ok" ? <CircleCheck size={22} className="text-ok" /> : <TriangleAlert size={22} style={{ color: TONE_HEX[summaryTone] }} />}
          <div className="min-w-0 flex-1">
            <div className="text-h3 font-semibold">{title}</div>
            <div className="mt-0.5 text-small text-mute">{running ? "Идёт проверка…" : "Проверено только что"}</div>
          </div>
          <Button icon={<RefreshCw size={15} className={cn(running && "animate-spin")} />} onClick={run} disabled={running}>
            {running ? "Проверяем…" : "Проверить снова"}
          </Button>
          <Button icon={<FileDown size={16} />} onClick={() => L.notify({ tone: "success", title: "Отчёт сохранён", text: "dreamrp-report.zip на рабочем столе. Личных данных в нём нет." })}>
            Сохранить отчёт
          </Button>
        </div>
        {running && <Progress value="scan" height={2} track="bg-transparent" />}
        <div className="grid grid-cols-2">
          {checks.map((c, i) => (
            <div key={c.name} className={cn("flex items-center gap-3.5 px-6 py-4", i % 2 === 0 && "border-r border-line", i < checks.length - 2 && "border-b border-line")}>
              <span className="h-2 w-2 shrink-0 rounded-full" style={{ background: TONE_HEX[c.tone] }} />
              <div className="min-w-0 flex-1">
                <div className="text-body font-medium">{c.name}</div>
                <div className="truncate text-small text-mute">{c.note}</div>
              </div>
              <span className={cn("text-body font-medium", /DR-|\d\.\d/.test(c.value) && "font-mono text-small")} style={{ color: c.tone === "ok" ? undefined : TONE_HEX[c.tone] }}>
                {c.value}
              </span>
            </div>
          ))}
        </div>
      </section>

      <GroupLabel className="mt-8">Компьютер</GroupLabel>
      <section className={cn(card, "grid grid-cols-2 gap-x-8 px-6 py-2")}>
        {SYSTEM(L.settings.installPath, L.installedVersion).map(([k, v, mono]) => (
          <div key={k} className="flex items-baseline justify-between gap-4 border-b border-line py-3 [&:nth-last-child(-n+2)]:border-b-0">
            <span className="shrink-0 text-small text-mute">{k}</span>
            <span className="selectable truncate text-right text-small text-fg">
              {v}
              {mono && <span className="font-mono text-cap">{mono}</span>}
            </span>
          </div>
        ))}
      </section>

      <GroupLabel
        className="mt-8"
        action={
          <div className="-mr-2 flex gap-1">
            <Button variant="ghost" icon={<Copy size={15} />} onClick={() => L.notify({ tone: "success", title: "Журнал скопирован" })}>
              Копировать
            </Button>
            <Button variant="ghost" icon={<FolderOpen size={15} />} onClick={() => L.notify({ tone: "info", title: "Открываем папку журналов" })}>
              Папка журналов
            </Button>
          </div>
        }
      >
        Журнал
      </GroupLabel>
      <div className="selectable overflow-hidden rounded-card border border-line bg-night-950 py-3 font-mono text-cap leading-[1.9]">
        {log.map(([t, lvl, msg]) => (
          <div key={t + msg} className={cn("flex gap-4 px-5", lvl === "error" && "bg-bad/10")}>
            <span className="text-dim">{t}</span>
            <span className={cn("w-10", lvl === "error" ? "text-bad" : lvl === "warn" ? "text-warn" : "text-mute")}>{lvl}</span>
            <span className={lvl === "error" ? "text-fg" : "text-fg-2"}>{msg}</span>
          </div>
        ))}
      </div>
      <p className="mt-3 flex items-center gap-2 text-small text-mute">
        <Chip>Без личных данных</Chip> Пароли, токены и переписка в отчёт не попадают.
      </p>
    </SystemLayout>
  );
}
