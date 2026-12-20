import { useState } from "react";
import { FileText, LifeBuoy } from "lucide-react";
import { PROFILE } from "../../data";
import { ERROR_CODE } from "../../store/boot";
import { useLauncher } from "../../state";
import { ModalActions, ModalHead, ModalShell } from "../ModalShell";
import { Button, CapsLabel, Segmented, TextArea, Toggle } from "../ui";

type Topic = "launch" | "account" | "players" | "other";

export function SupportModal({ attach }: { attach?: boolean }) {
  const L = useLauncher();
  const [topic, setTopic] = useState<Topic>("launch");
  const [withReport, setWithReport] = useState(true);
  const [text, setText] = useState(attach ? `Игра не запускается: ${ERROR_CODE.code} в ${ERROR_CODE.time}. Проверка файлов не помогла.` : "");
  return (
    <ModalShell onClose={L.closeModal} width={600}>
      <ModalHead icon={<LifeBuoy size={22} strokeWidth={2} />} tone="info" title="Написать в поддержку" text={`Ответ придёт на ${PROFILE.email} и в уведомления лаунчера.`} />
      <div className="mt-6 space-y-5">
        <div>
          <span className="mb-2 block text-small font-medium text-fg-2">Тема</span>
          <Segmented
            value={topic}
            onChange={setTopic}
            label="Тема обращения"
            options={[
              { value: "launch", label: "Запуск и загрузка" },
              { value: "account", label: "Аккаунт" },
              { value: "players", label: "Игроки" },
              { value: "other", label: "Другое" },
            ]}
          />
        </div>
        <TextArea label="Что случилось" rows={4} value={text} onChange={(e) => setText(e.target.value)} placeholder="Опишите, что вы делали и что пошло не так" />
        <button type="button" role="switch" aria-checked={withReport} onClick={() => setWithReport(!withReport)} className="flex w-full items-center gap-4 rounded-ctl border border-line bg-night-800 px-4 py-3 text-left hover:border-line-strong">
          <FileText size={18} className="shrink-0 text-mute" />
          <span className="min-w-0 flex-1">
            <span className="block text-body font-medium">Приложить отчёт диагностики</span>
            <span className="block text-small text-mute">dreamrp-report.zip · 48 КБ · без паролей и токенов</span>
          </span>
          <Toggle checked={withReport} />
        </button>
      </div>
      <ModalActions>
        <Button variant="ghost" onClick={L.closeModal}>
          Отмена
        </Button>
        <Button
          variant="primary"
          size="lg"
          shape="d"
          disabled={text.trim().length < 10}
          onClick={() => {
            L.closeModal();
            L.notify({ tone: "success", title: "Обращение №4822 отправлено", text: "Ответ придёт на почту и в уведомления." });
          }}
        >
          <CapsLabel>Отправить</CapsLabel>
        </Button>
      </ModalActions>
    </ModalShell>
  );
}
