//! Bridge between `ApplicationCore` `EventBus` and Slint UI.
//!
//! Runs in the Tokio thread and marshals `AppEvent` updates onto the Slint event
//! loop using `slint::invoke_from_event_loop`. UI objects are never handed to
//! the Tokio thread; only `Weak<MainWindow>` is used for safe upgrade.
//!
//! On the UI thread the bridge turns the domain state into the play view
//! (state.rs table) plus the few models that depend on it. Lists are small and
//! bounded (five packages, a handful of releases), so nothing large is copied.

use std::cell::RefCell;

use slint::{ComponentHandle, Model, ModelRc, VecModel, Weak};
use tokio::sync::broadcast::error::RecvError;

use crate::mock_data::{self, SERVERS};
use crate::sample_content;
use crate::simulation::{Simulation, build_metrics};
use crate::state::{
    self, HOTFIX_BUILD, PlayCtx, Progress, ServerCtx, TaskKind, Variant, play_view,
};
use crate::{MainWindow, PlayView, UiState};

use gta6rp_application::events::{AppEvent, EventBus};
use gta6rp_domain::screen::ScreenState;

/// UI-thread context that is not part of the domain state.
#[derive(Clone, Debug)]
pub struct BridgeCtx {
    pub state: ScreenState,
    pub permille: u32,
    pub history: Vec<u32>,
    pub variant: Variant,
    pub retries: u32,
    pub queue_pos: u32,
    pub task: TaskKind,
    pub disk_free_gb: Option<u64>,
}

impl Default for BridgeCtx {
    fn default() -> Self {
        Self {
            state: ScreenState::NotInstalled,
            permille: 0,
            history: Vec::new(),
            variant: Variant::None,
            retries: 0,
            queue_pos: 0,
            task: TaskKind::Update,
            disk_free_gb: None,
        }
    }
}

thread_local! {
    static CTX: RefCell<BridgeCtx> = RefCell::new(BridgeCtx::default());
}

/// Read or change the UI-thread context.
pub fn with_ctx<T>(f: impl FnOnce(&mut BridgeCtx) -> T) -> T {
    CTX.with(|ctx| f(&mut ctx.borrow_mut()))
}

/// Subscribes to the event bus and applies screen-state changes to the Slint window.
///
/// The function runs until the event bus signals `Shutdown` or the channel
/// closes. All Slint updates are marshaled through `invoke_from_event_loop`,
/// so the Slint event loop is never blocked. When the receiver lags behind, the
/// latest state is read back from the core, so the UI always converges.
pub async fn run_event_loop(
    events: EventBus,
    window: Weak<MainWindow>,
    simulation: Simulation,
    initial: ScreenState,
) {
    let mut receiver = events.subscribe();
    let mut previous = initial;

    loop {
        let state = match receiver.recv().await {
            Ok(AppEvent::ScreenChanged(state)) => state,
            Err(RecvError::Lagged(_)) => simulation.current_state(),
            Ok(AppEvent::ActionRejected { .. }) => {
                let window = window.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(window) = window.upgrade() {
                        window.global::<UiState>().invoke_notify(
                            "warn".into(),
                            "Действие сейчас недоступно".into(),
                            "Дождитесь окончания текущей операции.".into(),
                            "".into(),
                            "".into(),
                        );
                    }
                });
                continue;
            }
            Ok(AppEvent::Shutdown) | Err(RecvError::Closed) => break,
            Ok(AppEvent::StartupCompleted(_) | AppEvent::StartupFailed(_)) => continue,
        };

        let permille = simulation.on_state(state);
        let quiet = simulation.take_quiet(state);
        let history = simulation.history();
        let before = std::mem::replace(&mut previous, state);
        let window = window.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(window) = window.upgrade() {
                with_ctx(|ctx| {
                    if !ctx.variant.fits(state) {
                        ctx.variant = Variant::None;
                    }
                    if state == ScreenState::Ready || state == ScreenState::Running {
                        ctx.retries = 0;
                    }
                });
                apply_ui_state(&window, state, permille, &history);
                if !quiet {
                    transition_toast(&window, before, state);
                }
            }
        });
    }
}

