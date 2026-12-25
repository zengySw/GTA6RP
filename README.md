# GTA6RP Launcher

Rust-first desktop launcher prototype для **Linux x86_64** (ветка `linux`) с Axum API бэкендом.
Клиент на Slint, сейчас в режиме synthetic fixture — не устанавливает и не запускает
настоящую GTA VI. До официального PC-релиза и валидации законного пути интеграции
используются только синтетические фикстуры. Код остаётся кроссплатформенным: сборка
под Windows сохраняется, но эта ветка проверяется и поставляется в первую очередь для Linux.

## Стек технологий

| Область | Технология |
|---------|------------|
| Desktop UI | Slint (декларативный `.slint`, без браузера) |
| Desktop logic | Rust |
| Async runtime | Tokio |
| HTTP client | Reqwest (blocking, в фоновых потоках) |
| Backend | Axum |
| Database | PostgreSQL (backend) + SQLite (local state) |
| Database access | SQLx |
| Serialization | Serde |
| Logging | tracing |
| Hashing | SHA-256, Argon2id |
| Build | cargo (edition 2024, rust 1.95+; toolchain 1.100.0) |

## Структура репозитория

```
gta6rp/
├── Cargo.toml                 # Workspace (лаунчер, updater, manifest tool, API, crates)
├── PLAN.md                    # Главный план разработки (11 фаз)
├── AGENTS.md                  # Инструкции для агентов-разработчиков
├── README.md                  # Этот файл
├── apps/
│   ├── api/                   # Axum бэкенд (auth, health, OpenAPI, PostgreSQL)
│   ├── launcher/              # Slint десктоп-клиент (main, auth_client, UI)
│   ├── manifest-tool/         # gta6rp-manifest: build/sign/verify/check
│   └── updater/               # gta6rp-updater: установка обновлений и откат
├── crates/
│   ├── domain/                # ScreenState, RelativePath, Settings
│   ├── application/           # ApplicationCore, EventBus, CancellationToken
│   ├── installation/          # SafeRoot, атомарная запись, free space
│   ├── local-store/           # SQLite локальное состояние
│   ├── download-engine/       # загрузка пакетов
│   ├── manifest-engine/       # схема и валидация manifest
│   ├── verification/          # Ed25519-подписи и наборы ключей
│   ├── update-engine/         # проверка релизов и handoff в updater
│   └── game-provider/         # интеграция с игровым клиентом (fixtures)
├── packaging/linux/           # .desktop-файл для Linux
├── scripts/linux/             # run/build/install/package для Linux
├── docs/                      # архитектура, API, БД, ADR, аудит
├── infrastructure/compose/    # Docker Compose для PostgreSQL
└── graphify-out/              # Граф знаний (граф кодовой базы)
```

## Архитектура

Основные правила (см. `AGENTS.md`):

1. **UI не работает с файловой системой, БД и CDN напрямую.**
2. **Domain не зависит от Slint, HTTP или SQLx.**
3. **Длительные операции выполняются в фоновых задачах.**
4. **Backend — модульный монолит, не набор микросервисов.**
5. **Клиент не исполняет произвольные команды, полученные с Backend.**
6. **UI не содержит secret-ключей.**

### Слои

- **`crates/domain`** — чистые доменные типы: конечный автомат экранов (`ScreenState`/`ScreenAction`), валидация относительных путей (`RelativePath`), настройки (`Settings`). Нет зависимостей от инфраструктуры.
- **`crates/application`** — оцияфно-независимые примитивы: `ApplicationCore` (редуктор состояний вне UI-потока), `EventBus` (broadcast канал событий), `CancellationToken`, `ShutdownSupervisor`, `LocalStatePort` (порт для локального состояния).
- **`crates/installation`** — безопасная запись файлов в канонизированный корень (`SafeRoot`), отказ от симлинков, атомарная запись через temp-файл + rename, проверка свободного места.
- **`crates/local-store`** — SQLite через SQLx: настройки, выбранный путь установки, активный manifest ID, чекпоинты скачивания, восстановление после аварийного завершения.
- **`apps/launcher`** — Slint UI, точка входа, `auth_client` (регистрация/логин/refresh/logout; токен хранится в системном защищённом хранилище: Secret Service на Linux, Credential Manager на Windows, с in-memory fallback), мост `ApplicationCore → Slint` через `invoke_from_event_loop`.
- **`apps/api`** — Axum API: регистрация, логин, refresh-токены с ротацией, `/users/me`, health, OpenAPI, CORS, rate limiting, graceful shutdown.

## Быстрый старт на Linux

### Требования

- Linux x86_64 с графической сессией Wayland или X11
- Rust 1.95+ (в репозитории закреплён 1.100.0 в `rust-toolchain.toml`) с `rustfmt` и `clippy`
- Системные библиотеки для Slint/winit:

```sh
sudo apt-get update
sudo apt-get install -y libfontconfig1-dev libxkbcommon-dev libwayland-dev libx11-dev libxcb1-dev
```

Для Fedora:

```sh
sudo dnf install fontconfig-devel libxkbcommon-devel wayland-devel libX11-devel libxcb-devel
```

### Сборка и запуск

```sh
# Собрать всё
cargo build --workspace

# Проверить форматирование
cargo fmt --all -- --check

# Проверить линтер
cargo clippy --workspace --all-targets --all-features -- -D warnings

# Запустить все тесты
cargo test --workspace

# Запустить лаунчер (из workspace)
./scripts/linux/run.sh
# или напрямую
cargo run -p gta6rp-launcher

# Запустить API бэкенд (требуется PostgreSQL; читает .env)
./scripts/linux/run-api.sh
```

### Release-сборка и установка

