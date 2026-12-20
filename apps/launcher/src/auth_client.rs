use std::{
    net::IpAddr,
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use reqwest::{StatusCode, blocking::Client, redirect::Policy};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use slint::{ComponentHandle, Timer, Weak};

use crate::{
    MainWindow, UiState,
    token_vault::{KeyringBackend, Persistence, TokenVault},
};

static VAULT: LazyLock<TokenVault<KeyringBackend>> =
    LazyLock::new(|| TokenVault::new(KeyringBackend));
const DEFAULT_API_BASE: &str = "http://127.0.0.1:8080/api/v1";

#[derive(Serialize)]
struct Credentials<'a> {
    email: &'a str,
    password: &'a str,
}

#[derive(Serialize)]
struct RefreshRequest<'a> {
    refresh_token: &'a str,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: String,
    user: UserResponse,
}

#[derive(Deserialize)]
struct UserResponse {
    email: String,
}

#[derive(Deserialize)]
struct RegisterResponse {
    email: String,
}

enum Completion {
    SignedIn {
        email: String,
        persistence: Persistence,
    },
    Registered {
        email: String,
    },
    SignedOut,
    StillSignedIn(String),
    RefreshRetry(String),
    Failed(String),
    NoSession,
}

const ACCESS_REFRESH_SECONDS: u64 = 14 * 60;
const REFRESH_RETRY_SECONDS: u64 = 30;

#[allow(clippy::too_many_lines)] // Wires both auth callbacks in one place.
pub fn bind(window: &MainWindow) {
    let base_url =
        std::env::var("GTA6RP_API_BASE_URL").unwrap_or_else(|_| DEFAULT_API_BASE.to_owned());
    let access_token = Arc::new(Mutex::new(None::<String>));
    let busy = Arc::new(AtomicBool::new(false));

    let weak_window = window.as_weak();
    let token_state = Arc::clone(&access_token);
    let busy_state = Arc::clone(&busy);
    let api_base = base_url.clone();
    window
        .global::<UiState>()
        .on_submit_auth(move |email, password, register| {
            if busy_state.swap(true, Ordering::AcqRel) {
                return;
            }
            if let Some(window) = weak_window.upgrade() {
                window.global::<UiState>().set_account_busy(true);
                window
                    .global::<UiState>()
                    .set_account_status("Подключаемся к сервису аккаунтов…".into());
                window.global::<UiState>().set_account_error("".into());
            }

            let weak_window = weak_window.clone();
            let token_state = Arc::clone(&token_state);
            let busy_state = Arc::clone(&busy_state);
            let api_base = api_base.clone();
            let email = email.to_string();
            let password = password.to_string();
            thread::spawn(move || {
                let completion = if register {
                    register_account(&api_base, &email, &password)
                        .map(|user| Completion::Registered { email: user.email })
                } else {
                    login(&api_base, &email, &password).map(|tokens| {
                        let persistence = VAULT.store(&tokens.refresh_token);
                        if let Ok(mut current_token) = token_state.lock() {
                            *current_token = Some(tokens.access_token.clone());
                        }
                        Completion::SignedIn {
                            email: tokens.user.email,
                            persistence,
                        }
                    })
                }
                .unwrap_or_else(|message| Completion::Failed(message.to_owned()));

                busy_state.store(false, Ordering::Release);
                report_completion(
                    &weak_window,
                    &api_base,
                    &token_state,
                    &busy_state,
                    completion,
                );
            });
        });

    let weak_window = window.as_weak();
    let token_state = Arc::clone(&access_token);
    let busy_state = Arc::clone(&busy);
    let api_base = base_url.clone();
    window.global::<UiState>().on_sign_out(move || {
        if busy_state.swap(true, Ordering::AcqRel) {
            return;
        }
        if let Some(window) = weak_window.upgrade() {
            window.global::<UiState>().set_account_busy(true);
            window
                .global::<UiState>()
                .set_account_status("Выходим…".into());
        }
        let weak_window = weak_window.clone();
        let token_state = Arc::clone(&token_state);
        let busy_state = Arc::clone(&busy_state);
        let api_base = api_base.clone();
        thread::spawn(move || {
            let completion = if let Some(refresh_token) = VAULT.load() {
                match revoke_session(&api_base, &refresh_token) {
                    Ok(()) => {
                        VAULT.delete();
                        if let Ok(mut current_token) = token_state.lock() {
                            *current_token = None;
                        }
                        Completion::SignedOut
                    }
                    Err(message) => Completion::StillSignedIn(message.to_owned()),
                }
            } else {
                if let Ok(mut current_token) = token_state.lock() {
                    *current_token = None;
                }
                Completion::SignedOut
            };
            busy_state.store(false, Ordering::Release);
            report_completion(
                &weak_window,
                &api_base,
                &token_state,
                &busy_state,
                completion,
            );
        });
    });

    restore_session(base_url, window.as_weak(), access_token, busy);
}

