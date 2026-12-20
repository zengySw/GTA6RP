//! The play view-model: one table for every play state (prototype `src/play.ts`).
//!
//! The dock, the Downloads page and the top-bar badge all render from the
//! [`PlayView`] built here. Everything is a pure function of the domain
//! [`ScreenState`], the simulated progress and a few context values, so the
//! copy is easy to review and to test.
//!
//! The domain state machine has eleven states. The prototype shows a few more
//! sub-states (client not found, applying, moving, queue, interrupted
//! downloads, optional update). They are **not** domain states: they exist
//! only as [`Variant`] overlays that the developer demo menu applies on top of
//! a compatible domain state (see `main.rs`, `demo_target`).

use std::collections::{HashSet, VecDeque};

use gta6rp_domain::screen::{ScreenAction, ScreenState};

use crate::format;

/// Sample client build installed before the hotfix (not a real release).
pub const BASE_BUILD: &str = "1.4.3";
/// Sample hotfix build.
pub const HOTFIX_BUILD: &str = "1.4.4";
/// Progress is tracked in permille.
pub const FULL: u32 = 1000;

/// Sample task sizes in MB (prototype `TASK_MB`).
pub const INSTALL_MB: f64 = 41_472.0;
pub const UPDATE_MB: f64 = 642.0;
pub const REPAIR_MB: f64 = 212.0;
pub const MOVE_MB: f64 = 41_472.0;
/// Sample number of client files.
pub const TOTAL_FILES: u64 = 48_211;

/// What a download is for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskKind {
    Install,
    Update,
    Repair,
}

impl TaskKind {
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Install => "install",
            Self::Update => "update",
            Self::Repair => "repair",
        }
    }

    #[must_use]
    pub const fn size_mb(self) -> f64 {
        match self {
            Self::Install => INSTALL_MB,
            Self::Update => UPDATE_MB,
            Self::Repair => REPAIR_MB,
        }
    }
}

/// Why a download stopped on its own (demo overlay on `Paused`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Interrupt {
    Net,
    Cdn,
    Disk,
    Signature,
}

/// Prototype sub-states that are not part of the domain state machine. Only
/// the developer demo menu sets them.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum Variant {
    #[default]
    None,
    /// On `NotInstalled`: the chosen folder had no client.
    NotFound,
    /// On `Downloading`: unpacking / applying the update.
    Installing,
    /// On `Verifying`: moving the client to another folder.
    Moving,
    /// On `Launching`: waiting in the server queue.
    Queue,
    /// On `Paused`: the download stopped by itself.
    Interrupted(Interrupt),
    /// On `Paused`: a partial download was found on start-up.
    Resumed,
    /// On `UpdateAvailable`: the update is optional.
    UpdateOptional,
}

impl Variant {
    /// Whether the overlay still applies to `state`.
    #[must_use]
    pub const fn fits(self, state: ScreenState) -> bool {
        matches!(
            (self, state),
            (Self::None, _)
                | (Self::NotFound, ScreenState::NotInstalled)
                | (Self::Installing, ScreenState::Downloading)
                | (Self::Moving, ScreenState::Verifying)
                | (Self::Queue, ScreenState::Launching)
                | (Self::Interrupted(_) | Self::Resumed, ScreenState::Paused)
                | (Self::UpdateOptional, ScreenState::UpdateAvailable)
        )
    }
}

/// The selected server as far as the play table needs it.
#[derive(Clone, Copy, Debug)]
pub struct ServerCtx<'a> {
    pub name: &'a str,
    pub maintenance: bool,
    pub back: &'a str,
    pub queue: u32,
    /// Minutes per queue place.
    pub queue_pace: f64,
}

/// Everything the play table reads.
#[derive(Clone, Copy, Debug)]
pub struct PlayCtx<'a> {
    pub state: ScreenState,
    pub variant: Variant,
    pub permille: u32,
    pub offline: bool,
    pub retries: u32,
    pub task: TaskKind,
    pub server: ServerCtx<'a>,
    pub character: Option<&'a str>,
    pub installed: &'a str,
    pub latest: &'a str,
    pub last_verified: &'a str,
    /// Current download speed in tenths of MB/s.
    pub speed_tenths: u32,
    pub on_diagnostics: bool,
    pub looked_in: &'a str,
    pub moving_to: &'a str,
    pub queue_pos: u32,
}

