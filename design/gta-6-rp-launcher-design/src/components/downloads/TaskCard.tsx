import type { ReactNode } from "react";
import { CircleAlert, CircleCheck, Download, FolderOpen, FolderSearch, Gamepad2, Info, LoaderCircle, RefreshCw, ShieldCheck, Wrench } from "lucide-react";
import { DAMAGED_FILES, HOTFIX, PACKAGES, TOTAL_FILES, TOTAL_SIZE } from "../../data";
import { usePlayView } from "../../play";
import { ERROR_CODE } from "../../store/boot";
import { useLauncher } from "../../state";
import { TONE_HEX, alpha, type Tone } from "../../tokens";
import { cn } from "../../utils/cn";
import { fmtDec, fmtRu } from "../../utils/format";
import { Button, Progress, Toggle, card } from "../ui";
import { ActiveTask } from "./ActiveTask";

function Idle({ icon, tone, title, text, children, actions }: { icon: ReactNode; tone: Tone; title: string; text: ReactNode; children?: ReactNode; actions?: ReactNode }) {
  const c = TONE_HEX[tone];
  return (
    <div className="flex items-start gap-6">
      <span className="flex h-14 w-14 shrink-0 items-center justify-center rounded-card" style={{ background: alpha(c, 0.12), color: c }}>
        {icon}
      </span>
      <div className="min-w-0 flex-1">
        <h2 className="text-h2 font-semibold">{title}</h2>
        <div className="mt-1.5 text-body text-mute">{text}</div>
        {children}
        {actions && <div className="mt-6 flex flex-wrap gap-2.5">{actions}</div>}
      </div>
    </div>
  );
}

function Facts({ items }: { items: [string, string, boolean?][] }) {
  return (
    <dl className="mt-6 grid grid-cols-4 gap-6 border-t border-line pt-5">
      {items.map(([k, v, mono]) => (
        <div key={k} className="min-w-0">
          <dt className="text-cap text-mute">{k}</dt>
          <dd className={cn("mt-1.5 truncate text-body font-medium text-fg", mono && "font-mono text-small")}>{v}</dd>
        </div>
      ))}
    </dl>
  );
}

function SizeBreakdown() {
  return (
    <ul className="mt-5 divide-y divide-line border-y border-line">
      {PACKAGES.map((p) => (
        <li key={p.id} className="flex h-10 items-center gap-4 text-body">
          <span className="min-w-0 flex-1 truncate text-fg-2">{p.name}</span>
          <span className="text-small text-mute">{fmtDec(p.size)} ГБ</span>
        </li>
      ))}
    </ul>
  );
}