fn restore_session(
    api_base: String,
    window: Weak<MainWindow>,
    access_token: Arc<Mutex<Option<String>>>,
    busy: Arc<AtomicBool>,
) {
    busy.store(true, Ordering::Release);
    if let Some(window) = window.upgrade() {
        window.global::<UiState>().set_account_busy(true);
        window
            .global::<UiState>()
            .set_account_status("Проверяем сохранённый вход…".into());
    }
    thread::spawn(move || {
        let completion = match VAULT.load() {
            Some(refresh_token) => match refresh_session(&api_base, &refresh_token) {
                Ok(tokens) => {
                    let persistence = VAULT.store(&tokens.refresh_token);
                    if let Ok(mut current_token) = access_token.lock() {
                        *current_token = Some(tokens.access_token.clone());
                    }
                    Completion::SignedIn {
                        email: tokens.user.email,
                        persistence,
                    }
                }
                Err(AuthFailure::Unauthorized) => {
                    VAULT.delete();
                    Completion::Failed("Сохранённый вход истёк. Войдите снова.".to_owned())
                }
                Err(failure) => Completion::Failed(failure.message().to_owned()),
            },
            None => Completion::NoSession,
        };
        busy.store(false, Ordering::Release);
        report_completion(&window, &api_base, &access_token, &busy, completion);
    });
}

fn report_completion(
    window: &Weak<MainWindow>,
    api_base: &str,
    access_token: &Arc<Mutex<Option<String>>>,
    busy: &Arc<AtomicBool>,
    completion: Completion,
) {
    let window = window.clone();
    let api_base = api_base.to_owned();
    let access_token = Arc::clone(access_token);
    let busy = Arc::clone(busy);
    let _ = slint::invoke_from_event_loop(move || {
        let Some(window) = window.upgrade() else {
            return;
        };
        let ui = window.global::<UiState>();
        ui.set_account_busy(false);
        match completion {
            Completion::SignedIn { email, persistence } => {
                ui.set_account_signed_in(true);
                let status = match persistence {
                    Persistence::Secure => format!("Вы вошли как {email}"),
                    Persistence::MemoryOnly => format!(
                        "Вы вошли как {email}. Защищённое хранилище недоступно, поэтому вход не сохранится после закрытия лаунчера."
                    ),
                };
                ui.set_account_status(status.into());
                ui.set_account_error("".into());
                if !ui.get_session_active() {
                    let start = ui.get_start_page();
                    ui.invoke_go(start);
                }
                ui.set_session_active(true);
                ui.set_account_label(email.into());
                ui.set_account_password("".into());
                schedule_refresh(
                    api_base,
                    window.as_weak(),
                    access_token,
                    busy,
                    ACCESS_REFRESH_SECONDS,
                );
            }
            Completion::Registered { email } => {
                ui.set_account_signed_in(false);
                ui.set_account_status(format!("Аккаунт {email} создан. Теперь войдите.").into());
                ui.set_account_error("".into());
                ui.set_account_password("".into());
                ui.set_auth_view("signin".into());
            }
            Completion::SignedOut => {
                ui.set_account_signed_in(false);
                ui.set_session_active(false);
                ui.set_auth_view("signin".into());
                ui.set_account_status("".into());
                if let Ok(mut token) = access_token.lock() {
                    *token = None;
                }
            }
            Completion::StillSignedIn(message) => {
                ui.set_account_signed_in(true);
                ui.invoke_notify(
                    "warn".into(),
                    "Не удалось выйти".into(),
                    message.into(),
                    "".into(),
                    "".into(),
                );
            }
            Completion::RefreshRetry(message) => {
                ui.set_account_signed_in(true);
                ui.set_account_status(message.into());
                schedule_refresh(
                    api_base,
                    window.as_weak(),
                    access_token,
                    busy,
                    REFRESH_RETRY_SECONDS,
                );
            }
            Completion::Failed(message) => {
                ui.set_account_signed_in(false);
                ui.set_account_error(message.into());
                ui.set_account_status("".into());
            }
            Completion::NoSession => {
                ui.set_account_signed_in(false);
                ui.set_account_status("".into());
            }
        }
    });
}

