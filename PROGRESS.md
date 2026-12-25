# Прогресс разработки

## Общее состояние
- Ветка: `linux`
- Текущий этап: **PHASE 8 — Launcher Updates & Releases (в процессе)**
- Платформа поставки ветки: **Linux x86_64** (Wayland/X11); кроссплатформенный код
  и сборка под Windows сохранены

## План фаз (из PLAN.md)

| Фаза | Статус | Комментарий |
|------|--------|-------------|
| PHASE 0 | ✅ | Technical Validation & Foundation |
| PHASE 1 | ✅ | UI Foundation |
| PHASE 2 | ✅ | Backend Foundation |
| PHASE 3 | ✅ | Accounts & Security |
| PHASE 4 | ✅ | Rust Core & Local State |
| PHASE 5 | ✅ | Download Engine |
| PHASE 6 | ✅ | Manifest, Verification & Installation |
| PHASE 7 | ✅ | Game Manager |
| PHASE 8 | 🔄 | Launcher Updates & Releases |
| PHASE 9 | ⬜ | Servers, News & Settings |
| PHASE 10 | 🔄 | Admin API & Admin Panel (10.2: локальная часть manifest tool) |
| PHASE 11 | ⬜ | QA, Security & Release Candidate |

## PHASE 6 — завершённые MVP

### MVP 6.1 — Manifest schema и валидация (завершено)
- Crate `crates/manifest-engine`
- Schema version 1
- File entries (path, size, sha256, download URL)
- Platform/channel fields
- Manifest ID
- Signature metadata
- Serde validation (deserialize с deny_unknown_fields)
- 13 тестов, все проходят

### MVP 6.2 — Подпись и проверка манифеста (завершено)
- Crate `crates/verification` (HMAC-SHA256 для тестирования)
- Тестовая пара ключей (generate/from_bytes)
- Подпись манифеста (sign_manifest)
- Проверка корректной подписи (verify_manifest)
- Отклонение изменённого манифеста
- Отклонение неизвестного ключа
- Отклонение неподписанного манифеста
- Дизайн ротации ключей (key_id в подписи)
- Закрытый ключ вне клиента (только VerificationKey в клиенте)
- 7 тестов, все проходят

### MVP 6.3 — Install plan и diff (завершено)
- Crate `crates/installation` расширение - InstallPlan
- Сравнение локального состояния с манифестом
- Missing/changed/extra файлы
- Install plan (InstallPlan, InstallPlanEntry, InstallAction)
- Общий объём изменений (total_download_size, total_action_count)
- Проверка свободного места (через ensure_free_space)
- 13 тестов, все проходят

### MVP 6.4 — Staging, journal, rollback (завершено)
- Staging directory support
- Проверка перед применением
- Журнал операций (InstallJournal)
- Безопасное применение (apply_install_plan)
- Восстановление незавершённой операции (rollback_journal)
- Rollback
- Защита пользовательских файлов (через SafeRoot)

## PHASE 7 — Game Manager (завершён)

### MVP 7.1 — Synthetic fixture (завершено)
- Crate `crates/game-provider`
- Synthetic fixture тестовая структура каталогов
- Тестовый manifest
- Тестовое приложение
- FixtureGameProvider
- Обнаружение и проверка установки
- 6 тестов, все проходят

### MVP 7.2 — Установка fixture (завершено)
- Выбор каталога (SafeRoot::open)
- Проверка доступности (SafeRoot::open)
- Проверка свободного места (через ensure_free_space)
- Отображение состояния (через DownloadProgress/verification)
- Установка fixture (install_fixture)
- Проверка и восстановление (verify_installed, restore_installation)
- Обновление (через переустановку)

### MVP 7.3 — Запуск тестового приложения (завершено)
- Запуск тестового приложения (launch_game)
- PID (из процесса)
- Мониторинг процесса (is_process_running)
- Обработка завершения (wait_for_process)
- Запрет повторного запуска (через проверку запущенного процесса)
- Ошибки отсутствующего executable (NotFound error)
- Безопасные аргументы запуска (без shell, только явные аргументы)

### CHECKPOINT 7
- Fixture обнаруживается и устанавливается.
- Повреждённая установка восстанавливается.
- Тестовое приложение запускается.
- Состояние процесса корректно.
- Game Provider независим от UI.
- Реальная GTA VI не заявлена поддерживаемой без проверки.

