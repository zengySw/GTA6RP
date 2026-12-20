//! Developer tool (feature `dev-snapshots`): walks through the screens of the
//! running window and writes each one as a PPM file.
//!
//! Only the window's own render buffer is captured, never the desktop.
//! Environment: `GTA6RP_SNAPSHOT_DIR` (required), `GTA6RP_SNAP_SIZE` (for
//! example `1440x900`, logical pixels, the default) and `GTA6RP_SNAP_SCENES` (comma list of
//! scene names; all by default). The scale factor follows `SLINT_SCALE_FACTOR`.
//! Progress is frozen at the prototype's still values while capturing.
//!
//! With `GTA6RP_SNAP_HEADLESS=1` the window is rendered off screen by Slint's
//! software renderer at exactly the requested size and scale factor
//! (`GTA6RP_SNAP_SCALE`, e.g. `1.5`), so nothing appears on the desktop and a
//! tiling window manager cannot change the size.

use std::rc::Rc;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{EventLoopProxy, Platform, WindowAdapter};
use slint::{ComponentHandle, EventLoopError, PlatformError, Timer, TimerMode};

use crate::actions::apply_demo;
use crate::mock_data::sample_server_index;
use crate::simulation::Simulation;
use crate::{MainWindow, UiState};

/// A scene: file name and `;`-separated steps (see [`run_step`]).
type Scene = (String, String);

