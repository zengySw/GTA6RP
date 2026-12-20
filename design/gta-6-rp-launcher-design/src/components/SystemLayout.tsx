import { useState, type ReactNode } from "react";
import { BookOpen, Download, Gamepad2, Info, LifeBuoy, MonitorCog, Bell, Stethoscope, type LucideIcon } from "lucide-react";
import { SNAP } from "../snapshot";
import { useLauncher } from "../state";
import type { Page, Section } from "../types";
import { type Tone } from "../tokens";
import { cn } from "../utils/cn";
import { IconTile, PageHeader, Toggle } from "./ui";

type RailId = Section | Exclude<Page, "home" | "servers" | "news" | "downloads" | "profile" | "settings">;

/* Section memory survives page switches (Settings ↔ Help pages remount). */
let currentSection: Section = SNAP.section ?? "game";
export function useSection(): [Section, (s: Section) => void] {
  const [s, set] = useState<Section>(currentSection);
  return [
    s,
    (v: Section) => {
      currentSection = v;
      set(v);
    },
  ];
}

const GROUPS: { title: string; items: { id: RailId; label: string; icon: LucideIcon }[] }[] = [
  {
    title: "Настройки",
    items: [
      { id: "game", label: "Игра", icon: Gamepad2 },
      { id: "downloads", label: "Загрузки", icon: Download },
      { id: "launcher", label: "Лаунчер", icon: MonitorCog },
      { id: "notifications", label: "Уведомления", icon: Bell },
    ],
  },
  {
    title: "Помощь",
    items: [
      { id: "diagnostics", label: "Диагностика", icon: Stethoscope },
      { id: "rules", label: "Правила", icon: BookOpen },
      { id: "support", label: "Поддержка", icon: LifeBuoy },
      { id: "about", label: "О лаунчере", icon: Info },
    ],
  },
];

const PAGE_IDS: RailId[] = ["diagnostics", "rules", "support", "about"];

export function SystemLayout({ active, onSection, title, sub, actions, children }: { active: RailId; onSection?: (s: Section) => void; title: string; sub?: ReactNode; actions?: ReactNode; children: ReactNode }) {
  const L = useLauncher();
  const pick = (id: RailId) => {
    if (PAGE_IDS.includes(id)) return L.go(id as Page);
    currentSection = id as Section;
    if (onSection) onSection(id as Section);
    else L.go("settings");
  };
  return (
    <div className="flex h-full">
      <nav className="w-[calc(var(--gutter)+228px)] shrink-0 border-r border-line pt-8 pr-4 pl-[var(--gutter)] max-[1180px]:w-[calc(var(--gutter)+204px)]" aria-label="Настройки и помощь">
        {GROUPS.map((g) => (
          <div key={g.title} className="mb-6">
            <div className="mb-2 px-3 text-cap font-medium text-mute">{g.title}</div>
            {g.items.map((it) => {
              const on = active === it.id;
              return (
                <button
                  key={it.id}
                  onClick={() => pick(it.id)}
                  aria-current={on ? "page" : undefined}
                  className={cn("relative flex h-10 w-full items-center gap-3 rounded-thumb px-3 text-left text-body font-medium transition-colors", on ? "bg-white/[.07] text-fg" : "text-mute hover:bg-white/[.04] hover:text-fg")}
                >
                  {on && <span className="bg-afterglow-v absolute inset-y-2.5 left-0 w-[2px] rounded-full" />}
                  <it.icon size={17} strokeWidth={1.8} className={cn("shrink-0", on && "text-coral")} />
                  <span className="truncate">{it.label}</span>
                </button>
              );
            })}
          </div>
        ))}
      </nav>
      <div className="page-scroll min-w-0 flex-1">
        <div key={active} className="mx-auto w-full max-w-[880px] animate-fade-in px-10 pt-8 pb-10 max-[1180px]:px-8">
          <PageHeader title={title} sub={sub}>
            {actions}
          </PageHeader>
          {children}
        </div>
      </div>
    </div>
  );
}

/* ───────────── Settings rows ───────────── */
export function Group({ title, children, className }: { title?: string; children: ReactNode; className?: string }) {
  return (
    <section className={cn("mt-8", className)}>
      {title && <h2 className="mb-3 text-small font-medium text-mute">{title}</h2>}
      <div className="divide-y divide-line rounded-card border border-line bg-night-850">{children}</div>
    </section>
  );
}

interface RowProps {
  icon: LucideIcon | ReactNode;
  tone?: Tone;
  title: ReactNode;
  text?: ReactNode;
  children?: ReactNode;
  /** Toggle rows: the whole row is the switch (≥ 72px hit area). */
  toggle?: { checked: boolean; onChange: (v: boolean) => void };
  className?: string;
}

function RowIcon({ icon, tone }: { icon: RowProps["icon"]; tone: Tone }) {
  const isComponent = typeof icon === "function" || (typeof icon === "object" && icon !== null && "render" in (icon as object));
  const Comp = icon as LucideIcon;
  return <IconTile tone={tone} icon={isComponent ? <Comp size={17} strokeWidth={1.9} /> : (icon as ReactNode)} />;
}

export function Row({ icon, tone = "neutral", title, text, children, toggle, className }: RowProps) {
  const body = (
    <>
      <RowIcon icon={icon} tone={tone} />
      <span className="min-w-0 flex-1">
        <span className="block text-body font-medium text-fg">{title}</span>
        {text && <span className="mt-0.5 block text-small leading-snug text-mute">{text}</span>}
      </span>
    </>
  );
  const base = "flex min-h-[72px] w-full items-center gap-4 px-5 py-4 text-left";
  if (toggle)
    return (
      <button type="button" role="switch" aria-checked={toggle.checked} onClick={() => toggle.onChange(!toggle.checked)} className={cn(base, "transition-colors first:rounded-t-card last:rounded-b-card hover:bg-white/[.025]", className)}>
        {body}
        <Toggle checked={toggle.checked} />
      </button>
    );
  return (
    <div className={cn(base, className)}>
      {body}
      {children && <div className="flex shrink-0 items-center gap-2.5">{children}</div>}
    </div>
  );
}
