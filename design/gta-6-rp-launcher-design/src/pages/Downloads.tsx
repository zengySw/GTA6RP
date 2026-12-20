import { RELEASES, SEASON_BAND } from "../data";
import { Changelog } from "../components/downloads/Changelog";
import { Packages } from "../components/downloads/Packages";
import { TaskCard } from "../components/downloads/TaskCard";
import { Photo } from "../components/Photo";
import { usePlayView } from "../play";
import { useLauncher } from "../state";
import { AFTERGLOW, C } from "../tokens";

/* Downloads: a letterboxed season band (the version's key art) with the page title on it.
   While a task runs, its progress runs along the band's bottom edge: a second horizon. */
function KeyArtBand() {
  const L = useLauncher();
  const view = usePlayView();
  const active = view.transfer && typeof view.progress === "number";
  const fill = view.horizon === "brand" ? AFTERGLOW : view.horizon === "paused" ? "rgb(255 255 255 / .35)" : view.horizon === "warn" ? C.warn : C.bad;
  const sub = L.installedVersion
    ? `Клиент ${L.installedVersion} · Сезон 2 «${RELEASES[0].title}» · автообновление ${L.settings.autoUpdate ? "включено" : "выключено"}`
    : "Клиент ещё не установлен · Сезон 2 «Неоновый прилив»";
  return (
    <div className="relative h-[168px] shrink-0 overflow-hidden bg-night-950 [@media(max-height:760px)]:h-[136px]">
      <Photo shot={SEASON_BAND} />
      <div className="grade-left absolute inset-0" />
      <div className="grade-band absolute inset-0" />
      <div className="px-page absolute inset-x-0 bottom-6">
        <h1 className="font-display text-h1 font-semibold">Загрузки</h1>
        <p className="mt-2 text-body text-fg-2">{sub}</p>
      </div>
      <div className="absolute inset-x-0 bottom-0 h-[2px]" aria-hidden>
        <div className="absolute inset-x-0 bottom-0 h-px bg-line" />
        {active && <div className="absolute inset-y-0 left-0 transition-[width] duration-300" style={{ width: `${(view.progress as number) * 100}%`, background: fill }} />}
      </div>
    </div>
  );
}

export function DownloadsPage() {
  const L = useLauncher();
  const installed = L.installedVersion !== "";
  return (
    <div className="page-scroll h-full">
      <KeyArtBand />
      <div className="px-page grid grid-cols-[minmax(0,1fr)_clamp(340px,28vw,460px)] gap-6 pt-6 pb-8 max-[1180px]:grid-cols-[minmax(0,1fr)_320px]">
        <div className="flex min-w-0 flex-col gap-5">
          <TaskCard />
          {(installed || L.task === "install") && L.phase !== "notInstalled" && L.phase !== "notFound" && L.phase !== "detecting" && <Packages className="flex-1" />}
        </div>
        <Changelog />
      </div>
    </div>
  );
}
