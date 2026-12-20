//! SAMPLE DATA ONLY (prototype `src/data`): releases, client packages,
//! profile, folder suggestions, service status, notifications, support
//! tickets and rules. Fictional placeholder content, clearly separate from the
//! real parts of the launcher (sign-in, stored settings, free disk space,
//! the screen state machine). Replaced once the matching backend contracts
//! exist.

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::format;
use crate::mock_data::{SERVERS, character_on, server_shot};
use crate::state::{self, BASE_BUILD, FULL, HOTFIX_BUILD, TOTAL_FILES};
use crate::{
    ChangeItem, CharacterInfo, CheckInfo, DayInfo, KeyValue, LogLine, MainWindow, NotificationInfo,
    PackageInfo, PlaceInfo, ReleaseInfo, ServiceInfo, TextPair, TicketInfo, UiState,
};

/// (kind, text)
type Change = (&'static str, &'static str);

struct SampleRelease {
    version: &'static str,
    date: &'static str,
    size: &'static str,
    title: &'static str,
    hotfix: bool,
    changes: &'static [Change],
}

const HOTFIX: SampleRelease = SampleRelease {
    version: HOTFIX_BUILD,
    date: "Сегодня",
    size: "642 МБ",
    title: "Исправления",
    hotfix: true,
    changes: &[
        ("fix", "Вылет при входе в клуб Flamingo Noir"),
        ("tune", "Синхронизация транспорта на высокой скорости"),
        ("fix", "Микрофон пропадал после сворачивания игры"),
    ],
};

const RELEASES: [SampleRelease; 4] = [
    SampleRelease {
        version: BASE_BUILD,
        date: "12 ноября",
        size: "1,86 ГБ",
        title: "Неоновый прилив",
        hotfix: false,
        changes: &[
            ("new", "Ночные гонки: лобби, ставки и рейтинг"),
            ("new", "Интерьеры клуба Flamingo Noir"),
            ("tune", "Рассинхрон транспорта снижен на 38%"),
            ("fix", "Пропадал голосовой чат после смены сессии"),
        ],
    },
    SampleRelease {
        version: "1.4.2",
        date: "9 ноября",
        size: "920 МБ",
        title: "Полицейская реформа",
        hotfix: false,
        changes: &[
            ("new", "Пять уровней розыска и заграждения"),
            ("new", "Планшет сотрудника полиции"),
            ("fix", "Зависание анимации задержания"),
        ],
    },
    SampleRelease {
        version: "1.4.1",
        date: "5 ноября",
        size: "1,12 ГБ",
        title: "Марина",
        hotfix: false,
        changes: &[
            ("new", "42 объекта недвижимости у воды"),
            ("new", "Ипотека и аренда причалов"),
            ("tune", "Интерьеры загружаются вдвое быстрее"),
        ],
    },
    SampleRelease {
        version: "1.4.0",
        date: "1 ноября",
        size: "3,40 ГБ",
        title: "Coral Keys",
        hotfix: false,
        changes: &[
            ("new", "Новый hardcore-сервер"),
            ("new", "Система ранений и медицины"),
            ("fix", "Более 60 исправлений карты"),
        ],
    },
];

/// Client packages: (id, name, size in GB, files).
const PACKAGES: [(&str, &str, f64, u64); 5] = [
    ("core", "Основа клиента DreamRP", 3.2, 2140),
    ("res", "Ресурсы серверов", 21.4, 26_380),
    ("season", "Сезон 2 «Неоновый прилив»", 11.8, 14_215),
    ("ui", "Интерфейс и шрифты", 3.2, 4120),
    ("voice", "Голосовой чат", 0.9, 1356),
];
/// Packages touched by the hotfix and the damaged ones (repair).
const PATCHED: [&str; 3] = ["core", "season", "voice"];
const DAMAGED: [&str; 2] = ["core", "res"];

/// Damaged files of the repair sample: (path, size).
const DAMAGED_FILES: [(&str, &str); 3] = [
    ("bin/net_core.dll", "18 МБ"),
    ("data/res/interiors_07.pak", "164 МБ"),
    ("data/res/shaders.pak", "30 МБ"),
];

