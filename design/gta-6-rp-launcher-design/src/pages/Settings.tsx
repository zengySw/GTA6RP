import { ArrowLeftRight, Bell, CalendarClock, Download, EyeOff, FlaskConical, FolderOpen, Gauge, HardDrive, Home, Languages, MonitorUp, Newspaper, PanelBottomClose, Power, Server, ShieldCheck, Trash2, Volume2 } from "lucide-react";
import { TOTAL_SIZE } from "../data";
import { Group, Row, SystemLayout, useSection } from "../components/SystemLayout";
import { Button, Segmented, Select } from "../components/ui";
import { useLauncher } from "../state";
import { C } from "../tokens";
import type { Section } from "../types";
import { fmtDec } from "../utils/format";

const META: Record<Section, { title: string; sub: string }> = {
  game: { title: "Игра", sub: "Где лежит клиент, проверка файлов и запуск" },
  downloads: { title: "Загрузки и обновления", sub: "Скорость, автообновление и канал версий" },
  launcher: { title: "Лаунчер", sub: "Поведение окна, язык и автозапуск" },
  notifications: { title: "Уведомления", sub: "О чём сообщать и как" },
};

const DISK_GB = 512;
const OTHER_GB = 58;

function InstallLocation() {
  const L = useLauncher();
  const installed = L.installedVersion !== "";
  const cacheGb = L.cacheMb / 1024;
  const client = installed ? TOTAL_SIZE : 0;
  const free = DISK_GB - client - cacheGb - OTHER_GB;
  const parts = [
    { label: "DreamRP", gb: client, color: C.coral },
    { label: "Кэш", gb: cacheGb, color: C.amber },
    { label: "Другое", gb: OTHER_GB, color: "rgb(255 255 255 / .28)" },
  ];
  return (
    <section className="mt-8 rounded-card border border-line bg-night-850 p-6">
      <div className="flex items-center gap-4">
        <span className="flex h-12 w-12 shrink-0 items-center justify-center rounded-ctl-lg bg-night-700 text-fg-2">
          <HardDrive size={22} strokeWidth={1.8} />
        </span>
        <div className="min-w-0 flex-1">
          <div className="selectable truncate font-mono text-body text-fg">{L.settings.installPath}</div>
          <div className="mt-1 text-small text-mute">
            NVMe SSD · свободно {Math.round(free)} ГБ из {DISK_GB} ГБ
          </div>
        </div>
        <Button icon={<FolderOpen size={16} />} disabled={!installed} onClick={() => L.notify({ tone: "info", title: "Открываем папку", text: L.settings.installPath })}>
          Открыть
        </Button>
        <Button icon={<ArrowLeftRight size={16} />} disabled={!installed || L.busy || L.phase === "running"} onClick={() => L.openModal({ type: "move" })}>
          Переместить…
        </Button>
      </div>
      <div className="mt-6 flex h-2.5 w-full gap-[3px] overflow-hidden rounded-full bg-white/[.06]">
        {parts.map((p) => (
          <span key={p.label} className="h-full transition-[width] duration-500 first:rounded-l-[5px]" style={{ width: `${Math.max(p.gb > 0 ? 0.5 : 0, (p.gb / DISK_GB) * 100)}%`, background: p.color }} />
        ))}
      </div>
      <div className="mt-3 flex flex-wrap gap-x-6 gap-y-1 text-small text-mute">
        {parts.map((p) => (
          <span key={p.label} className="flex items-center gap-2">
            <span className="h-2 w-2 rounded-full" style={{ background: p.color }} />
            {p.label} <span className="text-fg-2">{fmtDec(p.gb, p.gb < 10 ? 2 : 1)} ГБ</span>
          </span>
        ))}
        <span className="flex items-center gap-2">
          <span className="h-2 w-2 rounded-full bg-white/[.1]" />
          Свободно <span className="text-fg-2">{Math.round(free)} ГБ</span>
        </span>
      </div>
    </section>
  );
}

function GameSection() {
  const L = useLauncher();
  const installed = L.installedVersion !== "";
  const idle = !L.busy && L.phase !== "running" && installed;
  return (
    <>
      <InstallLocation />
      <Group title="Обслуживание">
        <Row icon={ShieldCheck} title="Проверка файлов" text={`Сверяем 48 211 файлов с подписанным манифестом. Последняя проверка ${L.lastVerified}.`}>
          <Button
            disabled={!idle}
            onClick={() => {
              L.verify();
              L.go("downloads");
            }}
          >
            Проверить
          </Button>
        </Row>
        <Row icon={Trash2} title="Кэш" text={L.cacheMb > 0 ? `Шейдеры, превью и ресурсы серверов — ${fmtDec(L.cacheMb / 1024, 2)} ГБ.` : "Кэш пуст. Он наполнится при следующем входе."}>
          <Button disabled={L.cacheMb === 0} onClick={() => L.openModal({ type: "cache" })}>
            Очистить…
          </Button>
        </Row>
        <Row icon={HardDrive} tone="bad" title="Удалить клиент" text="Освободит 40,5 ГБ. Аккаунт и персонажи останутся.">
          <Button variant="danger" disabled={!idle} onClick={() => L.openModal({ type: "uninstall" })}>
            Удалить…
          </Button>
        </Row>
      </Group>
      <Group title="Запуск">
        <Row icon={Server} title="Выбранный сервер" text="На него ведёт «Играть». Сменить можно и в нижней панели.">
          <Select value={L.selected.id} onChange={(v) => L.selectServer(v)} options={L.servers.filter((s) => s.status !== "maintenance" && !s.whitelist).map((s) => ({ value: s.id, label: s.name, hint: s.mode }))} />
        </Row>
        <Row icon={EyeOff} title="Прятать лаунчер во время игры" text="Окно вернётся, когда вы выйдете из игры." toggle={{ checked: L.settings.hideOnLaunch, onChange: (v) => L.setSetting("hideOnLaunch", v) }} />
      </Group>
    </>
  );
}