/// Progress shown by the horizon line and the meter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Progress {
    None,
    Scan,
    Value(f32),
}

/// A labelled action with an icon (`PlayAction`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Action {
    pub label: &'static str,
    pub icon: &'static str,
    pub command: &'static str,
}

/// Kind of the dock primary button.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrimaryKind {
    Brand,
    Neutral,
    Busy,
    Live,
}

impl PrimaryKind {
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Brand => "brand",
            Self::Neutral => "neutral",
            Self::Busy => "busy",
            Self::Live => "live",
        }
    }
}

/// One play state as the dock renders it.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayView {
    pub key: String,
    pub tone: &'static str,
    pub label: &'static str,
    pub title: String,
    pub detail: String,
    pub progress: Progress,
    pub horizon: &'static str,
    pub meter: Option<(String, &'static str)>,
    pub primary_kind: PrimaryKind,
    pub primary: Action,
    pub secondary: Option<Action>,
    pub transfer: bool,
}

const fn act(label: &'static str, icon: &'static str, command: &'static str) -> Action {
    Action {
        label,
        icon,
        command,
    }
}

impl PlayView {
    fn new(key: &str, tone: &'static str, label: &'static str) -> Self {
        Self {
            key: key.to_owned(),
            tone,
            label,
            title: String::new(),
            detail: String::new(),
            progress: Progress::None,
            horizon: "brand",
            meter: None,
            primary_kind: PrimaryKind::Brand,
            primary: act("Играть", "play", "play"),
            secondary: None,
            transfer: false,
        }
    }

    fn text(mut self, title: impl Into<String>, detail: impl Into<String>) -> Self {
        self.title = title.into();
        self.detail = detail.into();
        self
    }

    fn primary(mut self, kind: PrimaryKind, action: Action) -> Self {
        self.primary_kind = kind;
        self.primary = action;
        self
    }

    fn secondary(mut self, action: Option<Action>) -> Self {
        self.secondary = action;
        self
    }

    fn horizon(mut self, horizon: &'static str) -> Self {
        self.horizon = horizon;
        self
    }

    fn progress(mut self, fraction: f32, transfer: bool) -> Self {
        self.progress = Progress::Value(fraction);
        self.meter = Some((pct(fraction), "%"));
        self.transfer = transfer;
        self
    }
}

#[allow(clippy::cast_precision_loss)] // Permille values are tiny.
fn fraction(permille: u32) -> f32 {
    permille.min(FULL) as f32 / FULL as f32
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 0..=100.
fn pct(fraction: f32) -> String {
    ((fraction * 100.0).round().clamp(0.0, 100.0) as u32).to_string()
}

/// The prototype phase id for a domain state plus its overlay.
#[must_use]
pub const fn phase_id(state: ScreenState, variant: Variant) -> &'static str {
    match (state, variant) {
        (ScreenState::NotInstalled, Variant::NotFound) => "notFound",
        (ScreenState::NotInstalled, _) => "notInstalled",
        (ScreenState::Detecting, _) => "detecting",
        (ScreenState::Verifying, Variant::Moving) => "moving",
        (ScreenState::Verifying, _) => "verifying",
        (ScreenState::UpdateAvailable, _) => "update",
        (ScreenState::Downloading, Variant::Installing) => "installing",
        (ScreenState::Downloading | ScreenState::Paused, _) => "downloading",
        (ScreenState::Ready, _) => "ready",
        (ScreenState::Launching, _) => "launching",
        (ScreenState::Running, _) => "running",
        (ScreenState::RepairRequired, _) => "repair",
        (ScreenState::Error, _) => "error",
    }
}

/// Whether the launcher is doing file or launch work (prototype `busy`).
#[must_use]
pub const fn is_busy(state: ScreenState) -> bool {
    state.is_busy() || matches!(state, ScreenState::Paused)
}

/// The client build shown as installed in `state` ("" when there is none).
#[must_use]
pub const fn installed_version(state: ScreenState) -> &'static str {
    match state {
        ScreenState::NotInstalled | ScreenState::Detecting => "",
        ScreenState::Ready | ScreenState::Launching | ScreenState::Running => HOTFIX_BUILD,
        _ => BASE_BUILD,
    }
}

