import { useState } from "react";
import { AppWindow, Ban, CircleAlert, FolderSearch } from "lucide-react";
import { INSTALL_PATH } from "../../data";
import { SNAP } from "../../snapshot";
import type { PickResult } from "../../types";
import { cn } from "../../utils/cn";
import { Chip } from "../ui";

/* Folder choice for Install and Move. Known drives are listed; the last row opens the
   native Windows folder dialog (in Slint: rfd / IFileOpenDialog). The returned path is
   validated by the launcher before it can be chosen: free space, write access, and not
   inside Program Files. */

export const NEED_GB = 40.5;

interface Place {
  path: string;
  kind: string;
  free: number;
  reason?: string;
}

const PLACES: Place[] = [
  { path: INSTALL_PATH, kind: "NVMe SSD", free: 412 },
  { path: "E:\\Library\\DreamRP", kind: "HDD · загрузка серверов медленнее", free: 1240 },
  { path: "C:\\Games\\DreamRP", kind: "NVMe SSD · системный", free: 38, reason: "Мало места: свободно 38 ГБ, нужно 40,5 ГБ" },
];

/** What the system dialog «returns» for each demo validation result. */
const PICKED: Record<PickResult, Place> = {
  ok: { path: "F:\\Games\\DreamRP", kind: "NVMe SSD", free: 812 },
  nospace: { path: "G:\\DreamRP", kind: "USB-накопитель", free: 12, reason: "Не хватит места: нужно 40,5 ГБ, свободно 12 ГБ" },
  readonly: { path: "C:\\Program Files\\DreamRP", kind: "NVMe SSD · системный", free: 38, reason: "Нет прав на запись. Выберите папку вне Program Files" },
};

const freeLabel = (gb: number) => (gb >= 1000 ? `${(gb / 1000).toFixed(2).replace(".", ",")} ТБ` : `${gb} ГБ`);

function Radio({ on }: { on: boolean }) {
  return <span className={cn("flex h-5 w-5 shrink-0 items-center justify-center rounded-full border-2", on ? "border-coral" : "border-white/25")}>{on && <span className="h-2.5 w-2.5 rounded-full bg-coral" />}</span>;
}

function PlaceRow({ p, active, tag, onPick }: { p: Place; active: boolean; tag?: string; onPick: () => void }) {
  const blocked = !!p.reason;
  return (
    <button
      type="button"
      disabled={blocked}
      onClick={onPick}
      className={cn("flex w-full items-center gap-4 rounded-ctl border px-4 py-3.5 text-left transition-colors", active ? "border-coral/60 bg-coral/[.07]" : "border-line bg-night-800 hover:border-line-strong", blocked && "border-line bg-night-850")}
    >
      {blocked ? <Ban size={20} className="shrink-0 text-disabled" aria-label="Недоступно" /> : <Radio on={active} />}
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-2">
          <span className={cn("truncate font-mono text-small", blocked ? "text-mute" : "text-fg")}>{p.path}</span>
          {tag && <Chip tone={tag === "Рекомендуем" ? "ok" : "neutral"}>{tag}</Chip>}
        </span>
        <span className={cn("mt-1 block text-small", blocked ? "text-bad" : "text-mute")}>{p.reason ?? p.kind}</span>
      </span>
      <span className={cn("shrink-0 text-right", blocked && "opacity-60")}>
        <span className="block text-body font-medium">{freeLabel(p.free)}</span>
        <span className="block text-cap text-mute">свободно</span>
      </span>
    </button>
  );
}

/** Row that opens the native folder dialog. «…» is the Windows convention for «opens a dialog». */
function BrowseRow({ picked, onBrowse, onPick, active }: { picked: Place | null; onBrowse: () => void; onPick: () => void; active: boolean }) {
  if (picked)
    return (
      <div className="space-y-2">
        <PlaceRow p={picked} active={active} tag="Своя папка" onPick={onPick} />
        <button type="button" onClick={onBrowse} className="flex min-h-8 items-center gap-2 rounded-inner px-2 text-small font-medium text-fg-2 hover:bg-white/[.05] hover:text-fg">
          <FolderSearch size={15} /> Выбрать другую папку…
        </button>
      </div>
    );
  return (
    <button type="button" onClick={onBrowse} className="flex w-full items-center gap-4 rounded-ctl border border-line-strong bg-night-850 px-4 py-3.5 text-left transition-colors hover:bg-night-800">
      <span className="flex h-5 w-5 shrink-0 items-center justify-center text-coral">
        <FolderSearch size={19} />
      </span>
      <span className="min-w-0 flex-1">
        <span className="block text-body font-medium">Выбрать другую папку…</span>
        <span className="mt-0.5 block text-small text-mute">Откроется окно выбора папки Windows</span>
      </span>
      <AppWindow size={18} className="shrink-0 text-mute" aria-hidden />
    </button>
  );
}

export function useFolderChoice(initial: string | null) {
  const [choice, setChoice] = useState<string | null>(SNAP.pick ? PICKED[SNAP.pick].path : initial);
  const [picked, setPicked] = useState<Place | null>(SNAP.pick ? PICKED[SNAP.pick] : null);
  const valid = choice !== null && !(picked && picked.path === choice && picked.reason);
  return { choice, setChoice, picked, setPicked, valid };
}

export function FolderPicker({ state, currentTag, current }: { state: ReturnType<typeof useFolderChoice>; currentTag: string; current: string }) {
  const { choice, setChoice, picked, setPicked } = state;
  const browse = () => {
    /* Prototype: the system dialog returns a fixed folder; the launcher validates it. */
    const order: PickResult[] = ["ok", "nospace", "readonly"];
    const next = picked ? order[(order.findIndex((k) => PICKED[k].path === picked.path) + 1) % order.length] : "ok";
    setPicked(PICKED[next]);
    setChoice(PICKED[next].path);
  };
  return (
    <div className="mt-6 space-y-2" role="radiogroup" aria-label="Папка для клиента">
      {PLACES.map((p) => (
        <PlaceRow key={p.path} p={p} active={choice === p.path} tag={p.path === current ? currentTag : undefined} onPick={() => setChoice(p.path)} />
      ))}
      <BrowseRow picked={picked} active={!!picked && choice === picked.path} onBrowse={browse} onPick={() => picked && setChoice(picked.path)} />
      {picked?.reason && choice === picked.path && (
        <p className="flex items-center gap-2 px-1 pt-1 text-small text-mute">
          <CircleAlert size={14} className="shrink-0 text-bad" /> Эту папку выбрать нельзя — выберите другую.
        </p>
      )}
    </div>
  );
}
