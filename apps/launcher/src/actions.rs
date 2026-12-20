//! Launcher intents from the UI. Every handler only enqueues core actions or
//! updates UI properties; nothing blocks and nothing touches files or network.
//!
//! The developer demo menu (`demo-state`) is compiled in only for debug builds
//! or the `dev-snapshots` feature and is shown only with `GTA6RP_DEV_MENU=1`.

use std::time::Duration;

use gta6rp_application::CoreControl;
use gta6rp_domain::screen::{ScreenAction, ScreenState};
use slint::{ComponentHandle, SharedString};

use crate::app_bridge::{self, with_ctx};
use crate::simulation::Simulation;
use crate::state::{Interrupt, TaskKind, Variant};
use crate::{MainWindow, UiState};

/// How long the "checking for updates" spinner runs (sample delay).
const UPDATE_CHECK_DELAY: Duration = Duration::from_millis(1400);

/// Where cancelling a running task goes, with the toast to show.
#[must_use]
pub fn cancel_plan(state: ScreenState) -> Option<(ScreenState, &'static str, &'static str)> {
    match state {
        ScreenState::Detecting => Some((ScreenState::NotInstalled, "Поиск остановлен", "")),
        ScreenState::Verifying => Some((ScreenState::UpdateAvailable, "Проверка остановлена", "")),
        ScreenState::Downloading | ScreenState::Paused => Some((
            ScreenState::UpdateAvailable,
            "Загрузка остановлена",
            "Скачанные данные удалены.",
        )),
        ScreenState::Launching => Some((ScreenState::Ready, "Запуск отменён", "")),
        _ => None,
    }
}

/// A demo menu entry: the domain state to walk to and the overlay to show.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DemoTarget {
    pub state: ScreenState,
    pub variant: Variant,
    pub task: TaskKind,
    pub retries: u32,
}

/// Target of a demo menu entry (prototype phase names).
#[must_use]
pub fn demo_target(name: &str) -> Option<DemoTarget> {
    use ScreenState as S;
    let at = |state, variant| DemoTarget {
        state,
        variant,
        task: TaskKind::Update,
        retries: 0,
    };
    Some(match name {
        "notInstalled" => at(S::NotInstalled, Variant::None),
        "notFound" => at(S::NotInstalled, Variant::NotFound),
        "detecting" => at(S::Detecting, Variant::None),
        "verifying" => at(S::Verifying, Variant::None),
        "moving" => at(S::Verifying, Variant::Moving),
        "update" => at(S::UpdateAvailable, Variant::None),
        "updateOptional" => at(S::UpdateAvailable, Variant::UpdateOptional),
        "downloading" => at(S::Downloading, Variant::None),
        "install" => DemoTarget {
            task: TaskKind::Install,
            ..at(S::Downloading, Variant::None)
        },
        "paused" => at(S::Paused, Variant::None),
        "resumed" => at(S::Paused, Variant::Resumed),
        "interrupt:net" => at(S::Paused, Variant::Interrupted(Interrupt::Net)),
        "interrupt:cdn" => at(S::Paused, Variant::Interrupted(Interrupt::Cdn)),
        "interrupt:disk" => at(S::Paused, Variant::Interrupted(Interrupt::Disk)),
        "interrupt:signature" => at(S::Paused, Variant::Interrupted(Interrupt::Signature)),
        "installing" => at(S::Downloading, Variant::Installing),
        "ready" => at(S::Ready, Variant::None),
        "launching" => at(S::Launching, Variant::None),
        "queue" => at(S::Launching, Variant::Queue),
        "running" => at(S::Running, Variant::None),
        "repair" => DemoTarget {
            task: TaskKind::Repair,
            ..at(S::RepairRequired, Variant::None)
        },
        "error" => at(S::Error, Variant::None),
        "errorRepeat" => DemoTarget {
            retries: 2,
            ..at(S::Error, Variant::None)
        },
        _ => return None,
    })
}

/// Whether the developer demo menu is available in this build and session.
#[must_use]
pub fn dev_menu_enabled() -> bool {
    let compiled = cfg!(any(debug_assertions, feature = "dev-snapshots"));
    compiled && std::env::var("GTA6RP_DEV_MENU").is_ok_and(|value| value == "1")
}