/// Whether the hotfix build is already known in `state` (shown in the changelog).
#[must_use]
pub const fn hotfix_known(state: ScreenState) -> bool {
    matches!(
        state,
        ScreenState::UpdateAvailable
            | ScreenState::Downloading
            | ScreenState::Paused
            | ScreenState::Ready
            | ScreenState::Launching
            | ScreenState::Running
    )
}

/// Build the play view for `ctx` (prototype `usePlayView`).
#[must_use]
#[allow(clippy::too_many_lines)] // One flat table keeps the copy easy to review.
pub fn play_view(ctx: &PlayCtx<'_>) -> PlayView {
    use PrimaryKind::{Brand, Busy, Live, Neutral};
    use ScreenState as S;

    let p = fraction(ctx.permille);
    let diag = (!ctx.on_diagnostics).then(|| act("Диагностика", "stethoscope", "diagnostics"));

    // Offline overrides idle states: an online RP cannot be played offline.
    let idle = matches!(
        ctx.state,
        S::Ready | S::UpdateAvailable | S::NotInstalled | S::RepairRequired | S::Error
    );
    if ctx.offline && idle {
        return PlayView::new("offline", "warn", "Нет сети")
            .text(
                "Нет подключения к интернету",
                "Без сети на сервер не попасть. Проверьте кабель или Wi-Fi.",
            )
            .horizon("warn")
            .primary(Neutral, act("Повторить", "rotate-ccw", "reconnect"))
            .secondary(diag);
    }

    match ctx.state {
        S::NotInstalled if ctx.variant == Variant::NotFound => {
            PlayView::new("notFound", "warn", "Не найден")
                .text(
                    format!("Клиент не найден в {}", ctx.looked_in),
                    "Укажите другую папку или установите заново",
                )
                .horizon("warn")
                .primary(Brand, act("Установить", "download", "install-modal"))
                .secondary(Some(act("Другая папка…", "folder-open", "locate")))
        }
        S::NotInstalled => PlayView::new("notInstalled", "brand", "Не установлено")
            .text(
                "Клиент не установлен",
                format!("{} · ≈ 15 мин при 50 МБ/с", format::size(INSTALL_MB)),
            )
            .primary(Brand, act("Установить", "download", "install-modal"))
            .secondary(Some(act("Указать папку…", "folder-open", "locate"))),
        S::Detecting => {
            let mut view = PlayView::new("detecting", "neutral", "Поиск")
                .text("Ищем клиент", format!("Проверяем {}", ctx.looked_in))
                .primary(Busy, act("Поиск…", "loader", ""))
                .secondary(Some(act("Отменить", "x", "cancel")));
            view.progress = Progress::Scan;
            view
        }
        S::Verifying if ctx.variant == Variant::Moving => {
            PlayView::new("moving", "brand", "Перенос")
                .text(
                    format!("Переносим клиент в {}", ctx.moving_to),
                    format!(
                        "{} из {} · играть можно после переноса",
                        format::size(f64::from(p) * MOVE_MB),
                        format::size(MOVE_MB)
                    ),
                )
                .progress(p, true)
                .primary(Busy, act("Перенос…", "loader", ""))
                .secondary(Some(act("Отменить", "x", "cancel")))
        }
        S::Verifying => PlayView::new("verifying", "brand", "Проверка")
            .text(
                "Проверяем файлы",
                format!(
                    "Сверяем с подписанным манифестом · {}",
                    format::eta(f64::from(1.0 - p) * 110.0)
                ),
            )
            .progress(p, true)
            .primary(Busy, act("Проверка…", "loader", ""))
            .secondary(Some(act("Остановить", "x", "cancel"))),
        S::UpdateAvailable if ctx.variant == Variant::UpdateOptional => {
            PlayView::new("updateOptional", "info", "Обновление")
                .text(
                    format!("Доступно обновление {}", ctx.latest),
                    format!(
                        "{} · можно играть и на {}",
                        format::size(UPDATE_MB),
                        ctx.installed
                    ),
                )
                .primary(Brand, act("Играть", "play", "play"))
                .secondary(Some(act("Обновить", "download", "update")))
        }
        S::UpdateAvailable => PlayView::new("update", "warn", "Обновление")
            .text(
                format!("Вышло обновление {}", ctx.latest),
                format!("{} · нужно для входа на серверы", format::size(UPDATE_MB)),
            )
            .horizon("warn")
            .primary(Brand, act("Обновить", "download", "update")),
        S::Downloading if ctx.variant == Variant::Installing => {
            let install = ctx.task == TaskKind::Install;
            let detail = if p < 0.4 {
                "Распаковка архивов"
            } else if p < 0.8 {
                "Запись файлов на диск"
            } else {
                "Проверка результата"
            };
            PlayView::new(
                "installing",
                "brand",
                if install {
                    "Установка"
                } else {
                    "Применяем"
                },
            )
            .text(
                if install {
                    "Распаковываем клиент"
                } else {
                    "Применяем обновление"
                },
                detail,
            )
            .progress(p, true)
            .primary(
                Busy,
                act(
                    if install {
                        "Установка…"
                    } else {
                        "Применяем…"
                    },
                    "loader",
                    "",
                ),
            )
        }
        S::Downloading | S::Paused => downloading_view(ctx, p, diag),
        S::Launching if ctx.variant == Variant::Queue && ctx.queue_pos > 0 => {
            let total = if ctx.server.queue > 0 {
                ctx.server.queue
            } else {
                14
            };
            #[allow(clippy::cast_precision_loss)] // Queue places are tiny.
            let done = 1.0 - ctx.queue_pos as f32 / (total + 1) as f32;
            let mut view = PlayView::new("queue", "brand", "Очередь")
                .text(
                    format!("Очередь на {}: вы {}-й", ctx.server.name, ctx.queue_pos),
                    format!(
                        "{} · лаунчер можно свернуть, позовём",
                        format::eta(f64::from(ctx.queue_pos) * ctx.server.queue_pace * 60.0)
                    ),
                )
                .primary(Busy, act("В очереди", "loader", ""))
                .secondary(Some(act("Покинуть очередь", "x", "leave-queue")));
            view.progress = Progress::Value(done);
            view.meter = Some((ctx.queue_pos.to_string(), "место"));
            view
        }
        S::Launching => {
            let step = if p < 0.35 {
                "Шаг 1 из 3 · проверка файлов"
            } else if p < 0.7 {
                "Шаг 2 из 3 · запуск клиента"
            } else {
                "Шаг 3 из 3 · подключение к серверу"
            };
            PlayView::new("launching", "brand", "Запуск")
                .text(format!("Запускаем игру · {}", ctx.server.name), step)
                .progress(p, false)
                .primary(Busy, act("Запуск…", "loader", ""))
                .secondary(Some(act("Отменить", "x", "cancel")))
        }
        S::Running => {
            let detail = ctx.character.map_or_else(
                || "Лаунчер можно свернуть".to_owned(),
                |name| format!("{name} · лаунчер можно свернуть"),
            );
            let mut view = PlayView::new("running", "ok", "В игре")
                .text(format!("Вы в игре · {}", ctx.server.name), detail)
                .primary(Live, act("В игре", "play", ""))
                .secondary(Some(act("Закрыть игру", "square", "stop-modal")));
            // The session clock ticks in the UI (Fmt.clock(session-seconds)).
            view.meter = Some((String::new(), "сессия"));
            view
        }
        S::RepairRequired => PlayView::new("repair", "warn", "Нужен ремонт")
            .text(
                "Повреждены 3 файла клиента",
                "Скачаем заново только их — 212 МБ",
            )
            .horizon("warn")
            .primary(Brand, act("Восстановить", "wrench", "repair"))
            .secondary(Some(act("Подробнее", "info", "repair-modal"))),
        S::Error if ctx.retries >= 2 => PlayView::new("errorRepeat", "bad", "Ошибка")
            .text(
                "Игра снова не запустилась",
                "Проверим файлы клиента — это пара минут",
            )
            .horizon("bad")
            .primary(Brand, act("Проверить", "shield-check", "verify"))
            .secondary(Some(act("Подробнее", "info", "error-modal"))),
        S::Error => PlayView::new("error", "bad", "Ошибка")
            .text(
                "Игра не запустилась",
                "Игровой клиент не ответил за 15 секунд · DR-1042",
            )
            .horizon("bad")
            .primary(Brand, act("Повторить", "rotate-ccw", "retry"))
            .secondary(Some(act("Подробнее", "info", "error-modal"))),
        S::Ready => ready_view(ctx),
    }
}

