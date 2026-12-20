import { useState } from "react";
import { Copy, Eye, EyeOff, KeyRound, LogOut, Mail, Pencil, Plus, ShieldCheck } from "lucide-react";
import { IMG, PROFILE, SERVERS, type Character } from "../data";
import { Mark } from "../components/Brand";
import { Photo } from "../components/Photo";
import { Group, Row } from "../components/SystemLayout";
import { BrandIcon, Button, Chip, Dot, IconButton, PageHeader, SectionTitle, card } from "../components/ui";
import { useLauncher } from "../state";
import { cn } from "../utils/cn";
import { fmtDec } from "../utils/format";

/** The DreamRP ID as a physical card, printed over the photo of the player's server. */
function IdCard() {
  const L = useLauncher();
  const [show, setShow] = useState(false);
  return (
    <section className="relative h-[264px] w-[440px] shrink-0 overflow-hidden rounded-media border border-line-strong bg-night-800 max-[1180px]:w-[392px]">
      <Photo shot={L.selected.photo} opacity={0.4} />
      <div className="grade-left absolute inset-0" />
      <div className="relative flex h-full flex-col p-6">
        <div className="flex items-center justify-between">
          <span className="flex items-center gap-2 text-small font-medium text-fg-2">
            <Mark size={28} />
            DreamRP ID
          </span>
          <Chip tone="brand" onImage>
            {PROFILE.tier}
          </Chip>
        </div>
        <div className="mt-6 flex items-center gap-5">
          <img src={IMG.avatar} alt="Аватар" className="h-[84px] w-[84px] rounded-media object-cover ring-1 ring-white/15" />
          <div className="min-w-0">
            <div className="truncate font-display text-h2 font-semibold">{PROFILE.nick}</div>
            <div className="mt-1.5 text-small text-fg-2">
              Уровень {PROFILE.level} · в городе с {PROFILE.since}
            </div>
          </div>
        </div>
        <div className="mt-auto flex items-center gap-1">
          <span className="selectable mr-1 font-mono text-ui tracking-[.04em] text-fg">{show ? PROFILE.dreamIdFull : PROFILE.dreamId}</span>
          <IconButton label={show ? "Скрыть ID" : "Показать ID"} variant="ghost" size={32} onClick={() => setShow((v) => !v)}>
            {show ? <EyeOff size={16} /> : <Eye size={16} />}
          </IconButton>
          <IconButton label="Скопировать ID" variant="ghost" size={32} onClick={() => L.notify({ tone: "success", title: "DreamRP ID скопирован" })}>
            <Copy size={15} />
          </IconButton>
          <span className="ml-auto flex items-center gap-2 text-small text-ok">
            <Dot tone="ok" size={7} ring /> В сети
          </span>
        </div>
      </div>
    </section>
  );
}

function PlayTime() {
  const maxH = Math.max(...PROFILE.days.map((d) => d.h));
  return (
    <section className={cn(card, "flex min-w-0 flex-1 gap-8 p-6")}>
      <div className="flex w-[220px] shrink-0 flex-col max-[1180px]:w-[168px]">
        <div className="text-small text-mute">Всего в игре</div>
        <div className="mt-2 font-display text-num font-medium max-[1180px]:text-display">
          {PROFILE.hoursTotal}
          <span className="ml-1.5 text-h2 text-mute">ч</span>
        </div>
        <dl className="mt-auto grid grid-cols-2 gap-x-6 gap-y-3 max-[1180px]:grid-cols-1">
          {[
            [String(PROFILE.sessions), "сессии"],
            [PROFILE.avgSession, "в среднем"],
          ].map(([v, k]) => (
            <div key={k}>
              <dt className="sr-only">{k}</dt>
              <dd className="text-h3 leading-none font-semibold">{v}</dd>
              <dd className="mt-1.5 text-small text-mute">{k}</dd>
            </div>
          ))}
        </dl>
      </div>
      <div className="flex min-w-0 flex-1 flex-col">
        <div className="flex items-baseline justify-between text-small">
          <span className="text-mute">Последние 14 дней</span>
          <span className="font-medium text-fg">{fmtDec(PROFILE.hoursTwoWeeks)} ч</span>
        </div>
        <div className="mt-4 flex flex-1 items-end gap-[clamp(6px,0.7vw,14px)]" aria-label="Часы в игре по дням">
          {PROFILE.days.map((d) => {
            const top = d.h === maxH;
            return (
              <div key={d.d} className="flex h-full flex-1 flex-col items-center justify-end gap-2" title={`${d.d} ноября: ${fmtDec(d.h)} ч`}>
                {top && <span className="text-cap font-medium text-coral">{fmtDec(d.h)}</span>}
                <span className={cn("w-full rounded-t-[6px] rounded-b-[2px]", top ? "bg-coral" : d.h === 0 ? "bg-night-700" : "bg-night-600")} style={{ height: Math.max(3, Math.round((d.h / maxH) * 120)) }} />
                <span className={cn("text-cap", top ? "text-fg" : "text-mute")}>{d.d}</span>
              </div>
            );
          })}
        </div>
      </div>
    </section>
  );
}