/** The status card on Downloads, one body per play state. No primary here: the dock owns it. */
export function TaskCard() {
  const L = useLauncher();
  const view = usePlayView();
  const install = (
    <Button icon={<Download size={16} />} onClick={() => L.openModal({ type: "install" })}>
      Установить · 40,5 ГБ
    </Button>
  );
  let body: ReactNode;

  if (view.transfer) body = <ActiveTask view={view} />;
  else
    switch (L.phase) {
      case "detecting":
        body = (
          <Idle icon={<FolderSearch size={26} />} tone="info" title="Ищем клиент" text={<span className="font-mono text-small">{L.lookedIn}</span>}>
            <Progress value="scan" className="mt-5 max-w-[360px]" />
          </Idle>
        );
        break;
      case "notFound":
        body = (
          <Idle
            icon={<CircleAlert size={26} />}
            tone="warn"
            title="Клиент не найден"
            text={
              <>
                В <span className="font-mono text-small text-fg-2">{L.lookedIn}</span> нет файлов DreamRP. Нужна папка, в которой лежит DreamRP.exe.
              </>
            }
            actions={
              <>
                <Button icon={<FolderOpen size={16} />} onClick={L.locate}>
                  Указать другую папку…
                </Button>
                {install}
              </>
            }
          />
        );
        break;
      case "notInstalled":
        body = (
          <Idle
            icon={<Download size={26} />}
            tone="brand"
            title="Клиент не установлен"
            text="Понадобится 40,5 ГБ на диске. Загрузку можно ставить на паузу и продолжать после перезапуска."
            actions={
              <>
                {install}
                <Button variant="ghost" icon={<FolderOpen size={16} />} onClick={L.locate}>
                  Указать папку с клиентом…
                </Button>
              </>
            }
          >
            <SizeBreakdown />
          </Idle>
        );
        break;
      case "update":
        body = L.optionalUpdate ? (
          <Idle icon={<Download size={26} />} tone="info" title={`Доступно обновление ${L.latestVersion}`} text={`${HOTFIX.size} · можно играть и на ${L.installedVersion}. Что изменилось — справа.`} actions={<Button icon={<Download size={16} />} onClick={L.startUpdate}>Обновить сейчас</Button>} />
        ) : (
          <Idle icon={<Download size={26} />} tone="warn" title={`Вышло обновление ${L.latestVersion}`} text={`${HOTFIX.size} · нужно для входа на серверы. Установлена ${L.installedVersion}.`}>
            <button type="button" role="switch" aria-checked={L.settings.autoUpdate} onClick={() => L.setSetting("autoUpdate", !L.settings.autoUpdate)} className="mt-5 flex w-full items-center gap-4 rounded-ctl border border-line bg-night-800 px-4 py-3 text-left hover:border-line-strong">
              <RefreshCw size={17} className="shrink-0 text-mute" />
              <span className="min-w-0 flex-1">
                <span className="block text-body font-medium">Обновлять автоматически</span>
                <span className="block text-small text-mute">Тогда следующие обновления скачаются сами, без этой кнопки</span>
              </span>
              <Toggle checked={L.settings.autoUpdate} />
            </button>
          </Idle>
        );
        break;
      case "repair":
        body = (
          <Idle icon={<Wrench size={26} />} tone="warn" title="Нужно восстановить 3 файла" text="Эти файлы не совпали с подписанным манифестом. Скачаем заново только их, 212 МБ.">
            <ul className="mt-5 divide-y divide-line border-y border-line">
              {DAMAGED_FILES.map((f) => (
                <li key={f.path} className="flex h-10 items-center gap-3">
                  <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-warn" />
                  <span className="selectable min-w-0 flex-1 truncate font-mono text-small text-fg-2">{f.path}</span>
                  <span className="text-small text-mute">{f.size}</span>
                </li>
              ))}
            </ul>
          </Idle>
        );
        break;
      case "error":
        body = (
          <Idle
            icon={<CircleAlert size={26} />}
            tone="bad"
            title="Последний запуск не удался"
            text={`Игровой клиент не ответил за 15 секунд (${ERROR_CODE.code}). Проверка файлов обычно помогает.`}
            actions={
              <>
                <Button icon={<ShieldCheck size={16} />} onClick={L.verify}>
                  Проверить файлы
                </Button>
                <Button variant="ghost" icon={<Info size={16} />} onClick={() => L.openModal({ type: "error" })}>
                  Подробнее
                </Button>
              </>
            }
          />
        );
        break;
      case "running":
        body = <Idle icon={<Gamepad2 size={26} />} tone="ok" title="Игра запущена" text="Пока игра открыта, проверка и обновление недоступны." />;
        break;
      case "launching":
        body = <Idle icon={<LoaderCircle size={26} className="animate-spin" />} tone="brand" title="Идёт запуск" text="Проверка и обновление станут доступны, когда игра закроется." />;
        break;
      default:
        body = (
          <Idle
            icon={<CircleCheck size={28} />}
            tone="ok"
            title="Всё готово к игре"
            text="Файлы совпадают с подписанным манифестом. Обновлений нет."
            actions={
              <>
                <Button icon={<ShieldCheck size={16} />} onClick={L.verify}>
                  Проверить файлы
                </Button>
                <Button icon={<RefreshCw size={15} className={cn(L.checking && "animate-spin")} />} onClick={L.checkUpdates} disabled={L.checking}>
                  {L.checking ? "Ищем обновления…" : "Проверить обновления"}
                </Button>
              </>
            }
          >
            <Facts
              items={[
                ["Версия", L.installedVersion, true],
                ["Файлы", fmtRu(TOTAL_FILES)],
                ["Размер", `${fmtDec(TOTAL_SIZE)} ГБ`],
                ["Проверено", L.lastVerified],
              ]}
            />
          </Idle>
        );
    }

  return <section className={cn(card, "shrink-0 p-7")}>{body}</section>;
}
