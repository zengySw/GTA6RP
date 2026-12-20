import { ArrowUpRight, Check, Hourglass, Info, Lock, Star, UserRound, Wrench } from "lucide-react";
import { characterOn, type GameServer } from "../data";
import { useLauncher } from "../state";
import { TONE_HEX } from "../tokens";
import { cn } from "../utils/cn";
import { fmtRu } from "../utils/format";
import { Photo } from "./Photo";
import { serverTone } from "./ServerPicker";
import { BrandIcon, Button, Chip, Dot, IconButton, Notice, Skeleton, TextLink } from "./ui";
import { pingTone } from "./viz";

const STATUS_LABEL = { online: "Онлайн", busy: "Много игроков", maintenance: "Техработы" } as const;
const card = "flex flex-col overflow-hidden rounded-card border border-line bg-night-850";
const photoH = "relative h-[clamp(152px,calc(55vh-315px),300px)] shrink-0 overflow-hidden [@media(max-height:780px)]:h-[128px]";

function Footer({ s, onChoose }: { s: GameServer; onChoose: () => void }) {
  const L = useLauncher();
  const down = s.status === "maintenance";
  const isSelected = s.id === L.selected.id;
  const pending = L.pending.includes(s.id);
  if (down)
    return (
      <Notice icon={<Wrench size={15} />} tone="warn">
        Техработы до {s.back} по вашему времени. Персонажи и имущество в безопасности.
      </Notice>
    );
  if (pending)
    return (
      <Notice icon={<Hourglass size={15} />} tone="info">
        Заявка на рассмотрении. Ответ придёт в уведомления.
      </Notice>
    );
  if (isSelected) return null;
  if (L.serverLocked)
    return (
      <div className="flex w-full flex-col gap-2">
        <Button size="lg" disabled className="w-full" icon={<Lock size={16} />}>
          Выбрать сервер
        </Button>
        <span className="text-small text-mute">Сменить сервер можно после выхода из игры.</span>
      </div>
    );
  if (s.whitelist)
    return (
      <Button size="lg" className="w-full" icon={<BrandIcon name="discord" size={17} />} iconRight={<ArrowUpRight size={16} className="text-mute" />} onClick={onChoose}>
        Открыть заявку в Discord
      </Button>
    );
  return (
    <Button size="lg" className="w-full" onClick={onChoose}>
      Выбрать сервер
    </Button>
  );
}

/* Server detail. Natural height, no inner scroller: the page scrolls as a whole.
   Its action only selects; the dock's «Играть» stays the single primary. */
