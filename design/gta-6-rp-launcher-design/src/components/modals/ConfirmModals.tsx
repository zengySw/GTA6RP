import { ArrowUpRight, KeyRound, LogOut, Power, ShieldOff, Square, Trash2, X } from "lucide-react";
import { BRAND, PROFILE } from "../../data";
import { TASK_MB, useLauncher } from "../../state";
import { fmtDec } from "../../utils/format";
import { ModalActions, ModalHead, ModalShell } from "../ModalShell";
import { BrandIcon, Button, TextField } from "../ui";

/* Confirmations. Destructive or exit actions use `danger` (never the gradient, never the
   D-shape); the safe choice gets data-autofocus so Enter does no harm. */

export function CloseModal() {
  const L = useLauncher();
  const what = L.phase === "downloading" ? "загрузка" : L.phase === "verifying" ? "проверка файлов" : "работа с файлами";
  return (
    <ModalShell onClose={L.closeModal}>
      <ModalHead icon={<Power size={22} strokeWidth={2} />} tone="neutral" title="Закрыть DreamRP?" text={`Сейчас идёт ${what}. При закрытии она встанет на паузу и продолжится при следующем запуске.`} />
      <p className="mt-4 text-small text-mute">Чтобы крестик всегда сворачивал окно, включите «Сворачивать в трей» в настройках лаунчера.</p>
      <ModalActions>
        <Button variant="ghost" onClick={L.closeModal}>
          Отмена
        </Button>
        <Button
          data-autofocus
          onClick={() => {
            L.closeModal();
            L.notify({ tone: "info", title: "DreamRP в трее", text: "Иконка рядом с часами вернёт окно." });
          }}
        >
          Свернуть в трей
        </Button>
        <Button variant="danger" onClick={L.closeModal}>
          Закрыть
        </Button>
      </ModalActions>
    </ModalShell>
  );
}

export function StopGameModal() {
  const L = useLauncher();
  return (
    <ModalShell onClose={L.closeModal}>
      <ModalHead icon={<Square size={18} fill="currentColor" strokeWidth={0} />} tone="bad" title="Закрыть игру?" text="Игра закроется сразу. Лучше выйти через меню игры — так персонаж не останется в городе посреди сцены." />
      <ModalActions>
        <Button variant="secondary" data-autofocus onClick={L.closeModal}>
          Не закрывать
        </Button>
        <Button
          variant="danger"
          onClick={() => {
            L.closeModal();
            L.stopGame();
          }}
        >
          Закрыть игру
        </Button>
      </ModalActions>
    </ModalShell>
  );
}

export function CancelDownloadModal() {
  const L = useLauncher();
  const got = fmtDec((L.progress * TASK_MB[L.task]) / 1024);
  return (
    <ModalShell onClose={L.closeModal}>
      <ModalHead icon={<X size={22} strokeWidth={2} />} tone="warn" title="Остановить загрузку?" text={`Скачанные ${got} ГБ удалятся, и начать придётся заново. Если нужно просто освободить сеть, поставьте загрузку на паузу.`} />
      <ModalActions>
        <Button variant="secondary" data-autofocus onClick={L.closeModal}>
          Продолжить загрузку
        </Button>
        <Button
          variant="danger"
          onClick={() => {
            L.closeModal();
            L.cancelDownload();
          }}
        >
          Остановить и удалить
        </Button>
      </ModalActions>
    </ModalShell>
  );
}

export function UninstallModal() {
  const L = useLauncher();
  return (
    <ModalShell onClose={L.closeModal}>
      <ModalHead icon={<Trash2 size={21} strokeWidth={2} />} tone="bad" title="Удалить клиент DreamRP?" text="Удалим всё, что лаунчер установил, — 40,5 ГБ. Аккаунт, персонажи и настройки лаунчера останутся." />
      <div className="selectable mt-4 rounded-ctl border border-line bg-night-950 px-4 py-3 font-mono text-small text-fg-2">{L.settings.installPath}</div>
      <ModalActions>
        <Button variant="ghost" data-autofocus onClick={L.closeModal}>
          Отмена
        </Button>
        <Button
          variant="danger"
          icon={<Trash2 size={16} />}
          onClick={() => {
            L.closeModal();
            L.uninstall();
          }}
        >
          Удалить клиент
        </Button>
      </ModalActions>
    </ModalShell>
  );
}