## PHASE 8 — Launcher Updates & Releases (в процессе)

### MVP 8.1 — Release metadata и версионирование (завершено)
- Crate `crates/update-engine`
- Release metadata (версия, канал, URL манифеста, размер, SHA-256, примечания)
- Semantic versioning (parse_version, Version тип)
- Stable/beta каналы (ReleaseChannel)
- Minimum supported version (проверка в check_update)
- Release notes (ReleaseNotes тип)
- Подпись metadata (Ed25519 через sign_release_metadata/verify_signature)
- UpdateChecker с проверкой обновлений, сигнатур, каналов, минимальной версии
- 11 тестов, все проходят

### MVP 8.2 — Проверка обновлений при старте (в процессе)
- [x] Проверка обновлений при старте
  - Автоматическая проверка при старте окна (`release_client::check_at_startup`)
  - Ручная проверка из страницы «О лаунчере» (`check-launcher`)
  - Проверка выполняется в фоновом потоке, UI callback не делает I/O
- [x] Источник метаданных: `GET /api/v1/launcher/release` в `apps/api`
  - Метаданные подписываются сервером (`GTA6RP_RELEASE_SIGNING_KEY`)
  - Клиент проверяет подпись (`GTA6RP_RELEASE_VERIFICATION_KEY`)
  - Без ключа проверки клиент отклоняет обновление
- [x] Скачивание обновлений
  - `gta6rp_update_engine::download_release_package` через `download-engine`
  - Пакет качается в staging-каталог лаунчера (`<local state>/updates`)
  - Только HTTPS (для локальной разработки — loopback по HTTP)
  - Имя файла берётся из URL и не может выйти за пределы staging-каталога
  - Хост пакета должен быть в списке `GTA6RP_RELEASE_ALLOWED_HOSTS`
  - Таймаут запроса считается из подписанного размера пакета
- [x] Проверка подписи и целостности пакета
  - Размер и SHA-256 сверяются с подписанными метаданными
  - Несовпавший пакет удаляется и не принимается
  - Пакет читается в память и проверяется там: распаковываются ровно те байты,
    которые сверены с подписью (файл на диске может быть изменён при чтении,
    копия в памяти — нет)
  - Распакованные и установленные файлы сверяются по дайджесту с содержимым
    пакета, поэтому устанавливается только содержимое релиза
  - Redirect на другой хост не отслеживается: цель redirect проверяется той же
    политикой (TLS + allowlist хостов), что и исходный URL; понижение схемы
    (https → http) запрещено
- [x] Передача управления updater/bootstrapper
  - Новый бинарь `apps/updater` (`gta6rp-updater`)
  - Лаунчер пишет запрос передачи управления (`UpdateHandoff`) и запускает updater
  - Запрос содержит только путь пакета и подписанные метаданные; корень
    установки и имя лаунчера передаются через окружение, поэтому изменённый
    запрос не может перенести установку или запустить другой файл
  - Updater сам проверяет подпись метаданных и дайджест пакета своим ключом
  - Пакет — zip, распаковка идёт в staging внутри корня установки
  - Пути внутри пакета проверяются: `..`, абсолютные пути и symlink отклоняются
  - Внутренние имена каталогов строятся из номера версии и хеша, а не из
    сырой строки версии
  - Запрос метаданных API: redirect разрешён только внутри того же origin
- [x] Проверка запуска новой версии
  - Новый лаунчер пишет маркер готовности (`GTA6RP_LAUNCHER_READY_MARKER`)
    с токеном, который выдаёт updater
  - Updater ждёт маркер и проверяет, что процесс новой версии ещё жив
  - Если лаунчер умер, не поднялся или завис — процесс завершается и идёт откат
