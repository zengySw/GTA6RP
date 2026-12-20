import type { ReactNode } from "react";
import { ArrowRight, Check, CircleAlert, LoaderCircle, WifiOff } from "lucide-react";
import { TOTAL_FILES } from "../../data";
import type { PlayView } from "../../play";
import { TASK_MB, useLauncher } from "../../state";
import { cn } from "../../utils/cn";
import { fmtDec, fmtEta, fmtRu, fmtSize } from "../../utils/format";
import { Callout, Chip, Progress } from "../ui";
import { Sparkline } from "../viz";

/* Detail of a running task. The dock owns the controls (pause, cancel, retry), so this
   card has none: it is the place for numbers. Live numbers are JetBrains Mono. */

function Stat({ k, v, sub }: { k: string; v: string; sub?: string }) {
  return (
    <div className="min-w-0">
      <div className="text-cap text-mute">{k}</div>
      <div className="mt-1.5 truncate font-mono text-h2 leading-none font-medium tracking-[-.02em]">{v}</div>
      {sub && <div className="mt-1.5 truncate text-small text-mute">{sub}</div>}
    </div>
  );
}

const REASON: Record<string, { icon: ReactNode; tone: "warn" | "bad"; title: string; text: string }> = {
  "interrupt:net": { icon: <WifiOff size={18} />, tone: "warn", title: "Нет сети", text: "Скачанное сохранено. Продолжим сами, когда сеть вернётся." },
  "interrupt:cdn": { icon: <CircleAlert size={18} />, tone: "warn", title: "Сервер обновлений не отвечает", text: "Повторим через 30 с. Скачанное сохранено." },
  "interrupt:disk": { icon: <CircleAlert size={18} />, tone: "bad", title: "Не хватает места на диске D:", text: "Нужно ещё 6,2 ГБ. Очистите кэш или перенесите клиент на другой диск." },
  "interrupt:signature": { icon: <CircleAlert size={18} />, tone: "bad", title: "Файлы не прошли проверку подлинности", text: "Подпись манифеста не совпала. Загрузка остановлена, ничего не установлено." },
};

function Steps({ progress }: { progress: number }) {
  const steps = ["Распаковка архивов", "Запись файлов на диск", "Проверка результата"];
  const now = progress < 0.4 ? 0 : progress < 0.8 ? 1 : 2;
  return (
    <ol className="mt-6 grid grid-cols-3 gap-4 border-t border-line pt-5">
      {steps.map((s, i) => (
        <li key={s} className={cn("flex items-center gap-2.5 text-body", i > now ? "text-mute" : "text-fg")}>
          {i < now ? <Check size={16} className="text-ok" /> : i === now ? <LoaderCircle size={16} className="animate-spin text-coral" /> : <span className="mx-[5px] h-1.5 w-1.5 rounded-full bg-white/25" />}
          {s}
        </li>
      ))}
    </ol>
  );
}

export function ActiveTask({ view }: { view: PlayView }) {
  const L = useLauncher();
  const pct = typeof view.progress === "number" ? view.progress : 0;
  const isMove = L.phase === "moving";
  const size = isMove ? TASK_MB.move : TASK_MB[L.task];
  const done = pct * size;
  const downloading = L.phase === "downloading";
  const live = view.key === "downloading";
  const reason = REASON[view.key];
  const tone = view.key === "paused" ? "neutral" : reason ? reason.tone : "brand";

  return (
    <>
      <div className="flex items-start justify-between gap-6">
        <div className="min-w-0">
          <Chip tone={tone}>{view.label}</Chip>
          <h2 className="mt-3 text-h2 font-semibold">{downloading ? { install: "Установка DreamRP", update: `Обновление ${L.latestVersion}`, repair: "Восстановление файлов" }[L.task] : view.title}</h2>
          <p className="mt-1.5 text-body text-mute">{downloading ? `${fmtSize(done)} из ${fmtSize(size)} · ${live ? fmtEta((size - done) / Math.max(L.speed, 1)) : "загрузка стоит"}` : view.detail}</p>
        </div>
      </div>
      <div className="mt-5 flex items-center gap-4">
        <Progress value={pct} tone={tone === "brand" ? "brand" : tone} className="flex-1" />
        <span className="w-12 shrink-0 text-right font-mono text-body font-medium">{Math.round(pct * 100)}%</span>
      </div>
      {reason && (
        <Callout className="mt-5" icon={reason.icon} tone={reason.tone} title={reason.title}>
          {reason.text}
        </Callout>
      )}
      {downloading && (
        <>
          <div className="mt-6 grid grid-cols-4 gap-6 border-t border-line pt-5">
            <Stat k="Скорость" v={live ? `${fmtDec(L.speed)}` : "—"} sub="МБ/с" />
            <Stat k="Скачано" v={fmtSize(done)} sub={`из ${fmtSize(size)}`} />
            <Stat k="Осталось" v={live ? fmtEta((size - done) / Math.max(L.speed, 1)).replace("≈ ", "") : "—"} sub={live ? "при текущей скорости" : "на паузе"} />
            <Stat k="Файлы" v={fmtRu(Math.floor(pct * TOTAL_FILES))} sub={`из ${fmtRu(TOTAL_FILES)}`} />
          </div>
          <div className="mt-5">
            <Sparkline data={L.speedHistory} height={44} muted={!live} />
          </div>
        </>
      )}
      {L.phase === "verifying" && (
        <div className="mt-6 grid grid-cols-4 gap-6 border-t border-line pt-5">
          <Stat k="Проверено" v={fmtRu(Math.floor(pct * TOTAL_FILES))} sub={`из ${fmtRu(TOTAL_FILES)} файлов`} />
          <Stat k="Совпало" v={fmtRu(Math.floor(pct * TOTAL_FILES))} sub="с манифестом" />
          <Stat k="Проблемы" v="0" sub="пока не найдено" />
          <Stat k="Осталось" v={fmtEta((1 - pct) * 110).replace("≈ ", "")} sub="на этом диске" />
        </div>
      )}
      {L.phase === "installing" && <Steps progress={pct} />}
      {isMove && (
        <div className="mt-6 flex items-center gap-4 border-t border-line pt-5 font-mono text-small">
          <span className="truncate text-mute">{L.settings.installPath}</span>
          <ArrowRight size={16} className="shrink-0 text-coral" />
          <span className="truncate text-fg">{L.movingTo}</span>
        </div>
      )}
    </>
  );
}