#[allow(clippy::too_many_lines)] // One flat table of scenes.
fn scenes() -> Vec<Scene> {
    let mut list: Vec<Scene> = Vec::new();
    let mut add = |name: &str, steps: &str| list.push((name.to_owned(), steps.to_owned()));
    add("home", "demo:ready;page:home");
    for page in [
        "servers",
        "news",
        "downloads",
        "profile",
        "settings",
        "diagnostics",
        "about",
        "rules",
        "support",
    ] {
        add(page, &format!("demo:ready;page:{page}"));
    }
    for section in ["downloads", "launcher", "notifications"] {
        add(
            &format!("settings-{section}"),
            &format!("demo:ready;page:settings;section:{section}"),
        );
    }
    for phase in [
        "notInstalled",
        "notFound",
        "detecting",
        "verifying",
        "moving",
        "update",
        "updateOptional",
        "downloading",
        "paused",
        "installing",
        "ready",
        "launching",
        "queue",
        "running",
        "repair",
        "error",
    ] {
        add(
            &format!("home-phase-{phase}"),
            &format!("demo:{phase};page:home"),
        );
        add(
            &format!("downloads-{phase}"),
            &format!("demo:{phase};page:downloads"),
        );
    }
    add("home-phase-error-retries2", "demo:errorRepeat;page:home");
    add(
        "home-phase-maintenance",
        "server:ember;demo:ready;page:home",
    );
    add(
        "home-phase-ready-harbor",
        "server:harbor;demo:ready;page:home",
    );
    add("home-phase-downloading-install", "demo:install;page:home");
    add("downloads-install", "demo:install;page:downloads");
    add(
        "downloads-packages-open",
        "demo:ready;page:downloads;packages",
    );
    for why in ["net", "cdn", "disk", "signature"] {
        add(
            &format!("home-phase-interrupt-{why}"),
            &format!("demo:interrupt:{why};page:home"),
        );
        add(
            &format!("downloads-interrupt-{why}"),
            &format!("demo:interrupt:{why};page:downloads"),
        );
    }
    add("home-phase-interrupt-restart", "demo:resumed;page:home");
    for modal in [
        "article",
        "close",
        "error",
        "install",
        "cache",
        "logout",
        "whitelist",
        "repair",
        "stopGame",
        "cancelDownload",
        "uninstall",
        "twofaOff",
        "support",
        "move",
    ] {
        add(
            &format!("modal-{modal}"),
            &format!("demo:ready;page:home;modal:{modal}"),
        );
    }
    for menu in ["server", "account", "notifications", "status", "launch"] {
        add(
            &format!("menu-{menu}"),
            &format!("demo:ready;page:home;menu:{menu}"),
        );
    }
    for tone in ["info", "success", "warn", "error"] {
        add(
            &format!("toast-{tone}"),
            &format!("demo:ready;page:home;toast:{tone}"),
        );
    }
    for view in [
        "welcome",
        "saved",
        "signin",
        "register",
        "twofa",
        "discord",
        "confirm",
        "forgot",
        "forgotSent",
    ] {
        add(&format!("auth-{view}"), &format!("auth:{view}"));
    }
    add("auth-signin-error", "auth:signin;autherr");
    add("auth-signin-password", "auth:signin;autherr:password");
    add("auth-signin-locked", "auth:signin;autherr:locked");
    add("auth-signin-offline", "auth:signin;autherr:offline");
    add("auth-register-error", "auth:register;autherr:register");
    add("auth-twofa-error", "auth:twofa;autherr:code");
    add("state-offline", "demo:ready;page:home;offline");
    add(
        "state-offline-downloading",
        "demo:downloading;page:home;offline",
    );
    add("state-offline-servers", "demo:ready;page:servers;offline");
    add(
        "state-offline-diagnostics",
        "demo:ready;page:diagnostics;offline",
    );
    add("state-loading-home", "demo:ready;page:home;loading");
    add("state-loading-servers", "demo:ready;page:servers;loading");
    add("state-loading-news", "demo:ready;page:news;loading");
    add("state-empty-servers", "demo:ready;page:servers;query:zzz");
    add("state-maintenance", "server:ember;demo:ready;page:servers");
    add(
        "state-servers-harbor",
        "server:harbor;demo:ready;page:servers",
    );
    add(
        "state-servers-chars",
        "demo:ready;page:servers;filter:chars",
    );
    add("state-servers-locked", "demo:launching;page:servers");
    add(
        "state-servers-whitelist",
        "demo:ready;page:servers;focus:mangrove",
    );
    add(
        "state-servers-whitelist-pending",
        "demo:ready;page:servers;focus:mangrove;pending:mangrove",
    );
    add(
        "menu-status-offline",
        "demo:ready;page:home;offline;menu:status",
    );
    add(
        "menu-notifications-read",
        "demo:ready;page:home;read;menu:notifications",
    );
    add("menu-server-locked", "demo:launching;page:home;menu:server");
    add("menu-account-dev", "demo:ready;page:home;menu:account");
    add("menu-demo", "demo:ready;page:home;menu:demo");
    add("state-selfupdate", "demo:ready;page:home;selfupdate");
    add("state-selfupdate-about", "demo:ready;page:about;selfupdate");
    add("state-diagnostics-error", "demo:error;page:diagnostics");
    add(
        "state-settings-notInstalled",
        "demo:notInstalled;page:settings",
    );
    add("chrome-maximized", "demo:ready;page:home;maximize");
    add("stress-home", "demo:downloading;page:home;stress");
    add("stress-profile", "demo:ready;page:profile;stress");
    add("stress-settings", "demo:ready;page:settings;stress");
    add("stress-servers", "demo:ready;page:servers;stress");
    list
}

fn sample_toast(ui: &UiState<'_>, tone: &str) {
    let (title, text, label) = match tone {
        "success" => (
            "Файлы в порядке",
            "48 211 файлов проверено, повреждений нет.",
            "",
        ),
        "warn" => (
            "Мало места на диске",
            "Свободно 18 ГБ. Следующее обновление может не поместиться.",
            "Освободить место",
        ),
        "error" => (
            "Не удалось сохранить отчёт",
            "Нет доступа к папке «Рабочий стол». Выберите другую папку.",
            "Выбрать папку…",
        ),
        _ => (
            "Ocean Drive Sprint через 15 минут",
            "Лобби уже открыто на сервере Sunset.",
            "Открыть новость",
        ),
    };
    ui.invoke_notify(
        tone.into(),
        title.into(),
        text.into(),
        label.into(),
        "".into(),
    );
}

