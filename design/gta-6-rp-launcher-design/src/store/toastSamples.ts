import type { Toast, ToastTone } from "../types";

/* Sample toasts for ?toast=<tone> snapshots. Each one is consistent with the default
   «ready» dock it is shown over. Actions are inert in stills. */
export function sampleToast(tone: ToastTone): Omit<Toast, "id"> {
  switch (tone) {
    case "success":
      return { tone, title: "Файлы в порядке", text: "48 211 файлов проверено, повреждений нет." };
    case "warn":
      return { tone, title: "Мало места на диске D:", text: "Свободно 18 ГБ. Следующее обновление может не поместиться.", action: { label: "Освободить место", run: () => {} } };
    case "error":
      return { tone, title: "Не удалось сохранить отчёт", text: "Нет доступа к папке «Рабочий стол». Выберите другую папку.", action: { label: "Выбрать папку…", run: () => {} } };
    default:
      return { tone, title: "Ocean Drive Sprint через 15 минут", text: "Лобби уже открыто на сервере Sunset.", action: { label: "Открыть новость", run: () => {} } };
  }
}