export function ServerDetail({ server: s, onChoose }: { server: GameServer; onChoose: () => void }) {
  const L = useLauncher();
  const down = s.status === "maintenance";
  const isSelected = s.id === L.selected.id;
  const fav = L.favorites.includes(s.id);
  const ch = characterOn(s.id);
  const stats = [
    { k: "Игроки", v: down ? "—" : fmtRu(s.online), sub: `из ${fmtRu(s.max)}` },
    { k: "Пинг", v: s.ping ? `${s.ping}` : "—", sub: "мс", color: s.ping ? TONE_HEX[pingTone(s.ping)] : undefined },
    { k: "Аптайм, %", v: s.uptime.replace("%", ""), sub: "за 30 дней" },
  ];
  const footer = Footer({ s, onChoose });

  return (
    <aside key={s.id} className={cn(card, "animate-fade-in")} aria-label={`Сервер ${s.name}`}>
      <div className={photoH}>
        <Photo shot={s.photo} opacity={down ? 0.45 : undefined} />
        <div className="grade-card absolute inset-0" />
        <div className="absolute top-4 right-14 left-5 flex flex-wrap gap-1.5">
          {isSelected && (
            <Chip tone="brand" onImage icon={<Check size={12} strokeWidth={2.6} />}>
              Выбран
            </Chip>
          )}
          <Chip onImage icon={<Dot tone={serverTone(s)} size={6} />}>
            {STATUS_LABEL[s.status]}
          </Chip>
          {s.tags.map((t) => (
            <Chip key={t} onImage>
              {t}
            </Chip>
          ))}
        </div>
        <IconButton label={fav ? "Убрать из избранного" : "В избранное"} variant="glass" size={32} onClick={() => L.toggleFavorite(s.id)} className={cn("absolute top-3.5 right-4", fav && "text-amber")}>
          <Star size={16} fill={fav ? "currentColor" : "none"} />
        </IconButton>
        <div className="absolute right-5 bottom-4 left-6">
          <h2 className="font-display text-title font-semibold">{s.name}</h2>
          <div className="mt-1.5 text-small text-fg-2">
            {s.mode} · {s.district} · {s.region}
          </div>
        </div>
      </div>

      <div className="flex flex-1 flex-col px-6 pt-5 pb-5">
        <div className="grid grid-cols-3 divide-x divide-line rounded-ctl border border-line">
          {stats.map((st) => (
            <div key={st.k} className="min-w-0 px-4 py-3 max-[1360px]:px-3">
              <div className="truncate text-cap text-mute">{st.k}</div>
              <div className="mt-1.5 truncate font-display text-h2 leading-none font-medium max-[1360px]:text-h3" style={{ color: st.color }}>
                {st.v}
              </div>
              <div className="mt-1 text-cap text-mute">{st.sub}</div>
            </div>
          ))}
        </div>

        {ch && (
          <div className="mt-4 flex items-center gap-3 rounded-ctl bg-night-800 px-3.5 py-2.5">
            <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-thumb bg-coral/15 text-coral">
              <UserRound size={16} />
            </span>
            <span className="min-w-0 flex-1">
              <span className="block text-cap text-mute">Ваш персонаж здесь</span>
              <span className="block truncate text-body font-medium">
                {ch.name} · ур. {ch.level}
              </span>
            </span>
            <span className="shrink-0 text-small text-mute">был {ch.last}</span>
          </div>
        )}

        <p className="mt-4 line-clamp-3 text-body leading-relaxed text-fg-2">{s.long}</p>
        <ul className="mt-3 grid grid-cols-2 gap-x-4 gap-y-2">
          {s.features.map((f) => (
            <li key={f} className="flex items-start gap-2 text-small text-fg-2">
              <Check size={14} strokeWidth={2.6} className="mt-[3px] shrink-0 text-coral" />
              {f}
            </li>
          ))}
        </ul>

        {(s.entry || s.age) && (
          <div className="mt-4 space-y-1.5">
            {s.entry && (
              <Notice icon={<Info size={14} />} tone="info">
                {s.entry}
              </Notice>
            )}
            {s.age && (
              <Notice icon={<Info size={14} />} tone="neutral" className="text-mute">
                {s.age}+: возраст подтверждается при первом входе на сервер
              </Notice>
            )}
          </div>
        )}

        <div className="mt-3">
          <TextLink icon={<ArrowUpRight size={14} />} onClick={() => L.notify({ tone: "info", title: `Открываем правила ${s.name}`, text: "В браузере, на сайте DreamRP." })}>
            Правила сервера
          </TextLink>
        </div>

        {footer && <div className="mt-auto pt-5">{footer}</div>}
      </div>
    </aside>
  );
}

export function ServerDetailSkeleton() {
  return (
    <aside className={card} aria-busy>
      <div className={cn(photoH, "bg-night-800")}>
        <Skeleton className="absolute bottom-4 left-6 h-7 w-40" />
      </div>
      <div className="space-y-4 px-6 pt-5 pb-6">
        <div className="grid grid-cols-3 gap-3">
          {[0, 1, 2].map((i) => (
            <Skeleton key={i} className="h-[74px]" />
          ))}
        </div>
        <Skeleton className="h-4 w-full" />
        <Skeleton className="h-4 w-5/6" />
        <Skeleton className="h-4 w-2/3" />
        <Skeleton className="mt-6 h-12 w-full" />
      </div>
    </aside>
  );
}
