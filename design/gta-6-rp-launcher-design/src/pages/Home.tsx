import { useEffect, useState } from "react";
import { ArrowRight, BellPlus, BellRing, Check } from "lucide-react";
import { NEWS, SEASON, SEASON_ART, openCount, totalOnline, type NewsItem } from "../data";
import { Photo, Thumb } from "../components/Photo";
import { Button, Dot, Skeleton, TextLink } from "../components/ui";
import { usePlayView } from "../play";
import { SNAP } from "../snapshot";
import { useLauncher } from "../state";
import { cn } from "../utils/cn";
import { fmtClock, fmtRu, players } from "../utils/format";

/* Home: one dominant image, a title card in the lower third (like a film title), one quiet
   strip of news. Play lives in the dock. */

function useCountdown(from: number) {
  const [left, setLeft] = useState(from);
  useEffect(() => {
    if (SNAP.still) return;
    const iv = window.setInterval(() => setLeft((l) => Math.max(0, l - 1)), 1000);
    return () => window.clearInterval(iv);
  }, []);
  return left;
}

function EventTicket() {
  const { reminder, setReminder, notify, offline } = useLauncher();
  const left = useCountdown(SEASON.event.startsIn);
  return (
    <div className="flex h-12 items-center gap-4 rounded-ctl border border-white/15 bg-night-950/78 pr-1.5 pl-4">
      <span className="text-small whitespace-nowrap">
        <span className="font-medium text-fg">{SEASON.event.name}</span>
        {offline ? (
          <span className="text-mute"> · {SEASON.event.when.toLowerCase()}, по данным на {SEASON.syncedAt}</span>
        ) : (
          <>
            <span className="text-mute"> · старт через </span>
            <span className="font-mono font-medium text-fg">{fmtClock(left)}</span>
          </>
        )}
      </span>
      <button
        onClick={() => {
          setReminder(!reminder);
          notify(reminder ? { tone: "info", title: "Напоминание выключено" } : { tone: "success", title: "Напомним за 15 минут", text: `${SEASON.event.name} · ${SEASON.event.when.toLowerCase()}` });
        }}
        className={cn("flex h-9 items-center gap-1.5 rounded-thumb px-3 text-small font-medium transition-colors", reminder ? "bg-coral/15 text-coral" : "bg-white/[.09] text-fg hover:bg-white/[.14]")}
      >
        {reminder ? <BellRing size={15} /> : <BellPlus size={15} />}
        {reminder ? "Напомним" : "Напомнить"}
      </button>
    </div>
  );
}

/* First run: plain-text steps (not buttons); the install CTA is the dock primary. */
function FirstRunSteps() {
  const view = usePlayView();
  const downloading = view.transfer && typeof view.progress === "number";
  const steps = [
    { title: "Выберите папку", text: "нужно 40,5 ГБ", state: downloading ? "done" : "now" },
    { title: "Загрузка", text: downloading ? `${Math.round((view.progress as number) * 100)}% · можно на паузу` : "≈ 15 мин при 50 МБ/с", state: downloading ? "now" : "next" },
    { title: "Играйте", text: "выберите сервер", state: "next" },
  ];
  return (
    <ol className="mt-8 flex w-fit flex-wrap items-center gap-x-5 gap-y-3 rounded-ctl border border-white/10 bg-night-950/78 px-4 py-3 max-[1180px]:gap-x-3" aria-label="Три шага до игры">
      {steps.map((s, i) => (
        <li key={s.title} className="flex items-center gap-5 max-[1180px]:gap-3">
          <span className="flex items-center gap-3">
            <span className={cn("flex h-7 w-7 items-center justify-center rounded-full font-mono text-small font-medium", s.state === "now" ? "bg-coral/15 text-coral" : s.state === "done" ? "bg-ok/15 text-ok" : "bg-white/[.08] text-mute")}>
              {s.state === "done" ? <Check size={14} strokeWidth={2.6} /> : i + 1}
            </span>
            <span>
              <span className={cn("block text-body leading-tight font-medium", s.state === "next" ? "text-fg-2" : "text-fg")}>{s.title}</span>
              <span className="block text-small text-mute">{s.text}</span>
            </span>
          </span>
          {i < steps.length - 1 && <span className="h-px w-8 bg-white/20 max-[1180px]:w-4" aria-hidden />}
        </li>
      ))}
    </ol>
  );
}