/// Reset between scenes so each one starts from the same signed-in state.
fn reset(window: &MainWindow) {
    let ui = window.global::<UiState>();
    ui.set_menu("".into());
    ui.set_modal("".into());
    ui.set_offline(false);
    ui.set_loading(false);
    ui.set_launcher_update(false);
    ui.set_session_active(true);
    ui.set_packages_open(false);
    ui.set_section("game".into());
    ui.invoke_set_server_query("".into());
    ui.invoke_set_server_filter("all".into());
    ui.invoke_select_server(0, true);
    for id in (0..8).rev() {
        ui.invoke_dismiss_toast(id);
    }
}

fn run_step(window: &MainWindow, simulation: &Simulation, step: &str) {
    let ui = window.global::<UiState>();
    let (key, value) = step.split_once(':').unwrap_or((step, ""));
    match key {
        "demo" => apply_demo(window, simulation, value),
        "page" => ui.invoke_go(value.into()),
        "section" => ui.set_section(value.into()),
        "modal" => {
            let index = if value == "whitelist" { 4 } else { 0 };
            ui.invoke_open_modal(value.into(), index);
        }
        "menu" => ui.set_menu(value.into()),
        "toast" => sample_toast(&ui, value),
        "server" => ui.invoke_select_server(sample_server_index(value), true),
        "focus" => ui.set_focus_server(sample_server_index(value)),
        "query" => ui.invoke_set_server_query(value.into()),
        "auth" => {
            ui.set_session_active(false);
            ui.set_auth_view(value.into());
        }
        "autherr" => {
            let message = match value {
                "locked" => "Слишком много попыток. Попробуйте через 15 минут",
                "offline" => "Нет связи. Проверьте подключение к интернету",
                "register" => "Этот адрес уже связан с DreamRP ID",
                "code" => "Неверный код. Осталось 4 попытки",
                _ => "Неверный пароль. Осталось 4 попытки",
            };
            ui.set_account_error(message.into());
        }
        "offline" => ui.set_offline(true),
        "loading" => ui.set_loading(true),
        "selfupdate" => ui.set_launcher_update(true),
        "packages" => ui.set_packages_open(true),
        "read" => ui.invoke_read_all_notes(),
        "filter" => ui.invoke_set_server_filter(value.into()),
        "pending" => set_server_pending(&ui, value),
        "maximize" => ui.invoke_window_toggle_maximize(),
        // Long names and large values for layout checks.
        "stress" => {
            ui.set_nick("Maximilian_Konstantinopolsky_Junior".into());
            ui.set_players_online(1_234_567);
            ui.set_hours_total(12_345);
            ui.set_install_path(
                "/home/user/Very Long Folder Name/Games/Another Nested Folder/DreamRP Client"
                    .into(),
            );
        }
        _ => {}
    }
    crate::app_bridge::refresh(window);
}

/// Mark a sample server's whitelist request as pending for its snapshot.
fn set_server_pending(ui: &UiState<'_>, id: &str) {
    use slint::Model;

    for model in [ui.get_servers(), ui.get_servers_visible()] {
        for row in 0..model.row_count() {
            if let Some(mut server) = model.row_data(row)
                && server.id == id
            {
                server.pending = true;
                model.set_row_data(row, server);
            }
        }
    }
}

