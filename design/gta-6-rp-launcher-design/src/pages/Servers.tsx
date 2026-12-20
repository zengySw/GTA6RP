import { useMemo, useState } from "react";
import { Hourglass, Lock, Search, Star, UserRound, Wrench } from "lucide-react";
import { SEASON, characterOn, openCount, totalOnline, type GameServer } from "../data";
import { Thumb } from "../components/Photo";
import { ServerDetail, ServerDetailSkeleton } from "../components/ServerDetail";
import { Chip, Dot, PageHeader, Segmented, Skeleton, card } from "../components/ui";
import { Capacity, SignalBars, pingTone } from "../components/viz";
import { SNAP } from "../snapshot";
import { useLauncher } from "../state";
import { TONE_HEX } from "../tokens";
import { cn } from "../utils/cn";
import { fmtRu, players } from "../utils/format";

type Filter = "all" | "fav" | "chars" | "open";

function ServerRow({ s, focused, onFocus, onChoose }: { s: GameServer; focused: boolean; onFocus: () => void; onChoose: () => void }) {
  const L = useLauncher();
  const selected = s.id === L.selected.id;
  const down = s.status === "maintenance";
  const fav = L.favorites.includes(s.id);
  const pending = L.pending.includes(s.id);
  const ch = characterOn(s.id);
  return (
    <div
      role="button"
      tabIndex={0}
      aria-pressed={focused}
      onClick={onFocus}
      onDoubleClick={onChoose}
      onKeyDown={(e) => e.key === "Enter" && onChoose()}
      className={cn("group relative flex min-h-[clamp(84px,calc(12vh-24px),104px)] items-center gap-4 border-b border-line py-3 pr-3 pl-4 transition-colors", focused ? "bg-night-800" : "hover:bg-white/[.025]")}
    >
      {selected && <span className="bg-afterglow-v absolute inset-y-3 left-0 w-[2px] rounded-full" aria-hidden />}
      <Thumb shot={s.photo} width={56} dim={down} />
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <span className={cn("truncate text-ui font-semibold", down && "text-mute")}>{s.name}</span>
          {selected && <Chip tone="brand">Выбран</Chip>}
          {s.whitelist && !pending && (
            <Chip tone="info" icon={<Lock size={11} />}>
              По заявке
            </Chip>
          )}
          {pending && (
            <Chip tone="info" icon={<Hourglass size={11} />}>
              Заявка на рассмотрении
            </Chip>
          )}
          {s.queue && <Chip tone="warn">Очередь {s.queue}</Chip>}
          {down && <Chip icon={<Wrench size={11} />}>Техработы до {s.back}</Chip>}
        </div>
        <div className="mt-1 truncate text-small text-mute">
          {s.mode} · {s.district}
        </div>
        {ch && (
          <div className="mt-1 flex items-center gap-1.5 truncate text-small text-fg-2">
            <UserRound size={13} className="shrink-0 text-coral" />
            Ваш персонаж: {ch.name} · ур. {ch.level}
          </div>
        )}
      </div>
      <div className="w-[120px] shrink-0 text-small text-mute max-[1599px]:hidden">{s.region}</div>
      <div className="w-[136px] shrink-0 max-[1180px]:w-[104px]">
        <div className="text-body">
          <span className={cn("font-semibold", down ? "text-mute" : "text-fg")}>{down ? "—" : fmtRu(s.online)}</span>
          <span className="text-mute"> / {fmtRu(s.max)}</span>
        </div>
        <Capacity value={s.online / s.max} off={down} className="mt-2" />
      </div>
      <div className="flex w-[76px] shrink-0 items-center gap-2">
        <SignalBars ping={s.ping} />
        <span className="text-small" style={{ color: s.ping ? TONE_HEX[pingTone(s.ping)] : undefined }}>
          {s.ping ? `${s.ping} мс` : "—"}
        </span>
      </div>
      <button
        aria-label={fav ? "Убрать из избранного" : "В избранное"}
        title={fav ? "Убрать из избранного" : "В избранное"}
        onClick={(e) => {
          e.stopPropagation();
          L.toggleFavorite(s.id);
        }}
        className={cn("flex h-9 w-9 shrink-0 items-center justify-center rounded-thumb transition-colors hover:bg-white/[.07]", fav ? "text-amber" : "text-dim opacity-60 group-hover:opacity-100 hover:text-fg")}
      >
        <Star size={17} fill={fav ? "currentColor" : "none"} />
      </button>
    </div>
  );
}