function PulseLine() {
  const { servers, offline } = useLauncher();
  const total = totalOnline(servers);
  if (offline)
    return (
      <p className="mt-6 flex items-center gap-2.5 text-small text-fg-2">
        <Dot tone="neutral" size={7} /> Нет сети · данные на {SEASON.syncedAt}
      </p>
    );
  return (
    <p className="mt-6 flex items-center gap-2.5 text-small text-fg-2">
      <Dot tone="ok" size={7} ring />
      <span>
        <span className="font-medium text-fg">{fmtRu(total)}</span> {players(total)} сейчас в городе · {openCount(servers)} из {servers.length} серверов открыты
      </span>
    </p>
  );
}

function HeroCopy() {
  const L = useLauncher();
  const firstRun = L.installedVersion === "";
  return (
    <div className="max-w-[720px]">
      <div className="flex items-center gap-3 text-small">
        <span className="flex h-7 items-center gap-2 rounded-full border border-white/15 bg-night-950/78 pr-3 pl-2.5 font-medium">
          <span className="h-2 w-2 rounded-full bg-coral" />
          {firstRun ? "Добро пожаловать" : SEASON.label}
        </span>
        <span className="text-fg-2">{firstRun ? "Осталось установить клиент" : SEASON.until}</span>
      </div>
      <h1 className="mt-5 font-display text-hero font-semibold">
        {firstRun ? (
          <>
            Город ждёт
            <br />
            твою историю
          </>
        ) : (
          <>
            {SEASON.title[0]}
            <br />
            {SEASON.title[1]}
          </>
        )}
      </h1>
      <p className="mt-5 max-w-[480px] text-lead text-fg-2 [@media(max-height:760px)]:hidden">
        {firstRun ? "Живая экономика, госструктуры, семьи и сотни историй каждую ночь." : SEASON.lead}
      </p>
      {firstRun ? (
        <FirstRunSteps />
      ) : (
        <div className="mt-8 flex flex-wrap items-center gap-3">
          <Button variant="glass" size="lg" iconRight={<ArrowRight size={17} />} onClick={() => L.openModal({ type: "article", id: NEWS[0].id })}>
            О сезоне
          </Button>
          <EventTicket />
        </div>
      )}
      <PulseLine />
    </div>
  );
}

function Teaser({ item }: { item: NewsItem }) {
  const { openModal, readNews } = useLauncher();
  const unread = !readNews.includes(item.id);
  return (
    <button
      onClick={() => openModal({ type: "article", id: item.id })}
      className="group flex min-w-0 items-center gap-4 rounded-card border border-line bg-night-900/90 p-2.5 pr-4 text-left transition-colors hover:border-line-strong hover:bg-night-850"
    >
      <Thumb shot={item.photo} width={112} height={76} />
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-2 text-cap">
          <span className="font-medium text-coral">{item.category}</span>
          <span className="text-mute">{item.date}</span>
          {unread && <span className="h-1.5 w-1.5 rounded-full bg-coral" aria-label="Не прочитано" />}
        </span>
        <span className="mt-1.5 line-clamp-2 block text-ui leading-snug font-semibold text-fg">{item.title}</span>
      </span>
    </button>
  );
}

function NewsStrip({ className }: { className?: string }) {
  const { go, loading } = useLauncher();
  return (
    <section className={cn("[@media(max-height:640px)]:hidden", className)}>
      <div className="mb-2 flex items-center justify-between">
        <h2 className="text-h3 font-semibold">Свежее в городе</h2>
        <TextLink onClick={() => go("news")} icon={<ArrowRight size={15} />}>
          Все новости
        </TextLink>
      </div>
      <div className="grid grid-cols-3 gap-4">
        {loading
          ? [0, 1, 2].map((i) => (
              <div key={i} className="flex items-center gap-4 rounded-card border border-line bg-night-900/90 p-2.5">
                <Skeleton className="h-[76px] w-[112px]" />
                <div className="flex-1 space-y-2.5">
                  <Skeleton className="h-3 w-28" />
                  <Skeleton className="h-4 w-full" />
                  <Skeleton className="h-4 w-2/3" />
                </div>
              </div>
            ))
          : NEWS.slice(1, 4).map((n) => <Teaser key={n.id} item={n} />)}
      </div>
    </section>
  );
}

export function HomePage() {
  return (
    <div className="relative h-full overflow-hidden bg-night-950">
      <Photo shot={SEASON_ART} />
      <div className="grade-left absolute inset-0" />
      <div className="grade-bottom absolute inset-0" />
      <div className="grade-top absolute inset-x-0 top-0 h-28" />
      <div className="px-gutter relative flex h-full flex-col pt-[clamp(24px,5vh,64px)] pb-7">
        <div className="min-h-4 flex-1" />
        <HeroCopy />
        <NewsStrip className="mt-[clamp(32px,6vh,80px)]" />
      </div>
    </div>
  );
}