- [x] Rollback
  - Журнал операций (`InstallJournal`) + резервная копия заменённых файлов
  - Откат восстанавливает прежние файлы и удаляет новые
  - Откат срабатывает и при ошибке установки, и при ошибке запуска
  - Журнал удаляется раньше резервной копии, поэтому не бывает журнала без
    бэкапа; отсутствующий бэкап при откате — ошибка, а не повод удалить файл
  - После отката запускается прежняя версия лаунчера
  - Прежняя версия может быть старше протокола маркера: тогда достаточно, чтобы
    процесс не упал сразу после старта
  - Updater пишет отчёт об ошибке (`GTA6RP_UPDATE_ERROR_FILE`) до запуска
    лаунчера, лаунчер показывает его при старте
  - Прерванное обновление восстанавливается: лаунчер находит журнал в корне
    установки и передаёт управление updater в режиме `--recover`, тот
    возвращает прежние файлы и запускает лаунчер снова
  - Установка поверх любого невосстановленного журнала (в том числе другой
    версии) отклоняется, а оставшийся журнал восстанавливается вместо запуска
    полуобновлённой установки
  - Неудачное восстановление не уничтожает журнал: попытка повторяется при
    следующем старте лаунчера, а пользователь видит отчёт об ошибке
  - Ошибка до начала установки (неверная подпись, чужой пакет, ошибка
    распаковки) не оставляет пользователя без лаунчера: updater пишет отчёт и
    запускает прежнюю установленную версию
  - Резервная копия пишется во временный файл и переименовывается на место:
    прерванная копия никогда не выглядит как готовый бэкап
  - В журнале хранятся размер и SHA-256 бэкапа: усечённый или повреждённый
    бэкап не восстанавливается поверх установленного файла, а откат
    завершается ошибкой; восстановление проверяет дайджест копии до rename
  - Повторная попытка установки переиспользует бэкап и его метаданные из журнала
    (дайджест не пересчитывается), не дописывает дубль записи, а для файла,
    созданного этой же попыткой, бэкап не требуется
  - Ошибки целостности (дайджест, усечение) не повторяются 60 раз: откат
    завершается сразу
  - Бэкап от прошлой сессии не принимается за эталон: он используется, только
    если совпадает по содержимому с заменяемым файлом
  - Неудачный откат не оставляет пользователя без лаунчера: установленный
    executable запускается, а отчёт пишется в файл ошибки
  - Восстановление запускается независимо от доступности каталога отчётов

Тесты всего: 299 (workspace). В затронутых крейтах: `apps/api` — 9,
`crates/update-engine` — 46 (скачивание, отказ по дайджесту и размеру, HTTPS,
allowlist хостов, таймаут, имя файла, URL-политика, redirect на чужой хост,
запрет понижения схемы при redirect, порядок версий semver, строгий разбор
версии, prerelease+build, большие numeric-идентификаторы, build-only релиз,
передача управления, набор доверенных ключей и ротация), `apps/launcher` — 72 (процент загрузки, хранение
проверенных метаданных, приём подписанного и ротированного релиза, отказ для
изменённого/неподписанного/чужеканального/недоверенного релиза, чтение канала,
запрос передачи управления, отчёт об ошибке, проверка origin при redirect,
Linux-название ОС и Linux-пути в подсказках),
`apps/updater` — 29 (распаковка,
безопасные пути, отказ по подписи и дайджесту, полный цикл установки и запуска,
откат с прежней версией, восстановление прерванного обновления, запуск
лаунчера при восстановлении без журнала, восстановление без бэкапа, проверка
подменённого файла, запуск прежнего лаунчера при отклонённом пакете, запуск
лаунчера при неудачном откате, установка поверх чужого журнала с его
восстановлением, отчёт об ошибке до запуска лаунчера, отчёт существует к
моменту старта восстановленного лаунчера, отсутствие retry для ошибок
целостности, лимит числа записей в пакете, сохранение Unix executable-бита при
распаковке),
`crates/installation` — 25 (установка, откат, повторная установка нового файла
и заменённого файла, отсутствие бэкапа при повторной установке, откат без
бэкапа, откат с усечённым или повреждённым бэкапом, повреждённый бэкап после
повторной установки, замена устаревшего бэкапа, сериализация журнала),
`crates/download-engine` — 6, `apps/manifest-tool` — 18 (3 unit + 15 CLI
integration: build/sign/verify round-trip, in-place подпись, отказ для
неподписанного/чужого/недоверенного/изменённого манифеста, ротация ключей,
dry-run check для изменённых/отсутствующих/лишних файлов, симлинки, не-UTF-8 и
невалидные пути, пустые файлы и каталог, ошибки аргументов и утечка ключа).