export function TwoFaOffModal() {
  const L = useLauncher();
  return (
    <ModalShell onClose={L.closeModal}>
      <ModalHead icon={<ShieldOff size={21} strokeWidth={2} />} tone="warn" title="Выключить вход с кодом?" text="Без кода аккаунт проще угнать: хватит одного пароля. Чтобы выключить, подтвердите паролем." />
      <TextField className="mt-5" label="Пароль" type="password" icon={<KeyRound size={18} />} placeholder="Пароль от DreamRP ID" autoComplete="current-password" />
      <ModalActions>
        <Button data-autofocus onClick={L.closeModal}>
          Оставить включённым
        </Button>
        <Button
          variant="danger"
          onClick={() => {
            L.closeModal();
            L.setTwoFa(false);
            L.notify({ tone: "warn", title: "Вход с кодом выключен", text: "Включить снова можно в профиле." });
          }}
        >
          Выключить
        </Button>
      </ModalActions>
    </ModalShell>
  );
}

export function CacheModal() {
  const L = useLauncher();
  return (
    <ModalShell onClose={L.closeModal}>
      <ModalHead icon={<Trash2 size={21} strokeWidth={2} />} tone="warn" title="Очистить кэш?" text={`Удалим ${fmtDec(L.cacheMb / 1024, 2)} ГБ временных файлов: шейдеры, превью и ресурсы серверов. Первый вход после этого будет дольше.`} />
      <ModalActions>
        <Button variant="ghost" data-autofocus onClick={L.closeModal}>
          Отмена
        </Button>
        <Button
          variant="danger"
          onClick={() => {
            L.closeModal();
            L.clearCache();
          }}
        >
          Очистить
        </Button>
      </ModalActions>
    </ModalShell>
  );
}

export function LogoutModal() {
  const L = useLauncher();
  return (
    <ModalShell onClose={L.closeModal}>
      <ModalHead icon={<LogOut size={21} strokeWidth={2} />} tone="neutral" title={`Выйти из ${BRAND.name}?`} text={`Персонажи и прогресс останутся на месте. Для следующего входа понадобится пароль от ${PROFILE.nick}.`} />
      <ModalActions>
        <Button variant="ghost" data-autofocus onClick={L.closeModal}>
          Остаться
        </Button>
        <Button
          variant="danger"
          onClick={() => {
            L.closeModal();
            L.signOut();
          }}
        >
          Выйти
        </Button>
      </ModalActions>
    </ModalShell>
  );
}

/** Whitelist: the application lives in Discord. No fake «sent» toast. */
export function WhitelistModal({ id }: { id: string }) {
  const L = useLauncher();
  const s = L.servers.find((x) => x.id === id);
  if (!s) return null;
  return (
    <ModalShell onClose={L.closeModal} width={520}>
      <ModalHead
        icon={<BrandIcon name="discord" size={22} />}
        tone="info"
        title={`${s.name}: вход по заявке`}
        text="Это закрытый тест новых механик. Заявка — короткая анкета в нашем Discord. Когда её одобрят, сервер откроется здесь и придёт уведомление."
      />
      <ModalActions>
        <Button variant="ghost" data-autofocus onClick={L.closeModal}>
          Позже
        </Button>
        <Button variant="primary" shape="d" icon={<BrandIcon name="discord" size={16} />} iconRight={<ArrowUpRight size={16} />} onClick={L.closeModal}>
          Открыть заявку в Discord
        </Button>
      </ModalActions>
    </ModalShell>
  );
}
