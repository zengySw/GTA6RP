import { useRef } from "react";
import { ArrowRight, Check, ChevronUp, Hourglass, Lock, UserRound, Wrench } from "lucide-react";
import { characterOn, type GameServer } from "../data";
import { useLauncher } from "../state";
import { cn } from "../utils/cn";
import { fmtRu, players } from "../utils/format";
import { Thumb } from "./Photo";
import { Dot, Notice, popLabel, popPanel, useDismiss } from "./ui";
import { SignalBars } from "./viz";

export const serverTone = (s: GameServer) => (s.status === "maintenance" ? "neutral" : s.status === "busy" ? "warn" : "ok");

/** One-line live status for a server, always in words (never colour only). */
export function serverStatusText(s: GameServer, offline?: boolean) {
  if (offline) return "Нет связи с сервером";
  if (s.status === "maintenance") return `Техработы до ${s.back}`;
  if (s.queue) return `Очередь ${s.queue} · ${s.ping} мс`;
  return `${fmtRu(s.online)} ${players(s.online)} · ${s.ping} мс`;
}

function PickerRow({ s, locked }: { s: GameServer; locked: boolean }) {
  const L = useLauncher();
  const down = s.status === "maintenance";
  const active = s.id === L.selected.id;
  const ch = characterOn(s.id);
  const pending = L.pending.includes(s.id);
  const disabled = locked || down || pending;
  return (
    <button
      disabled={disabled}
      onClick={() => {
        L.setMenu(null);
        if (s.whitelist) return L.openModal({ type: "whitelist", id: s.id });
        L.selectServer(s.id);
      }}
      className={cn("flex h-[56px] w-full items-center gap-3 rounded-thumb px-2 text-left transition-colors disabled:pointer-events-none", active ? "bg-white/[.06]" : "hover:bg-white/[.05]", disabled && !active && "opacity-55")}
    >
      <Thumb shot={s.photo} width={40} dim={down} />
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-1.5 text-body leading-tight font-medium">
          {s.name}
          {s.whitelist && <Lock size={12} className="text-mute" aria-label="По заявке" />}
        </span>
        <span className="mt-0.5 flex items-center gap-1.5 truncate text-cap text-mute">
          {ch ? (
            <>
              <UserRound size={12} className="shrink-0 text-coral" />
              <span className="truncate text-fg-2">
                {ch.name} · ур. {ch.level}
              </span>
            </>
          ) : (
            s.mode
          )}
        </span>
      </span>
      <span className={cn("shrink-0 text-right text-small", down ? "text-mute" : s.queue ? "text-warn" : "text-mute")}>
        {down ? (
          <span className="flex items-center gap-1.5">
            <Wrench size={12} /> до {s.back}
          </span>
        ) : pending ? (
          <span className="flex items-center gap-1.5 text-info">
            <Hourglass size={12} /> заявка
          </span>
        ) : s.queue ? (
          `очередь ${s.queue}`
        ) : (
          fmtRu(s.online)
        )}
      </span>
      <span className="flex w-5 shrink-0 justify-center">{active ? <Check size={16} className="text-coral" aria-label="Выбран" /> : <SignalBars ping={s.ping} />}</span>
    </button>
  );
}

/** Dock-left server selector. Opens upward. Locked only while the game starts or runs. */
export function ServerPicker() {
  const { servers, selected, go, menu, setMenu, offline, serverLocked } = useLauncher();
  const ref = useRef<HTMLDivElement>(null);
  const open = menu === "server";
  useDismiss(ref, open, () => setMenu(null));
  const tone = offline ? "neutral" : serverTone(selected);

  return (
    <div ref={ref} className="relative w-[272px] shrink-0 max-[1180px]:w-[224px]">
      <button
        onClick={() => setMenu(open ? null : "server")}
        className={cn("group flex h-14 w-full items-center gap-3 rounded-ctl pr-3 pl-1.5 text-left transition-colors", open ? "bg-white/[.07]" : "hover:bg-white/[.05]")}
        aria-label={`Сервер: ${selected.name}. Сменить`}
      >
        <Thumb shot={selected.photo} width={44} dim={selected.status === "maintenance"} />
        <span className="min-w-0 flex-1">
          <span className="flex items-center gap-1.5 text-ui leading-tight font-semibold">
            <span className="truncate">{selected.name}</span>
            <ChevronUp size={15} className={cn("shrink-0 text-mute transition-transform", !open && "rotate-180")} />
          </span>
          <span className="mt-1 flex items-center gap-2 text-small leading-none text-mute">
            <Dot tone={tone} size={6} />
            <span className="truncate">{serverStatusText(selected, offline)}</span>
          </span>
        </span>
      </button>

      {open && (
        <div className={cn(popPanel, "absolute bottom-full left-0 mb-[26px] w-[400px]")}>
          <div className={popLabel}>Выбор сервера</div>
          {serverLocked && (
            <Notice icon={<Lock size={14} />} tone="neutral" className="mx-3 mb-2 text-mute">
              Сменить сервер можно после выхода из игры.
            </Notice>
          )}
          {servers.map((s) => (
            <PickerRow key={s.id} s={s} locked={serverLocked} />
          ))}
          <div className="my-1 h-px bg-line" />
          <button onClick={() => go("servers")} className="flex h-10 w-full items-center justify-between rounded-thumb px-3 text-body text-fg-2 transition-colors hover:bg-white/[.05] hover:text-fg">
            Все серверы и подробности <ArrowRight size={16} />
          </button>
        </div>
      )}
    </div>
  );
}