### Подпись релизов (Ed25519)
- Закрытый ключ (seed) остаётся на сервере: `GTA6RP_RELEASE_SIGNING_KEY`
- Key ID подписи на сервере: `GTA6RP_RELEASE_SIGNING_KEY_ID` (по умолчанию `release-key-1`)
- Клиент доверяет списку ключей: `GTA6RP_RELEASE_VERIFICATION_KEYS=key_id:hex,key_id:hex`
- Одиночный `GTA6RP_RELEASE_VERIFICATION_KEY` поддержан для `release-key-1`;
  задавать его вместе со списком запрещено
- Открытый ключ выводится из закрытого: `cargo run -p gta6rp-api -- --print-release-verification-key`
- Проверка строгая (`verify_strict`): отклоняются weak-ключи и неканоничные подписи
- Ротация: ADR-0008 (`docs/decisions/ADR-0008-manifest-signatures.md`); key ID
  ограничен ASCII `[A-Za-z0-9._-]`, неизвестный key ID отклоняется
- Тесты: `crates/verification` — 14 (набор ключей, разбор списка ключей,
  отклонение дублей и неизвестного key ID), `crates/update-engine` — ключевой
  набор в `UpdateChecker`, ротация и недоверенный ключ, `apps/api` — подпись
  с настроенным key ID, `apps/launcher`/`apps/updater` — приём ротированного ключа

### MVP 8.3 — Windows installer (не начато)
- Windows installer
- Uninstaller
- Upgrade поверх старой версии
- Подпись издателя
- Чистая Windows VM

### CHECKPOINT 8
- Обновление работает.
- Неподписанный пакет отклоняется.
- Прерванное обновление восстанавливается.
- Неудачный релиз не лишает возможности запустить клиент.
- Installer/uninstaller протестированы.

## PHASE 9 — Servers, News & Settings (не Started)
## PHASE 10 — Admin API & Admin Panel (10.2: локальная часть завершена)

### MVP 10.2 — Manifest tool (локальная часть)
- Crate `apps/manifest-tool`, бинарь `gta6rp-manifest`
- `build`: сканирование каталога, сортировка по пути, SHA-256 и размеры
  потоково, проверка путей через `RelativePath`, отказ для симлинков,
  спецфайлов, не-UTF-8 имён и пустых файлов, HTTPS URL из base + percent-encoding,
  валидация собранного манифеста через `Manifest::from_json`
- `sign`: Ed25519 seed из `GTA6RP_MANIFEST_SIGNING_KEY` (64 hex), `--key-id` по
  умолчанию `release-key-1`, `--out` или перезапись манифеста, ключ не попадает
  в вывод и ошибки
- `verify`: `VerificationKeySet::from_spec` + `verify_manifest`, ненулевой exit
  для неподписанного, чужого, недоверенного или изменённого манифеста
- `check`: dry-run сверка source с manifest (отсутствующие/лишние файлы, размер,
  SHA-256), ненулевой exit при расхождении
- Загрузка объектов, публикация metadata и проверка опубликованной версии не
  реализованы: они требуют Admin API (MVP 10.1)
- 13 тестов (3 unit + 10 CLI integration)

## PHASE 11 — QA, Security & Release Candidate (не Started)

## Изменённые файлы
- `PROGRESS.md` (создан и обновлён)
- `PLAN.md` (обновлён - PHASE 6-8 MVP и чекпоинты помечены выполненными)
- `Cargo.toml` (добавлены crates/manifest-engine, crates/verification, crates/download-engine, crates/game-provider, crates/update-engine, apps/manifest-tool)
- `apps/manifest-tool/` (новый crate — MVP 10.2 локальная часть, 18 тестов)
- `crates/domain/Cargo.toml` (добавлен serde)
- `crates/domain/src/path.rs` (добавлены Serialize, Deserialize для RelativePath)
- `crates/manifest-engine/` (новый crate - MVP 6.1, 13 тестов)
- `crates/verification/` (новый crate - MVP 6.2, 14 тестов)
- `crates/download-engine/` (новый crate - PHASE 5 MVP 5.1-5.3, 6 тестов)
- `crates/game-provider/` (новый crate - PHASE 7 MVP 7.1-7.3, 6 тестов)
- `crates/update-engine/` (новый crate - PHASE 8 MVP 8.1-8.2, 46 тестов)
- `crates/installation/Cargo.toml` (добавлены зависимости serde, serde_json, sha2, hex, gta6rp-manifest-engine)
- `crates/installation/src/safe_root.rs` (добавлен InstallPlan, InstallJournal, MVP 6.3-6.4)
- `crates/installation/src/update.rs` (новый) — применение файлов с резервной копией и
  журналом, откат, поиск незавершённых обновлений, атомарная запись бэкапа,
  проверка размера и SHA-256 бэкапа при откате, переиспользование метаданных
  бэкапа при повторной установке, замена устаревшего бэкапа, 25 тестов

