import { useRef } from "react";
import { ArrowLeftRight, Ellipsis, FolderOpen, RefreshCw, ShieldCheck, Square, Stethoscope } from "lucide-react";
import { usePlayView, type PlayAction, type PlayView } from "../play";
import { useLauncher } from "../state";
import { AFTERGLOW, C, TONE_HEX, alpha } from "../tokens";
import { cn } from "../utils/cn";
import { ServerPicker } from "./ServerPicker";
import { Button, Dot, IconButton, popItem, popPanel, useDismiss } from "./ui";

/* The Play Dock: one persistent place for the play control on every page.
   Fixed geometry so nothing shifts between states: picker 272 · state text (flex) ·
   meter 96 · secondary slot 192 · ⋯ 48 · primary 288 (under 1180px: 224 / 72 / 156 / 248).
   Its top edge is the horizon line: hairline at rest, 2px progress while working. */

const HORIZON_FILL = { brand: AFTERGLOW, paused: "rgb(255 255 255 / .35)", warn: C.warn, bad: C.bad } as const;

function HorizonLine({ view }: { view: PlayView }) {
  const tinted = view.progress === null && (view.tone === "warn" || view.tone === "bad" || view.key === "running");
  return (
    <div className="absolute inset-x-0 top-0 h-[2px] overflow-hidden" aria-hidden>
      <div className="absolute inset-x-0 top-0 h-px" style={{ background: tinted ? alpha(TONE_HEX[view.tone], 0.55) : "rgb(255 255 255 / .08)" }} />
      {typeof view.progress === "number" && (
        <div className="absolute inset-y-0 left-0 transition-[width] duration-300 ease-out" style={{ width: `${view.progress * 100}%`, background: HORIZON_FILL[view.horizon] }} />
      )}
      {view.progress === "scan" && <div className="animate-scan absolute inset-y-0 left-0 w-[28%]" style={{ background: AFTERGLOW }} />}
    </div>
  );
}

function Meter({ view }: { view: PlayView }) {
  const m = view.meter;
  return (
    <div className="flex w-[96px] shrink-0 flex-col items-end justify-center max-[1180px]:w-[72px]" aria-live="off">
      {m &&
        (m.unit === "%" ? (
          <span className="font-mono text-title leading-none font-medium tracking-[-.04em]">
            {m.value}
            <span className="ml-0.5 text-ui text-mute">%</span>
          </span>
        ) : (
          <>
            <span className="text-cap text-mute">{m.unit}</span>
            <span className={cn("mt-1 font-mono leading-none font-medium", m.value.length > 3 ? "text-h2" : "text-title")}>{m.value}</span>
          </>
        ))}
    </div>
  );
}

function StateText({ view }: { view: PlayView }) {
  return (
    <div className="flex min-w-0 flex-1 items-center gap-4">
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2.5 text-ui leading-tight font-semibold">
          {view.progress === null && <Dot tone={view.tone} size={8} ring />}
          <span className="truncate">{view.title}</span>
        </div>
        <div className="mt-1.5 truncate text-small text-mute">{view.detail}</div>
      </div>
      <Meter view={view} />
    </div>
  );
}