fn schedule_refresh(
    api_base: String,
    window: Weak<MainWindow>,
    access_token: Arc<Mutex<Option<String>>>,
    busy: Arc<AtomicBool>,
    delay_seconds: u64,
) {
    Timer::single_shot(Duration::from_secs(delay_seconds), move || {
        if busy.swap(true, Ordering::AcqRel) {
            schedule_refresh(api_base, window, access_token, busy, REFRESH_RETRY_SECONDS);
            return;
        }
        if let Some(window) = window.upgrade() {
            window.global::<UiState>().set_account_busy(true);
            window
                .global::<UiState>()
                .set_account_status("Refreshing the session…".into());
        }

        thread::spawn(move || {
            let completion = if let Some(refresh_token) = VAULT.load() {
                match refresh_session(&api_base, &refresh_token) {
                    Ok(tokens) => {
                        let persistence = VAULT.store(&tokens.refresh_token);
                        if let Ok(mut current_token) = access_token.lock() {
                            *current_token = Some(tokens.access_token);
                        }
                        Completion::SignedIn {
                            email: tokens.user.email,
                            persistence,
                        }
                    }
                    Err(AuthFailure::Unauthorized) => {
                        VAULT.delete();
                        if let Ok(mut current_token) = access_token.lock() {
                            *current_token = None;
                        }
                        Completion::Failed("Сессия истекла. Войдите снова.".to_owned())
                    }
                    Err(failure) => Completion::RefreshRetry(failure.message().to_owned()),
                }
            } else {
                if let Ok(mut current_token) = access_token.lock() {
                    *current_token = None;
                }
                Completion::SignedOut
            };
            busy.store(false, Ordering::Release);
            report_completion(&window, &api_base, &access_token, &busy, completion);
        });
    });
}

fn register_account(
    api_base: &str,
    email: &str,
    password: &str,
) -> Result<RegisterResponse, &'static str> {
    let client = make_client()?;
    post_json(
        &client,
        api_url(api_base, "auth/register")?,
        &Credentials { email, password },
    )
}

fn login(api_base: &str, email: &str, password: &str) -> Result<TokenResponse, &'static str> {
    let client = make_client()?;
    post_json(
        &client,
        api_url(api_base, "auth/login")?,
        &Credentials { email, password },
    )
}

fn refresh_session(api_base: &str, refresh_token: &str) -> Result<TokenResponse, AuthFailure> {
    let client = make_client().map_err(|_| AuthFailure::Service)?;
    post_json(
        &client,
        api_url(api_base, "auth/refresh").map_err(|_| AuthFailure::Service)?,
        &RefreshRequest { refresh_token },
    )
    .map_err(|message| match message {
        "Неверная почта или пароль." => AuthFailure::Unauthorized,
        "Сервис аккаунтов недоступен. Проверьте подключение." => {
            AuthFailure::Network
        }
        _ => AuthFailure::Service,
    })
}

fn revoke_session(api_base: &str, refresh_token: &str) -> Result<(), &'static str> {
    let client = make_client()?;
    let response = client
        .post(api_url(api_base, "auth/logout")?)
        .json(&RefreshRequest { refresh_token })
        .send()
        .map_err(|_| "Сервис аккаунтов недоступен. Проверьте подключение.")?;
    if response.status() == StatusCode::NO_CONTENT {
        Ok(())
    } else if response.status() == StatusCode::UNAUTHORIZED {
        Err("Сохранённый вход больше не действует.")
    } else {
        Err("Сервис не смог завершить выход.")
    }
}

fn post_json<T: DeserializeOwned, B: Serialize>(
    client: &Client,
    url: String,
    body: &B,
) -> Result<T, &'static str> {
    let response = client
        .post(url)
        .json(body)
        .send()
        .map_err(|_| "Сервис аккаунтов недоступен. Проверьте подключение.")?;
    let status = response.status();
    if !status.is_success() {
        return Err(match status {
            StatusCode::UNAUTHORIZED => "Неверная почта или пароль.",
            StatusCode::CONFLICT => "Аккаунт с этой почтой уже есть.",
            StatusCode::UNPROCESSABLE_ENTITY => "Проверьте почту и пароль: не короче 8 символов.",
            StatusCode::TOO_MANY_REQUESTS => "Слишком много попыток. Подождите и попробуйте снова.",
            _ => "Сервис не смог выполнить запрос.",
        });
    }
    response
        .json()
        .map_err(|_| "Сервис вернул неожиданный ответ.")
}

fn make_client() -> Result<Client, &'static str> {
    Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .redirect(Policy::none())
        .build()
        .map_err(|_| "Не удалось подготовить сетевое подключение.")
}

fn api_url(base_url: &str, suffix: &str) -> Result<String, &'static str> {
    let parsed =
        reqwest::Url::parse(base_url).map_err(|_| "Адрес сервиса аккаунтов указан неверно.")?;
    let host = parsed
        .host_str()
        .ok_or("Адрес сервиса аккаунтов указан неверно.")?;
    let loopback = host == "localhost"
        || host
            .parse::<IpAddr>()
            .is_ok_and(|address| address.is_loopback());
    if (parsed.scheme() != "https" && !loopback)
        || parsed.username() != ""
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err("Для удалённого сервиса нужен HTTPS.");
    }
    Ok(format!("{}/{suffix}", base_url.trim_end_matches('/')))
}

#[derive(Clone, Copy)]
enum AuthFailure {
    Unauthorized,
    Network,
    Service,
}

impl AuthFailure {
    fn message(self) -> &'static str {
        match self {
            Self::Unauthorized => "Сохранённый вход истёк. Войдите снова.",
            Self::Network => "Сервис аккаунтов недоступен. Сохранённый вход оставлен.",
            Self::Service => "Сервис аккаунтов вернул неожиданный ответ.",
        }
    }
}
