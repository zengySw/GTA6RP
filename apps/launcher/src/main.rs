#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod actions;
mod app_bridge;
mod auth_client;
#[cfg(feature = "dev-snapshots")]
#[allow(clippy::semicolon_if_nothing_returned)] // One-line scene closures.
mod dev_snapshots;
mod format;
mod local_state;
mod mock_data;
mod release_client;
mod sample_content;
mod simulation;
mod state;
mod toasts;
mod token_vault;
mod window_chrome;

slint::include_modules!();

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use gta6rp_application::{ApplicationCore, CoreControl};
use gta6rp_domain::screen::ScreenState;
use slint::{CloseRequestResponse, ComponentHandle, ModelRc, PlatformError, VecModel};

use simulation::Simulation;

fn main() -> Result<(), PlatformError> {
    // An interrupted update leaves a journal in the installation root. The
    // updater restores the files the journal describes and starts the
    // launcher again, so the launcher hands the control over to it instead of
    // starting with a half-updated installation.
    if release_client::recover_interrupted_update() {
        return Ok(());
    }

    // The window frame depends on the platform (see window_chrome.rs); the
    // backend must be chosen before the first window exists.
    #[cfg(feature = "dev-snapshots")]
    let chrome = if dev_snapshots::headless_requested() {
        dev_snapshots::install_headless()?;
        window_chrome::Chrome::Custom
    } else {
        window_chrome::select_backend()
    };
    #[cfg(not(feature = "dev-snapshots"))]
    let chrome = window_chrome::select_backend();
    let window = MainWindow::new()?;
    window_chrome::bind(&window, chrome);
    let _live_counts = mock_data::bind(&window);
    sample_content::bind(&window);
    toasts::bind(&window);
    auth_client::bind(&window);
    release_client::bind(&window);

    // Channels for handing the core controls, StartupReport, free space info,
    // and the shutdown signal between threads.
    let (control_tx, control_rx) = mpsc::channel();
    let (startup_tx, startup_rx) = mpsc::channel();
    let (freespace_tx, freespace_rx) = mpsc::channel();
    let (shutdown_tx, shutdown_rx) = mpsc::channel();

    let weak_window = window.as_weak();

    // ApplicationCore and LocalStore run in a dedicated system thread with
    // their own Tokio runtime. The Slint event loop keeps the main thread.
    let thread = thread::spawn(move || {
        let runtime = match tokio::runtime::Runtime::new() {
            Ok(runtime) => runtime,
            Err(error) => {
                eprintln!("failed to create the Tokio runtime: {error}");
                return;
            }
        };

        // Open local state and run startup preparation.
        let (local_state, startup_report) =
            match runtime.block_on(local_state::LocalStateHandle::open()) {
                Ok(opened) => opened,
                Err(error) => {
                    eprintln!("failed to open local state: {error}");
                    return;
                }
            };
        let _ = startup_tx.send(startup_report);

        // Free space on the launcher data disk, shown in Settings and
        // Diagnostics (real data).
        if let Ok(db_path) = local_state::database_path()
            && let Some(parent) = db_path.parent()
        {
            let result = local_state::LocalStateHandle::check_free_space(parent, 0);
            let _ = freespace_tx.send(result);
        }

        // Spawn the application core.
        let core_handle = runtime.block_on(async {
            ApplicationCore::spawn(ScreenState::NotInstalled, 16, Duration::from_secs(5))
        });
        let control = core_handle.control();
        let events = control.events();
        let simulation = Simulation::new(control.clone(), weak_window.clone());
        let _ = control_tx.send((control, simulation.clone()));

        // Bridge EventBus updates to the Slint UI thread. The bridge runs as
        // a task until the core publishes `Shutdown`.
        let bridge = runtime.spawn(app_bridge::run_event_loop(
            events,
            weak_window,
            simulation,
            ScreenState::NotInstalled,
        ));

        // Wait for the shutdown signal from the UI thread, then stop the
        // core (which ends the bridge) and close the local store.
        let _ = shutdown_rx.recv();
        let _ = runtime.block_on(core_handle.shutdown());
        let _ = runtime.block_on(bridge);
        runtime.block_on(local_state.close());
    });

    let startup_error =
        |what: &str| PlatformError::Other(format!("launcher startup failed: {what}"));
    let (core_control, simulation): (CoreControl, Simulation) = control_rx
        .recv()
        .map_err(|_| startup_error("the application core did not start"))?;
    let startup_report = startup_rx
        .recv()
        .map_err(|_| startup_error("local state is unavailable"))?;
    let freespace_info = freespace_rx.recv().ok().and_then(Result::ok);

    // Apply loaded settings to the UI.
    apply_settings_to_ui(&window, &startup_report.settings, freespace_info.as_ref());

    // Apply initial state from the core to the UI.
    let initial_state = core_control.current_state();
    app_bridge::apply_ui_state(
        &window,
        initial_state,
        simulation.progress(),
        &simulation.history(),
    );

    actions::bind(&window, &core_control, &simulation);
    bind_window_controls(&window);

    // Check for a newer launcher release once the window is up.
    release_client::check_at_startup(&window);

    // Show the result of the last update attempt, if it failed.
    release_client::report_failed_update(&window);

    #[cfg(feature = "dev-snapshots")]
    let _snapshots = dev_snapshots::start(&window, &simulation);

    // The updater waits for this marker to learn that the new launcher came
    // up; without it the update is rolled back.
    slint::Timer::single_shot(READY_SIGNAL_DELAY, signal_ready);

    window.run()?;

    // Signal shutdown to the background thread, then join it.
    let _ = shutdown_tx.send(());
    let _ = thread.join();
    Ok(())
}