function LaunchOptions() {
  const L = useLauncher();
  const ref = useRef<HTMLDivElement>(null);
  const open = L.menu === "launch";
  useDismiss(ref, open, () => L.setMenu(null));
  const installed = L.installedVersion !== "";
  const idle = !L.busy && L.phase !== "running" && installed;
  const items = [
    { icon: ShieldCheck, label: "Проверить файлы", run: L.verify, disabled: !idle },
    { icon: RefreshCw, label: "Проверить обновления", run: L.checkUpdates, disabled: !idle },
    { icon: FolderOpen, label: "Открыть папку клиента", run: () => L.notify({ tone: "info", title: "Открываем папку", text: L.settings.installPath }), disabled: !installed },
    { icon: ArrowLeftRight, label: "Переместить клиент…", run: () => L.openModal({ type: "move" }), disabled: !idle },
    ...(L.page === "diagnostics" ? [] : [{ icon: Stethoscope, label: "Диагностика", run: () => L.go("diagnostics"), disabled: false }]),
  ];
  return (
    <div ref={ref} className="relative">
      <IconButton label="Ещё действия" size={48} onClick={() => L.setMenu(open ? null : "launch")} className={cn(open && "bg-night-600 text-fg")}>
        <Ellipsis size={20} />
      </IconButton>
      {open && (
        <div className={cn(popPanel, "absolute right-0 bottom-full mb-[30px] w-[264px]")}>
          {items.map((o) => (
            <button
              key={o.label}
              disabled={o.disabled}
              className={cn(popItem, "disabled:opacity-40")}
              onClick={() => {
                L.setMenu(null);
                o.run();
              }}
            >
              <o.icon size={17} strokeWidth={1.8} className="text-mute" />
              {o.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

const PRIMARY_BOX = "relative flex h-14 w-[288px] shrink-0 items-center justify-center gap-3 overflow-hidden rounded-l-[14px] rounded-r-[28px] pr-8 pl-7 max-[1180px]:w-[248px] max-[1180px]:gap-2.5 max-[1180px]:pr-6 max-[1180px]:pl-5";

function PrimaryLabel({ text }: { text: string }) {
  return <span className="font-display text-lead leading-none font-semibold tracking-[.02em] whitespace-nowrap uppercase max-[1180px]:text-ui">{text}</span>;
}

function PrimaryButton({ view }: { view: PlayView }) {
  const p = view.primary;
  const Icon = p.icon;
  if (p.kind === "brand")
    return (
      <button onClick={p.run} className={cn(PRIMARY_BOX, "bg-afterglow hover:bg-afterglow-hi text-on-glow shadow-[0_14px_36px_-14px_rgba(255,106,89,.85)] transition-transform duration-150 active:scale-[.985]")}>
        <Icon size={20} strokeWidth={2.4} fill={p.label === "Играть" || p.label === "Продолжить" ? "currentColor" : "none"} className="shrink-0" />
        <PrimaryLabel text={p.label} />
      </button>
    );
  if (p.kind === "live")
    return (
      <div className={cn(PRIMARY_BOX, "text-ok")} role="status">
        <Dot tone="ok" size={10} ring />
        <PrimaryLabel text={p.label} />
      </div>
    );
  return (
    <button
      onMouseDown={(e) => e.stopPropagation()}
      onClick={p.run}
      disabled={p.disabled}
      className={cn(PRIMARY_BOX, "border border-line-strong bg-night-700 text-fg transition-[background,transform] duration-150 hover:bg-night-600 active:scale-[.985] disabled:pointer-events-none")}
    >
      <Icon size={19} strokeWidth={2.2} className={cn("shrink-0", p.kind === "busy" && "animate-spin text-coral")} fill={p.label === "Пауза" ? "currentColor" : "none"} />
      <span className={cn(p.kind === "busy" && "text-fg-2")}>
        <PrimaryLabel text={p.label} />
      </span>
    </button>
  );
}

function Secondary({ a }: { a: PlayAction }) {
  const square = a.icon === Square;
  return (
    <Button variant="ghost" size="lg" onClick={a.run} disabled={a.disabled} className="px-4 max-[1180px]:px-3" icon={square ? <Square size={11} fill="currentColor" strokeWidth={0} className="text-bad" /> : <a.icon size={17} strokeWidth={2} className="max-[1180px]:hidden" />}>
      {a.label}
    </Button>
  );
}

export function PlayDock() {
  const view = usePlayView();
  return (
    <footer className="px-gutter relative z-30 flex h-[var(--dock-h)] shrink-0 items-center gap-6 bg-night-950 max-[1180px]:gap-4" aria-label="Запуск игры">
      <HorizonLine view={view} />
      <ServerPicker />
      <div className="h-10 w-px shrink-0 bg-line" />
      <StateText view={view} />
      <div className="flex shrink-0 items-center gap-2.5 max-[1180px]:gap-2">
        {/* Fixed secondary slot: the meter and the state text never shift between states. */}
        <div className={cn("flex w-[192px] justify-end max-[1180px]:w-[156px]", !view.secondary.length && !view.meter && "hidden")}>
          {view.secondary.map((s) => (
            <Secondary key={s.label} a={s} />
          ))}
        </div>
        <LaunchOptions />
        <PrimaryButton view={view} />
      </div>
    </footer>
  );
}