fn ready_view(ctx: &PlayCtx<'_>) -> PlayView {
    if ctx.server.maintenance {
        return PlayView::new("maintenance", "warn", "Техработы")
            .text(
                format!("{}: техработы до {}", ctx.server.name, ctx.server.back),
                "Выберите другой сервер, чтобы играть сейчас",
            )
            .horizon("warn")
            .primary(
                PrimaryKind::Neutral,
                act("Другой сервер", "arrow-left-right", "server-menu"),
            );
    }
    let queued = ctx.server.queue > 0;
    let detail = if queued {
        format!(
            "{}: очередь {} игроков · {}",
            ctx.server.name,
            ctx.server.queue,
            format::eta(f64::from(ctx.server.queue) * ctx.server.queue_pace * 60.0)
        )
    } else {
        format!("Версия {} · проверено {}", ctx.installed, ctx.last_verified)
    };
    PlayView::new("ready", if queued { "warn" } else { "ok" }, "Готово")
        .text("Всё готово к игре", detail)
        .primary(PrimaryKind::Brand, act("Играть", "play", "play"))
}

fn task_name(ctx: &PlayCtx<'_>) -> String {
    match ctx.task {
        TaskKind::Install => "Установка DreamRP".to_owned(),
        TaskKind::Update => format!("Обновление {}", ctx.latest),
        TaskKind::Repair => "Восстановление файлов".to_owned(),
    }
}