/// Start the walk-through if `GTA6RP_SNAPSHOT_DIR` is set.
pub fn start(window: &MainWindow, simulation: &Simulation) -> Option<Timer> {
    let dir = std::env::var("GTA6RP_SNAPSHOT_DIR").ok()?;
    simulation.set_still(true);
    let size = std::env::var("GTA6RP_SNAP_SIZE").unwrap_or_else(|_| "1440x900".to_owned());
    if let Some((w, h)) = size.split_once('x') {
        window.window().set_size(slint::LogicalSize::new(
            w.parse().unwrap_or(1440.0),
            h.parse().unwrap_or(900.0),
        ));
    }
    let wanted: Option<Vec<String>> = std::env::var("GTA6RP_SNAP_SCENES")
        .ok()
        .map(|list| list.split(',').map(str::to_owned).collect());
    let scenes: Vec<Scene> = scenes()
        .into_iter()
        .filter(|(name, _)| {
            wanted
                .as_ref()
                .is_none_or(|list| list.iter().any(|w| w == name))
        })
        .collect();

    let timer = Timer::default();
    let weak = window.as_weak();
    let simulation = simulation.clone();
    let mut step = 0_usize;
    // Two ticks per scene: set up, then capture once animations settled.
    timer.start(TimerMode::Repeated, Duration::from_millis(700), move || {
        let Some(window) = weak.upgrade() else { return };
        let scene = step / 2;
        let capture = step % 2 == 1;
        step += 1;
        let Some((name, steps)) = scenes.get(scene) else {
            let _ = slint::quit_event_loop();
            return;
        };
        if capture {
            match window.window().take_snapshot() {
                Ok(buffer) => {
                    let mut data =
                        format!("P6\n{} {}\n255\n", buffer.width(), buffer.height()).into_bytes();
                    for pixel in buffer.as_slice() {
                        data.extend_from_slice(&[pixel.r, pixel.g, pixel.b]);
                    }
                    if let Err(error) = std::fs::write(format!("{dir}/{name}.ppm"), data) {
                        eprintln!("snapshot {name}: {error}");
                    }
                }
                Err(error) => eprintln!("snapshot {name}: {error}"),
            }
            return;
        }
        reset(&window);
        for part in steps.split(';') {
            run_step(&window, &simulation, part);
        }
    });
    Some(timer)
}

enum Event {
    Call(Box<dyn FnOnce() + Send>),
    Quit,
}

struct Proxy(Arc<Mutex<mpsc::Sender<Event>>>);

impl EventLoopProxy for Proxy {
    fn quit_event_loop(&self) -> Result<(), EventLoopError> {
        self.0
            .lock()
            .map_err(|_| EventLoopError::EventLoopTerminated)?
            .send(Event::Quit)
            .map_err(|_| EventLoopError::EventLoopTerminated)
    }

    fn invoke_from_event_loop(
        &self,
        event: Box<dyn FnOnce() + Send>,
    ) -> Result<(), EventLoopError> {
        self.0
            .lock()
            .map_err(|_| EventLoopError::EventLoopTerminated)?
            .send(Event::Call(event))
            .map_err(|_| EventLoopError::EventLoopTerminated)
    }
}

/// Off-screen platform: software renderer, no window on the desktop.
struct Headless {
    window: Rc<MinimalSoftwareWindow>,
    sender: Arc<Mutex<mpsc::Sender<Event>>>,
    receiver: mpsc::Receiver<Event>,
}

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.window.clone())
    }

    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> {
        Some(Box::new(Proxy(Arc::clone(&self.sender))))
    }

    fn run_event_loop(&self) -> Result<(), PlatformError> {
        loop {
            slint::platform::update_timers_and_animations();
            self.window.draw_if_needed(|_| {});
            let wait = slint::platform::duration_until_next_timer_update()
                .unwrap_or(Duration::from_millis(16))
                .min(Duration::from_millis(16));
            match self.receiver.recv_timeout(wait) {
                Ok(Event::Call(call)) => call(),
                Ok(Event::Quit) | Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

/// Whether snapshots should be rendered off screen.
#[must_use]
pub fn headless_requested() -> bool {
    std::env::var("GTA6RP_SNAPSHOT_DIR").is_ok()
        && std::env::var("GTA6RP_SNAP_HEADLESS").is_ok_and(|value| value == "1")
}

/// Install the off-screen platform. Must run before the window is created.
pub fn install_headless() -> Result<(), PlatformError> {
    let (sender, receiver) = mpsc::channel();
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let scale: f32 = std::env::var("GTA6RP_SNAP_SCALE")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(1.0);
    window.dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged {
        scale_factor: scale,
    });
    slint::platform::set_platform(Box::new(Headless {
        window,
        sender: Arc::new(Mutex::new(sender)),
        receiver,
    }))
    .map_err(|error| PlatformError::Other(error.to_string()))
}
