/* Client packages for integrity checks. Neutral names: the launcher delivers DreamRP
   packages for the synthetic fixture, it does not distribute a game world. */
export interface ClientPackage {
  id: string;
  name: string;
  size: number;
  files: number;
}

export const PACKAGES: ClientPackage[] = [
  { id: "core", name: "Основа клиента DreamRP", size: 3.2, files: 2140 },
  { id: "res", name: "Ресурсы серверов", size: 21.4, files: 26380 },
  { id: "season", name: "Сезон 2 «Неоновый прилив»", size: 11.8, files: 14215 },
  { id: "ui", name: "Интерфейс и шрифты", size: 3.2, files: 4120 },
  { id: "voice", name: "Голосовой чат", size: 0.9, files: 1356 },
];

export const TOTAL_FILES = PACKAGES.reduce((a, c) => a + c.files, 0);
export const TOTAL_SIZE = PACKAGES.reduce((a, c) => a + c.size, 0);
/** Packages touched by the 1.4.4 hotfix and the repair task (for per-package states). */
export const PATCHED = ["core", "season", "voice"];
export const DAMAGED = ["core", "res"];

export const INSTALL_PATH = "D:\\Games\\DreamRP";
/** Path the system folder dialog «returns» in the prototype. */
export const PICKED_PATH = "E:\\Games\\DreamRP";

export const DAMAGED_FILES = [
  { path: "bin/net_core.dll", size: "18 МБ" },
  { path: "data/res/interiors_07.pak", size: "164 МБ" },
  { path: "data/res/shaders.pak", size: "30 МБ" },
];