/// Hours per day for the last 14 days, oldest first.
const DAYS: [(&str, f32); 14] = [
    ("12", 1.4),
    ("13", 0.0),
    ("14", 2.1),
    ("15", 3.2),
    ("16", 0.8),
    ("17", 4.6),
    ("18", 3.9),
    ("19", 2.5),
    ("20", 1.2),
    ("21", 3.8),
    ("22", 0.6),
    ("23", 4.4),
    ("24", 5.6),
    ("25", 3.4),
];

/// Characters: (name, role, cash, server id).
const CHARACTERS: [(&str, &str, &str, &str); 2] = [
    (
        "Vince Moreno",
        "Совладелец автосалона «Sunset Motors»",
        "$1\u{202f}284\u{202f}500",
        "sunset",
    ),
    (
        "Dario Kane",
        "Детектив городской полиции",
        "$86\u{202f}200",
        "coral",
    ),
];

const SERVICES: [(&str, &str, &str); 4] = [
    ("Вход и аккаунты", "Работает", "ok"),
    ("Сервер обновлений", "Работает", "ok"),
    ("Голосовой чат", "Работает", "ok"),
    ("Игровые серверы", "5 из 6", "warn"),
];

/// (icon, tone, title, meta, unread, target)
const NOTIFICATIONS: [(&str, &str, &str, &str, bool, &str); 4] = [
    (
        "calendar-clock",
        "brand",
        "Ocean Drive Sprint — сегодня в 21:00",
        "Ивент · 20 мин назад",
        true,
        "article:0",
    ),
    (
        "newspaper",
        "info",
        "Клуб Flamingo Noir открывает двери",
        "Новости · 12 ноября",
        true,
        "article:1",
    ),
    (
        "life-buoy",
        "ok",
        "Ответ по обращению №4821",
        "Поддержка · вчера",
        false,
        "support",
    ),
    (
        "download",
        "neutral",
        "Клиент 1.4.3 установлен",
        "Загрузки · 12 ноября",
        false,
        "downloads",
    ),
];

const TICKETS: [(&str, &str, &str, &str, &str); 2] = [
    (
        "4821",
        "Не приходит код для входа",
        "вчера",
        "Есть ответ",
        "ok",
    ),
    (
        "4790",
        "Жалоба на игрока · Sunset",
        "8 ноября",
        "Закрыто",
        "neutral",
    ),
];

const RULES: [(&str, &str); 6] = [
    (
        "Оставайтесь в роли",
        "Говорите и действуйте от лица персонажа. Вне роли — только в чате OOC.",
    ),
    (
        "Без метагейминга",
        "Персонаж знает лишь то, что увидел и услышал в игре. Стримы и Discord — не источник.",
    ),
    (
        "Без пауэргейминга",
        "Не делайте невозможного и не навязывайте другим исход сцены.",
    ),
    (
        "Цените жизнь персонажа",
        "Под прицелом персонаж ведёт себя так, будто жизнь у него одна.",
    ),
    (
        "Уважайте чужую игру",
        "Никаких оскорблений, дискриминации и травли — ни в роли, ни вне её.",
    ),
    (
        "Только честная игра",
        "Сторонние программы с преимуществом и злоупотребление багами — бан без предупреждения.",
    ),
];

fn to_model<T: Clone + 'static, I: IntoIterator<Item = T>>(items: I) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items.into_iter().collect::<Vec<T>>()))
}

fn release_info(release: &SampleRelease, installed: &str) -> ReleaseInfo {
    ReleaseInfo {
        version: release.version.into(),
        date: release.date.into(),
        size: release.size.into(),
        title: release.title.into(),
        installed: release.version == installed,
        available: release.hotfix && release.version != installed,
        changes: to_model(release.changes.iter().map(|(kind, text)| ChangeItem {
            kind: (*kind).into(),
            text: (*text).into(),
        })),
    }
}

/// Changelog: the hotfix first once it is known.
#[must_use]
pub fn releases(installed: &str, hotfix_known: bool) -> Vec<ReleaseInfo> {
    let mut list = Vec::new();
    if hotfix_known {
        list.push(release_info(&HOTFIX, installed));
    }
    list.extend(RELEASES.iter().map(|r| release_info(r, installed)));
    list
}

