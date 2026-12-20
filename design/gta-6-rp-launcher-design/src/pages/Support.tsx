import { ArrowRight, CircleHelp, Gauge, HardDrive, KeyRound, LifeBuoy, ShieldCheck } from "lucide-react";
import { PROFILE } from "../data";
import { SystemLayout } from "../components/SystemLayout";
import { Button, Chip, GroupLabel, IconTile, card } from "../components/ui";
import { useLauncher } from "../state";
import type { Tone } from "../tokens";
import { cn } from "../utils/cn";

const TICKETS: { id: string; title: string; when: string; state: string; tone: Tone }[] = [
  { id: "4821", title: "Не приходит код для входа", when: "вчера", state: "Есть ответ", tone: "ok" },
  { id: "4790", title: "Жалоба на игрока · Sunset", when: "8 ноября", state: "Закрыто", tone: "neutral" },
];

export function SupportPage() {
  const L = useLauncher();
  const fixes = [
    { icon: ShieldCheck, title: "Игра не запускается", text: "Чаще всего помогает проверка файлов", run: () => L.go("diagnostics") },
    { icon: Gauge, title: "Медленная загрузка", text: "Проверьте ограничение скорости и сеть", run: () => L.go("settings") },
    { icon: HardDrive, title: "Не хватает места", text: "Очистите кэш или перенесите клиент", run: () => L.go("settings") },
    { icon: KeyRound, title: "Не получается войти", text: "Восстановите пароль по почте", run: () => L.notify({ tone: "info", title: "Восстановление пароля", text: "Ссылку отправим на почту." }) },
  ];
  return (
    <SystemLayout
      active="support"
      title="Поддержка"
      sub={`Ответ придёт на ${PROFILE.email} и в уведомления лаунчера.`}
      actions={
        <Button icon={<LifeBuoy size={16} />} onClick={() => L.openModal({ type: "support" })}>
          Написать в поддержку
        </Button>
      }
    >
      <GroupLabel className="mt-8">Частые проблемы</GroupLabel>
      <div className="grid grid-cols-2 gap-3">
        {fixes.map((f) => (
          <button key={f.title} onClick={f.run} className="group flex items-center gap-4 rounded-card border border-line bg-night-850 p-4 text-left transition-colors hover:border-line-strong hover:bg-night-800">
            <IconTile icon={<f.icon size={18} strokeWidth={1.9} />} size={40} />
            <span className="min-w-0 flex-1">
              <span className="block text-body font-medium">{f.title}</span>
              <span className="block truncate text-small text-mute">{f.text}</span>
            </span>
            <ArrowRight size={16} className="shrink-0 text-mute transition-transform group-hover:translate-x-0.5 group-hover:text-fg" />
          </button>
        ))}
      </div>

      <GroupLabel className="mt-8">Мои обращения</GroupLabel>
      <section className={cn(card, "divide-y divide-line")}>
        {TICKETS.map((t) => (
          <div key={t.id} className="flex min-h-[64px] items-center gap-4 px-5 py-3">
            <span className="w-14 shrink-0 font-mono text-small text-mute">№{t.id}</span>
            <span className="min-w-0 flex-1">
              <span className="block truncate text-body font-medium">{t.title}</span>
              <span className="block text-small text-mute">{t.when}</span>
            </span>
            <Chip tone={t.tone}>{t.state}</Chip>
          </div>
        ))}
      </section>
      <p className="mt-4 flex items-center gap-2 text-small text-mute">
        <CircleHelp size={15} className="shrink-0" /> К обращению можно приложить отчёт диагностики — без паролей и токенов.
      </p>
    </SystemLayout>
  );
}
