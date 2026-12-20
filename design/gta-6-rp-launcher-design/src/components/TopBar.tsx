import type { ReactNode } from "react";
import { FlaskConical, LifeBuoy, LogOut, Settings, UserRound } from "lucide-react";
import { IMG, NEWS, PROFILE } from "../data";
import { usePlayView } from "../play";
import { SNAP } from "../snapshot";
import { useLauncher } from "../state";
import type { Page } from "../types";
import { cn } from "../utils/cn";
import { Logo } from "./Brand";
import { DevMenu } from "./DevMenu";
import { BarPopover, Notifications, ServiceStatus } from "./TopBarPopovers";
import { Chip, Dot, popItem } from "./ui";

const NAV: { id: Page; label: string }[] = [
  { id: "home", label: "Главная" },
  { id: "servers", label: "Серверы" },
  { id: "news", label: "Новости" },
  { id: "downloads", label: "Загрузки" },
];
const SYSTEM_PAGES: Page[] = ["settings", "diagnostics", "about", "rules", "support"];

function DownloadsBadge() {
  const view = usePlayView();
  if (view.transfer && typeof view.progress === "number") {
    const stalled = view.key !== "downloading" && view.key !== "verifying" && view.key !== "installing" && view.key !== "moving";
    return <span className={cn("font-mono text-small font-medium", stalled ? "text-mute" : "text-coral")}>{Math.round(view.progress * 100)}%</span>;
  }
  if (view.horizon === "warn" || view.horizon === "bad") return <Dot tone={view.horizon === "bad" ? "bad" : "warn"} size={7} />;
  return null;
}

function NavTabs() {
  const { page, go, readNews } = useLauncher();
  const unread = NEWS.filter((n) => !readNews.includes(n.id)).length;
  return (
    <nav className="flex h-full items-stretch" aria-label="Разделы">
      {NAV.map((item) => {
        const active = page === item.id;
        return (
          <button
            key={item.id}
            onClick={() => go(item.id)}
            aria-current={active ? "page" : undefined}
            className={cn("relative flex items-center gap-2 px-3.5 text-ui font-medium transition-colors max-[1180px]:px-3", active ? "text-fg" : "text-mute hover:text-fg")}
          >
            {item.label}
            {item.id === "news" && unread > 0 && <span className="flex h-5 min-w-5 items-center justify-center rounded-full bg-coral/15 px-1.5 text-cap font-semibold text-coral" aria-label={`${unread} непрочитанных`}>{unread}</span>}
            {item.id === "downloads" && <DownloadsBadge />}
            <span className={cn("bg-afterglow absolute inset-x-3.5 bottom-0 h-[2px] rounded-full transition-opacity max-[1180px]:inset-x-3", active ? "opacity-100" : "opacity-0")} />
          </button>
        );
      })}
    </nav>
  );
}

function AccountMenu() {
  const L = useLauncher();
  const view = usePlayView();
  const items: { icon: typeof Settings; label: string; page: Page }[] = [
    { icon: UserRound, label: "Профиль", page: "profile" },
    { icon: Settings, label: "Настройки", page: "settings" },
    { icon: LifeBuoy, label: "Помощь и поддержка", page: "support" },
  ];
  return (
    <BarPopover
      id="account"
      className="w-[288px]"
      trigger={(open, toggle) => (
        <button onClick={toggle} aria-label="Аккаунт" className={cn("ml-1 flex h-9 items-center rounded-full p-0.5 transition-colors", open || L.page === "profile" ? "bg-white/[.08]" : "hover:bg-white/[.06]")}>
          <img src={IMG.avatar} alt="" className={cn("h-8 w-8 rounded-full object-cover ring-2", L.page === "profile" ? "ring-coral" : "ring-white/10")} />
        </button>
      )}
    >
      <button onClick={() => L.go("profile")} className="flex w-full items-center gap-3 rounded-thumb p-2.5 text-left hover:bg-white/[.05]">
        <img src={IMG.avatar} alt="" className="h-10 w-10 rounded-full object-cover" />
        <span className="min-w-0 flex-1">
          <span className="block truncate text-body font-semibold">{PROFILE.nick}</span>
          <span className="block text-small text-mute">DreamRP ID · {PROFILE.tier}</span>
        </span>
      </button>
      <div className="my-1 h-px bg-line" />
      {items.map((i) => (
        <button key={i.label} className={popItem} onClick={() => L.go(i.page)}>
          <i.icon size={17} strokeWidth={1.8} className="text-mute" />
          {i.label}
        </button>
      ))}
      {SNAP.dev && (
        <button className={popItem} onClick={() => L.setMenu("demo")}>
          <FlaskConical size={17} strokeWidth={1.8} className="text-mute" />
          <span className="flex-1">Демо-состояния</span>
          <Chip>{view.label}</Chip>
        </button>
      )}
      <div className="my-1 h-px bg-line" />
      <button className={popItem} onClick={() => L.openModal({ type: "logout" })}>
        <LogOut size={17} strokeWidth={1.8} className="text-mute" />
        Выйти
      </button>
    </BarPopover>
  );
}

