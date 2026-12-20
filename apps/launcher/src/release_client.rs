//! Launcher update check.
//!
//! The check runs off the UI thread: the callback only flips a UI flag and
//! spawns a worker, the worker performs the HTTP request and signature
//! verification, and the result is delivered back through the Slint event
//! loop. No file, network, or hashing work happens inside a UI callback.

use std::{
    path::PathBuf,
    process::Stdio,
    sync::{LazyLock, Mutex},
    thread,
    time::Duration,
};

use gta6rp_installation::SafeRoot;
use gta6rp_update_engine::{
    ReleaseChannel, ReleaseMetadata, ReleasePackage, UpdateChecker, UpdateHandoff, UpdateStatus,
    VerificationKeySet, Version, download_release_package, trusted_release_keys_from_env,
    validate_secure_url,
};
use reqwest::{Url, blocking::Client};
use slint::ComponentHandle;

use crate::{MainWindow, UiState, actions, local_state};

const DEFAULT_API_BASE: &str = "http://127.0.0.1:8080/api/v1";
const UPDATE_CHECK_TIMEOUT: Duration = Duration::from_secs(10);
/// The largest number of redirects that are followed for a release request.
///
/// A redirect inside the same origin is allowed, but a server that redirects
/// to itself must not keep the client busy until the timeout.
const MAX_REDIRECTS: usize = 5;
/// Delay before the automatic startup check runs.
const STARTUP_CHECK_DELAY: Duration = Duration::from_millis(800);
/// Environment variable holding the comma-separated list of hosts that may
/// serve release packages.
const RELEASE_ALLOWED_HOSTS_ENV: &str = "GTA6RP_RELEASE_ALLOWED_HOSTS";
/// Environment variable that overrides the path of the updater executable.
const UPDATER_PATH_ENV: &str = "GTA6RP_UPDATER_PATH";
/// Environment variable with the directory the launcher is installed in.
const INSTALL_ROOT_ENV: &str = "GTA6RP_INSTALL_ROOT";
/// Environment variable with the name of the launcher executable.
///
/// The updater takes the name from the environment, not from the request
/// file, so a modified request cannot make it run another file.
const EXECUTABLE_ENV: &str = "GTA6RP_LAUNCHER_EXECUTABLE";
/// Environment variable with the file the updater reports a failed update in.
const UPDATE_ERROR_FILE_ENV: &str = "GTA6RP_UPDATE_ERROR_FILE";
/// Environment variable with the file the launcher writes when it is up.
const READY_MARKER_ENV: &str = "GTA6RP_LAUNCHER_READY_MARKER";
/// Name of the file the updater reports a failed update in.
const UPDATE_ERROR_FILE: &str = "last-update-error.txt";
/// Name of the updater executable next to the launcher.
const UPDATER_EXECUTABLE: &str = "gta6rp-updater";

/// The last release metadata whose signature was verified.
///
/// The download uses this copy, so the size and the digest the package is
/// checked against are the ones the server signed.
static VERIFIED_RELEASE: LazyLock<Mutex<Option<ReleaseMetadata>>> =
    LazyLock::new(|| Mutex::new(None));

/// The package that was downloaded and verified against the release metadata.
static DOWNLOADED_PACKAGE: LazyLock<Mutex<Option<ReleasePackage>>> =
    LazyLock::new(|| Mutex::new(None));

/// Outcome of a launcher update check.
enum CheckCompletion {
    /// The installed version is the newest one.
    UpToDate,
    /// A newer release is available and its signature was verified.
    UpdateAvailable {
        available: Version,
        channel: ReleaseChannel,
        metadata: Box<ReleaseMetadata>,
    },
    /// The check could not be completed.
    Failed {
        /// Short message for the user.
        message: String,
        /// Technical details for the local log.
        details: String,
    },
}

impl CheckCompletion {
    /// A failed check with a short message and technical details.
    fn failed(message: impl Into<String>, details: impl Into<String>) -> Self {
        Self::Failed {
            message: message.into(),
            details: details.into(),
        }
    }
}