function EmptyList({ onReset, filter }: { onReset: () => void; filter: Filter }) {
  const text = filter === "chars" ? "У вас пока нет персонажей. Их создают при первом входе на сервер." : "Попробуйте другое название или покажите все серверы.";
  return (
    <div className="flex flex-1 flex-col items-center justify-center px-6 py-16 text-center">
      <span className="flex h-12 w-12 items-center justify-center rounded-ctl-lg bg-night-700 text-mute">
        <Search size={20} />
      </span>
      <div className="mt-4 text-h3 font-semibold">Таких серверов нет</div>
      <div className="mt-1.5 max-w-[340px] text-body text-mute">{text}</div>
      <button onClick={onReset} className="mt-5 h-10 rounded-ctl border border-line-strong bg-night-700 px-4 text-body font-medium transition-colors hover:bg-night-600">
        Показать все
      </button>
    </div>
  );
}

function RowSkeleton() {
  return (
    <div className="flex min-h-[84px] items-center gap-4 border-b border-line px-4">
      <Skeleton className="h-14 w-14" />
      <div className="flex-1 space-y-2">
        <Skeleton className="h-4 w-40" />
        <Skeleton className="h-3 w-56" />
      </div>
      <Skeleton className="h-4 w-28" />
      <Skeleton className="h-4 w-16" />
    </div>
  );
}

export function ServersPage() {
  const L = useLauncher();
  const { servers, selected, favorites } = L;
  const [focusId, setFocusId] = useState(SNAP.focus ?? selected.id);
  const [filter, setFilter] = useState<Filter>(SNAP.filter ?? "all");
  const [q, setQ] = useState(SNAP.query ?? "");

  const list = useMemo(() => {
    const needle = q.trim().toLowerCase();
    return servers.filter((s) => {
      if (filter === "fav" && !favorites.includes(s.id)) return false;
      if (filter === "chars" && !characterOn(s.id)) return false;
      if (filter === "open" && (s.status === "maintenance" || s.whitelist)) return false;
      return !needle || `${s.name} ${s.district} ${s.mode}`.toLowerCase().includes(needle);
    });
  }, [servers, filter, q, favorites]);

  const focus = servers.find((s) => s.id === focusId) ?? selected;
  const total = totalOnline(servers);

  const choose = (s: GameServer) => {
    setFocusId(s.id);
    if (s.whitelist) return L.openModal({ type: "whitelist", id: s.id });
    if (s.status === "maintenance") return;
    L.selectServer(s.id);
  };

  return (
    <div className="page-scroll h-full">
      <div className="px-page flex min-h-full flex-col gap-6 pt-8 pb-8">
        <PageHeader
          title="Серверы"
          sub={
            <span className="flex items-center gap-2">
              <Dot tone={L.offline ? "neutral" : "ok"} size={7} ring={!L.offline} />
              <span className="font-medium text-fg">{fmtRu(total)}</span> {players(total)} в городе · {openCount(servers)} из {servers.length} серверов открыты
            </span>
          }
        >
          <Segmented
            value={filter}
            onChange={setFilter}
            label="Фильтр серверов"
            options={[
              { value: "all", label: "Все" },
              { value: "fav", label: "Избранные" },
              { value: "chars", label: "Мои персонажи" },
              { value: "open", label: "Открытые" },
            ]}
          />
          <label className="flex h-10 w-[220px] items-center gap-2.5 rounded-ctl border border-line bg-night-850 px-3.5 transition-colors focus-within:border-coral/60 max-[1180px]:w-[180px]">
            <Search size={16} className="shrink-0 text-dim" />
            <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Найти сервер" className="w-full bg-transparent text-body outline-none placeholder:text-dim" />
          </label>
        </PageHeader>

        <div className="grid grid-cols-[minmax(0,1fr)_clamp(380px,28vw,520px)] gap-6 max-[1180px]:grid-cols-[minmax(0,1fr)_340px]">
          <div className={cn(card, "flex flex-col overflow-hidden")}>
            {L.loading ? (
              [0, 1, 2, 3, 4, 5].map((i) => <RowSkeleton key={i} />)
            ) : list.length === 0 ? (
              <EmptyList
                filter={filter}
                onReset={() => {
                  setQ("");
                  setFilter("all");
                }}
              />
            ) : (
              list.map((s) => <ServerRow key={s.id} s={s} focused={s.id === focus.id} onFocus={() => setFocusId(s.id)} onChoose={() => choose(s)} />)
            )}
            <div className="mt-auto flex h-12 items-center justify-between gap-4 px-4 text-small text-mute">
              <span>{L.loading ? "Загружаем список…" : `${list.length} из ${servers.length} серверов · двойной щелчок выбирает сервер`}</span>
              <span>{L.offline ? `по данным на ${SEASON.syncedAt}` : "обновлено 12 с назад"}</span>
            </div>
          </div>
          {L.loading ? <ServerDetailSkeleton /> : <ServerDetail server={focus} onChoose={() => choose(focus)} />}
        </div>
      </div>
    </div>
  );
}