fn total_size() -> f64 {
    PACKAGES.iter().map(|p| p.2).sum()
}

/// Client packages with a per-package state (prototype `Packages.tsx`).
#[must_use]
#[allow(clippy::cast_precision_loss)] // File counts and sizes are small.
pub fn packages(phase: &str, task: &str, permille: u32) -> Vec<PackageInfo> {
    let total_files = PACKAGES.iter().map(|p| p.3).sum::<u64>() as f64;
    let total = total_size();
    let progress = f64::from(permille.min(FULL)) / f64::from(FULL);
    let installing = (phase == "downloading" || phase == "installing") && task == "install";
    let transferring = phase == "downloading" || phase == "installing";
    let (mut files, mut size) = (0.0, 0.0);
    PACKAGES
        .iter()
        .map(|(id, name, gb, count)| {
            let start = files / total_files;
            files += *count as f64;
            let end = files / total_files;
            let s_start = size / total;
            size += gb;
            let s_end = size / total;
            let state = if installing && phase == "downloading" {
                if progress >= s_end {
                    "ok"
                } else if progress >= s_start {
                    "active"
                } else {
                    "wait"
                }
            } else if phase == "verifying" {
                if progress >= end {
                    "ok"
                } else if progress >= start {
                    "active"
                } else {
                    "wait"
                }
            } else if phase == "repair" && DAMAGED.contains(id) {
                "bad"
            } else if transferring
                && (if task == "update" {
                    &PATCHED[..]
                } else {
                    &DAMAGED[..]
                })
                .contains(id)
            {
                "active"
            } else if phase == "update" && PATCHED.contains(id) {
                "patch"
            } else {
                "ok"
            };
            let local = if phase == "verifying" {
                ((progress - start) / (end - start)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            #[allow(clippy::cast_possible_truncation)] // 0..1 shares.
            PackageInfo {
                name: (*name).into(),
                size_text: format!("{} ГБ", format::dec(*gb, 1)).into(),
                files_text: format!("{} файлов", format::ru(*count)).into(),
                share: (gb / total) as f32,
                state: state.into(),
                local: local as f32,
            }
        })
        .collect()
}

/// Whether the package list opens by itself (files checked or repaired).
#[must_use]
pub fn packages_auto_open(phase: &str, task: &str) -> bool {
    matches!(phase, "verifying" | "repair" | "update")
        || ((phase == "downloading" || phase == "installing") && task == "install")
        || (phase == "downloading" && task == "repair")
}

/// Diagnostics checks (prototype `useChecks`). Live values are sample data,
/// except the disk line, which uses the real free space when known.
#[must_use]
pub fn checks(
    offline: bool,
    phase: &str,
    installed: &str,
    last_verified: &str,
    disk_free: Option<u64>,
) -> Vec<CheckInfo> {
    let check = |name: &str, value: &str, note: &str, tone: &str| CheckInfo {
        name: name.into(),
        value: value.into(),
        note: note.into(),
        tone: tone.into(),
        mono: value.starts_with("DR-") || value.chars().filter(|c| *c == '.').count() >= 2,
    };
    let na = |name: &str, value: &str, note: &str, tone: &str| {
        if offline {
            check(name, "—", note, "neutral")
        } else {
            check(name, value, note, tone)
        }
    };
    let failed = phase == "error";
    let files = if phase == "repair" {
        ("3 с ошибкой", "warn")
    } else if installed.is_empty() {
        ("Нет клиента", "neutral")
    } else {
        ("В порядке", "ok")
    };
    let disk = disk_free.map_or_else(|| "нет данных".to_owned(), |gb| format!("{gb} ГБ"));
    vec![
        check(
            "Интернет",
            if offline {
                "Нет связи"
            } else {
                "18 мс"
            },
            if offline {
                "Проверьте кабель или Wi-Fi"
            } else {
                "Стабильно, без потерь"
            },
            if offline { "bad" } else { "ok" },
        ),
        na("Вход DreamRP ID", "42 мс", "Сервер входа отвечает", "ok"),
        na(
            "Сервер обновлений",
            "46 МБ/с",
            "Ближайший узел: Франкфурт",
            "ok",
        ),
        na(
            "Игровые серверы",
            "5 из 6",
            "Ember на техработах до 18:00",
            "warn",
        ),
        check(
            "Файлы клиента",
            files.0,
            &format!("Проверено {last_verified}"),
            files.1,
        ),
        check(
            "Запуск игры",
            if failed {
                "DR-1042"
            } else {
                "Без ошибок"
            },
            if failed {
                "Сбой в 21:04, клиент не ответил"
            } else {
                "Последний запуск — вчера"
            },
            if failed { "bad" } else { "ok" },
        ),
        check(
            "Место на диске",
            &disk,
            "Свободно на диске данных лаунчера",
            if disk_free.is_some() { "ok" } else { "neutral" },
        ),
        check(
            "Лаунчер",
            env!("CARGO_PKG_VERSION"),
            "Последняя версия",
            "ok",
        ),
    ]
}

/// Diagnostics headline, tone and the «N из M в порядке» summary.
#[must_use]
pub fn diagnostics_summary(
    list: &[CheckInfo],
    offline: bool,
    failed: bool,
) -> (String, &'static str, String) {
    let issues = list
        .iter()
        .filter(|c| c.tone == "warn" || c.tone == "bad")
        .count();
    let tone = if list.iter().any(|c| c.tone == "bad") {
        "bad"
    } else if issues > 0 {
        "warn"
    } else {
        "ok"
    };
    let title = if offline {
        "Нет связи с DreamRP".to_owned()
    } else if failed {
        "Игра не запускается".to_owned()
    } else if tone == "ok" {
        "Всё работает".to_owned()
    } else {
        format!(
            "Почти всё в порядке · {issues} {}",
            format::plural(issues as u64, ["замечание", "замечания", "замечаний"])
        )
    };
    let summary = format!("{} из {} в порядке.", list.len() - issues, list.len());
    (title, tone, summary)
}

/// Name of the operating system for «Запускать вместе с …».
#[must_use]
pub const fn os_name() -> &'static str {
    if cfg!(windows) {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else if cfg!(target_os = "linux") {
        "Linux"
    } else {
        "системой"
    }
}

/// Launch log excerpt (sample); the error lines appear after a failed launch.
#[must_use]
pub fn log_lines(failed: bool) -> Vec<LogLine> {
    let line = |time: &str, level: &str, msg: &str| LogLine {
        time: time.into(),
        level: level.into(),
        msg: msg.into(),
    };
    let mut lines = vec![
        line("09:41:02", "info", "verify  48 211 files, 0 mismatches"),
        line("09:41:03", "info", "update  channel=stable latest=1.4.3"),
    ];
    if failed {
        lines.push(line("21:04:12", "info", "launch  prepare session «Sunset»"));
        lines.push(line("21:04:13", "info", "launch  start client 1.4.3"));
        lines.push(line(
            "21:04:28",
            "error",
            "launch  no response in 15000 ms · DR-1042",
        ));
    } else {
        lines.push(line("21:04:12", "info", "launch  session «Sunset» started"));
    }
    lines.push(line("21:06:40", "info", "net     servers 5/6 reachable"));
    lines
}

/// Computer facts for Diagnostics. Operating system, architecture and
/// processor threads are read from the running system; the rest is unknown
/// until a system-info probe exists.
#[must_use]
pub fn system_info(install_path: &str, installed: &str) -> Vec<KeyValue> {
    let os = match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    };
    let threads = std::thread::available_parallelism().map_or(0, std::num::NonZero::get);
    let row = |key: &str, value: &str, mono: &str| KeyValue {
        key: key.into(),
        value: value.into(),
        mono: mono.into(),
    };
    vec![
        row("Система", &format!("{os} · {}", std::env::consts::ARCH), ""),
        row(
            "Процессор",
            &format!(
                "{threads} {}",
                format::plural(threads as u64, ["поток", "потока", "потоков"])
            ),
            "",
        ),
        row("Видеокарта", "нет данных", ""),
        row("Память", "нет данных", ""),
        row("Лаунчер", "", env!("CARGO_PKG_VERSION")),
        row(
            "Клиент",
            if installed.is_empty() {
                "не установлен"
            } else {
                ""
            },
            installed,
        ),
        row(
            "Папка клиента",
            if install_path.is_empty() {
                "не выбрана"
            } else {
                ""
            },
            install_path,
        ),
        row(
            "Размер клиента",
            &format!("{} ГБ", format::dec(total_size(), 1)),
            "",
        ),
    ]
}

/// Suggested client folder under the user's home directory. Only reads
/// environment variables; nothing is created.
#[must_use]
pub fn default_install_dir() -> String {
    let home = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok();
    home.map_or_else(String::new, |home| {
        std::path::Path::new(&home)
            .join("Games")
            .join("DreamRP")
            .display()
            .to_string()
    })
}

/// Folder suggestions for the install and move dialogs. The first entry is
/// the suggested folder with the real free space when known; the others are
/// SAMPLE places in the platform's path style.
#[must_use]
pub fn places(suggested: &str, free_gb: Option<u64>) -> Vec<PlaceInfo> {
    let place = |path: &str, kind: &str, free: u64, reason: &str| PlaceInfo {
        path: path.into(),
        kind: kind.into(),
        free_text: format::free_space(free).into(),
        reason: reason.into(),
        tag: "".into(),
    };
    let (second, third) = if cfg!(windows) {
        ("E:\\Library\\DreamRP", "C:\\Program Files\\DreamRP")
    } else if cfg!(target_os = "macos") {
        ("/Volumes/Library/DreamRP", "/Applications/DreamRP")
    } else {
        ("/mnt/library/DreamRP", "/opt/DreamRP")
    };
    let first_kind = if free_gb.is_some() {
        "Диск данных лаунчера"
    } else {
        "Папка по умолчанию"
    };
    vec![
        place(suggested, first_kind, free_gb.unwrap_or(0), ""),
        place(second, "HDD · загрузка серверов медленнее", 1240, ""),
        place(
            third,
            "Системная папка",
            38,
            "Нет прав на запись. Выберите папку в домашнем каталоге",
        ),
    ]
}

/// Fill the static sample models.
pub fn bind(window: &MainWindow) {
    let ui = window.global::<UiState>();
    let max = DAYS.iter().map(|d| d.1).fold(0.0_f32, f32::max);
    ui.set_days(to_model(DAYS.iter().map(|(label, hours)| DayInfo {
        label: (*label).into(),
        hours_text: format::dec(f64::from(*hours), 1).into(),
        ratio: if max > 0.0 { hours / max } else { 0.0 },
        top: (*hours - max).abs() < f32::EPSILON,
        empty: *hours == 0.0,
    })));
    ui.set_characters(to_model(CHARACTERS.iter().map(
        |(name, role, cash, server_id)| {
            let server = SERVERS
                .iter()
                .find(|s| s.id == *server_id)
                .unwrap_or(&SERVERS[0]);
            let (level, last) = character_on(server_id).map_or((0, ""), |c| (c.1, c.2));
            CharacterInfo {
                name: (*name).into(),
                role: (*role).into(),
                level,
                cash: (*cash).into(),
                server: server.name.into(),
                last: last.into(),
                shot: server_shot(server),
            }
        },
    )));
    ui.set_services(to_model(SERVICES.iter().map(|(name, state, tone)| {
        ServiceInfo {
            name: (*name).into(),
            state: (*state).into(),
            tone: (*tone).into(),
        }
    })));
    ui.set_notifications(to_model(NOTIFICATIONS.iter().map(
        |(icon, tone, title, meta, unread, target)| NotificationInfo {
            icon: (*icon).into(),
            tone: (*tone).into(),
            title: (*title).into(),
            meta: (*meta).into(),
            unread: *unread,
            target: (*target).into(),
        },
    )));
    ui.set_tickets(to_model(TICKETS.iter().map(
        |(id, title, when, state, tone)| TicketInfo {
            id: (*id).into(),
            title: (*title).into(),
            when: (*when).into(),
            state: (*state).into(),
            tone: (*tone).into(),
        },
    )));
    ui.set_rules(to_model(RULES.iter().map(|(title, text)| TextPair {
        title: (*title).into(),
        text: (*text).into(),
    })));
    ui.set_damaged_files(to_model(DAMAGED_FILES.iter().map(|(path, size)| {
        TextPair {
            title: (*path).into(),
            text: (*size).into(),
        }
    })));
    ui.set_total_files(format::ru(TOTAL_FILES).into());
    ui.set_client_size(format::size(state::INSTALL_MB).into());
    ui.set_update_size(format::size(state::UPDATE_MB).into());
    ui.set_launcher_version(env!("CARGO_PKG_VERSION").into());
    ui.set_os_name(os_name().into());
    ui.set_packages_summary(SharedString::from(format!(
        "{} пакетов · {} ГБ",
        PACKAGES.len(),
        format::dec(total_size(), 1)
    )));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packages_add_up_to_the_client() {
        let files: u64 = PACKAGES.iter().map(|p| p.3).sum();
        assert_eq!(files, TOTAL_FILES);
        assert!((total_size() - 40.5).abs() < 0.01);
    }

    #[test]
    fn verification_walks_through_the_packages() {
        let list = packages("verifying", "update", 340);
        let states: Vec<_> = list.iter().map(|p| p.state.to_string()).collect();
        assert_eq!(states, ["ok", "active", "wait", "wait", "wait"]);
        assert!(list[1].local > 0.0 && list[1].local < 1.0);
    }

    #[test]
    fn update_marks_patched_packages() {
        let states: Vec<_> = packages("update", "update", 0)
            .iter()
            .map(|p| p.state.to_string())
            .collect();
        assert_eq!(states, ["patch", "ok", "patch", "ok", "patch"]);
        assert!(packages_auto_open("update", "update"));
        assert!(!packages_auto_open("ready", "update"));
    }

    #[test]
    fn releases_mark_installed_and_available_builds() {
        let list = releases(BASE_BUILD, true);
        assert_eq!(list.len(), RELEASES.len() + 1);
        assert!(list[0].available && !list[0].installed);
        assert!(list[1].installed);
        let list = releases(HOTFIX_BUILD, true);
        assert!(list[0].installed && !list[0].available);
        assert_eq!(releases("", false).len(), RELEASES.len());
    }

    #[test]
    fn offline_checks_have_no_live_values() {
        let list = checks(true, "ready", BASE_BUILD, "сегодня", Some(412));
        assert_eq!(list[0].tone.as_str(), "bad");
        assert_eq!(list[1].value.as_str(), "—");
        assert_eq!(list[6].value.as_str(), "412 ГБ");
        let failed = checks(false, "error", BASE_BUILD, "сегодня", None);
        assert!(failed[5].mono);
        assert_eq!(failed[6].tone.as_str(), "neutral");
    }

    #[test]
    fn diagnostics_summary_counts_issues() {
        let list = checks(false, "ready", BASE_BUILD, "сегодня", Some(1));
        let (title, tone, summary) = diagnostics_summary(&list, false, false);
        assert_eq!(tone, "warn");
        assert_eq!(title, "Почти всё в порядке · 1 замечание");
        assert_eq!(summary, "7 из 8 в порядке.");
        let list = checks(true, "ready", BASE_BUILD, "сегодня", None);
        assert_eq!(
            diagnostics_summary(&list, true, false).0,
            "Нет связи с DreamRP"
        );
    }

    #[test]
    fn log_shows_the_failure_only_after_a_failed_launch() {
        assert!(log_lines(true).iter().any(|l| l.level == "error"));
        assert!(log_lines(false).iter().all(|l| l.level != "error"));
    }

    #[test]
    fn places_block_the_system_folder() {
        let list = places("/home/u/Games/DreamRP", Some(120));
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].free_text.as_str(), "120 ГБ");
        assert!(list[0].reason.is_empty());
        assert!(!list[2].reason.is_empty());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_platform_is_reported() {
        assert_eq!(os_name(), "Linux");
        let list = places("/home/u/Games/DreamRP", Some(120));
        assert_eq!(list[1].path.as_str(), "/mnt/library/DreamRP");
        assert_eq!(list[2].path.as_str(), "/opt/DreamRP");
    }
}