function CharacterCard({ c }: { c: Character }) {
  const server = SERVERS.find((s) => s.id === c.serverId) ?? SERVERS[0];
  return (
    <article className={cn(card, "flex min-w-0 flex-col overflow-hidden")}>
      <div className="relative h-[124px] shrink-0">
        <Photo shot={server.photo} />
        <div className="grade-card absolute inset-0" />
        <span className="absolute top-3 left-4">
          <Chip onImage>{server.name}</Chip>
        </span>
      </div>
      <div className="flex flex-1 flex-col p-4 pt-3.5">
        <div className="truncate text-h3 font-semibold">{c.name}</div>
        <div className="mt-1 line-clamp-2 text-small text-mute">{c.role}</div>
        <div className="mt-auto flex items-end justify-between gap-3 pt-4">
          <span className="text-small text-mute">
            ур. {c.level} · был {c.last}
          </span>
          <span className="text-ui font-semibold">{c.cash}</span>
        </div>
      </div>
    </article>
  );
}

function Characters() {
  const free = PROFILE.slots - PROFILE.characters.length;
  return (
    <section className="flex min-w-0 flex-1 flex-col">
      <SectionTitle className="mb-3" action={<span className="text-small text-mute">{PROFILE.characters.length} из {PROFILE.slots} мест</span>}>
        Персонажи
      </SectionTitle>
      <div className="grid flex-1 grid-cols-3 gap-4">
        {PROFILE.characters.map((c) => (
          <CharacterCard key={c.name} c={c} />
        ))}
        {Array.from({ length: free }, (_, i) => (
          <div key={i} className="flex flex-col items-start justify-end rounded-card border border-line-strong p-4">
            <span className="flex h-10 w-10 items-center justify-center rounded-thumb bg-night-800 text-mute">
              <Plus size={18} />
            </span>
            <span className="mt-4 block text-h3 font-semibold text-fg-2">Свободное место</span>
            <span className="mt-1 block text-small text-mute">Персонажа создают при первом входе на сервер</span>
          </div>
        ))}
      </div>
    </section>
  );
}

function Security() {
  const L = useLauncher();
  const soon = (title: string) => () => L.notify({ tone: "info", title, text: "В прототипе данные не запрашиваются." });
  return (
    <section className="flex w-[420px] shrink-0 flex-col max-[1180px]:w-[360px]">
      <SectionTitle className="mb-3">Безопасность</SectionTitle>
      <Group className="mt-0">
        <Row icon={ShieldCheck} tone={L.twoFa ? "ok" : "warn"} title="Вход с кодом" text={L.twoFa ? "Код из приложения при каждом входе" : "Выключен: хватит одного пароля"} toggle={{ checked: L.twoFa, onChange: (v) => (v ? L.setTwoFa(true) : L.openModal({ type: "twofaOff" })) }} />
        <Row icon={Mail} title="Почта" text={<span className="font-mono text-cap">{PROFILE.email}</span>}>
          <Button size="sm" variant="ghost" onClick={soon("Смена почты")}>
            Изменить
          </Button>
        </Row>
        <Row icon={KeyRound} title="Пароль" text={`Изменён ${PROFILE.passwordChanged}`}>
          <Button size="sm" variant="ghost" onClick={soon("Смена пароля")}>
            Сменить
          </Button>
        </Row>
        <Row icon={<BrandIcon name="discord" size={17} />} title="Discord" text="vince.moreno · привязан">
          <Button size="sm" variant="ghost" onClick={soon("Отвязать Discord")}>
            Отвязать
          </Button>
        </Row>
      </Group>
    </section>
  );
}

export function ProfilePage() {
  const L = useLauncher();
  return (
    <div className="page-scroll h-full">
      <div className="px-page pt-8 pb-10">
        <PageHeader title="Профиль">
          <span className="text-small text-mute">Сменить ник можно через {PROFILE.nickChangeIn}</span>
          <Button icon={<Pencil size={15} />} disabled title={`Ник можно сменить через ${PROFILE.nickChangeIn}`}>
            Изменить ник
          </Button>
          <Button variant="ghost" icon={<LogOut size={15} />} onClick={() => L.openModal({ type: "logout" })}>
            Выйти
          </Button>
        </PageHeader>
        <div className="mt-7 flex gap-6">
          <IdCard />
          <PlayTime />
        </div>
        <div className="mt-9 flex gap-6">
          <Characters />
          <Security />
        </div>
      </div>
    </div>
  );
}
