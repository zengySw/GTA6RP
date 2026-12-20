/* Client releases and launcher releases (synthetic). */
export type ChangeKind = "new" | "fix" | "tune";

export interface Release {
  version: string;
  date: string;
  size: string;
  sizeMb: number;
  title: string;
  hotfix?: boolean;
  changes: { kind: ChangeKind; text: string }[];
}

export const HOTFIX: Release = {
  version: "1.4.4",
  date: "Сегодня",
  size: "642 МБ",
  sizeMb: 642,
  title: "Исправления",
  hotfix: true,
  changes: [
    { kind: "fix", text: "Вылет при входе в клуб Flamingo Noir" },
    { kind: "tune", text: "Синхронизация транспорта на высокой скорости" },
    { kind: "fix", text: "Микрофон пропадал после сворачивания игры" },
  ],
};

export const RELEASES: Release[] = [
  {
    version: "1.4.3",
    date: "12 ноября",
    size: "1,86 ГБ",
    sizeMb: 1905,
    title: "Неоновый прилив",
    changes: [
      { kind: "new", text: "Ночные гонки: лобби, ставки и рейтинг" },
      { kind: "new", text: "Интерьеры клуба Flamingo Noir" },
      { kind: "tune", text: "Рассинхрон транспорта снижен на 38%" },
      { kind: "fix", text: "Пропадал голосовой чат после смены сессии" },
    ],
  },
  {
    version: "1.4.2",
    date: "9 ноября",
    size: "920 МБ",
    sizeMb: 920,
    title: "Полицейская реформа",
    changes: [
      { kind: "new", text: "Пять уровней розыска и заграждения" },
      { kind: "new", text: "Планшет сотрудника полиции" },
      { kind: "fix", text: "Зависание анимации задержания" },
    ],
  },
  {
    version: "1.4.1",
    date: "5 ноября",
    size: "1,12 ГБ",
    sizeMb: 1147,
    title: "Марина",
    changes: [
      { kind: "new", text: "42 объекта недвижимости у воды" },
      { kind: "new", text: "Ипотека и аренда причалов" },
      { kind: "tune", text: "Интерьеры загружаются вдвое быстрее" },
    ],
  },
  {
    version: "1.4.0",
    date: "1 ноября",
    size: "3,40 ГБ",
    sizeMb: 3482,
    title: "Coral Keys",
    changes: [
      { kind: "new", text: "Новый hardcore-сервер" },
      { kind: "new", text: "Система ранений и медицины" },
      { kind: "fix", text: "Более 60 исправлений карты" },
    ],
  },
];

export const BASE_VERSION = RELEASES[0].version;

/** The launcher updates itself separately from the client (PLAN.md §2). */
export const LAUNCHER = {
  current: "0.9.0",
  build: "2291",
  next: "0.9.1",
  nextNotes: "Быстрее докачивает после обрыва связи",
};