/// Bind the "check for launcher updates" callback.
pub fn bind(window: &MainWindow) {
    let base_url =
        std::env::var("GTA6RP_API_BASE_URL").unwrap_or_else(|_| DEFAULT_API_BASE.to_owned());

    let weak_window = window.as_weak();
    window.global::<UiState>().on_check_launcher(move || {
        let Some(window) = weak_window.upgrade() else {
            return;
        };
        let ui = window.global::<UiState>();
        if ui.get_checking_launcher() {
            return;
        }
        ui.set_checking_launcher(true);
        ui.set_launcher_update(false);

        let weak = window.as_weak();
        let api_base = base_url.clone();
        let channel = channel_from_setting(&ui.get_channel());
        thread::spawn(move || {
            let completion = check_for_updates(&api_base, channel);
            let _ = slint::invoke_from_event_loop(move || {
                let Some(window) = weak.upgrade() else { return };
                let ui = window.global::<UiState>();
                ui.set_checking_launcher(false);
                report(&ui, completion);
            });
        });
    });

    bind_download(window);
    bind_postpone(window);
    bind_restart(window);

    // Show the version of the running launcher instead of the design fixture.
    let ui = window.global::<UiState>();
    ui.set_launcher_version(current_version().to_string().into());
}

/// Bind the "postpone the launcher update" callback.
///
/// The banner is hidden until the next check finds the update again.
fn bind_postpone(window: &MainWindow) {
    let weak_window = window.as_weak();
    window.global::<UiState>().on_postpone_launcher(move || {
        let Some(window) = weak_window.upgrade() else {
            return;
        };
        window.global::<UiState>().set_launcher_update(false);
    });
}

/// Bind the "install the update and restart" callback.
///
/// The callback hands the control over to the updater: it writes the handoff
/// request, starts the updater, and closes the launcher. The updater installs
/// the release and starts the new launcher.
///
/// The file and process work runs in a worker thread, so the UI callback only
/// flips a flag and starts the worker.
fn bind_restart(window: &MainWindow) {
    let weak_window = window.as_weak();
    window.global::<UiState>().on_restart_launcher(move || {
        let Some(window) = weak_window.upgrade() else {
            return;
        };
        let ui = window.global::<UiState>();
        if ui.get_installing_launcher() {
            return;
        }
        ui.set_installing_launcher(true);

        let weak = window.as_weak();
        thread::spawn(move || {
            let outcome = start_update();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(window) = weak.upgrade() else { return };
                let ui = window.global::<UiState>();
                ui.set_installing_launcher(false);
                match outcome {
                    Ok(()) => {
                        // The updater takes over from here.
                        let _ = slint::quit_event_loop();
                    }
                    Err(error) => {
                        eprintln!("launcher update handoff failed: {error}");
                        actions::notify(
                            &ui,
                            "error",
                            "Не удалось установить обновление",
                            "Попробуйте ещё раз или обновите лаунчер позже.",
                        );
                    }
                }
            });
        });
    });
}

/// Hand the control over to the updater.
///
/// The request carries the signed release metadata, so the updater can check
/// the signature and the package digest again instead of trusting the
/// launcher.
fn start_update() -> Result<(), String> {
    let Some(metadata) = verified_release() else {
        return Err("no release with a verified signature".to_owned());
    };
    let Some(package) = downloaded_package() else {
        return Err("the release package is not downloaded".to_owned());
    };
    if package.version != metadata.version.to_string() || package.sha256 != metadata.sha256 {
        return Err("the downloaded package does not match the verified release".to_owned());
    }

    let current_executable = std::env::current_exe()
        .map_err(|error| format!("cannot find the launcher executable: {error}"))?;
    let install_root = current_executable
        .parent()
        .ok_or_else(|| "the launcher executable has no directory".to_owned())?;
    let executable_name = current_executable
        .file_name()
        .ok_or_else(|| "the launcher executable has no name".to_owned())?
        .to_string_lossy()
        .into_owned();

    let update_dir = local_state::updates_dir()
        .map_err(|error| format!("cannot prepare the update directory: {error}"))?;
    let request_path = update_dir.join(format!("handoff-{}.json", package_name(&package)));
    let error_file = update_dir.join(UPDATE_ERROR_FILE);
    // A report from an earlier attempt must not be shown again.
    let _ = std::fs::remove_file(&error_file);

    let request = build_handoff(&metadata, &package);
    request.write_to(&request_path)?;

    let updater = updater_executable().ok_or_else(|| {
        format!("the updater executable was not found next to the launcher; set {UPDATER_PATH_ENV}")
    })?;
    std::process::Command::new(&updater)
        .arg("--request")
        .arg(&request_path)
        // The updater takes the installation root and the name of the
        // launcher from the environment, not from the request file, so a
        // modified request cannot move the installation somewhere else or
        // make the updater run another file.
        .env(INSTALL_ROOT_ENV, install_root)
        .env(EXECUTABLE_ENV, &executable_name)
        // The updater reports a failed update there; the launcher shows the
        // report when it starts again.
        .env(UPDATE_ERROR_FILE_ENV, &error_file)
        .stdin(Stdio::null())
        .spawn()
        .map_err(|error| format!("cannot start the updater: {error}"))?;
    Ok(())
}

