import { IMG, MOODS, type Shot } from "./photos";

/* All content is synthetic demo data for the DreamRP prototype. Live numbers
   (online, ping, uptime, queue) come from the backend in the real client. */

export type ServerStatus = "online" | "busy" | "maintenance";

export interface GameServer {
  id: string;
  name: string;
  district: string;
  long: string;
  online: number;
  max: number;
  ping: number;
  status: ServerStatus;
  region: string;
  mode: string;
  tags: string[];
  features: string[];
  /** Each server owns one photograph and one colour mood. Never the season hero. */
  photo: Shot;
  whitelist?: boolean;
  queue?: number;
  /** Minutes per queue slot, for the «≈ N мин» estimate. */
  queuePace?: number;
  uptime: string;
  /** Local time the server reopens (shown with «по вашему времени»). */
  back?: string;
  /** Extra entry requirement shown in the detail panel. */
  entry?: string;
  age?: number;
}

export const SERVERS: GameServer[] = [
  {
    id: "sunset",
    name: "Sunset",
    district: "Ocean Drive",
    long: "Флагман DreamRP. Живая экономика, госструктуры, семьи и картели — здесь начинаются самые громкие истории города.",
    online: 1284,
    max: 2000,
    ping: 24,
    status: "online",
    region: "Франкфурт",
    mode: "Classic RP",
    tags: ["RU", "Голос"],
    features: ["Голосовой чат 3D", "48 работ и бизнесов", "Сезонные ивенты", "Помощь новичкам в игре"],
    photo: { src: IMG.neon, focus: "26% 52%", zoom: 1.12, mood: MOODS.sunset },
    uptime: "99,98%",
  },
  {
    id: "midnight",
    name: "Midnight",
    district: "Little Havana",
    long: "Молодой сервер с незанятым рынком недвижимости и свободными местами в организациях. Лучший выбор, чтобы начать с нуля.",
    online: 968,
    max: 2000,
    ping: 27,
    status: "online",
    region: "Франкфурт",
    mode: "Classic RP",
    tags: ["RU", "Голос"],
    features: ["Свободная недвижимость", "Опыт ×2 до 10 уровня", "Голосовой чат 3D", "Общие ивенты с Sunset"],
    photo: { src: IMG.heist, focus: "86% 46%", zoom: 1.3, mood: MOODS.midnight },
    uptime: "99,95%",
  },
  {
    id: "harbor",
    name: "Harbor",
    district: "Порт и марина",
    long: "Сервер для тех, кто любит торговлю: порт, грузоперевозки, яхтенные причалы и серый рынок. В часы пик бывает очередь.",
    online: 1876,
    max: 2000,
    ping: 31,
    status: "busy",
    region: "Варшава",
    mode: "Economy RP",
    tags: ["RU", "Голос"],
    features: ["Расширенная экономика", "Морская логистика", "Аукцион недвижимости", "Приоритетный вход для Prime"],
    photo: { src: IMG.marina, focus: "60% 30%", zoom: 1.1, mood: MOODS.harbor },
    queue: 14,
    queuePace: 0.3,
    uptime: "99,91%",
  },
  {
    id: "coral",
    name: "Coral Keys",
    district: "Острова",
    long: "Для тех, кто ценит глубину. Обязательные отыгровки, реалистичные ранения и последствия каждого решения.",
    online: 412,
    max: 800,
    ping: 33,
    status: "online",
    region: "Франкфурт",
    mode: "Hardcore RP",
    tags: ["RU", "18+"],
    features: ["Перманентная смерть", "Реалистичная медицина", "Минимальный HUD", "Строгие отыгровки"],
    photo: { src: IMG.keys, focus: "46% 70%", zoom: 1.15, mood: MOODS.coral },
    uptime: "99,97%",
    entry: "Перед первым входом — тест по правилам, 10 вопросов",
    age: 18,
  },
  {
    id: "mangrove",
    name: "Mangrove",
    district: "Болота",
    long: "Полигон DreamRP: здесь раньше всех появляются новые системы — охота, аэролодки, экспедиции. Прогресс может сбрасываться.",
    online: 126,
    max: 300,
    ping: 44,
    status: "online",
    region: "Хельсинки",
    mode: "Бета-тест",
    tags: ["Бета"],
    features: ["Ранний доступ к механикам", "Связь с разработчиками", "Награды за баг-репорты", "Возможны вайпы"],
    photo: { src: IMG.swamp, focus: "62% 58%", zoom: 1.25, mood: MOODS.mangrove },
    whitelist: true,
    uptime: "98,40%",
  },
  {
    id: "ember",
    name: "Ember",
    district: "Промзона",
    long: "Переезжаем на новое железо с повышенным тикрейтом. Персонажи и имущество в безопасности.",
    online: 0,
    max: 1500,
    ping: 0,
    status: "maintenance",
    region: "Варшава",
    mode: "Classic RP",
    tags: ["RU"],
    features: ["Тикрейт 60 Гц после работ", "Компенсация: 3 дня Prime", "Все данные сохранены"],
    photo: { src: IMG.cars, focus: "40% 8%", zoom: 1.55, mood: MOODS.ember },
    uptime: "—",
    back: "18:00",
  },
];

export const totalOnline = (list: GameServer[]) => list.reduce((a, s) => a + s.online, 0);
export const openCount = (list: GameServer[]) => list.filter((s) => s.status !== "maintenance").length;
