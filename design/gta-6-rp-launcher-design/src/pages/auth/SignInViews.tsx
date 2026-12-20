import { useState } from "react";
import { ChevronRight, CircleAlert, RotateCcw, UserRound, WifiOff } from "lucide-react";
import { IMG, PROFILE } from "../../data";
import { BrandIcon, Button, Callout, Checkbox, TextField, TextLink } from "../../components/ui";
import { useLauncher } from "../../state";
import { Divider, PasswordField, Submit, Title } from "./parts";

/* First launch, sign-in with a saved session, and plain sign-in with its error states. */

export function DiscordButton() {
  const L = useLauncher();
  return (
    <Button variant="secondary" size="lg" className="w-full" disabled={L.offline} icon={<BrandIcon name="discord" size={18} className="text-[#8f99ff]" />} onClick={() => L.setAuthView("discord")}>
      Войти через Discord
    </Button>
  );
}

/** First launch, no saved session: two equal choices. */
export function Welcome() {
  const L = useLauncher();
  return (
    <>
      <Title text="Один DreamRP ID — для лаунчера, сайта и всех серверов. Регистрация займёт минуту.">Добро пожаловать в DreamRP</Title>
      <div className="mt-8 space-y-3">
        <Submit type="button" onClick={() => L.setAuthView("register")}>
          Создать DreamRP ID
        </Submit>
        <Button variant="secondary" size="xl" className="w-full" onClick={() => L.setAuthView("signin")}>
          У меня есть аккаунт
        </Button>
      </div>
      <Divider>или</Divider>
      <DiscordButton />
    </>
  );
}

function OfflineCallout() {
  const L = useLauncher();
  return (
    <Callout
      className="mt-6"
      tone="warn"
      icon={<WifiOff size={18} />}
      title="Нет сети"
      action={
        <Button size="sm" icon={<RotateCcw size={14} />} onClick={() => L.setOffline(false)}>
          Повторить
        </Button>
      }
    >
      Войти не получится, пока нет подключения.
    </Callout>
  );
}

function SignInForm() {
  const L = useLauncher();
  const [remember, setRemember] = useState(true);
  const err = L.authError;
  const locked = err === "locked";
  const blocked = locked || L.offline;
  return (
    <form
      className="space-y-4"
      onSubmit={(e) => {
        e.preventDefault();
        if (blocked) return;
        if (L.twoFa) L.setAuthView("twofa");
        else L.signIn();
      }}
    >
      <TextField label="DreamRP ID или почта" icon={<UserRound size={18} />} placeholder="DRP-0000-0000 или почта" defaultValue={L.authView === "signin" && err ? "Vince_Moreno" : undefined} autoComplete="username" disabled={blocked} />
      <PasswordField label="Пароль" disabled={blocked} initial={err === "password" ? "neon-tide" : ""} error={err === "password" ? "Неверный пароль. Осталось 4 попытки" : undefined} />
      <div className="flex items-center justify-between">
        <Checkbox checked={remember} onChange={setRemember}>
          Запомнить меня
        </Checkbox>
        <TextLink onClick={() => L.setAuthView("forgot")}>Забыли пароль?</TextLink>
      </div>
      {locked && (
        <Callout tone="bad" icon={<CircleAlert size={18} />} title="Слишком много попыток">
          Вход снова откроется через <span className="font-mono text-fg">4:59</span>. Если не помните пароль — восстановите его.
        </Callout>
      )}
      <div className="pt-1">
        <Submit disabled={blocked}>Войти</Submit>
      </div>
    </form>
  );
}

export function SignIn() {
  const L = useLauncher();
  return (
    <>
      <Title text="Введите DreamRP ID или почту и пароль.">Вход в DreamRP</Title>
      {L.offline && <OfflineCallout />}
      <div className="mt-8">
        <SignInForm />
      </div>
      <div className="mt-3">
        <DiscordButton />
      </div>
    </>
  );
}

/** Returning player with a remembered session on this computer. */
export function Saved() {
  const L = useLauncher();
  return (
    <>
      <Title text="Войдите с DreamRP ID, чтобы продолжить.">С возвращением</Title>
      {L.offline && <OfflineCallout />}
      <button
        onClick={L.signIn}
        disabled={L.offline}
        className="mt-8 flex w-full items-center gap-3.5 rounded-card border border-line-strong bg-night-850 p-3 pr-4 text-left transition-colors hover:bg-night-800 disabled:opacity-50"
      >
        <img src={IMG.avatar} alt="" className="h-11 w-11 rounded-full object-cover" />
        <span className="min-w-0 flex-1">
          <span className="block truncate text-body font-semibold">{PROFILE.nick}</span>
          <span className="block text-small text-mute">Вход сохранён на этом компьютере</span>
        </span>
        <ChevronRight size={18} className="text-mute" />
      </button>
      <Divider>или другой аккаунт</Divider>
      <SignInForm />
    </>
  );
}