/* Window caption buttons: Windows 11 proportions, 1px glyphs. */
function Caption({ onClick, label, danger, children }: { onClick: () => void; label: string; danger?: boolean; children: ReactNode }) {
  return (
    <button aria-label={label} title={label} onClick={onClick} className={cn("flex h-full w-[46px] items-center justify-center text-fg-2 transition-colors duration-100", danger ? "hover:bg-[#C42B1C] hover:text-white" : "hover:bg-white/[.07]")}>
      <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" strokeWidth="1">
        {children}
      </svg>
    </button>
  );
}

function Captions() {
  const L = useLauncher();
  /* Close honours the tray setting; it only asks when the setting is off and work is running. */
  const close = () => {
    if (L.settings.minimizeToTray) return L.notify({ tone: "info", title: "DreamRP свёрнут в трей", text: "Иконка у часов вернёт окно. Поведение крестика — в настройках." });
    if (L.busy) return L.openModal({ type: "close" });
    L.notify({ tone: "info", title: "Лаунчер закрыт", text: "В прототипе окно остаётся на месте." });
  };
  return (
    <div className="flex h-full">
      <Caption label="Свернуть" onClick={() => L.notify({ tone: "info", title: "Лаунчер свёрнут", text: "В прототипе окно остаётся на месте." })}>
        <path d="M0 5.5h10" />
      </Caption>
      <Caption label="Развернуть" onClick={() => {}}>
        <rect x=".5" y=".5" width="9" height="9" rx="1.5" />
      </Caption>
      <Caption label="Закрыть" danger onClick={close}>
        <path d="M.5.5l9 9M9.5.5l-9 9" />
      </Caption>
    </div>
  );
}

export function TopBar() {
  const L = useLauncher();
  const sys = SYSTEM_PAGES.includes(L.page);
  return (
    <header className="relative z-40 flex h-[var(--bar-h)] shrink-0 items-stretch border-b border-line bg-night-950">
      <div className="flex items-center pr-6 pl-[var(--gutter)] max-[1180px]:pr-4">
        <button onClick={() => L.signedIn && L.go("home")} aria-label="DreamRP — на главную" className="flex h-10 items-center">
          <Logo size={17} />
        </button>
      </div>
      {L.signedIn && <NavTabs />}
      <div className="flex-1" />
      {L.signedIn && (
        <div className="relative flex items-center gap-1 pr-3">
          <ServiceStatus />
          <Notifications />
          <button
            onClick={() => L.go("settings")}
            aria-label="Настройки"
            title="Настройки"
            className={cn("flex h-9 w-9 items-center justify-center rounded-ctl transition-colors", sys ? "bg-white/[.08] text-fg" : "text-mute hover:bg-white/[.06] hover:text-fg")}
          >
            <Settings size={18} strokeWidth={1.8} />
          </button>
          <AccountMenu />
          {SNAP.dev && <DevMenu />}
        </div>
      )}
      <div className="my-auto h-5 w-px bg-line-strong" />
      <Captions />
    </header>
  );
}
