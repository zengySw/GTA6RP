import type { ReactNode } from "react";
import { ArrowUpCircle, WifiOff } from "lucide-react";
import { LAUNCHER, SEASON } from "../data";
import { useLauncher } from "../state";
import { TONE_HEX, alpha, type Tone } from "../tokens";
import { Button } from "./ui";

/* Window-wide banners under the top bar. Informative; the dock keeps the actions. */
function Banner({ tone, icon, children, actions }: { tone: Tone; icon: ReactNode; children: ReactNode; actions?: ReactNode }) {
  const c = TONE_HEX[tone];
  return (
    <div className="px-gutter flex h-11 shrink-0 items-center gap-3 border-b text-small" style={{ background: alpha(c, 0.08), borderColor: alpha(c, 0.2) }} role="status">
      <span className="shrink-0" style={{ color: c }}>
        {icon}
      </span>
      <span className="min-w-0 flex-1 truncate text-fg-2">{children}</span>
      {actions}
    </div>
  );
}

export function OfflineBanner() {
  return (
    <Banner tone="warn" icon={<WifiOff size={16} />}>
      <span className="font-medium text-fg">Нет подключения к интернету.</span> Новости и серверы — по данным на {SEASON.syncedAt}. Как только сеть вернётся, всё обновится само.
    </Banner>
  );
}

/** Launcher self-update (PLAN.md §2): downloaded in the background, applied on restart. */
export function LauncherUpdateBanner() {
  const L = useLauncher();
  return (
    <Banner
      tone="info"
      icon={<ArrowUpCircle size={16} />}
      actions={
        <span className="flex shrink-0 items-center gap-1.5">
          <Button size="sm" variant="ghost" onClick={L.postponeLauncher}>
            Позже
          </Button>
          <Button size="sm" onClick={L.restartLauncher}>
            Перезапустить
          </Button>
        </span>
      }
    >
      <span className="font-medium text-fg">Готов лаунчер {LAUNCHER.next}.</span> {LAUNCHER.nextNotes}. Перезапуск займёт пару секунд{L.busy ? ", загрузка продолжится с того же места" : ""}.
    </Banner>
  );
}
