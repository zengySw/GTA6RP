import type { ReactNode } from "react";
import { ArrowLeft } from "lucide-react";
import { AUTH_ART, BRAND, SEASON, SERVERS, openCount, totalOnline } from "../../data";
import { Photo } from "../../components/Photo";
import { Dot, TextLink } from "../../components/ui";
import { useLauncher } from "../../state";
import type { AuthView } from "../../types";
import { fmtRu, players } from "../../utils/format";
import { Confirm, DiscordWait, Forgot, ForgotSent, Register, TwoFactor } from "./FlowViews";
import { Saved, SignIn, Welcome } from "./SignInViews";

const VIEWS: Record<AuthView, () => ReactNode> = {
  welcome: Welcome,
  saved: Saved,
  signin: SignIn,
  register: Register,
  twofa: TwoFactor,
  discord: DiscordWait,
  confirm: Confirm,
  forgot: Forgot,
  forgotSent: ForgotSent,
};

/** Where «back» goes from each view; null = no back link (the slot stays reserved). */
const BACK: Record<AuthView, { to: AuthView; label: string } | null> = {
  welcome: null,
  saved: null,
  signin: { to: "welcome", label: "Назад" },
  register: { to: "welcome", label: "Назад" },
  twofa: { to: "signin", label: "Другой аккаунт" },
  discord: null,
  confirm: null,
  forgot: { to: "signin", label: "Ко входу" },
  forgotSent: null,
};

function Footer() {
  const L = useLauncher();
  const v = L.authView;
  const link =
    v === "signin" || v === "saved" ? (
      <span className="text-mute">
        Нет DreamRP ID? <TextLink tone="coral" onClick={() => L.setAuthView("register")}>Создать</TextLink>
      </span>
    ) : v === "register" ? (
      <span className="text-mute">
        Уже есть DreamRP ID? <TextLink tone="coral" onClick={() => L.setAuthView("signin")}>Войти</TextLink>
      </span>
    ) : (
      <span />
    );
  return (
    <div className="mt-auto flex min-h-16 w-full max-w-[400px] items-end justify-between gap-4 pt-8 text-small">
      {link}
      <span className="flex min-h-8 shrink-0 items-center text-cap text-mute">{BRAND.footer}</span>
    </div>
  );
}

function ArtPanel() {
  const L = useLauncher();
  const total = totalOnline(SERVERS);
  const story = L.authView === "register" || L.authView === "confirm";
  return (
    <div className="relative min-w-0 flex-1 overflow-hidden bg-night-950">
      <Photo shot={AUTH_ART} />
      <div className="absolute inset-y-0 left-0 w-[45%] bg-gradient-to-r from-night-900 to-transparent" />
      <div className="grade-bottom absolute inset-0" />
      <div className="absolute right-12 bottom-12 left-12">
        <h2 className="font-display text-display font-semibold">
          {story ? (
            <>
              Одна жизнь.
              <br />
              Тысячи сюжетов.
            </>
          ) : (
            <>
              Город ждёт
              <br />
              твою историю
            </>
          )}
        </h2>
        <div className="mt-5 flex flex-wrap items-center gap-x-3 gap-y-2 text-small text-fg-2">
          {L.offline ? (
            <span className="flex items-center gap-2">
              <Dot tone="neutral" size={7} /> Нет сети · данные на {SEASON.syncedAt}
            </span>
          ) : (
            <>
              <span className="flex items-center gap-2">
                <Dot tone="ok" size={7} ring />
                <span className="font-medium text-fg">{fmtRu(total)}</span> {players(total)} сейчас в городе
              </span>
              <span className="text-mute">·</span>
              <span>{openCount(SERVERS)} серверов открыты</span>
              <span className="text-mute">·</span>
              <span>{SEASON.label} уже идёт</span>
            </>
          )}
        </div>
      </div>
    </div>
  );
}

/* Signed-out shell. The form is top-aligned at a fixed offset with a reserved back-link
   slot, so titles never jump between views. */
export function AuthPage() {
  const L = useLauncher();
  const View = VIEWS[L.authView];
  const back = BACK[L.authView];
  return (
    <div className="flex h-full bg-night-900">
      <div className="page-scroll w-[540px] shrink-0 max-[1180px]:w-[460px]">
        <div className="flex min-h-full flex-col px-16 pt-[clamp(28px,7vh,80px)] pb-8 max-[1180px]:px-10">
          <div className="mb-5 h-8">
            {back && (
              <TextLink tone="mute" onClick={() => L.setAuthView(back.to)}>
                <ArrowLeft size={15} /> {back.label}
              </TextLink>
            )}
          </div>
          <div className="w-full max-w-[400px] animate-enter" key={L.authView}>
            <View />
          </div>
          <Footer />
        </div>
      </div>
      <ArtPanel />
    </div>
  );
}
