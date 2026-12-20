import { useState } from "react";
import { ChevronDown, CircleCheck, Download, LoaderCircle, TriangleAlert } from "lucide-react";
import { DAMAGED, PACKAGES, PATCHED, TOTAL_FILES, TOTAL_SIZE } from "../../data";
import { SNAP } from "../../snapshot";
import { useLauncher } from "../../state";
import { cn } from "../../utils/cn";
import { fmtDec, fmtRu } from "../../utils/format";
import { Progress, card } from "../ui";

/* Neutral shades for the size bar: sizes are information, not status. */
const SHADES = ["rgb(255 255 255 / .62)", "rgb(255 255 255 / .42)", "rgb(255 255 255 / .28)", "rgb(255 255 255 / .18)", "rgb(255 255 255 / .1)"];

type PkgState = "ok" | "active" | "wait" | "patch" | "bad";
const LABEL: Record<PkgState, string> = { ok: "Готов", active: "", wait: "В очереди", patch: "Есть обновление", bad: "Повреждён" };
const COLOR: Record<PkgState, string> = { ok: "text-ok", active: "text-coral", wait: "text-mute", patch: "text-warn", bad: "text-warn" };

/* Client packages behind a disclosure. Opens by itself while files are being checked or
   repaired, because that is when per-package state matters. Hidden before install. */
export function Packages({ className }: { className?: string }) {
  const L = useLauncher();
  const { phase, progress } = L;
  const installing = (phase === "downloading" || phase === "installing") && L.task === "install";
  const auto = phase === "verifying" || phase === "repair" || phase === "update" || installing || (phase === "downloading" && L.task === "repair");
  const [open, setOpen] = useState(SNAP.packagesOpen);
  const shown = open || auto;
  const transferring = phase === "downloading" || phase === "installing";

  let acc = 0;
  let accSize = 0;
  const rows = PACKAGES.map((c) => {
    const start = acc / TOTAL_FILES;
    acc += c.files;
    const end = acc / TOTAL_FILES;
    const sStart = accSize / TOTAL_SIZE;
    accSize += c.size;
    const sEnd = accSize / TOTAL_SIZE;
    let state: PkgState = "ok";
    if (installing && phase === "downloading") state = progress >= sEnd ? "ok" : progress >= sStart ? "active" : "wait";
    else if (phase === "verifying") state = progress >= end ? "ok" : progress >= start ? "active" : "wait";
    else if (phase === "repair" && DAMAGED.includes(c.id)) state = "bad";
    else if (transferring && (L.task === "update" ? PATCHED : DAMAGED).includes(c.id)) state = "active";
    else if (phase === "update" && PATCHED.includes(c.id)) state = "patch";
    const local = phase === "verifying" ? Math.min(1, Math.max(0, (progress - start) / (end - start))) : 0;
    return { ...c, state, local };
  });

  return (
    <section className={cn(card, "flex flex-col", className)}>
      <button type="button" aria-expanded={shown} onClick={() => setOpen(!open)} disabled={auto} className="flex min-h-14 w-full items-center gap-4 px-6 text-left">
        <span className="text-h3 font-semibold">Пакеты клиента</span>
        <span className="min-w-0 flex-1 truncate text-small text-mute">
          {PACKAGES.length} пакетов · {fmtDec(TOTAL_SIZE)} ГБ · <span className="font-mono">{L.settings.installPath}</span>
        </span>
        {!auto && (
          <span className="flex items-center gap-1.5 text-small font-medium text-fg-2">
            {shown ? "Скрыть" : "Показать"}
            <ChevronDown size={16} className={cn("transition-transform", shown && "rotate-180")} />
          </span>
        )}
      </button>
      {!shown && (
        <div className="px-6 pb-5">
          <div className="flex h-2 w-full gap-[3px] overflow-hidden rounded-full">
            {PACKAGES.map((p, i) => (
              <span key={p.id} className="h-full first:rounded-l-[4px] last:rounded-r-[4px]" style={{ width: `${(p.size / TOTAL_SIZE) * 100}%`, background: SHADES[i] }} />
            ))}
          </div>
          <div className="mt-3 flex flex-wrap gap-x-5 gap-y-1 text-small text-mute">
            {PACKAGES.map((p, i) => (
              <span key={p.id} className="flex items-center gap-2">
                <span className="h-2 w-2 rounded-full" style={{ background: SHADES[i] }} />
                {p.name} <span className="text-fg-2">{fmtDec(p.size)} ГБ</span>
              </span>
            ))}
          </div>
        </div>
      )}
      {shown && (
        <ul className="divide-y divide-line border-t border-line px-6">
          {rows.map((c) => (
            <li key={c.id} className="flex h-12 items-center gap-4 text-body">
              <span className="flex w-5 shrink-0 justify-center">
                {c.state === "ok" && <CircleCheck size={17} className="text-ok" />}
                {c.state === "active" && <LoaderCircle size={17} className="animate-spin text-coral" />}
                {c.state === "wait" && <span className="h-2 w-2 rounded-full bg-white/20" />}
                {c.state === "patch" && <Download size={16} className="text-warn" />}
                {c.state === "bad" && <TriangleAlert size={16} className="text-warn" />}
              </span>
              <span className="min-w-0 flex-1 truncate font-medium">{c.name}</span>
              {c.state === "active" && phase === "verifying" && <Progress value={c.local} height={3} className="w-24 max-[1180px]:hidden" />}
              <span className="w-28 text-right text-small text-mute max-[1180px]:hidden">{fmtRu(c.files)} файлов</span>
              <span className="w-16 text-right text-small text-mute">{fmtDec(c.size)} ГБ</span>
              <span className={cn("w-[120px] text-right text-small", COLOR[c.state])}>{c.state === "active" ? (phase === "verifying" ? "Проверяем" : phase === "installing" ? "Записываем" : "Скачиваем") : LABEL[c.state]}</span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
