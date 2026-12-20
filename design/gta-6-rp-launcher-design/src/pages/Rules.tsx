import { ArrowUpRight, ClipboardCheck } from "lucide-react";
import { SERVERS } from "../data";
import { Thumb } from "../components/Photo";
import { SystemLayout } from "../components/SystemLayout";
import { Button, Chip, GroupLabel, card } from "../components/ui";
import { useLauncher } from "../state";
import { cn } from "../utils/cn";

const CORE = [
  { title: "Оставайтесь в роли", text: "Говорите и действуйте от лица персонажа. Вне роли — только в чате OOC." },
  { title: "Без метагейминга", text: "Персонаж знает лишь то, что увидел и услышал в игре. Стримы и Discord — не источник." },
  { title: "Без пауэргейминга", text: "Не делайте невозможного и не навязывайте другим исход сцены." },
  { title: "Цените жизнь персонажа", text: "Под прицелом персонаж ведёт себя так, будто жизнь у него одна." },
  { title: "Уважайте чужую игру", text: "Никаких оскорблений, дискриминации и травли — ни в роли, ни вне её." },
  { title: "Только честная игра", text: "Сторонние программы с преимуществом и злоупотребление багами — бан без предупреждения." },
];

export function RulesPage() {
  const L = useLauncher();
  const open = (what: string) => () => L.notify({ tone: "info", title: `Открываем: ${what}`, text: "В браузере, на сайте DreamRP." });
  return (
    <SystemLayout
      active="rules"
      title="Правила"
      sub="Общие для всех серверов. У каждого сервера есть свои дополнения."
      actions={
        <Button iconRight={<ArrowUpRight size={16} />} onClick={open("полные правила")}>
          Полные правила
        </Button>
      }
    >
      <ol className={cn(card, "mt-8 grid grid-cols-2")}>
        {CORE.map((r, i) => (
          <li key={r.title} className={cn("flex gap-4 px-6 py-5", i % 2 === 0 && "border-r border-line", i < CORE.length - 2 && "border-b border-line")}>
            <span className="font-mono text-body font-medium text-coral">{String(i + 1).padStart(2, "0")}</span>
            <span className="min-w-0">
              <span className="block text-body font-semibold">{r.title}</span>
              <span className="mt-1 block text-small leading-snug text-mute">{r.text}</span>
            </span>
          </li>
        ))}
      </ol>

      <GroupLabel className="mt-8">Правила серверов</GroupLabel>
      <section className={cn(card, "divide-y divide-line")}>
        {SERVERS.map((s) => (
          <div key={s.id} className="flex min-h-[64px] items-center gap-4 px-5 py-3">
            <Thumb shot={s.photo} width={40} />
            <span className="min-w-0 flex-1">
              <span className="flex items-center gap-2 text-body font-medium">
                {s.name}
                {s.entry && (
                  <Chip tone="info" icon={<ClipboardCheck size={12} />}>
                    Тест перед входом · 10 вопросов
                  </Chip>
                )}
                {s.whitelist && <Chip tone="info">Вход по заявке</Chip>}
              </span>
              <span className="block text-small text-mute">{s.mode}</span>
            </span>
            <Button variant="ghost" size="sm" iconRight={<ArrowUpRight size={14} />} onClick={open(`правила ${s.name}`)}>
              Открыть
            </Button>
          </div>
        ))}
      </section>
      <p className="mt-4 text-small text-mute">Правила обновлены 1 ноября. Об изменениях пишем в новостях и уведомлениях.</p>
    </SystemLayout>
  );
}