/// Delay before the launcher reports that it is running.
const READY_SIGNAL_DELAY: Duration = Duration::from_millis(500);

/// Tell the updater that the launcher is up and running.
///
/// The updater passes the path of the marker file and a token in the
/// environment. The token is written into the file, so the updater can tell
/// that the marker was written by the launcher it started.
fn signal_ready() {
    let Ok(path) = std::env::var(READY_MARKER_ENV) else {
        return;
    };
    let Ok(token) = std::env::var(READY_TOKEN_ENV) else {
        return;
    };
    let path = std::path::PathBuf::from(path);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(error) = std::fs::write(&path, token) {
        eprintln!("cannot write the readiness marker: {error}");
    }
}

/// Environment variable with the file the launcher writes when it is up.
const READY_MARKER_ENV: &str = "GTA6RP_LAUNCHER_READY_MARKER";
/// Environment variable with the token the launcher writes into the marker.
const READY_TOKEN_ENV: &str = "GTA6RP_LAUNCHER_READY_TOKEN";

/// What closing the window does (prototype `Captions.close`): with «Сворачивать
/// при закрытии» on the window is minimized; while files are being worked on
/// the launcher asks first; otherwise it quits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CloseAction {
    Minimize,
    Ask,
    Quit,
}

const fn close_action(minimize_setting: bool, busy: bool) -> CloseAction {
    if minimize_setting {
        CloseAction::Minimize
    } else if busy {
        CloseAction::Ask
    } else {
        CloseAction::Quit
    }
}

fn request_close(window: &MainWindow) {
    let ui = window.global::<UiState>();
    match close_action(ui.get_minimize_to_tray(), ui.get_busy()) {
        CloseAction::Minimize => window.window().set_minimized(true),
        CloseAction::Ask => ui.invoke_open_modal("close".into(), 0),
        CloseAction::Quit => {
            let _ = slint::quit_event_loop();
        }
    }
}

/// Close handling for both the design's close button and the system one.
fn bind_window_controls(window: &MainWindow) {
    let weak = window.as_weak();
    window.window().on_close_requested(move || {
        if let Some(window) = weak.upgrade() {
            request_close(&window);
        }
        CloseRequestResponse::KeepWindowShown
    });

    let ui = window.global::<UiState>();
    let weak = window.as_weak();
    ui.on_window_close(move || {
        if let Some(window) = weak.upgrade() {
            request_close(&window);
        }
    });
    ui.on_quit_app(|| {
        let _ = slint::quit_event_loop();
    });
    let weak = window.as_weak();
    ui.on_setting_changed(move |_| {
        if let Some(window) = weak.upgrade() {
            app_bridge::refresh(&window);
        }
    });
}