fn downloading_view(ctx: &PlayCtx<'_>, p: f32, diag: Option<Action>) -> PlayView {
    let size = ctx.task.size_mb();
    let done = f64::from(p) * size;
    let saved = format!("{} из {}", format::size(done), format::size(size));
    let ask_cancel = Some(act("Отменить", "x", "cancel-modal"));
    let retry = act("Повторить", "rotate-ccw", "retry-download");
    let pause = Some(act("Пауза", "pause", "pause"));

    let interrupt = match ctx.variant {
        Variant::Interrupted(why) => Some(why),
        _ if ctx.offline && ctx.state == ScreenState::Downloading => Some(Interrupt::Net),
        _ => None,
    };
    if let Some(why) = interrupt {
        let (key, tone, title, detail, secondary) = match why {
            Interrupt::Net => (
                "interrupt:net",
                "warn",
                "Загрузка прервана: нет сети".to_owned(),
                format!("{saved} сохранено · продолжим сами, когда сеть вернётся"),
                pause,
            ),
            Interrupt::Cdn => (
                "interrupt:cdn",
                "warn",
                "Сервер обновлений не отвечает".to_owned(),
                format!("{saved} сохранено · повторим через 30 с"),
                pause,
            ),
            Interrupt::Disk => (
                "interrupt:disk",
                "bad",
                "Не хватает места на диске".to_owned(),
                format!("Нужно ещё 6,2 ГБ · {saved} сохранено"),
                Some(act("Освободить место", "hard-drive", "settings")),
            ),
            Interrupt::Signature => (
                "interrupt:signature",
                "bad",
                "Файлы не прошли проверку подлинности".to_owned(),
                "Загрузка остановлена, ничего не установлено".to_owned(),
                diag,
            ),
        };
        return PlayView::new(key, tone, "Прервано")
            .text(title, detail)
            .progress(p, true)
            .horizon(tone)
            .primary(PrimaryKind::Brand, retry)
            .secondary(secondary);
    }

    if ctx.state == ScreenState::Paused {
        let resumed = ctx.variant == Variant::Resumed;
        let name = task_name(ctx);
        let (title, detail) = if resumed {
            (
                format!("{name}: продолжим с {}%", pct(p)),
                format!("{saved} сохранено с прошлого запуска"),
            )
        } else {
            (
                format!("{name} на паузе"),
                format!("{saved} · продолжим с того же места"),
            )
        };
        return PlayView::new("paused", "neutral", "Пауза")
            .text(title, detail)
            .progress(p, true)
            .horizon("paused")
            .primary(PrimaryKind::Brand, act("Продолжить", "play", "resume"))
            .secondary(ask_cancel);
    }

    let speed = f64::from(ctx.speed_tenths.max(10)) / 10.0;
    PlayView::new("downloading", "brand", "Загрузка")
        .text(
            task_name(ctx),
            format!("{saved} · {}", format::eta((size - done) / speed)),
        )
        .progress(p, true)
        .primary(PrimaryKind::Neutral, act("Пауза", "pause", "pause"))
        .secondary(ask_cancel)
}

