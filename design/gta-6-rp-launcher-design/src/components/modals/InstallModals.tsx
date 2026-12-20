import { useState } from "react";
import { ArrowLeftRight, Download } from "lucide-react";
import { useLauncher } from "../../state";
import { ModalActions, ModalHead, ModalShell } from "../ModalShell";
import { Button, CapsLabel, Toggle } from "../ui";
import { FolderPicker, NEED_GB, useFolderChoice } from "./FolderPicker";

export function InstallModal() {
  const L = useLauncher();
  const folder = useFolderChoice(L.settings.installPath);
  const [shortcut, setShortcut] = useState(true);
  return (
    <ModalShell onClose={L.closeModal} width={620}>
      <ModalHead icon={<Download size={22} strokeWidth={2} />} tone="brand" title="Установка DreamRP" text={`Клиент займёт ${String(NEED_GB).replace(".", ",")} ГБ. Лучше выбрать SSD — серверы на нём загружаются заметно быстрее.`} />
      <FolderPicker state={folder} current={L.settings.installPath} currentTag="Рекомендуем" />
      <div className="mt-5 flex items-center gap-4 border-t border-line pt-4">
        <div className="min-w-0 flex-1 text-small text-mute">
          <span className="text-fg-2">≈ 15 мин при 50 МБ/с.</span> Загрузку можно ставить на паузу.
        </div>
        <button type="button" role="switch" aria-checked={shortcut} onClick={() => setShortcut(!shortcut)} className="-mr-2 flex min-h-10 items-center gap-3 rounded-thumb px-2 text-small text-fg-2 hover:bg-white/[.04]">
          Ярлык на рабочем столе
          <Toggle checked={shortcut} />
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
          disabled={!folder.valid}
          icon={<Download size={18} strokeWidth={2.4} />}
          onClick={() => {
            if (!folder.choice) return;
            L.closeModal();
            L.install(folder.choice);
          }}
        >
          <CapsLabel>Установить</CapsLabel>
        </Button>
      </ModalActions>
    </ModalShell>
  );
}

export function MoveModal() {
  const L = useLauncher();
  const folder = useFolderChoice(null);
  const same = folder.choice === L.settings.installPath;
  return (
    <ModalShell onClose={L.closeModal} width={620}>
      <ModalHead
        icon={<ArrowLeftRight size={22} strokeWidth={2} />}
        tone="info"
        title="Переместить клиент"
        text="Перенесём 40,5 ГБ и проверим файлы. Пока идёт перенос, играть нельзя; отменить можно до конца копирования."
      />
      <FolderPicker state={folder} current={L.settings.installPath} currentTag="Текущая" />
      <ModalActions>
        <Button variant="ghost" onClick={L.closeModal}>
          Отмена
        </Button>
        <Button
          variant="primary"
          size="lg"
          shape="d"
          disabled={!folder.valid || same}
          onClick={() => {
            if (!folder.choice) return;
            L.closeModal();
            L.moveClient(folder.choice);
          }}
        >
          <CapsLabel>Переместить</CapsLabel>
        </Button>
      </ModalActions>
    </ModalShell>
  );
}