/// Apply loaded settings and free space info to the Slint UI state.
fn apply_settings_to_ui(
    window: &MainWindow,
    settings: &gta6rp_domain::settings::Settings,
    freespace_info: Option<&gta6rp_installation::FreeSpaceInfo>,
) {
    let ui = window.global::<UiState>();
    ui.set_start_with_os(settings.auto_start);
    ui.set_minimize_to_tray(settings.close_to_tray);
    ui.set_notify_news(settings.notifications_enabled);
    ui.set_notify_updates(settings.notifications_enabled);
    ui.set_notify_events(settings.notifications_enabled);
    ui.set_language(language_code(&settings.language).into());
    ui.set_speed_limit(speed_limit_key(settings.download_limit_bytes_per_second).into());

    let suggested = sample_content::default_install_dir();
    let install_path = settings
        .install_root
        .as_ref()
        .map_or_else(String::new, |root| root.display().to_string());
    ui.set_install_path(install_path.clone().into());
    let target = if install_path.is_empty() {
        suggested.clone()
    } else {
        install_path
    };
    ui.set_looked_in(target.clone().into());
    ui.set_moving_to(target.into());

    let free_gb = freespace_info.map(|info| info.available_bytes / BYTES_PER_GB);
    if let Some(info) = freespace_info {
        ui.set_disk_known(true);
        #[allow(clippy::cast_precision_loss)] // Disk sizes are far below 2^52.
        {
            ui.set_disk_total_gb((info.total_bytes / BYTES_PER_GB) as f32);
            ui.set_disk_free_gb((info.available_bytes / BYTES_PER_GB) as f32);
        }
    }
    app_bridge::with_ctx(|ctx| ctx.disk_free_gb = free_gb);
    ui.set_places(ModelRc::new(VecModel::from(sample_content::places(
        &suggested, free_gb,
    ))));
}

const BYTES_PER_GB: u64 = 1_000_000_000;
const BYTES_PER_MB: u64 = 1_000_000;

/// Interface language code for the language select (ru, en, uk).
fn language_code(language: &str) -> &'static str {
    match language.split(['-', '_']).next().unwrap_or("") {
        "en" => "en",
        "uk" => "uk",
        _ => "ru",
    }
}

/// Key of the speed limit segment: none, 50, 20 and 5 MB/s.
fn speed_limit_key(limit: Option<u64>) -> &'static str {
    match limit {
        None | Some(0) => "0",
        Some(bytes) if bytes >= 40 * BYTES_PER_MB => "50",
        Some(bytes) if bytes >= 10 * BYTES_PER_MB => "20",
        Some(_) => "5",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_language_codes() {
        assert_eq!(language_code("ru"), "ru");
        assert_eq!(language_code("en-US"), "en");
        assert_eq!(language_code("uk"), "uk");
        assert_eq!(language_code("fr"), "ru");
    }

    #[test]
    fn maps_speed_limits() {
        assert_eq!(speed_limit_key(None), "0");
        assert_eq!(speed_limit_key(Some(0)), "0");
        assert_eq!(speed_limit_key(Some(50 * BYTES_PER_MB)), "50");
        assert_eq!(speed_limit_key(Some(20 * BYTES_PER_MB)), "20");
        assert_eq!(speed_limit_key(Some(5 * BYTES_PER_MB)), "5");
        assert_eq!(speed_limit_key(Some(1)), "5");
    }

    #[test]
    fn close_follows_the_setting_and_the_work() {
        assert_eq!(close_action(true, true), CloseAction::Minimize);
        assert_eq!(close_action(false, true), CloseAction::Ask);
        assert_eq!(close_action(false, false), CloseAction::Quit);
    }
}