function DownloadsSection() {
  const L = useLauncher();
  const s = L.settings;
  return (
    <>
      <Group>
        <Row icon={Gauge} title="Ограничение скорости, МБ/с" text="Пригодится, если сеть нужна для стрима или звонка.">
          <Segmented
            value={s.speedLimit}
            onChange={(v) => L.setSetting("speedLimit", v)}
            label="Ограничение скорости, МБ/с"
            options={[
              { value: "0", label: "Без лимита" },
              { value: "50", label: "50" },
              { value: "20", label: "20" },
              { value: "5", label: "5" },
            ]}
          />
        </Row>
        <Row icon={Download} title="Обновлять автоматически" text="Скачивать и ставить обновления, как только они выходят." toggle={{ checked: s.autoUpdate, onChange: (v) => L.setSetting("autoUpdate", v) }} />
        <Row icon={MonitorUp} title="Качать в фоне" text="Продолжать загрузку, когда лаунчер свёрнут в трей." toggle={{ checked: s.backgroundDownload, onChange: (v) => L.setSetting("backgroundDownload", v) }} />
      </Group>
      <Group title="Канал версий">
        <Row icon={FlaskConical} title="Какие версии получать" text={s.channel === "beta" ? "Тестовые сборки выходят раньше, но могут быть нестабильны." : "Проверенные сборки. Подходит большинству игроков."}>
          <Segmented
            value={s.channel}
            onChange={(v) => L.setSetting("channel", v)}
            label="Канал версий"
            options={[
              { value: "stable", label: "Стабильные" },
              { value: "beta", label: "Тестовые" },
            ]}
          />
        </Row>
      </Group>
    </>
  );
}

function LauncherSection() {
  const L = useLauncher();
  const s = L.settings;
  return (
    <>
      <Group>
        <Row icon={Languages} title="Язык интерфейса" text="Применится после перезапуска лаунчера.">
          <Select
            value={s.language}
            onChange={(v) => {
              L.setSetting("language", v);
              if (v !== s.language) L.notify({ tone: "info", title: "Язык сменится после перезапуска" });
            }}
            options={[
              { value: "ru", label: "Русский" },
              { value: "en", label: "English" },
              { value: "uk", label: "Українська" },
            ]}
          />
        </Row>
        <Row icon={Home} title="Открывать при запуске" text="Какую страницу показывать первой.">
          <Segmented
            value={s.startPage}
            onChange={(v) => L.setSetting("startPage", v)}
            label="Стартовая страница"
            options={[
              { value: "home", label: "Главная" },
              { value: "servers", label: "Серверы" },
            ]}
          />
        </Row>
      </Group>
      <Group title="Окно">
        <Row icon={Power} title="Запускать вместе с Windows" text="Лаунчер стартует свёрнутым и проверяет обновления." toggle={{ checked: s.startWithWindows, onChange: (v) => L.setSetting("startWithWindows", v) }} />
        <Row icon={PanelBottomClose} title="Сворачивать в трей при закрытии" text="Крестик прячет окно, а не завершает лаунчер." toggle={{ checked: s.minimizeToTray, onChange: (v) => L.setSetting("minimizeToTray", v) }} />
      </Group>
    </>
  );
}

function NotificationsSection() {
  const L = useLauncher();
  const s = L.settings;
  const rows = [
    { key: "notifyUpdates", icon: Download, title: "Обновления клиента", text: "Когда выходит версия и когда установка завершена." },
    { key: "notifyEvents", icon: CalendarClock, title: "Ивенты", text: "За 15 минут до событий, о которых вы просили напомнить." },
    { key: "notifyNews", icon: Newspaper, title: "Новости", text: "Анонсы сезонов и заметки команды." },
    { key: "notifySound", icon: Volume2, title: "Звук", text: "Короткий сигнал при уведомлении." },
  ] as const;
  return (
    <>
      <Group>
        {rows.map((r) => (
          <Row key={r.key} icon={r.icon} title={r.title} text={r.text} toggle={{ checked: s[r.key], onChange: (v) => L.setSetting(r.key, v) }} />
        ))}
      </Group>
      <Group title="Пример">
        <Row icon={Bell} title="Уведомления появляются над кнопкой «Играть»" text="Обычные исчезают через 5 секунд, предупреждения с действием — только по крестику.">
          <Button size="sm" onClick={() => L.notify({ tone: "info", title: "Так выглядит уведомление", text: "Наведите курсор — и оно не исчезнет." })}>
            Показать
          </Button>
        </Row>
      </Group>
    </>
  );
}

export function SettingsPage() {
  const [section, setSection] = useSection();
  const meta = META[section];
  return (
    <SystemLayout active={section} onSection={setSection} title={meta.title} sub={meta.sub}>
      {section === "game" && <GameSection />}
      {section === "downloads" && <DownloadsSection />}
      {section === "launcher" && <LauncherSection />}
      {section === "notifications" && <NotificationsSection />}
    </SystemLayout>
  );
}
