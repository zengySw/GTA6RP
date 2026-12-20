import { useState } from "react";
import { ArrowRight, Clock3 } from "lucide-react";
import { NEWS, NEWS_FILTERS, type NewsCategory, type NewsItem } from "../data";
import { Photo } from "../components/Photo";
import { Chip, PageHeader, Segmented, Skeleton } from "../components/ui";
import { useLauncher } from "../state";
import { cn } from "../utils/cn";

type Cat = "all" | NewsCategory;

function Unread({ id }: { id: string }) {
  const { readNews } = useLauncher();
  return readNews.includes(id) ? null : <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-coral" aria-label="Не прочитано" />;
}

/** Lead story: photo with a horizontal veil; text on the left, subject visible on the right. */
function Featured({ item, className }: { item: NewsItem; className?: string }) {
  const { openModal } = useLauncher();
  return (
    <button onClick={() => openModal({ type: "article", id: item.id })} className={cn("group relative overflow-hidden rounded-media text-left", className)}>
      <Photo shot={item.photo} className="transition-transform duration-700 ease-out-quint group-hover:scale-[1.02]" />
      <span className="grade-left-wide absolute inset-0" />
      <span className="grade-card absolute inset-x-0 bottom-0 h-1/3 opacity-70" />
      <span className="absolute bottom-8 left-8 block w-[min(520px,calc(100%-64px))]">
        <span className="flex items-center gap-2.5 text-small text-fg-2">
          <Chip tone="brand" onImage>
            {item.category}
          </Chip>
          <span>{item.date}</span>
          <span className="flex items-center gap-1.5">
            <Clock3 size={14} /> {item.readTime}
          </span>
          <Unread id={item.id} />
        </span>
        <span className="mt-4 block font-display text-title font-semibold text-balance">{item.title}</span>
        <span className="mt-3 line-clamp-2 block text-lead text-fg-2">{item.excerpt}</span>
        <span className="mt-5 inline-flex items-center gap-2 text-body font-medium text-fg">
          Читать <ArrowRight size={16} className="transition-transform group-hover:translate-x-1" />
        </span>
      </span>
    </button>
  );
}

/** Side story: photograph with the headline on a bottom veil; category on a solid chip. */
function Tile({ item, className }: { item: NewsItem; className?: string }) {
  const { openModal } = useLauncher();
  return (
    <button onClick={() => openModal({ type: "article", id: item.id })} className={cn("group relative min-h-[200px] overflow-hidden rounded-media text-left", className)}>
      <Photo shot={item.photo} className="transition-transform duration-700 ease-out-quint group-hover:scale-[1.03]" />
      <span className="grade-card absolute inset-0" />
      <span className="absolute top-4 left-5">
        <Chip tone="brand" onImage>
          {item.category}
        </Chip>
      </span>
      <span className="absolute inset-x-6 bottom-5 block">
        <span className="flex items-center gap-2 text-cap text-fg-2">
          {item.date} <Unread id={item.id} />
        </span>
        <span className="mt-1.5 line-clamp-2 block text-h3 font-semibold">{item.title}</span>
      </span>
    </button>
  );
}

/** Archive story: image above, text below on night. */
function Card({ item }: { item: NewsItem }) {
  const { openModal } = useLauncher();
  return (
    <button onClick={() => openModal({ type: "article", id: item.id })} className="group flex flex-col overflow-hidden rounded-media border border-line bg-night-850 text-left transition-colors hover:border-line-strong">
      <span className="relative block aspect-[16/8] overflow-hidden">
        <Photo shot={item.photo} className="transition-transform duration-700 ease-out-quint group-hover:scale-[1.03]" />
      </span>
      <span className="block p-5">
        <span className="flex items-center gap-2.5 text-cap">
          <span className="font-medium text-coral">{item.category}</span>
          <span className="text-mute">{item.date}</span>
          <Unread id={item.id} />
        </span>
        <span className="mt-2 line-clamp-2 block text-h3 font-semibold">{item.title}</span>
        <span className="mt-1.5 line-clamp-2 block text-body text-mute">{item.excerpt}</span>
      </span>
    </button>
  );
}

function LoadingGrid() {
  return (
    <div className="mt-7 grid grid-cols-3 grid-rows-[repeat(2,minmax(210px,1fr))] gap-5" aria-busy>
      <div className="relative col-span-2 row-span-2 min-h-[440px] rounded-media bg-night-850">
        <div className="absolute bottom-8 left-8 w-[46%] space-y-3">
          <Skeleton className="h-6 w-32" />
          <Skeleton className="h-8 w-full" />
          <Skeleton className="h-8 w-4/5" />
          <Skeleton className="h-4 w-3/5" />
        </div>
      </div>
      {[0, 1].map((i) => (
        <div key={i} className="relative rounded-media bg-night-850">
          <div className="absolute inset-x-6 bottom-5 space-y-2.5">
            <Skeleton className="h-3 w-20" />
            <Skeleton className="h-5 w-full" />
          </div>
        </div>
      ))}
    </div>
  );
}

export function NewsPage() {
  const { loading } = useLauncher();
  const [cat, setCat] = useState<Cat>("all");
  const list = cat === "all" ? NEWS : NEWS.filter((n) => n.category === cat);
  const [lead, ...rest] = list;
  const side = rest.slice(0, 2);
  const archive = rest.slice(2);

  return (
    <div className="page-scroll h-full">
      <div className="px-page pt-8 pb-10">
        <PageHeader title="Новости" sub="События города, обновления и заметки команды">
          <Segmented value={cat} onChange={setCat} label="Рубрика" options={NEWS_FILTERS} />
        </PageHeader>

        {loading ? (
          <LoadingGrid />
        ) : (
          <div key={cat} className="animate-fade-in">
            <div className={cn("mt-7 grid gap-5", side.length ? "grid-cols-3 grid-rows-[repeat(2,minmax(210px,1fr))]" : "grid-cols-1")}>
              {lead && <Featured item={lead} className={cn("min-h-[440px]", side.length ? "col-span-2 row-span-2" : "")} />}
              {side.map((n) => (
                <Tile key={n.id} item={n} className={side.length === 1 ? "row-span-2" : undefined} />
              ))}
            </div>
            {archive.length > 0 && (
              <>
                <h2 className="mt-10 mb-4 text-h3 font-semibold">Ранее</h2>
                <div className="grid grid-cols-3 gap-5">
                  {archive.map((n) => (
                    <Card key={n.id} item={n} />
                  ))}
                </div>
              </>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