fn to_view(view: &state::PlayView) -> PlayView {
    let (has_progress, scan, progress) = match view.progress {
        Progress::None => (false, false, 0.0),
        Progress::Scan => (false, true, 0.0),
        Progress::Value(v) => (true, false, v),
    };
    let (meter_value, meter_unit) = view
        .meter
        .clone()
        .map_or((String::new(), ""), |(value, unit)| (value, unit));
    let secondary = view.secondary.clone();
    PlayView {
        key: view.key.as_str().into(),
        tone: view.tone.into(),
        label: view.label.into(),
        title: view.title.as_str().into(),
        detail: view.detail.as_str().into(),
        has_progress,
        scan,
        progress,
        horizon: view.horizon.into(),
        meter_value: meter_value.into(),
        meter_unit: meter_unit.into(),
        primary_kind: view.primary_kind.id().into(),
        primary_label: view.primary.label.into(),
        primary_icon: view.primary.icon.into(),
        primary_action: view.primary.command.into(),
        secondary_label: secondary.as_ref().map_or("", |a| a.label).into(),
        secondary_icon: secondary.as_ref().map_or("", |a| a.icon).into(),
        secondary_action: secondary.as_ref().map_or("", |a| a.command).into(),
        transfer: view.transfer,
    }
}

/// Build the play view from the domain state and the UI context.
fn build_view(ui: &UiState<'_>, ctx: &BridgeCtx) -> state::PlayView {
    let index = usize::try_from(ui.get_selected_server()).unwrap_or(0);
    let server = SERVERS.get(index).unwrap_or(&SERVERS[0]);
    let character = mock_data::character_on(server.id).map(|c| c.0);
    let metrics = build_metrics(
        &ctx.history,
        ctx.permille,
        ctx.state == ScreenState::Downloading,
        ctx.task,
    );
    let installed = state::installed_version(ctx.state);
    let looked_in = ui.get_looked_in();
    let moving_to = ui.get_moving_to();
    let last_verified = ui.get_last_verified();
    play_view(&PlayCtx {
        state: ctx.state,
        variant: ctx.variant,
        permille: ctx.permille,
        offline: ui.get_offline(),
        retries: ctx.retries,
        task: ctx.task,
        server: ServerCtx {
            name: server.name,
            maintenance: server.status == 2,
            back: server.back,
            queue: server.queue,
            queue_pace: server.queue_pace,
        },
        character,
        installed,
        latest: if state::hotfix_known(ctx.state) {
            HOTFIX_BUILD
        } else {
            state::BASE_BUILD
        },
        last_verified: last_verified.as_str(),
        speed_tenths: metrics.speed_tenths,
        on_diagnostics: ui.get_page() == "diagnostics",
        looked_in: looked_in.as_str(),
        moving_to: moving_to.as_str(),
        queue_pos: ctx.queue_pos,
    })
}

fn set_metrics(ui: &UiState<'_>, ctx: &BridgeCtx) {
    let metrics = build_metrics(
        &ctx.history,
        ctx.permille,
        ctx.state == ScreenState::Downloading,
        ctx.task,
    );
    ui.set_speed_text(metrics.speed.into());
    ui.set_done_text(metrics.done.into());
    ui.set_size_text(metrics.size.into());
    if ctx.state == ScreenState::Verifying {
        let left = f64::from(state::FULL - ctx.permille.min(state::FULL)) / f64::from(state::FULL);
        ui.set_eta_text(
            crate::format::eta(left * 110.0)
                .replacen("≈ ", "", 1)
                .into(),
        );
    } else {
        ui.set_eta_text(metrics.eta.into());
    }
    ui.set_files_done(metrics.files.into());
    ui.set_speed_line(metrics.line.into());
    ui.set_speed_fill(metrics.fill.into());
    ui.set_speed_live(metrics.live);
}

fn set_packages(ui: &UiState<'_>, phase: &str, task: &str, permille: u32) {
    let list = sample_content::packages(phase, task, permille);
    let model = ui.get_packages();
    // Update in place when the shape is unchanged (progress ticks).
    if model.row_count() == list.len()
        && let Some(vec) = model
            .as_any()
            .downcast_ref::<VecModel<crate::PackageInfo>>()
    {
        for (row, item) in list.into_iter().enumerate() {
            if vec.row_data(row).as_ref() != Some(&item) {
                vec.set_row_data(row, item);
            }
        }
        return;
    }
    ui.set_packages(ModelRc::new(VecModel::from(list)));
}

fn apply_ctx(window: &MainWindow, ctx: &BridgeCtx, full: bool) {
    let ui = window.global::<UiState>();
    let view = build_view(&ui, ctx);
    let phase = state::phase_id(ctx.state, ctx.variant);
    let task = if ctx.variant == Variant::Installing && ctx.task == TaskKind::Install {
        "install"
    } else {
        ctx.task.id()
    };
    ui.set_play(to_view(&view));
    ui.set_phase(phase.into());
    ui.set_task(task.into());
    ui.set_busy(state::is_busy(ctx.state));
    ui.set_server_locked(matches!(
        ctx.state,
        ScreenState::Launching | ScreenState::Running
    ));
    #[allow(clippy::cast_precision_loss)] // Permille values are tiny.
    ui.set_progress(ctx.permille.min(state::FULL) as f32 / state::FULL as f32);
    set_metrics(&ui, ctx);
    set_packages(&ui, phase, task, ctx.permille);
    if !full {
        return;
    }
    let installed = state::installed_version(ctx.state);
    ui.set_installed_version(installed.into());
    ui.set_latest_version(
        if state::hotfix_known(ctx.state) {
            HOTFIX_BUILD
        } else {
            state::BASE_BUILD
        }
        .into(),
    );
    ui.set_packages_open(ui.get_packages_open() || sample_content::packages_auto_open(phase, task));
    ui.set_releases(ModelRc::new(VecModel::from(sample_content::releases(
        installed,
        state::hotfix_known(ctx.state),
    ))));
    refresh_diagnostics(window, ctx);
}

