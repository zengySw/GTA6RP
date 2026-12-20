import { useEffect } from "react";
import { ArrowRight, Clock3, Link2, X } from "lucide-react";
import { NEWS } from "../../data";
import { useLauncher } from "../../state";
import { ModalShell, ModalTitle } from "../ModalShell";
import { Photo } from "../Photo";
import { BrandIcon, Chip, IconButton } from "../ui";

export function ArticleModal({ id }: { id: string }) {
  const { closeModal, openModal, markRead, notify } = useLauncher();
  const idx = Math.max(0, NEWS.findIndex((n) => n.id === id));
  const item = NEWS[idx];
  const next = NEWS[(idx + 1) % NEWS.length];
  useEffect(() => markRead(item.id), [item.id]); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <ModalShell onClose={closeModal} width={880} flush>
      <div className="scroll-y" key={item.id}>
        <div className="relative h-[320px] shrink-0 overflow-hidden">
          <Photo shot={{ ...item.photo, zoom: Math.min(item.photo.zoom ?? 1, 1.3) }} />
          <div className="grade-card absolute inset-0" />
          <div className="absolute right-12 bottom-6 left-12">
            <div className="flex items-center gap-3 text-small text-fg-2">
              <Chip tone="brand" onImage>
                {item.category}
              </Chip>
              <span>{item.date}</span>
              <span className="flex items-center gap-1.5">
                <Clock3 size={14} /> {item.readTime}
              </span>
            </div>
            <ModalTitle className="mt-4 max-w-[680px] text-title font-bold text-balance">{item.title}</ModalTitle>
          </div>
        </div>
        <article className="selectable px-12 pt-6 pb-9">
          <p className="max-w-[680px] text-lead text-fg-2">{item.excerpt}</p>
          {item.highlights && (
            <ul className="mt-5 grid max-w-[680px] grid-cols-2 gap-x-8 gap-y-2.5 border-y border-line py-4">
              {item.highlights.map((h) => (
                <li key={h} className="flex items-center gap-3 text-body text-fg">
                  <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-coral" />
                  {h}
                </li>
              ))}
            </ul>
          )}
          <div className="mt-6 max-w-[680px] space-y-4 text-ui leading-[1.7] text-fg-2">
            {item.body.map((p, i) => (
              <p key={i}>{p}</p>
            ))}
          </div>
          <div className="mt-8 flex max-w-[680px] items-center gap-3 border-t border-line pt-5 text-small text-mute">
            <span>
              Автор: <span className="text-fg-2">{item.author}</span>
            </span>
            <span className="flex-1" />
            <IconButton label="Скопировать ссылку" size={36} onClick={() => notify({ tone: "success", title: "Ссылка скопирована" })}>
              <Link2 size={16} />
            </IconButton>
            <IconButton label="Обсудить в Discord" size={36} onClick={() => notify({ tone: "info", title: "Открываем Discord", text: "Канал #новости" })}>
              <BrandIcon name="discord" size={16} />
            </IconButton>
          </div>
        </article>
        <button onClick={() => openModal({ type: "article", id: next.id })} className="group flex w-full items-center gap-4 border-t border-line bg-night-800 px-12 py-4 text-left transition-colors hover:bg-night-700">
          <span className="relative block h-12 w-20 shrink-0 overflow-hidden rounded-thumb">
            <Photo shot={next.photo} />
          </span>
          <span className="min-w-0 flex-1">
            <span className="block text-cap text-mute">Следующая статья</span>
            <span className="mt-0.5 block truncate text-ui font-medium">{next.title}</span>
          </span>
          <ArrowRight size={18} className="text-mute transition-transform group-hover:translate-x-1 group-hover:text-fg" />
        </button>
      </div>
      <button aria-label="Закрыть статью" onClick={closeModal} className="absolute top-4 right-4 flex h-9 w-9 items-center justify-center rounded-full border border-white/15 bg-night-950/78 text-fg transition-colors hover:bg-night-950">
        <X size={17} />
      </button>
    </ModalShell>
  );
}