/// Shortest sequence of legal actions from `from` to `to`, or `None` when the
/// target cannot be reached. The state machine is the single source of truth,
/// so the UI never invents transitions of its own.
#[must_use]
pub fn path_to(from: ScreenState, to: ScreenState) -> Option<Vec<ScreenAction>> {
    if from == to {
        return Some(Vec::new());
    }
    let mut seen: HashSet<ScreenState> = HashSet::from([from]);
    let mut queue: VecDeque<(ScreenState, Vec<ScreenAction>)> = VecDeque::new();
    queue.push_back((from, Vec::new()));
    while let Some((state, path)) = queue.pop_front() {
        for action in ScreenAction::ALL {
            let Ok(next) = state.apply(action) else {
                continue;
            };
            if !seen.insert(next) {
                continue;
            }
            let mut next_path = path.clone();
            next_path.push(action);
            if next == to {
                return Some(next_path);
            }
            queue.push_back((next, next_path));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [ScreenState; 11] = [
        ScreenState::NotInstalled,
        ScreenState::Detecting,
        ScreenState::Verifying,
        ScreenState::UpdateAvailable,
        ScreenState::Downloading,
        ScreenState::Paused,
        ScreenState::Ready,
        ScreenState::Launching,
        ScreenState::Running,
        ScreenState::RepairRequired,
        ScreenState::Error,
    ];

    fn ctx(state: ScreenState) -> PlayCtx<'static> {
        PlayCtx {
            state,
            variant: Variant::None,
            permille: 480,
            offline: false,
            retries: 0,
            task: TaskKind::Update,
            server: ServerCtx {
                name: "Sunset",
                maintenance: false,
                back: "",
                queue: 0,
                queue_pace: 0.3,
            },
            character: Some("Vince Moreno"),
            installed: BASE_BUILD,
            latest: HOTFIX_BUILD,
            last_verified: "сегодня в 09:41",
            speed_tenths: 462,
            on_diagnostics: false,
            looked_in: "~/Games/DreamRP",
            moving_to: "~/Library/DreamRP",
            queue_pos: 9,
        }
    }

    #[test]
    fn every_state_has_copy_and_short_primary_labels() {
        for state in ALL {
            let view = play_view(&ctx(state));
            assert!(!view.title.is_empty(), "{state:?}");
            assert!(!view.label.is_empty(), "{state:?}");
            assert!(view.primary.label.chars().count() <= 12, "{state:?}");
        }
    }

    #[test]
    fn ready_plays_and_shows_the_version() {
        let view = play_view(&ctx(ScreenState::Ready));
        assert_eq!(view.key, "ready");
        assert_eq!(view.primary.command, "play");
        assert_eq!(view.primary_kind, PrimaryKind::Brand);
        assert_eq!(view.detail, "Версия 1.4.3 · проверено сегодня в 09:41");
        assert_eq!(view.progress, Progress::None);
    }

    #[test]
    fn maintenance_and_queue_follow_the_server() {
        let mut c = ctx(ScreenState::Ready);
        c.server.maintenance = true;
        c.server.back = "18:00";
        let view = play_view(&c);
        assert_eq!(view.key, "maintenance");
        assert_eq!(view.title, "Sunset: техработы до 18:00");

        let mut c = ctx(ScreenState::Ready);
        c.server.queue = 14;
        let view = play_view(&c);
        assert_eq!(view.tone, "warn");
        assert!(view.detail.contains("очередь 14 игроков"));
    }

    #[test]
    fn downloading_reports_size_and_meter() {
        let view = play_view(&ctx(ScreenState::Downloading));
        assert_eq!(view.title, "Обновление 1.4.4");
        assert!(
            view.detail.starts_with("308 МБ из 642 МБ · "),
            "{}",
            view.detail
        );
        assert_eq!(view.meter, Some(("48".to_owned(), "%")));
        assert!(view.transfer);
        assert_eq!(view.primary.command, "pause");
    }

    #[test]
    fn paused_and_resumed_downloads_continue() {
        let view = play_view(&ctx(ScreenState::Paused));
        assert_eq!(view.key, "paused");
        assert_eq!(view.horizon, "paused");
        assert_eq!(view.primary.command, "resume");

        let mut c = ctx(ScreenState::Paused);
        c.variant = Variant::Resumed;
        assert!(play_view(&c).title.ends_with("продолжим с 48%"));
    }

    #[test]
    fn interrupts_color_the_horizon() {
        for (why, key, tone) in [
            (Interrupt::Net, "interrupt:net", "warn"),
            (Interrupt::Cdn, "interrupt:cdn", "warn"),
            (Interrupt::Disk, "interrupt:disk", "bad"),
            (Interrupt::Signature, "interrupt:signature", "bad"),
        ] {
            let mut c = ctx(ScreenState::Paused);
            c.variant = Variant::Interrupted(why);
            let view = play_view(&c);
            assert_eq!(view.key, key);
            assert_eq!(view.horizon, tone);
            assert_eq!(view.primary.command, "retry-download");
        }
    }

    #[test]
    fn offline_overrides_idle_states_only() {
        let mut c = ctx(ScreenState::Ready);
        c.offline = true;
        assert_eq!(play_view(&c).key, "offline");
        let mut c = ctx(ScreenState::Verifying);
        c.offline = true;
        assert_eq!(play_view(&c).key, "verifying");
        let mut c = ctx(ScreenState::Downloading);
        c.offline = true;
        assert_eq!(play_view(&c).key, "interrupt:net");
    }

    #[test]
    fn repeated_errors_suggest_a_check() {
        let mut c = ctx(ScreenState::Error);
        assert_eq!(play_view(&c).primary.command, "retry");
        c.retries = 2;
        let view = play_view(&c);
        assert_eq!(view.key, "errorRepeat");
        assert_eq!(view.primary.command, "verify");
    }

    #[test]
    fn running_names_the_character_and_keeps_a_session_meter() {
        let view = play_view(&ctx(ScreenState::Running));
        assert_eq!(view.title, "Вы в игре · Sunset");
        assert_eq!(view.detail, "Vince Moreno · лаунчер можно свернуть");
        assert_eq!(view.primary_kind, PrimaryKind::Live);
        assert_eq!(view.meter.map(|m| m.1), Some("сессия"));
    }

    #[test]
    fn variants_only_fit_their_base_state() {
        assert!(Variant::Queue.fits(ScreenState::Launching));
        assert!(!Variant::Queue.fits(ScreenState::Ready));
        assert!(Variant::Interrupted(Interrupt::Net).fits(ScreenState::Paused));
        assert!(Variant::None.fits(ScreenState::Error));
        let mut c = ctx(ScreenState::Launching);
        c.variant = Variant::Queue;
        let view = play_view(&c);
        assert_eq!(view.key, "queue");
        assert_eq!(view.meter, Some(("9".to_owned(), "место")));
    }

    #[test]
    fn phase_ids_match_the_prototype() {
        assert_eq!(phase_id(ScreenState::Paused, Variant::None), "downloading");
        assert_eq!(phase_id(ScreenState::Verifying, Variant::Moving), "moving");
        assert_eq!(
            phase_id(ScreenState::NotInstalled, Variant::NotFound),
            "notFound"
        );
        assert_eq!(
            phase_id(ScreenState::RepairRequired, Variant::None),
            "repair"
        );
    }

    #[test]
    fn installed_version_follows_the_flow() {
        assert_eq!(installed_version(ScreenState::NotInstalled), "");
        assert_eq!(installed_version(ScreenState::UpdateAvailable), BASE_BUILD);
        assert_eq!(installed_version(ScreenState::Ready), HOTFIX_BUILD);
    }

    #[test]
    fn every_state_is_reachable_from_every_state() {
        for from in ALL {
            for to in ALL {
                let mut state = from;
                let path = path_to(from, to);
                assert!(path.is_some(), "{from:?} -> {to:?}");
                for action in path.unwrap_or_default() {
                    state = state.apply(action).unwrap_or(state);
                }
                assert_eq!(state, to, "{from:?} -> {to:?}");
            }
        }
    }
}