/// Diagnostics models (checks, system facts, log); cheap and bounded.
pub fn refresh_diagnostics(window: &MainWindow, ctx: &BridgeCtx) {
    let ui = window.global::<UiState>();
    let phase = state::phase_id(ctx.state, ctx.variant);
    let installed = state::installed_version(ctx.state);
    let last_verified = ui.get_last_verified();
    let install_path = ui.get_install_path();
    let offline = ui.get_offline();
    let checks = sample_content::checks(
        offline,
        phase,
        installed,
        last_verified.as_str(),
        ctx.disk_free_gb,
    );
    let (title, tone, summary) =
        sample_content::diagnostics_summary(&checks, offline, phase == "error");
    ui.set_diag_title(title.into());
    ui.set_diag_tone(tone.into());
    ui.set_diag_summary(summary.into());
    ui.set_checks(ModelRc::new(VecModel::from(checks)));
    ui.set_log_lines(ModelRc::new(VecModel::from(sample_content::log_lines(
        phase == "error",
    ))));
    ui.set_system_info(ModelRc::new(VecModel::from(sample_content::system_info(
        install_path.as_str(),
        installed,
    ))));
}

/// Apply a `ScreenState` and its progress to the Slint window properties.
pub fn apply_ui_state(window: &MainWindow, state: ScreenState, permille: u32, history: &[u32]) {
    let ui = window.global::<UiState>();
    if state == ScreenState::Running && ui.get_phase() != "running" {
        ui.set_session_seconds(0);
    }
    let ctx = with_ctx(|ctx| {
        ctx.state = state;
        ctx.permille = permille;
        ctx.history = history.to_vec();
        ctx.clone()
    });
    apply_ctx(window, &ctx, true);
}

/// Apply only the progress-dependent parts (called about 6 times a second).
pub fn apply_progress(window: &MainWindow, state: ScreenState, permille: u32, history: &[u32]) {
    let ctx = with_ctx(|ctx| {
        if ctx.state != state {
            return None;
        }
        ctx.permille = permille;
        ctx.history = history.to_vec();
        Some(ctx.clone())
    });
    if let Some(ctx) = ctx {
        apply_ctx(window, &ctx, false);
    }
}

/// Recompute the play view after a context change (server, offline, variant).
pub fn refresh(window: &MainWindow) {
    let ctx = with_ctx(|ctx| ctx.clone());
    apply_ctx(window, &ctx, true);
}

/// Toasts for the natural transitions of the preview flow.
fn transition_toast(window: &MainWindow, before: ScreenState, now: ScreenState) {
    let ui = window.global::<UiState>();
    let notify = |tone: &str, title: String, text: String, label: &str, target: &str| {
        ui.invoke_notify(
            tone.into(),
            title.into(),
            text.into(),
            label.into(),
            target.into(),
        );
    };
    match (before, now) {
        (ScreenState::Verifying, ScreenState::UpdateAvailable) => {
            ui.set_last_verified("только что".into());
            if ui.get_notify_updates() {
                notify(
                    "info",
                    format!("Вышло обновление {HOTFIX_BUILD}"),
                    "642 МБ · нужно для входа на серверы.".to_owned(),
                    "",
                    "",
                );
            }
        }
        (ScreenState::Downloading, ScreenState::Ready) => {
            if ui.get_notify_updates() {
                notify(
                    "success",
                    format!("Клиент обновлён до {HOTFIX_BUILD}"),
                    "Всё готово к игре.".to_owned(),
                    "",
                    "",
                );
            }
        }
        (ScreenState::Launching, ScreenState::Running) => {
            let index = usize::try_from(ui.get_selected_server()).unwrap_or(0);
            let server = SERVERS.get(index).unwrap_or(&SERVERS[0]);
            notify(
                "info",
                "Игра запущена".to_owned(),
                format!("{} · {}", server.name, server.district),
                "",
                "",
            );
        }
        _ => {}
    }
}
