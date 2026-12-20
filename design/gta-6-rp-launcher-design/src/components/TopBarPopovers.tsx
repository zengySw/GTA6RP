import { useRef, type ReactNode } from "react";
import { ArrowRight, Bell, CalendarClock, Download, LifeBuoy, Newspaper } from "lucide-react";
import { useLauncher } from "../state";
import { TONE_HEX, alpha, type Tone } from "../tokens";
import type { Menu } from "../types";
import { cn } from "../utils/cn";
import { Dot, TextLink, popPanel, useDismiss } from "./ui";

/** Popover anchored in the top bar, 8px below the bar edge. Open state lives in context
    so snapshots can open it. */
export function BarPopover({ id, trigger, children, className }: { id: Exclude<Menu, null>; trigger: (open: boolean, toggle: () => void) => ReactNode; children: ReactNode; className?: string }) {
  const { menu, setMenu } = useLauncher();
  const ref = useRef<HTMLDivElement>(null);
  const open = menu === id;
  useDismiss(ref, open, () => setMenu(null));
  return (
    <div ref={ref} className="relative flex items-center">
      {trigger(open, () => setMenu(open ? null : id))}
      {open && <div className={cn(popPanel, "absolute top-full right-0 mt-[18px]", className)}>{children}</div>}
    </div>
  );
}

const SERVICES: { name: string; state: string; tone: Tone }[] = [
  { name: "Вход и аккаунты", state: "Работает", tone: "ok" },
  { name: "Сервер обновлений", state: "Работает", tone: "ok" },
  { name: "Голосовой чат", state: "Работает", tone: "ok" },
  { name: "Игровые серверы", state: "5 из 6", tone: "warn" },
];

export function ServiceStatus() {
  const { offline, go } = useLauncher();
  const label = offline ? "Нет сети" : "Сервисы работают";
  return (
    <BarPopover
      id="status"
      className="w-[320px] p-2"
      trigger={(open, toggle) => (
        <button onClick={toggle} aria-label={`Состояние сервисов: ${label}`} className={cn("flex h-9 items-center gap-2 rounded-ctl px-3 text-small transition-colors", open ? "bg-white/[.08] text-fg" : "text-mute hover:bg-white/[.06] hover:text-fg")}>
          <Dot tone={offline ? "warn" : "ok"} size={7} ring />
          <span className="max-[1180px]:hidden">{label}</span>
          <span className="hidden max-[1180px]:inline">{offline ? "Нет сети" : "В норме"}</span>
        </button>
      )}
    >
      <div className="flex items-baseline justify-between px-2.5 pt-1.5 pb-2">
        <span className="text-body font-semibold">Состояние сервисов</span>
        <span className="text-cap text-mute">{offline ? "по данным на 21:04" : "12 с назад"}</span>
      </div>
      {SERVICES.map((s) => (
        <div key={s.name} className="flex h-9 items-center gap-3 px-2.5 text-body">
          <Dot tone={offline ? "neutral" : s.tone} size={7} />
          <span className="flex-1 text-fg-2">{s.name}</span>
          <span className="text-small" style={{ color: TONE_HEX[offline ? "neutral" : s.tone] }}>
            {offline ? "Нет данных" : s.state}
          </span>
        </div>
      ))}
      <div className="mx-2.5 mt-1.5 flex items-center justify-between gap-3 border-t border-line pt-2 text-small text-mute">
        <span>Ember: техработы до 18:00</span>
        <TextLink onClick={() => go("servers")} icon={<ArrowRight size={14} />}>
          Серверы
        </TextLink>
      </div>
    </BarPopover>
  );
}

export function Notifications() {
  const { go, openModal, notesRead, readAllNotes } = useLauncher();
  const items: { icon: typeof Bell; tone: Tone; title: string; meta: string; unread?: boolean; run: () => void }[] = [
    { icon: CalendarClock, tone: "brand", title: "Ocean Drive Sprint — сегодня в 21:00", meta: "Ивент · 20 мин назад", unread: true, run: () => openModal({ type: "article", id: "neon-tide" }) },
    { icon: Newspaper, tone: "info", title: "Клуб Flamingo Noir открывает двери", meta: "Новости · 12 ноября", unread: true, run: () => openModal({ type: "article", id: "flamingo" }) },
    { icon: LifeBuoy, tone: "ok", title: "Ответ по обращению №4821", meta: "Поддержка · вчера", run: () => go("support") },
    { icon: Download, tone: "neutral", title: "Клиент 1.4.3 установлен", meta: "Загрузки · 12 ноября", run: () => go("downloads") },
  ];
  const unreadCount = notesRead ? 0 : items.filter((n) => n.unread).length;
  return (
    <BarPopover
      id="notifications"
      className="w-[380px] p-2"
      trigger={(open, toggle) => (
        <button aria-label={unreadCount ? `Уведомления: ${unreadCount} новых` : "Уведомления"} title="Уведомления" onClick={toggle} className={cn("relative flex h-9 w-9 items-center justify-center rounded-ctl transition-colors", open ? "bg-white/[.08] text-fg" : "text-mute hover:bg-white/[.06] hover:text-fg")}>
          <Bell size={18} strokeWidth={1.8} />
          {unreadCount > 0 && <span className="absolute top-[7px] right-[8px] h-2 w-2 rounded-full bg-coral ring-2 ring-night-950" />}
        </button>
      )}
    >
      <div className="flex items-center justify-between px-2.5 pt-1 pb-1">
        <span className="text-body font-semibold">Уведомления</span>
        {unreadCount > 0 ? (
          <TextLink tone="mute" onClick={readAllNotes}>
            Прочитать все
          </TextLink>
        ) : (
          <span className="flex min-h-8 items-center text-small text-mute">Всё прочитано</span>
        )}
      </div>
      {items.map((n) => {
        const unread = n.unread && !notesRead;
        return (
          <button key={n.title} onClick={n.run} className="flex w-full items-start gap-3 rounded-thumb p-2.5 text-left transition-colors hover:bg-white/[.05]">
            <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-thumb" style={{ background: alpha(TONE_HEX[n.tone], 0.12), color: TONE_HEX[n.tone] }}>
              <n.icon size={17} strokeWidth={1.8} />
            </span>
            <span className="min-w-0 flex-1">
              <span className={cn("block truncate text-body", unread ? "font-medium text-fg" : "text-fg-2")}>{n.title}</span>
              <span className="block text-small text-mute">{n.meta}</span>
            </span>
            {unread && <span className="mt-2 h-1.5 w-1.5 shrink-0 rounded-full bg-coral" aria-label="Не прочитано" />}
          </button>
        );
      })}
    </BarPopover>
  );
}