### PHASE 8 MVP 8.2 — текущий срез
- `apps/api/src/lib.rs` — endpoint `GET /api/v1/launcher/release`, подпись метаданных
  серверным ключом, `ReleaseSigningKey`, настраиваемый key ID подписи, вывод
  открытого ключа, проверка конфигурации релиза (некорректное значение → 503), 8 тестов
- `apps/api/src/main.rs` — флаг `--print-release-verification-key`
- `apps/api/src/contracts.rs` — типы релиза убраны, используется общий контракт
  `gta6rp-update-engine`
- `apps/launcher/src/release_client.rs` (новый) — проверка обновлений при старте и
  по кнопке, проверка подписи, скачивание пакета, передача управления updater
  (файловая и процессная работа вне UI callback), восстановление прерванного
  обновления (не зависит от каталога отчётов), запрет redirect за пределы
  origin при запросе метаданных, ограничение числа redirect, форматирование
  размера
- `apps/launcher/src/actions.rs` — удалён фейковый обработчик `check-launcher`,
  который перезаписывал сетевой; `notify` стал публичным
- `apps/launcher/src/main.rs` — подключён `release_client`, вызов проверки при старте,
  запись маркера готовности с токеном, передача управления updater при
  прерванном обновлении
- `apps/launcher/src/local_state.rs` — `updates_dir()` для staging-пакетов
- `apps/launcher/ui/state.slint` — `downloading-launcher`, `launcher-download-progress`,
  `launcher-package-ready`, `installing-launcher`, callback `download-launcher`
- `apps/launcher/ui/pages/system.slint` — кнопка скачивания обновления с прогрессом
  и кнопка установки с перезапуском
- `apps/launcher/ui/app.slint` — баннер обновления: кнопка «Скачать»/«Установить» и
  «Позже» (обработчик `postpone-launcher` скрывает баннер)
- `apps/updater/` (новый бинарь) — проверка подписи, чтение пакета в память и
  сверка дайджеста, безопасная распаковка zip с дайджестом каждого файла и
  лимитами размера и числа записей, потоковая сверка дайджестов, установка с
  журналом, сверка установленных файлов, запуск новой версии, откат при
  ошибке установки и запуска, запуск прежнего лаунчера при ошибке до
  установки и при неудачном откате, отчёт об ошибке до запуска лаунчера,
  запрет установки поверх невосстановленного журнала любой версии с его
  восстановлением, режим `--recover`, набор доверенных ключей, сохранение Unix
  executable-бита из zip, 29 тестов
- `crates/update-engine/src/package.rs` (новый) — скачивание и проверка пакета
  обновления, allowlist хостов, проверка redirect (хост и схема), таймаут по
  размеру, 46 тестов в крейте (включая набор доверенных ключей)
- `crates/update-engine/src/handoff.rs` (новый) — запрос передачи управления между
  лаунчером и updater (только путь пакета и подписанные метаданные)
- `crates/update-engine/src/urls.rs` (новый) — общая политика URL для обновлений
- `crates/update-engine/src/keys.rs` (новый) — набор доверенных ключей релиза из
  окружения: список `GTA6RP_RELEASE_VERIFICATION_KEYS` (`key_id:hex`) и
  одиночный `GTA6RP_RELEASE_VERIFICATION_KEY`, одновременное задание обоих
  переменных отклоняется
- `docs/decisions/ADR-0008-manifest-signatures.md` (новый) — подпись манифестов и
  метаданных релизов Ed25519, формат доверия клиентов и процедура ротации ключа
