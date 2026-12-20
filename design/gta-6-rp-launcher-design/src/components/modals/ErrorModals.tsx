import { ArrowRight, CircleAlert, Copy, LifeBuoy, ShieldCheck, Wrench } from "lucide-react";
import { DAMAGED_FILES } from "../../data";
import { ERROR_CODE } from "../../store/boot";
import { useLauncher } from "../../state";
import { ModalActions, ModalHead, ModalShell } from "../ModalShell";
import { Button, TextLink } from "../ui";

const STEPS = [
  "Проверьте файлы клиента — это пара минут.",
  "Закройте программы, которые перехватывают запуск игр: оверлеи и запись экрана.",
  "Не помогло — напишите в поддержку, отчёт приложим сами.",
];

/** Shared log excerpt for the launch error (modal and Diagnostics). */
export const ERROR_LOG: [string, "info" | "warn" | "error", string][] = [
  ["21:04:12", "info", "launch  prepare session «Sunset»"],
  ["21:04:13", "info", "launch  start client 1.4.3"],
  ["21:04:28", "error", `launch  no response in 15000 ms · ${ERROR_CODE.code}`],
];

export function ErrorModal() {
  const L = useLauncher();
  return (
    <ModalShell onClose={L.closeModal} width={620}>
      <ModalHead icon={<CircleAlert size={22} strokeWidth={2} />} tone="bad" title="Игра не запустилась" text={`Игровой клиент не ответил за 15 секунд (${ERROR_CODE.code}). Обычно помогает одно из этого:`} />
      <ol className="mt-5 space-y-2.5 text-body text-fg-2">
        {STEPS.map((t, i) => (
          <li key={t} className="flex gap-3">
            <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-night-700 text-cap font-semibold text-fg-2">{i + 1}</span>
            <span className="pt-0.5">{t}</span>
          </li>
        ))}
      </ol>
      <div className="mt-5 flex items-center justify-between">
        <span className="text-small font-medium text-mute">Журнал запуска</span>
        <span className="flex items-center gap-4">
          <TextLink tone="mute" icon={<Copy size={14} />} onClick={() => L.notify({ tone: "success", title: "Отчёт скопирован", text: "Вставьте его в обращение в поддержку." })}>
            Скопировать
          </TextLink>
          <TextLink
          tone="mute"
          icon={<ArrowRight size={14} />}
          onClick={() => {
            L.closeModal();
            L.go("diagnostics");
          }}
        >
          Диагностика
          </TextLink>
        </span>
      </div>
      <div className="selectable mt-1.5 rounded-ctl border border-line bg-night-950 px-4 py-3 font-mono text-cap leading-[1.9] whitespace-pre text-mute">
        {ERROR_LOG.map(([t, lvl, msg]) => (
          <div key={t} className={lvl === "error" ? "text-bad" : undefined}>
            <span className="text-dim">{t}</span> {msg}
          </div>
        ))}
      </div>
      <ModalActions>
        <div className="flex gap-2.5">
          <Button icon={<LifeBuoy size={16} />} onClick={() => L.openModal({ type: "support", attach: true })}>
            Написать в поддержку
          </Button>
          <Button
            icon={<ShieldCheck size={16} />}
            variant="primary"
            shape="d"
            onClick={() => {
              L.closeModal();
              L.verify();
            }}
          >
            Проверить файлы
          </Button>
        </div>
      </ModalActions>
    </ModalShell>
  );
}

export function RepairModal() {
  const L = useLauncher();
  return (
    <ModalShell onClose={L.closeModal} width={560}>
      <ModalHead icon={<Wrench size={22} strokeWidth={2} />} tone="warn" title="Нужно восстановить 3 файла" text="Эти файлы не совпали с подписанным манифестом. Скачаем заново только их, остальное не тронем." />
      <ul className="mt-5 divide-y divide-line rounded-ctl border border-line">
        {DAMAGED_FILES.map((f) => (
          <li key={f.path} className="flex items-center gap-3 px-4 py-3">
            <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-warn" />
            <span className="selectable min-w-0 flex-1 truncate font-mono text-small text-fg-2">{f.path}</span>
            <span className="text-small text-mute">{f.size}</span>
          </li>
        ))}
      </ul>
      <ModalActions>
        <Button variant="ghost" onClick={L.closeModal}>
          Позже
        </Button>
        <Button
          variant="primary"
          shape="d"
          icon={<Wrench size={16} strokeWidth={2.2} />}
          onClick={() => {
            L.closeModal();
            L.startRepair();
          }}
        >
          Восстановить · 212 МБ
        </Button>
      </ModalActions>
    </ModalShell>
  );
}
