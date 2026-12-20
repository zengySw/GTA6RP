import { ArrowUpCircle, ArrowUpRight, Globe, RefreshCw } from "lucide-react";
import { BRAND, LAUNCHER } from "../data";
import { Mark, Wordmark } from "../components/Brand";
import { SystemLayout } from "../components/SystemLayout";
import { BrandIcon, Button, Chip, GroupLabel, card } from "../components/ui";
import { useLauncher } from "../state";
import { cn } from "../utils/cn";

const LINKS = [
  { icon: <Globe size={18} />, label: "Сайт", sub: "Новости и форум" },
  { icon: <BrandIcon name="discord" size={18} />, label: "Discord", sub: "Сообщество и заявки" },
  { icon: <BrandIcon name="telegram" size={17} />, label: "Telegram", sub: "Анонсы" },
  { icon: <BrandIcon name="youtube" size={18} />, label: "YouTube", sub: "Трейлеры и стримы" },
];

const CREDITS = [
  ["Unbounded", "шрифт · SIL OFL 1.1"],
  ["Onest", "шрифт · SIL OFL 1.1"],
  ["JetBrains Mono", "шрифт · SIL OFL 1.1"],
  ["Lucide", "иконки · ISC"],
];

/** Placeholder for Slint's own «Made with Slint» widget (AboutSlint), required by the
    Slint royalty-free licence. Same footprint: ~240 × 64. The port renders the real widget
    here; the prototype draws no Slint logo. */
function MadeWithSlint() {
  return (
    <div className="flex h-16 w-[240px] shrink-0 items-center gap-3 rounded-ctl border border-line-strong bg-night-800 px-3" aria-label="Made with Slint">
      <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded-thumb bg-night-700 font-mono text-cap text-mute">logo</span>
      <span className="min-w-0">
        <span className="block text-body font-semibold">Made with Slint</span>
        <span className="block text-cap text-mute">виджет AboutSlint</span>
      </span>
    </div>
  );
}

function VersionCard() {
  const L = useLauncher();
  return (
    <section className={cn(card, "mt-8 overflow-hidden")}>
      <div className="flex items-center gap-6 p-7">
        <Mark size={64} />
        <div className="min-w-0 flex-1">
          <Wordmark size={28} />
          <div className="mt-3 flex flex-wrap items-center gap-2 text-small text-mute">
            <span>
              Лаунчер <span className="font-mono text-cap text-fg-2">{LAUNCHER.current}</span> · сборка <span className="font-mono text-cap text-fg-2">{LAUNCHER.build}</span>
            </span>
            <Chip tone={L.settings.channel === "beta" ? "warn" : "ok"}>{L.settings.channel === "beta" ? "Тестовый канал" : "Стабильный канал"}</Chip>
          </div>
        </div>
        {!L.launcherUpdate && (
          <Button icon={<RefreshCw size={15} className={cn(L.checkingLauncher && "animate-spin")} />} onClick={L.checkLauncher} disabled={L.checkingLauncher}>
            {L.checkingLauncher ? "Проверяем…" : "Проверить обновления лаунчера"}
          </Button>
        )}
      </div>
      {L.launcherUpdate && (
        <div className="flex items-center gap-4 border-t border-line bg-info/[.06] px-7 py-4">
          <ArrowUpCircle size={18} className="shrink-0 text-info" />
          <span className="min-w-0 flex-1 text-body text-fg-2">
            <span className="font-medium text-fg">Готов лаунчер {LAUNCHER.next}.</span> {LAUNCHER.nextNotes}. Установится при перезапуске.
          </span>
          <Button onClick={L.restartLauncher}>Перезапустить</Button>
        </div>
      )}
    </section>
  );
}

export function AboutPage() {
  const L = useLauncher();
  return (
    <SystemLayout active="about" title="О лаунчере" sub="Версия, ссылки сообщества и лицензии">
      <VersionCard />

      <GroupLabel className="mt-8">Сообщество</GroupLabel>
      <div className="grid grid-cols-2 gap-3">
        {LINKS.map((l) => (
          <button key={l.label} onClick={() => L.notify({ tone: "info", title: `Открываем: ${l.label}`, text: "В браузере." })} className="group flex items-center gap-3.5 rounded-card border border-line bg-night-850 p-4 text-left transition-colors hover:border-line-strong hover:bg-night-800">
            <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded-thumb bg-night-700 text-fg-2">{l.icon}</span>
            <span className="min-w-0 flex-1">
              <span className="block text-body font-medium">{l.label}</span>
              <span className="block truncate text-small text-mute">{l.sub}</span>
            </span>
            <ArrowUpRight size={16} className="text-mute transition-colors group-hover:text-fg" />
          </button>
        ))}
      </div>

      <GroupLabel className="mt-8">Открытые компоненты</GroupLabel>
      <section className={card}>
        <div className="flex items-center gap-5 border-b border-line px-6 py-5">
          <MadeWithSlint />
          <p className="min-w-0 flex-1 text-small text-mute">Интерфейс лаунчера построен на Slint по бесплатной лицензии для настольных приложений.</p>
        </div>
        <div className="divide-y divide-line px-6">
          {CREDITS.map(([name, lic]) => (
            <div key={name} className="flex items-center justify-between py-3 text-small">
              <span className="text-fg-2">{name}</span>
              <span className="text-mute">{lic}</span>
            </div>
          ))}
        </div>
      </section>

      <p className="mt-8 text-small text-mute">{BRAND.footer}. Все материалы в лаунчере — демонстрационные.</p>
    </SystemLayout>
  );
}
