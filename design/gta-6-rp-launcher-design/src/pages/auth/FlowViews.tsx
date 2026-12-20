import { useEffect, useRef, useState } from "react";
import { CircleAlert, LoaderCircle, Mail, RotateCcw, UserRound } from "lucide-react";
import { PROFILE } from "../../data";
import { BrandIcon, Button, Checkbox, CodeCells, TextField, TextLink } from "../../components/ui";
import { SNAP } from "../../snapshot";
import { useLauncher } from "../../state";
import { cn } from "../../utils/cn";
import { PasswordField, Submit, Title } from "./parts";

/* Registration, e-mail confirmation, 2FA, Discord hand-off and password reset. */

export function Register() {
  const L = useLauncher();
  const demoErr = L.authError === "register";
  const [agree, setAgree] = useState(false);
  const [tried, setTried] = useState(demoErr);
  const needAgree = tried && !agree;
  return (
    <>
      <Title text="Один аккаунт для лаунчера, сайта и всех серверов.">Новый DreamRP ID</Title>
      <form
        className="mt-8 space-y-4"
        onSubmit={(e) => {
          e.preventDefault();
          setTried(true);
          if (agree && !demoErr) L.setAuthView("confirm");
        }}
      >
        <TextField
          label="Ник в игре"
          icon={<UserRound size={18} />}
          defaultValue="Vince_Moreno"
          error={demoErr ? "Ник Vince_Moreno занят. Свободен, например, Vince_Moreno27" : undefined}
          hint="Латиница, от 3 до 20 символов. Сменить можно раз в 30 дней."
        />
        <TextField label="Почта" type="email" icon={<Mail size={18} />} placeholder="you@example.com" defaultValue={demoErr ? "vince@example.com" : undefined} />
        <PasswordField label="Пароль" withStrength initial="neon-tide-2025" />
        <Checkbox checked={agree} onChange={setAgree} error={needAgree}>
          Мне есть 16 лет, я принимаю <span className="text-fg underline decoration-white/30 underline-offset-2">правила сообщества</span>
        </Checkbox>
        <div className="pt-1">
          <Submit>Создать аккаунт</Submit>
          {needAgree && (
            <p className="mt-2 flex items-center gap-2 text-small text-bad" role="alert">
              <CircleAlert size={14} /> Отметьте согласие с правилами
            </p>
          )}
        </div>
      </form>
    </>
  );
}

function Waiting({ children }: { children: React.ReactNode }) {
  return (
    <div className="mt-8 flex items-center gap-3.5 rounded-card border border-line bg-night-850 px-4 py-4 text-body text-fg-2">
      <LoaderCircle size={20} className="shrink-0 animate-spin text-coral" />
      {children}
    </div>
  );
}

export function Confirm() {
  const L = useLauncher();
  return (
    <>
      <Title
        text={
          <>
            Письмо отправили на <span className="font-mono text-small text-fg-2">{PROFILE.email}</span>. Перейдите по ссылке из письма — вход продолжится сам.
          </>
        }
      >
        Подтвердите почту
      </Title>
      <Waiting>
        <span className="flex-1">Ждём подтверждения…</span>
        <TextLink onClick={L.signIn}>Проверить сейчас</TextLink>
      </Waiting>
      <div className="mt-6 flex flex-wrap items-center gap-x-5 gap-y-2">
        <Button variant="secondary" disabled icon={<RotateCcw size={15} />}>
          Отправить ещё раз · <span className="font-mono">0:42</span>
        </Button>
        <TextLink onClick={() => L.setAuthView("register")}>Изменить почту</TextLink>
      </div>
      <p className="mt-6 text-small text-mute">Нет письма? Проверьте папку «Спам» — иногда оно попадает туда.</p>
    </>
  );
}

export function TwoFactor() {
  const L = useLauncher();
  const wrong = L.authError === "code";
  const [code, setCode] = useState(wrong ? "482913" : SNAP.still ? "482" : "");
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (!SNAP.still) input.current?.focus();
  }, []);
  return (
    <>
      <Title text={`Откройте приложение-аутентификатор и введите 6 цифр для ${PROFILE.nick}.`}>Код из приложения</Title>
      <label className="relative mt-8 block w-fit" onClick={() => input.current?.focus()}>
        <input
          ref={input}
          inputMode="numeric"
          aria-label="Код из приложения"
          value={code}
          maxLength={6}
          onChange={(e) => {
            const v = e.target.value.replace(/\D/g, "").slice(0, 6);
            setCode(v);
            if (v.length === 6) window.setTimeout(L.signIn, 250);
          }}
          className="absolute inset-0 opacity-0"
        />
        <CodeCells value={code} error={wrong} />
      </label>
      <p className={cn("mt-3 text-small", wrong ? "text-bad" : "text-mute")} role={wrong ? "alert" : undefined}>
        {wrong ? "Код не подошёл. Коды меняются каждые 30 секунд — введите новый." : "Проверим, как только введёте шестую цифру."}
      </p>
      <div className="mt-6 flex flex-col items-start gap-1">
        <TextLink onClick={() => L.notify({ tone: "info", title: "Резервный код", text: "Подойдёт любой из 10 кодов, которые вы сохранили при включении." })}>Не приходит код? Войти с резервным кодом</TextLink>
      </div>
    </>
  );
}

export function DiscordWait() {
  const L = useLauncher();
  useEffect(() => {
    if (SNAP.still) return;
    const t = window.setTimeout(L.signIn, 3500);
    return () => window.clearTimeout(t);
  }, [L.signIn]);
  return (
    <>
      <Title text="Мы открыли страницу Discord в браузере. Подтвердите вход там — лаунчер продолжит сам.">Продолжите вход в браузере</Title>
      <Waiting>
        <BrandIcon name="discord" size={18} className="shrink-0 text-[#8f99ff]" />
        <span className="flex-1">Ждём ответа от Discord…</span>
      </Waiting>
      <div className="mt-6 flex flex-wrap gap-2.5">
        <Button variant="secondary" onClick={() => L.notify({ tone: "info", title: "Открываем Discord ещё раз" })}>
          Открыть страницу ещё раз
        </Button>
        <Button variant="ghost" onClick={() => L.setAuthView("signin")}>
          Отменить
        </Button>
      </div>
    </>
  );
}

export function Forgot() {
  const L = useLauncher();
  return (
    <>
      <Title text="Пришлём на почту ссылку, по которой можно задать новый пароль.">Восстановление пароля</Title>
      <form
        className="mt-8 space-y-5"
        onSubmit={(e) => {
          e.preventDefault();
          L.setAuthView("forgotSent");
        }}
      >
        <TextField label="Почта или DreamRP ID" icon={<UserRound size={18} />} placeholder="you@example.com" defaultValue="vince@example.com" disabled={L.offline} />
        <Submit disabled={L.offline}>Отправить ссылку</Submit>
      </form>
    </>
  );
}

export function ForgotSent() {
  const L = useLauncher();
  return (
    <>
      <Title
        text={
          <>
            Если такой аккаунт есть, ссылка придёт на <span className="font-mono text-small text-fg-2">{PROFILE.email}</span> в течение пары минут. Она действует один час.
          </>
        }
      >
        Проверьте почту
      </Title>
      <div className="mt-8 flex flex-wrap items-center gap-x-5 gap-y-2">
        <Button variant="secondary" size="lg" onClick={() => L.setAuthView("signin")}>
          Ко входу
        </Button>
        <span className="text-small text-mute">
          Отправить ещё раз можно через <span className="font-mono text-fg-2">0:58</span>
        </span>
      </div>
    </>
  );
}