/// Build the handoff request for the updater.
///
/// The request carries the signed release metadata, so the updater checks the
/// signature and the package digest again instead of trusting the launcher.
fn build_handoff(metadata: &ReleaseMetadata, package: &ReleasePackage) -> UpdateHandoff {
    UpdateHandoff {
        package_path: package.path.to_string_lossy().into_owned(),
        metadata: metadata.clone(),
    }
}

/// A file name for the downloaded package.
///
/// The name comes from the download, which restricts it to characters that
/// cannot escape the update directory.
fn package_name(package: &ReleasePackage) -> String {
    package.path.file_name().map_or_else(
        || "package.zip".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Hand the control over to the updater when an update was interrupted.
///
/// An interrupted update leaves its journal in the installation root. The
/// updater restores the files the journal describes and starts the launcher
/// again, so the launcher hands the control over to it and closes instead of
/// starting with a half-updated installation.
///
/// The launcher that the updater starts is not checked again: the updater
/// manages the journal itself.
///
/// Returns true when the recovery was started.
pub fn recover_interrupted_update() -> bool {
    if std::env::var(READY_MARKER_ENV).is_ok() {
        // The launcher was started by the updater.
        return false;
    }
    let Ok(current_executable) = std::env::current_exe() else {
        return false;
    };
    let Some(install_root) = current_executable.parent() else {
        return false;
    };
    let Ok(journals) = gta6rp_installation::pending_journals(install_root) else {
        return false;
    };
    if journals.is_empty() {
        return false;
    }
    let Some(updater) = updater_executable() else {
        return false;
    };
    let Some(executable_name) = current_executable.file_name() else {
        return false;
    };
    // The report of a failed recovery is optional: the updater writes it when
    // it can. The recovery must start even when the report directory is not
    // available, otherwise a half-updated installation is started as it is.
    let report = local_state::updates_dir()
        .ok()
        .map(|directory| directory.join(UPDATE_ERROR_FILE));

    let mut command = std::process::Command::new(&updater);
    command
        .arg("--recover")
        .env(INSTALL_ROOT_ENV, install_root)
        .env(EXECUTABLE_ENV, executable_name)
        .stdin(Stdio::null());
    if let Some(report) = report {
        command.env(UPDATE_ERROR_FILE_ENV, report);
    }
    command.spawn().is_ok()
}

/// Show the result of the last update attempt.
///
/// The updater writes a report when an update fails and the previous launcher
/// is started again. The report is shown once and then removed. The technical
/// details go to the log; the user only sees that the old version works.
pub fn report_failed_update(window: &MainWindow) {
    let Ok(update_dir) = local_state::updates_dir() else {
        return;
    };
    let Some(message) = take_update_failure(&update_dir.join(UPDATE_ERROR_FILE)) else {
        return;
    };
    eprintln!("the launcher update failed: {message}");
    actions::notify(
        &window.global::<UiState>(),
        "error",
        "Обновление не установлено",
        "Лаунчер не обновился. Попробуйте позже; подробности — в журнале лаунчера.",
    );
}

/// Read the report of the last failed update and remove it.
///
/// The report is shown once: after it is read, the file is gone, so the next
/// start does not repeat the message.
fn take_update_failure(path: &std::path::Path) -> Option<String> {
    let message = std::fs::read_to_string(path).ok()?;
    let _ = std::fs::remove_file(path);
    let message = message.trim().to_owned();
    (!message.is_empty()).then_some(message)
}

/// The updater executable.
///
/// The updater is expected next to the launcher; the environment variable
/// overrides the path for development builds.
fn updater_executable() -> Option<PathBuf> {
    if let Ok(path) = std::env::var(UPDATER_PATH_ENV) {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }

    let current_executable = std::env::current_exe().ok()?;
    let directory = current_executable.parent()?;
    let name = if cfg!(windows) {
        format!("{UPDATER_EXECUTABLE}.exe")
    } else {
        UPDATER_EXECUTABLE.to_owned()
    };
    let candidate = directory.join(name);
    candidate.is_file().then_some(candidate)
}

/// The release channel the user selected in the settings.
fn channel_from_setting(value: &str) -> ReleaseChannel {
    if value.trim().eq_ignore_ascii_case("beta") {
        ReleaseChannel::Beta
    } else {
        ReleaseChannel::Stable
    }
}

/// Bind the "download the update package" callback.
///
/// The callback only starts the background work; the download itself runs on
/// its own thread with its own runtime.
fn bind_download(window: &MainWindow) {
    let weak_window = window.as_weak();
    window.global::<UiState>().on_download_launcher(move || {
        let Some(window) = weak_window.upgrade() else {
            return;
        };
        let ui = window.global::<UiState>();
        if ui.get_downloading_launcher() {
            return;
        }
        let Some(metadata) = verified_release() else {
            actions::notify(
                &ui,
                "info",
                "Обновление не найдено",
                "Сначала проверьте обновления лаунчера.",
            );
            return;
        };

        ui.set_downloading_launcher(true);
        ui.set_launcher_download_progress("0 %".into());

        let weak = window.as_weak();
        let progress_window = window.as_weak();
        thread::spawn(move || {
            let outcome = download_package(&metadata, &progress_window);
            let _ = slint::invoke_from_event_loop(move || {
                let Some(window) = weak.upgrade() else { return };
                let ui = window.global::<UiState>();
                ui.set_downloading_launcher(false);
                ui.set_launcher_download_progress("".into());
                match outcome {
                    Ok(package) => {
                        remember_package(package.clone());
                        ui.set_launcher_package_ready(true);
                        actions::notify(
                            &ui,
                            "success",
                            &format!("Обновление {version} загружено", version = package.version),
                            &format!("Пакет проверен: {size}.", size = format_bytes(package.size)),
                        );
                    }
                    Err(error) => {
                        eprintln!("launcher update download failed: {error}");
                        actions::notify(
                            &ui,
                            "error",
                            "Не удалось загрузить обновление",
                            "Повторите попытку позже или проверьте соединение.",
                        );
                    }
                }
            });
        });
    });
}

/// The release metadata whose signature was verified during the last check.
fn verified_release() -> Option<ReleaseMetadata> {
    VERIFIED_RELEASE
        .lock()
        .ok()
        .and_then(|release| release.clone())
}

/// Remember release metadata whose signature was verified.
fn remember_release(metadata: ReleaseMetadata) {
    if let Ok(mut release) = VERIFIED_RELEASE.lock() {
        *release = Some(metadata);
    }
}

/// The package that was downloaded and verified against the release metadata.
fn downloaded_package() -> Option<ReleasePackage> {
    DOWNLOADED_PACKAGE
        .lock()
        .ok()
        .and_then(|package| package.clone())
}

/// Remember the package that was downloaded and verified.
fn remember_package(package: ReleasePackage) {
    if let Ok(mut stored) = DOWNLOADED_PACKAGE.lock() {
        *stored = Some(package);
    }
}

/// Download the release package into the staging directory.
///
/// The package is verified against the signed metadata: the size and the
/// SHA-256 digest must match before the file is accepted. Progress is
/// published once per whole percent so the UI is not flooded with updates.
fn download_package(
    metadata: &ReleaseMetadata,
    progress_window: &slint::Weak<MainWindow>,
) -> Result<ReleasePackage, String> {
    let staging = local_state::updates_dir()
        .map_err(|error| format!("cannot prepare the update directory: {error}"))?;
    remove_stale_downloads(&staging);
    let root = SafeRoot::open(&staging)
        .map_err(|error| format!("cannot open the update directory: {error}"))?;

    let allowed_hosts = allowed_hosts();
    if allowed_hosts.is_empty() {
        return Err(format!(
            "no trusted release host is configured ({RELEASE_ALLOWED_HOSTS_ENV})"
        ));
    }

    let expected_size = metadata.size;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("cannot start the download: {error}"))?;

    runtime.block_on(async {
        let mut last_percent = 0_u32;
        download_release_package(&root, metadata, &allowed_hosts, |progress| {
            // The signed size is the reliable denominator: the server may
            // answer without a content length.
            let percent = percent_of(progress.downloaded_bytes, Some(expected_size));
            if percent > last_percent {
                last_percent = percent;
                publish_progress(progress_window, percent);
            }
            true
        })
        .await
        .map_err(|error| error.to_string())
    })
}

/// The hosts that may serve release packages.
///
/// The list comes from the environment so that the launcher never downloads
/// from a host the operator did not allow.
fn allowed_hosts() -> Vec<String> {
    std::env::var(RELEASE_ALLOWED_HOSTS_ENV)
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|host| !host.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Remove partial downloads left behind by an interrupted run.
///
/// The download engine writes to a temporary file and renames it into place
/// only after the digest matches. A launcher that was closed mid-download
/// leaves that temporary file behind.
fn remove_stale_downloads(directory: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(".gta6rp-download-") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// The whole percentage of the download, capped at 100.
fn percent_of(downloaded: u64, total: Option<u64>) -> u32 {
    let Some(total) = total.filter(|total| *total > 0) else {
        return 0;
    };
    let percent = downloaded.saturating_mul(100) / total;
    u32::try_from(percent.min(100)).unwrap_or(100)
}

/// Show the download percentage in the UI.
fn publish_progress(progress_window: &slint::Weak<MainWindow>, percent: u32) {
    let weak = progress_window.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(window) = weak.upgrade() {
            window
                .global::<UiState>()
                .set_launcher_download_progress(format!("{percent} %").into());
        }
    });
}

/// Check for updates once the launcher is up.
///
/// The check runs in the background and stays silent unless a newer release is
/// available: a backend that is unreachable at startup must not spam the user
/// with an error toast. The About page button still reports errors.
pub fn check_at_startup(window: &MainWindow) {
    let base_url =
        std::env::var("GTA6RP_API_BASE_URL").unwrap_or_else(|_| DEFAULT_API_BASE.to_owned());
    let weak_window = window.as_weak();

    // The timer fires once the event loop is running; the callback itself
    // only schedules the background work.
    slint::Timer::single_shot(STARTUP_CHECK_DELAY, move || {
        let Some(window) = weak_window.upgrade() else {
            return;
        };
        let ui = window.global::<UiState>();
        let channel = channel_from_setting(&ui.get_channel());
        let weak = window.as_weak();
        thread::spawn(move || {
            let completion = check_for_updates(&base_url, channel);
            let _ = slint::invoke_from_event_loop(move || {
                let Some(window) = weak.upgrade() else { return };
                let ui = window.global::<UiState>();
                if let CheckCompletion::UpdateAvailable {
                    available,
                    channel,
                    metadata,
                } = completion
                {
                    remember_release((*metadata).clone());
                    ui.set_launcher_update(true);
                    ui.set_launcher_next(available.to_string().into());
                    actions::notify(
                        &ui,
                        "info",
                        &format!("Доступно обновление {available}"),
                        &format!("{channel} · {}", format_bytes(metadata.size)),
                    );
                }
            });
        });
    });
}

/// Show the result of a check in the UI.
fn report(ui: &UiState<'_>, completion: CheckCompletion) {
    match completion {
        CheckCompletion::UpToDate => {
            actions::notify(
                ui,
                "success",
                "Обновлений лаунчера нет",
                &format!("Установлена версия {}.", current_version()),
            );
        }
        CheckCompletion::UpdateAvailable {
            available,
            channel,
            metadata,
        } => {
            remember_release((*metadata).clone());
            ui.set_launcher_update(true);
            ui.set_launcher_next(available.to_string().into());
            actions::notify(
                ui,
                "info",
                &format!("Доступно обновление {available}"),
                &format!("{channel} · {}", format_bytes(metadata.size)),
            );
        }
        CheckCompletion::Failed { message, details } => {
            eprintln!("launcher update check failed: {details}");
            actions::notify(ui, "error", "Ошибка проверки обновлений", &message);
        }
    }
}

/// Fetch the release metadata and compare it with the installed version.
fn check_for_updates(api_base: &str, channel: ReleaseChannel) -> CheckCompletion {
    let trusted_keys = match trusted_release_keys_from_env() {
        Ok(keys) => keys,
        Err(error) => {
            return CheckCompletion::failed(
                "Проверка обновлений недоступна: ключ проверки подписи не настроен.",
                error,
            );
        }
    };

    let metadata = match fetch_release_metadata(api_base) {
        Ok(metadata) => metadata,
        Err(error) => {
            return CheckCompletion::failed("Сервер обновлений недоступен.", error);
        }
    };

    evaluate_release(&current_version(), &metadata, trusted_keys, channel)
}

/// Compare the release metadata with the installed version.
///
/// The signature is verified before the metadata is used: an unsigned or
/// tampered release is rejected. The key is chosen by the key ID in the
/// signature from the trusted key set, so key rotation does not require a
/// launcher release.
fn evaluate_release(
    current: &Version,
    metadata: &ReleaseMetadata,
    trusted_keys: VerificationKeySet,
    channel: ReleaseChannel,
) -> CheckCompletion {
    let mut checker = UpdateChecker::with_trusted_keys(trusted_keys);
    checker.set_allowed_channels(vec![channel]);

    match checker.check_update(current, metadata) {
        Ok(UpdateStatus::UpToDate) => CheckCompletion::UpToDate,
        Ok(UpdateStatus::UpdateAvailable {
            available,
            channel,
            metadata,
            ..
        }) => CheckCompletion::UpdateAvailable {
            available,
            channel,
            metadata,
        },
        Err(error) => {
            // A launcher that is older than the minimum supported version
            // cannot install the release: the user needs a different build,
            // not a rejected signature.
            if let Some(minimum) = &metadata.min_supported_version
                && current < minimum
            {
                return CheckCompletion::failed(
                    format!(
                        "Установленная версия {current} устарела: обновление доступно с версии {minimum}."
                    ),
                    error.to_string(),
                );
            }
            CheckCompletion::failed(
                "Обновление отклонено: подпись или данные релиза не прошли проверку.",
                error.to_string(),
            )
        }
    }
}

/// Download the release metadata from the API.
///
/// # Errors
/// Returns a description of the failure for the local log.
fn fetch_release_metadata(api_base: &str) -> Result<ReleaseMetadata, String> {
    let base = Url::parse(api_base)
        .map_err(|error| format!("invalid API base URL {api_base}: {error}"))?;
    validate_secure_url(&base).map_err(|error| error.to_string())?;

    let client = Client::builder()
        .timeout(UPDATE_CHECK_TIMEOUT)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            // A redirect is only followed inside the same origin: the client
            // must not be sent to another host and must not continue over
            // plain HTTP. The number of redirects is limited as well, so a
            // server that redirects to itself cannot keep the client busy
            // until the timeout.
            let target = attempt.url();
            let within_limit = attempt.previous().len() <= MAX_REDIRECTS;
            let same_origin = attempt
                .previous()
                .last()
                .is_some_and(|previous| is_same_origin(previous, target));
            if within_limit && same_origin {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|error| format!("cannot create the HTTP client: {error}"))?;

    let url = format!("{}/launcher/release", base.as_str().trim_end_matches('/'));
    let response = client
        .get(&url)
        .send()
        .map_err(|error| format!("the update server is unreachable: {error}"))?;

    let status = response.status();
    if status.is_redirection() {
        return Err(format!(
            "the update server tried to redirect the request to {}, which is not allowed",
            response.url()
        ));
    }
    if !status.is_success() {
        return Err(format!("the update server answered {status}"));
    }

    response
        .json::<ReleaseMetadata>()
        .map_err(|error| format!("the update server sent an invalid answer: {error}"))
}

/// Whether the redirect target is inside the same origin.
///
/// The origin is the scheme, the host, and the port. A redirect to another
/// origin is not followed: the client must not be sent to another host and
/// must not continue over plain HTTP. A target with credentials is refused
/// as well: the client has no business sending them.
fn is_same_origin(previous: &Url, target: &Url) -> bool {
    let has_credentials = !target.username().is_empty() || target.password().is_some();
    !has_credentials
        && target.scheme() == previous.scheme()
        && target.host_str() == previous.host_str()
        && target.port_or_known_default() == previous.port_or_known_default()
}

/// The version of the running launcher.
fn current_version() -> Version {
    gta6rp_update_engine::parse_version(env!("CARGO_PKG_VERSION")).unwrap_or(Version {
        major: 0,
        minor: 1,
        patch: 0,
        pre: None,
        build: None,
    })
}

/// Human-readable size for the UI.
fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    #[allow(clippy::cast_precision_loss)] // Display only, one decimal place.
    let gib = bytes as f64 / GB as f64;
    #[allow(clippy::cast_precision_loss)] // Display only, one decimal place.
    let mib = bytes as f64 / MB as f64;
    #[allow(clippy::cast_precision_loss)] // Display only, one decimal place.
    let kib = bytes as f64 / KB as f64;

    if bytes >= GB {
        format!("{gib:.1} ГБ")
    } else if bytes >= MB {
        format!("{mib:.1} МБ")
    } else if bytes >= KB {
        format!("{kib:.1} КБ")
    } else {
        format!("{bytes} Б")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gta6rp_update_engine::RELEASE_KEY_ID;

    #[test]
    fn a_redirect_is_only_followed_inside_the_same_origin() {
        let url = |value: &str| Url::parse(value).expect("valid URL");
        let base = url("https://api.example.invalid/api/v1");

        assert!(
            is_same_origin(&base, &url("https://api.example.invalid/api/v2")),
            "the same origin is allowed"
        );
        assert!(
            !is_same_origin(&base, &url("http://api.example.invalid/api/v1")),
            "a downgrade to plain HTTP is not allowed"
        );
        assert!(
            !is_same_origin(&base, &url("https://other.example.invalid/api/v1")),
            "another host is not allowed"
        );
        assert!(
            !is_same_origin(&base, &url("https://api.example.invalid:8443/api/v1")),
            "another port is not allowed"
        );
        assert!(
            !is_same_origin(&base, &url("https://sub.api.example.invalid/api/v1")),
            "a subdomain is another host"
        );
        assert!(
            !is_same_origin(
                &base,
                &url("https://user:secret@api.example.invalid/api/v1")
            ),
            "a target with credentials is refused"
        );
    }

    #[test]
    fn formats_sizes_for_the_ui() {
        assert_eq!(format_bytes(512), "512 Б");
        assert_eq!(format_bytes(1_536), "1.5 КБ");
        assert_eq!(format_bytes(1_536_000), "1.5 МБ");
        assert_eq!(format_bytes(1_610_612_736), "1.5 ГБ");
    }

    #[test]
    fn current_version_matches_the_crate_version() {
        let version = current_version();
        assert_eq!(version.to_string(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn takes_the_failure_report_only_once() {
        let directory = std::env::temp_dir().join(format!(
            "gta6rp-launcher-report-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|time| time.as_nanos())
                .unwrap_or_default()
        ));
        std::fs::create_dir_all(&directory).expect("create temp dir");
        let report = directory.join("last-update-error.txt");
        std::fs::write(&report, " the launcher did not start ").expect("write report");

        let message = take_update_failure(&report).expect("the report must be read");
        assert_eq!(message, "the launcher did not start");
        assert!(!report.exists(), "the report must be removed");

        // The report is shown once.
        assert!(take_update_failure(&report).is_none());

        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn an_empty_failure_report_is_not_shown() {
        let directory = std::env::temp_dir().join(format!(
            "gta6rp-launcher-empty-report-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|time| time.as_nanos())
                .unwrap_or_default()
        ));
        std::fs::create_dir_all(&directory).expect("create temp dir");
        let report = directory.join("last-update-error.txt");
        std::fs::write(&report, "   ").expect("write report");

        assert!(take_update_failure(&report).is_none());

        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn reports_the_download_percentage() {
        assert_eq!(percent_of(0, Some(200)), 0);
        assert_eq!(percent_of(50, Some(200)), 25);
        assert_eq!(percent_of(200, Some(200)), 100);
        // An unknown total must not report progress.
        assert_eq!(percent_of(1_000, None), 0);
        // A total of zero is not a valid size.
        assert_eq!(percent_of(1_000, Some(0)), 0);
        // More bytes than announced stay at 100 percent.
        assert_eq!(percent_of(500, Some(200)), 100);
    }

    #[test]
    fn keeps_the_verified_release_for_the_download() {
        let metadata = ReleaseMetadata {
            version: Version {
                major: 1,
                minor: 2,
                patch: 3,
                pre: None,
                build: None,
            },
            channel: ReleaseChannel::Stable,
            manifest_url: "https://cdn.example.invalid/launcher-1.2.3.zip".to_owned(),
            size: 42,
            sha256: "a".repeat(64),
            release_notes_url: None,
            min_supported_version: None,
            signature: None,
        };

        remember_release(metadata.clone());
        let stored = verified_release().expect("the verified release must be kept");
        assert_eq!(stored, metadata);
    }

    #[test]
    fn builds_a_handoff_request_for_the_updater() {
        let metadata = ReleaseMetadata {
            version: Version {
                major: 1,
                minor: 2,
                patch: 3,
                pre: None,
                build: None,
            },
            channel: ReleaseChannel::Stable,
            manifest_url: "https://cdn.example.invalid/launcher-1.2.3.zip".to_owned(),
            size: 42,
            sha256: "a".repeat(64),
            release_notes_url: None,
            min_supported_version: None,
            signature: None,
        };
        let package = ReleasePackage {
            path: std::path::PathBuf::from("/state/updates/launcher-1.2.3.zip"),
            size: 42,
            sha256: "a".repeat(64),
            version: "1.2.3".to_owned(),
        };

        let request = build_handoff(&metadata, &package);

        assert_eq!(request.package_path, "/state/updates/launcher-1.2.3.zip");
        assert_eq!(request.metadata, metadata);
    }

    /// A release metadata with a valid signature, the signing key and the
    /// trusted set that verifies it.
    fn signed_release() -> (
        ReleaseMetadata,
        gta6rp_update_engine::SigningKeyHandle,
        VerificationKeySet,
    ) {
        let (signing, verification) =
            gta6rp_update_engine::SigningKeyHandle::generate(RELEASE_KEY_ID).expect("key pair");
        let mut metadata = ReleaseMetadata {
            version: Version {
                major: 2,
                minor: 0,
                patch: 0,
                pre: None,
                build: None,
            },
            channel: ReleaseChannel::Stable,
            manifest_url: "https://cdn.example.invalid/launcher-2.0.0.zip".to_owned(),
            size: 42,
            sha256: "a".repeat(64),
            release_notes_url: None,
            min_supported_version: None,
            signature: None,
        };
        gta6rp_update_engine::sign_release_metadata(&mut metadata, &signing)
            .expect("the release must be signed");
        (
            metadata,
            signing,
            VerificationKeySet::from_key(verification),
        )
    }

    #[test]
    fn accepts_a_signed_release() {
        let (metadata, _signing, trusted) = signed_release();
        let completion = evaluate_release(
            &Version {
                major: 1,
                minor: 0,
                patch: 0,
                pre: None,
                build: None,
            },
            &metadata,
            trusted,
            ReleaseChannel::Stable,
        );
        assert!(
            matches!(completion, CheckCompletion::UpdateAvailable { .. }),
            "a signed release must be accepted"
        );
    }

    #[test]
    fn rejects_a_tampered_release() {
        let (mut metadata, _signing, trusted) = signed_release();
        metadata.manifest_url = "https://evil.example.invalid/launcher-2.0.0.zip".to_owned();

        let completion = evaluate_release(
            &Version {
                major: 1,
                minor: 0,
                patch: 0,
                pre: None,
                build: None,
            },
            &metadata,
            trusted,
            ReleaseChannel::Stable,
        );
        assert!(
            matches!(completion, CheckCompletion::Failed { .. }),
            "a tampered release must be rejected"
        );
    }

    #[test]
    fn rejects_an_unsigned_release() {
        let (mut metadata, _signing, trusted) = signed_release();
        metadata.signature = None;

        let completion = evaluate_release(
            &Version {
                major: 1,
                minor: 0,
                patch: 0,
                pre: None,
                build: None,
            },
            &metadata,
            trusted,
            ReleaseChannel::Stable,
        );
        assert!(
            matches!(completion, CheckCompletion::Failed { .. }),
            "an unsigned release must be rejected"
        );
    }

    #[test]
    fn rejects_a_release_from_another_channel() {
        let (mut metadata, signing, trusted) = signed_release();
        metadata.channel = ReleaseChannel::Beta;
        gta6rp_update_engine::sign_release_metadata(&mut metadata, &signing)
            .expect("the release must be signed");

        let completion = evaluate_release(
            &Version {
                major: 1,
                minor: 0,
                patch: 0,
                pre: None,
                build: None,
            },
            &metadata,
            trusted,
            ReleaseChannel::Stable,
        );
        assert!(
            matches!(completion, CheckCompletion::Failed { .. }),
            "a beta release must not be accepted on the stable channel"
        );
    }

    #[test]
    fn accepts_a_release_signed_with_a_rotated_key() {
        let (_old_signing, old_verification) =
            gta6rp_update_engine::SigningKeyHandle::generate("release-key-1").expect("old key");
        let (new_signing, new_verification) =
            gta6rp_update_engine::SigningKeyHandle::generate("release-key-2").expect("new key");
        let trusted = VerificationKeySet::from_keys(vec![old_verification, new_verification])
            .expect("trusted keys");
        let (mut metadata, _, _) = signed_release();
        gta6rp_update_engine::sign_release_metadata(&mut metadata, &new_signing)
            .expect("the release must be signed with the new key");

        let completion = evaluate_release(
            &Version {
                major: 1,
                minor: 0,
                patch: 0,
                pre: None,
                build: None,
            },
            &metadata,
            trusted,
            ReleaseChannel::Stable,
        );
        assert!(
            matches!(completion, CheckCompletion::UpdateAvailable { .. }),
            "a release signed by a trusted rotated key must be accepted"
        );
    }

    #[test]
    fn rejects_a_release_signed_by_an_untrusted_key() {
        let (_signing, verification) =
            gta6rp_update_engine::SigningKeyHandle::generate("release-key-1").expect("key");
        let (foreign_signing, _) =
            gta6rp_update_engine::SigningKeyHandle::generate("release-key-2").expect("foreign key");
        let (mut metadata, _, _) = signed_release();
        gta6rp_update_engine::sign_release_metadata(&mut metadata, &foreign_signing)
            .expect("sign with the foreign key");

        let completion = evaluate_release(
            &Version {
                major: 1,
                minor: 0,
                patch: 0,
                pre: None,
                build: None,
            },
            &metadata,
            VerificationKeySet::from_key(verification),
            ReleaseChannel::Stable,
        );
        assert!(
            matches!(completion, CheckCompletion::Failed { .. }),
            "a release signed by an untrusted key must be rejected"
        );
    }

    #[test]
    fn reads_the_channel_from_the_settings() {
        assert!(matches!(
            channel_from_setting("stable"),
            ReleaseChannel::Stable
        ));
        assert!(matches!(channel_from_setting("beta"), ReleaseChannel::Beta));
        assert!(matches!(
            channel_from_setting(" BETA "),
            ReleaseChannel::Beta
        ));
    }
}
