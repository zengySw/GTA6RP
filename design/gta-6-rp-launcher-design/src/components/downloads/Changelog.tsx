import { useState } from "react";
import { ArrowUp, ChevronDown, Plus, Wrench, type LucideIcon } from "lucide-react";
import { HOTFIX, RELEASES, type ChangeKind } from "../../data";
import { useLauncher } from "../../state";
import { TONE_HEX, type Tone } from "../../tokens";
import { cn } from "../../utils/cn";
import { plural } from "../../utils/format";
import { Chip, card } from "../ui";

/* Change kinds are glyphs, not chips: less noise in a long list. */
export const KIND: Record<ChangeKind, { label: string; tone: Tone; icon: LucideIcon }> = {
  new: { label: "Новое", tone: "brand", icon: Plus },
  fix: { label: "Исправлено", tone: "ok", icon: Wrench },
  tune: { label: "Улучшено", tone: "info", icon: ArrowUp },
};

/** Release notes. Natural height (no inner scroller): latest versions first, older ones
    behind «Все версии». Before install only the current version is shown. */
export function Changelog({ className }: { className?: string }) {
  const { installedVersion, latestVersion } = useLauncher();
  const [all, setAll] = useState(false);
  const releases = latestVersion === HOTFIX.version ? [HOTFIX, ...RELEASES] : RELEASES;
  const limit = installedVersion === "" ? 1 : all ? releases.length : releases[0].hotfix ? 3 : 2;
  const hidden = releases.length - limit;
  return (
    <aside className={cn(card, "flex flex-col", className)}>
      <div className="flex h-14 items-center justify-between border-b border-line px-6">
        <span className="text-h3 font-semibold">Что нового</span>
        <span className="flex gap-3 text-cap text-mute max-[1180px]:hidden">
          {(Object.keys(KIND) as ChangeKind[]).map((k) => {
            const m = KIND[k];
            return (
              <span key={k} className="flex items-center gap-1.5">
                <m.icon size={12} strokeWidth={2.4} style={{ color: TONE_HEX[m.tone] }} />
                {m.label}
              </span>
            );
          })}
        </span>
      </div>
      <ol className="relative px-6 pt-5 pb-2">
        {releases.slice(0, limit).map((r, i) => {
          const installed = r.version === installedVersion;
          const available = !!r.hotfix && !installed;
          return (
            <li key={r.version} className="relative pb-6 pl-7">
              {i < limit - 1 && <span className="absolute top-[18px] -bottom-[6px] left-[5px] w-px bg-line-strong" aria-hidden />}
              <span className={cn("absolute top-[6px] left-0 h-[11px] w-[11px] rounded-full ring-4 ring-night-850", installed ? "bg-ok" : available ? "bg-coral" : "bg-night-600")} />
              <div className="flex flex-wrap items-center gap-2">
                <span className="font-mono text-ui leading-none font-semibold">{r.version}</span>
                <span className="text-body font-medium text-fg-2">{r.title}</span>
                {installed && <Chip tone="ok">Установлена</Chip>}
                {available && <Chip tone="warn">Доступна</Chip>}
              </div>
              <div className="mt-1.5 text-cap text-mute">
                {r.date} · {r.size}
              </div>
              <ul className="mt-3 space-y-2">
                {r.changes.map((c) => {
                  const k = KIND[c.kind];
                  return (
                    <li key={c.text} className="flex items-start gap-2.5 text-small leading-snug text-fg-2">
                      <k.icon size={13} strokeWidth={2.4} className="mt-[3px] shrink-0" style={{ color: TONE_HEX[k.tone] }} aria-label={k.label} />
                      <span>{c.text}</span>
                    </li>
                  );
                })}
              </ul>
            </li>
          );
        })}
      </ol>
      <div className="flex-1" />
      {installedVersion !== "" && (hidden > 0 || all) && (
        <button type="button" onClick={() => setAll(!all)} className="flex h-12 items-center justify-center gap-1.5 border-t border-line text-small font-medium text-fg-2 transition-colors hover:bg-white/[.03] hover:text-fg">
          {all ? "Свернуть" : `Все версии · ещё ${hidden} ${plural(hidden, ["версия", "версии", "версий"])}`}
          <ChevronDown size={15} className={cn("transition-transform", all && "rotate-180")} />
        </button>
      )}
    </aside>
  );
}