pub fn notify(ui: &UiState<'_>, tone: &str, title: &str, text: &str) {
    ui.invoke_notify(tone.into(), title.into(), text.into(), "".into(), "".into());
}

/// Jump to a demo state (dev menu and snapshots).
pub fn apply_demo(window: &MainWindow, simulation: &Simulation, name: &str) {
    let ui = window.global::<UiState>();
    match name {
        "offline" => ui.set_offline(!ui.get_offline()),
        "selfupdate" => ui.set_launcher_update(!ui.get_launcher_update()),
        "loading" => ui.set_loading(!ui.get_loading()),
        _ => {
            let Some(target) = demo_target(name) else {
                return;
            };
            with_ctx(|ctx| {
                ctx.variant = target.variant;
                ctx.task = target.task;
                ctx.retries = target.retries;
                ctx.queue_pos = if target.variant == Variant::Queue {
                    9
                } else {
                    0
                };
            });
            simulation.goto(target.state);
        }
    }
    app_bridge::refresh(window);
}

/// Connect the play intents to the application core.
#[allow(clippy::too_many_lines)] // One dispatch table for all play intents.
pub fn bind(window: &MainWindow, control: &CoreControl, simulation: &Simulation) {
    let ui = window.global::<UiState>();
    ui.set_dev_mode(dev_menu_enabled());

    let sim = simulation.clone();
    let core = control.clone();
    let weak = window.as_weak();
    ui.on_play_action(move |action: SharedString| {
        let Some(window) = weak.upgrade() else { return };
        let ui = window.global::<UiState>();
        let state = core.current_state();
        let apply = |action: ScreenAction| {
            let _ = core.apply(action);
        };
        match action.as_str() {
            "refresh" => app_bridge::refresh(&window),
            "play" if state == ScreenState::Ready || state == ScreenState::UpdateAvailable => {
                with_ctx(|ctx| ctx.queue_pos = 0);
                sim.goto(ScreenState::Launching);
            }
            "update" if state == ScreenState::UpdateAvailable => {
                with_ctx(|ctx| ctx.task = TaskKind::Update);
                apply(ScreenAction::DownloadStarted);
            }
            "install" if state == ScreenState::NotInstalled => {
                with_ctx(|ctx| ctx.task = TaskKind::Install);
                apply(ScreenAction::BeginSetup);
            }
            "repair" if state == ScreenState::RepairRequired => {
                with_ctx(|ctx| ctx.task = TaskKind::Repair);
                apply(ScreenAction::BeginSetup);
            }
            "pause" if state == ScreenState::Downloading => apply(ScreenAction::PauseRequested),
            "resume" | "retry-download" if state == ScreenState::Paused => {
                with_ctx(|ctx| ctx.variant = Variant::None);
                apply(ScreenAction::ResumeRequested);
            }
            "retry" if state == ScreenState::Error => {
                with_ctx(|ctx| ctx.retries += 1);
                sim.goto(ScreenState::Launching);
            }
            "verify" => {
                if state == ScreenState::Running {
                    notify(
                        &ui,
                        "info",
                        "Недоступно во время игры",
                        "Закройте игру, чтобы проверить файлы.",
                    );
                } else if !state.is_busy() && state != ScreenState::Paused {
                    sim.goto(ScreenState::Verifying);
                }
            }
            "cancel" | "leave-queue" | "cancel-download" => {
                if let Some((target, title, text)) = cancel_plan(state) {
                    with_ctx(|ctx| ctx.variant = Variant::None);
                    sim.goto(target);
                    notify(&ui, "info", title, text);
                }
            }
            "stop-game" if state == ScreenState::Running => {
                sim.goto(ScreenState::Ready);
                notify(
                    &ui,
                    "info",
                    "Игра закрыта",
                    "Игровое время сохранено в профиле.",
                );
            }
            "reconnect" => {
                ui.set_offline(false);
                app_bridge::refresh(&window);
            }
            "check-updates" => check_updates(&window, state),
            "open-folder" => {
                let path = ui.get_install_path();
                notify(&ui, "info", "Папка клиента", path.as_str());
            }
            "install-modal" => ui.invoke_open_modal("install".into(), 0),
            "locate" => ui.invoke_open_modal("locate".into(), 0),
            "cancel-modal" => ui.invoke_open_modal("cancelDownload".into(), 0),
            "stop-modal" => ui.invoke_open_modal("stopGame".into(), 0),
            "repair-modal" => ui.invoke_open_modal("repair".into(), 0),
            "error-modal" => ui.invoke_open_modal("error".into(), 0),
            "server-menu" => ui.set_menu("server".into()),
            "diagnostics" | "settings" | "downloads" | "servers" | "home" | "news" => {
                ui.invoke_go(action.clone());
            }
            _ => {}
        }
    });

    let sim = simulation.clone();
    let weak = window.as_weak();
    ui.on_demo_state(move |name| {
        if !dev_menu_enabled() && !cfg!(feature = "dev-snapshots") {
            return;
        }
        if let Some(window) = weak.upgrade() {
            apply_demo(&window, &sim, name.as_str());
        }
    });

    let weak = window.as_weak();
    ui.on_choose_folder(move |path, install| {
        let Some(window) = weak.upgrade() else { return };
        let ui = window.global::<UiState>();
        if install {
            ui.set_install_path(path.clone());
            ui.set_looked_in(path);
            ui.invoke_play_action("install".into());
        } else {
            ui.set_moving_to(path.clone());
            notify(
                &ui,
                "info",
                "Перенос клиента пока недоступен",
                "Лаунчер ещё не умеет переносить файлы. Папка не изменена.",
            );
        }
    });

    let weak = window.as_weak();
    ui.on_clear_cache(move || {
        let Some(window) = weak.upgrade() else { return };
        let ui = window.global::<UiState>();
        let freed = f64::from(ui.get_cache_mb().max(0)) / 1024.0;
        ui.set_cache_mb(0);
        notify(
            &ui,
            "success",
            "Кэш очищен",
            &format!("Освобождено {} ГБ.", crate::format::dec(freed, 2)),
        );
    });
}