- `crates/update-engine/src/lib.rs` — публичный реэкспорт ключей подписи,
  `RELEASE_KEY_ID`, варианты ошибок `UpdateError::Download` и `UpdateError::UntrustedHost`,
  порядок версий по правилам semver, строгий разбор версии (build metadata
  отделяется до pre-release, пустые части отклоняются), сравнение больших
  numeric-идентификаторов, политика build-only релизов
- `crates/verification/src/lib.rs` — переход на Ed25519: `SigningKeyHandle` с закрытым
  seed, `VerificationKey` с открытым ключом, строгая проверка, `VerificationKeySet`
  (набор доверенных ключей с key ID и разбором `key_id:hex`), 14 тестов
- `crates/download-engine/src/lib.rs` — настраиваемый таймаут запроса
  (`DownloaderConfig::with_timeout`), проверка цели redirect
  (`DownloaderConfig::with_redirect_check`), тест-сервер больше не переиспользует порт
  (была гонка, из-за которой тест падал в параллельном прогоне)
- `docs/api/openapi.yaml` — контракт нового endpoint, алгоритм подписи Ed25519,
  подпись в обязательных полях ответа
- `.env.example` — переменные ключей подписи, allowlist хостов, путь updater и
  протокол между лаунчером и updater (без значений)

## Linux-порт (ветка `linux`)
- ОС и подсказки: `sample_content::os_name` возвращает `Linux`; пути `places`
  на Linux — `/mnt/library/DreamRP` и `/opt/DreamRP`; `default_install_dir`
  использует `HOME`
- Окно: `window_chrome` на Wayland/X11 — frameless с собственными кнопками и
  app id `dreamrp`; `GTA6RP_WINDOW_FRAME=native` возвращает системную рамку
- Локальное состояние: `$XDG_CONFIG_HOME/gta6rp/launcher.db` (fallback
  `~/.config/gta6rp`), обновления в `.../updates/`
- Токен: Secret Service через `keyring`, при недоступности — in-memory fallback
- Updater: ищет `gta6rp-updater` без `.exe` рядом с лаунчером, пакет zip
  сохраняет Unix-права, установка и откат атомарны
- Сборка и установка: `scripts/linux/run.sh`, `build-release.sh` (bundle,
  tar.gz, update zip через `scripts/linux/package-update.py`),
  `install.sh` (без root: `$XDG_DATA_HOME/gta6rp` + `dreamrp.desktop` + иконка),
  `packaging/linux/dreamrp.desktop` (id совпадает с Wayland app_id `dreamrp`)
- CI: `.github/workflows/linux.yml` (release bundle, установка в temp XDG,
  `desktop-file-validate`, artifact)
- Backend: `scripts/linux/run-api.sh` загружает `.env` без shell-выполнения
  значений и при наличии поднимает пользовательский PostgreSQL 18.7
  (`~/.local/share/gta6rp-dev`). Проверено: `/api/v1/health` — 200,
  register → login → `/users/me` → refresh с ротацией → logout →
  отозванный access-токен получает 401
- Проверено на Linux: `cargo test --workspace` (299 тестов), release-сборка,
  headless-рендер `home.ppm` 1440x900, запуск установленного лаунчера в
  Wayland-сессии (создаёт `launcher.db`), manifest tool `build/sign/check` с
  `platform=linux-x64`

## Блокеры
- Windows не даёт заменить запущенный exe: сам updater нельзя обновить из пакета,
  пока он работает. Сейчас updater обновляет только файлы лаунчера, обновление
  updater остаётся за установщиком (MVP 8.3). На Linux ограничение не действует
  (запущенный файл можно заменить), но формат пакета общий
- Key rotation закрыт: клиент доверяет списку ключей с key ID, сервер задаёт
  key ID подписи; процедура ротации в ADR-0008

## Следующее действие
- Linux: e2e-проверка обновления лаунчера через подписанный релиз и updater
  (API → manifest → zip → установка → перезапуск → откат)
- PHASE 8 MVP 8.3: Windows installer, uninstaller, обновление поверх старой версии
- Собрать рабочий zip-пакет релиза и прогнать цепочку end-to-end: API → проверка →
  скачивание → установка → запуск новой версии → откат при ошибке