```sh
# Собрать dist/gta6rp-linux-x86_64/ и tar.gz, а также update zip
./scripts/linux/build-release.sh

# Установить для текущего пользователя (~/.local/share/gta6rp + .desktop)
./scripts/linux/install.sh
```

`build-release.sh` кладёт рядом `gta6rp-launcher`, `gta6rp-updater`, `dreamrp.desktop` и иконку.
`install.sh` не требует root: копирует файлы в `$XDG_DATA_HOME/gta6rp` (по умолчанию
`~/.local/share/gta6rp`), а ярлык — в `$XDG_DATA_HOME/applications/dreamrp.desktop`.
После установки лаунчер запускается из меню приложений или командой
`${XDG_DATA_HOME:-$HOME/.local/share}/gta6rp/gta6rp-launcher`.

### Linux-интеграция

- Окно: frameless-режим с собственными кнопками на Wayland и X11; при проблемах с
  композитором можно вернуть системную рамку: `GTA6RP_WINDOW_FRAME=native`.
- Локальное состояние: `$XDG_CONFIG_HOME/gta6rp/launcher.db` (по умолчанию
  `~/.config/gta6rp/launcher.db`), обновления — в `.../updates/`.
- Refresh-токен: Secret Service, если он доступен; иначе токен живёт только в памяти
  (вход работает, но сессия не запоминается после закрытия).
- Обновление лаунчера: `gta6rp-updater` запускается рядом с лаунчером, проверяет
  подпись метаданных релиза и дайджест пакета, атомарно устанавливает файлы с
  сохранением executable-бита и откатывается при неудачном запуске.

API-бэкенд читает настройки из переменных окружения и сам `.env` не загружает.
`scripts/linux/run-api.sh` загружает `.env` без выполнения shell-кода и, если установлен
пользовательский PostgreSQL (`$HOME/.local/share/gta6rp-dev/{pg,data}`, переопределяется
`GTA6RP_PG_BIN` и `GTA6RP_PGDATA`), запускает его перед API.

Для PostgreSQL через Docker Compose скопируйте `.env.example` в `.env`, настройте
`POSTGRES_PASSWORD` и `DATABASE_URL` и поднимите базу:

```sh
cp .env.example .env
docker compose -f infrastructure/compose/docker-compose.yml up -d postgres
./scripts/linux/run-api.sh
```

Лаунчер не запускает backend сам: `GTA6RP_API_BASE_URL` по умолчанию указывает на
`http://127.0.0.1:8080/api/v1`. Если API или PostgreSQL не запущены, вход покажет
«Сервис аккаунтов недоступен. Проверьте подключение.».

### Headless-проверка UI

Для проверки отрисовки без окна на Linux:

```sh
GTA6RP_SNAP_HEADLESS=1 GTA6RP_SNAPSHOT_DIR=/tmp/gta6rp-snapshots \
  cargo run -p gta6rp-launcher --features dev-snapshots
```

Кадры экранов сохраняются в PPM в указанном каталоге.

## Дорожная карта

Проект разделён на 11 фаз (см. `PLAN.md`):

| Фаза | Название | Статус |
|------|----------|--------|
| 0 | Technical Validation & Foundation | В процессе (Slint spike) |
| 1 | UI Foundation | В процессе |
| 2 | Backend Foundation | Частично (API реализован, контрактные тесты не начато) |
| 3 | Accounts & Security | Частично (auth реализован, RBAC нет) |
| 4 | Rust Core & Local State | В процессе (ApplicationCore, LocalStore подключены) |
| 5 | Download Engine | Частично (движок и очередь реализованы) |
| 6 | Manifest, Verification & Installation | Частично (manifest tool, Ed25519, установка и откат) |
| 7 | Game Manager | Не начато |
| 8 | Launcher Updates & Releases | Частично (updater, подписанные релизы, handoff) |
| 9 | Servers, News & Settings | Не начато |
| 10 | Admin API & Admin Panel | Частично (manifest tool; Admin API нет) |
| 11 | QA, Security & Release Candidate | Не начато |

## Важные ограничения

- **До официального PC-релиза GTA VI настоящая интеграция и запуск не считаются реализованными.** Вместо этого используется synthetic fixture — искусственная папка с тестовыми файлами.
- Пока не реализуются RP-модификации, игровые интеграции, скрипты внутри игры, внедрение кода, обход DRM/античита и распространение игровых бинарников без прав.
- Лаuncher не устанавливает и не запускает GTA VI.

## Граф знаний

Проект analysing через graphify. Результат находится в `graphify-out/`:
- `graph.json` — сырые данные графа
- `GRAPH_REPORT.md` — текстовый отчёт с communautés, узлами, связями

## Лицензия

Этот проект лицензирован под **Zengy Source-Available License 1.0 (ZSAL-1.0)**.

Вы свободны:

- Просматривать, изучать и скачивать исходный код.
- Использовать проект для персональных и некоммерческих целей.
- Модифицировать исходный код.
- Создавать и публиковать форки.
- Распространять оригинальные или модифицированные версии бесплатно.

Вы обязаны:

- Сохранять исходные уведомления об авторских правах и лицензию.
- Давать соответствующую кредит(original author).
- Чётко идентифицировать ваши изменения.
- Делать исходный код модификаций доступным при распространении модифицированных версий.
- Распространять производные работы под той же лицензией.

**Коммерческое использование не разрешено без предварительного письменного разрешения правообладателя.**

Это включает продажу программного обеспечения, предоставление платного доступа, включение в коммерческие продукты или использование как часть платных услуг.

Для коммерческих лицензионных запросов, пожалуйста, свяжитесь с правообладателем.

См. файл [LICENSE](LICENSE) для полного текста.

**Примечание:** Это Source-Available лицензия, а не лицензия, одобренная OSI (Open Source Initiative).