fn check_updates(window: &MainWindow, state: ScreenState) {
    let ui = window.global::<UiState>();
    if state.is_busy() || ui.get_checking() {
        return;
    }
    ui.set_checking(true);
    let weak = window.as_weak();
    slint::Timer::single_shot(UPDATE_CHECK_DELAY, move || {
        let Some(window) = weak.upgrade() else { return };
        let ui = window.global::<UiState>();
        ui.set_checking(false);
        match state {
            ScreenState::UpdateAvailable | ScreenState::Paused => notify(
                &ui,
                "info",
                "Доступно обновление 1.4.4",
                "642 МБ · нужно для входа на серверы.",
            ),
            ScreenState::Ready | ScreenState::Launching | ScreenState::Running => notify(
                &ui,
                "success",
                "Обновлений нет",
                "Установлена актуальная версия клиента.",
            ),
            _ => notify(
                &ui,
                "info",
                "Клиент не установлен",
                "Сначала завершите установку клиента.",
            ),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_demo_entry_has_a_fitting_target() {
        for name in [
            "notInstalled",
            "notFound",
            "detecting",
            "verifying",
            "moving",
            "update",
            "updateOptional",
            "downloading",
            "install",
            "paused",
            "resumed",
            "interrupt:net",
            "interrupt:cdn",
            "interrupt:disk",
            "interrupt:signature",
            "installing",
            "ready",
            "launching",
            "queue",
            "running",
            "repair",
            "error",
            "errorRepeat",
        ] {
            let target = demo_target(name);
            assert!(target.is_some(), "{name}");
            if let Some(target) = target {
                assert!(target.variant.fits(target.state), "{name}");
            }
        }
        assert!(demo_target("nope").is_none());
    }

    #[test]
    fn only_working_states_can_be_cancelled() {
        assert!(cancel_plan(ScreenState::Verifying).is_some());
        assert!(cancel_plan(ScreenState::Downloading).is_some());
        assert!(cancel_plan(ScreenState::Paused).is_some());
        assert!(cancel_plan(ScreenState::Launching).is_some());
        assert!(cancel_plan(ScreenState::Ready).is_none());
        assert!(cancel_plan(ScreenState::Running).is_none());
    }

    #[test]
    fn dev_menu_needs_the_environment_flag() {
        // The flag is not set in the test environment.
        if std::env::var("GTA6RP_DEV_MENU").is_err() {
            assert!(!dev_menu_enabled());
        }
    }
}
