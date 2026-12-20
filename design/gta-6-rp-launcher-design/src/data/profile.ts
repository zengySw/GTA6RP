export interface Character {
  name: string;
  role: string;
  level: number;
  cash: string;
  serverId: string;
  last: string;
}

export const PROFILE = {
  nick: "Vince_Moreno",
  tier: "Prime",
  level: 27,
  dreamId: "DRP-••••-4821",
  dreamIdFull: "DRP-7305-4821",
  email: "v•••••@example.com",
  /** Genitive, as in «в городе с марта 2025». */
  since: "марта 2025",
  hoursTotal: 386,
  hoursTwoWeeks: 21.5,
  sessions: 142,
  avgSession: "2 ч 43 мин",
  nickChangeIn: "12 дней",
  passwordChanged: "3 месяца назад",
  slots: 3,
  /** Hours per day for the last 14 days, oldest first. */
  days: [
    { d: "12", h: 1.4 },
    { d: "13", h: 0 },
    { d: "14", h: 2.1 },
    { d: "15", h: 3.2 },
    { d: "16", h: 0.8 },
    { d: "17", h: 4.6 },
    { d: "18", h: 3.9 },
    { d: "19", h: 2.5 },
    { d: "20", h: 1.2 },
    { d: "21", h: 3.8 },
    { d: "22", h: 0.6 },
    { d: "23", h: 4.4 },
    { d: "24", h: 5.6 },
    { d: "25", h: 3.4 },
  ],
  characters: [
    { name: "Vince Moreno", role: "Совладелец автосалона «Sunset Motors»", level: 27, cash: "$1 284 500", serverId: "sunset", last: "вчера" },
    { name: "Dario Kane", role: "Детектив городской полиции", level: 11, cash: "$86 200", serverId: "coral", last: "3 дня назад" },
  ] as Character[],
};

export const characterOn = (serverId: string) => PROFILE.characters.find((c) => c.serverId === serverId);
