//! Timer-driven preview of the setup, download and launch flow.
//!
//! The launcher has no real installer yet, so the state machine in the core is
//! advanced by timers here. Nothing touches the file system, network or any
//! process: the tasks only sleep, apply `ScreenAction`s and publish a bounded
//! number of progress updates (about 6 per second) to the UI thread.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
};
use std::time::{Duration, Instant};

use gta6rp_application::CoreControl;
use gta6rp_domain::screen::{ScreenAction, ScreenState};
use slint::Weak;

use crate::MainWindow;
use crate::format;
use crate::state::{FULL, TOTAL_FILES, TaskKind, path_to};

/// Tick of the preview flow: at most ~6 UI updates per second (PLAN.md).
const TICK: Duration = Duration::from_millis(170);
/// Number of speed samples kept for the sparkline.
const HISTORY: usize = 48;
/// How long a quiet navigation may take before toasts are enabled again.
const QUIET_WINDOW: Duration = Duration::from_secs(3);

/// Progress added per tick (permille) and the action that finishes the state.
fn plan(state: ScreenState) -> Option<(u32, ScreenAction)> {
    match state {
        ScreenState::Detecting => Some((125, ScreenAction::DetectionFinished)),
        ScreenState::Verifying => Some((45, ScreenAction::VerificationFinished)),
        ScreenState::Launching => Some((55, ScreenAction::LaunchConfirmed)),
        ScreenState::Downloading => Some((15, ScreenAction::DownloadCompleted)),
        _ => None,
    }
}

/// Progress shown in still mode (prototype `DEFAULT_PROGRESS`).
#[must_use]
pub const fn still_progress(state: ScreenState) -> u32 {
    match state {
        ScreenState::Verifying => 340,
        ScreenState::Downloading | ScreenState::Paused => 480,
        ScreenState::Launching => 550,
        _ => 0,
    }
}

/// Sample speed in tenths of MB/s for a progress value (deterministic curve).
#[must_use]
pub fn speed_tenths(permille: u32) -> u32 {
    let step = permille.min(FULL) / 10;
    380 + (step * 7 % 13) * 12
}

/// Prototype `demoSpeedHistory`, in tenths of MB/s, so stills look plausible.
#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)] // 48 samples of 26..71 MB/s.
pub fn demo_history() -> Vec<u32> {
    (0..HISTORY)
        .map(|i| {
            let i = i as f64;
            let v = 44.0 + 9.0 * (i / 3.1).sin() + 4.0 * (i / 1.3).sin() + i * 0.12;
            (v * 10.0).round() as u32
        })
        .collect()
}

/// Numbers and chart paths for the Downloads task card.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Metrics {
    pub speed: String,
    pub done: String,
    pub size: String,
    pub eta: String,
    pub files: String,
    pub line: String,
    pub fill: String,
    pub live: bool,
    pub speed_tenths: u32,
}

/// Build the transfer metrics from the speed history (tenths of MB/s).
#[must_use]
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
#[allow(clippy::cast_sign_loss)] // At most 48 samples, non-negative values.
pub fn build_metrics(history: &[u32], permille: u32, flowing: bool, task: TaskKind) -> Metrics {
    let current = if flowing {
        history.last().copied().unwrap_or(0)
    } else {
        0
    };
    let size = task.size_mb();
    let fraction = f64::from(permille.min(FULL)) / f64::from(FULL);
    let done = fraction * size;
    let count = history.len().max(2);
    let mut line = String::new();
    for (index, value) in history.iter().enumerate() {
        let x = index as f32 * 400.0 / (count - 1) as f32;
        let level = (*value as f32 / 10.0).min(80.0) / 80.0;
        let y = 44.0 - 2.0 - level * 38.0;
        let command = if index == 0 { 'M' } else { 'L' };
        // Writing to a String cannot fail.
        let _ = write!(line, "{command}{x:.1} {y:.1} ");
    }
    let fill = if line.is_empty() {
        String::new()
    } else {
        format!("{line}L400 44 L0 44 Z")
    };
    let speed = f64::from(current) / 10.0;
    Metrics {
        speed: if flowing {
            format::dec(speed, 1)
        } else {
            "—".to_owned()
        },
        done: format::size(done),
        size: format::size(size),
        eta: if flowing {
            format::eta((size - done) / speed.max(1.0)).replacen("≈ ", "", 1)
        } else {
            "—".to_owned()
        },
        files: format::ru((fraction * TOTAL_FILES as f64).floor() as u64),
        line: line.trim_end().to_owned(),
        fill,
        live: flowing,
        speed_tenths: current,
    }
}

struct Inner {
    progress: AtomicU32,
    generation: AtomicU64,
    resume: AtomicBool,
    still: AtomicBool,
    speeds: Mutex<VecDeque<u32>>,
    quiet: Mutex<Option<(ScreenState, Instant)>>,
}

/// Drives the preview flow from state changes.
#[derive(Clone)]
pub struct Simulation {
    control: CoreControl,
    window: Weak<MainWindow>,
    inner: Arc<Inner>,
}

impl Simulation {
    #[must_use]
    pub fn new(control: CoreControl, window: Weak<MainWindow>) -> Self {
        Self {
            control,
            window,
            inner: Arc::new(Inner {
                progress: AtomicU32::new(0),
                generation: AtomicU64::new(0),
                resume: AtomicBool::new(false),
                still: AtomicBool::new(false),
                speeds: Mutex::new(VecDeque::from(vec![0; HISTORY])),
                quiet: Mutex::new(None),
            }),
        }
    }

    /// The latest state reported by the core.
    pub fn current_state(&self) -> ScreenState {
        self.control.current_state()
    }

    /// Current progress in permille.
    pub fn progress(&self) -> u32 {
        self.inner.progress.load(Ordering::Acquire)
    }

    /// Freeze progress at the prototype's still values (snapshots only).
    #[cfg(feature = "dev-snapshots")]
    pub fn set_still(&self, still: bool) {
        self.inner.still.store(still, Ordering::Release);
    }

    fn reset_history(&self, state: ScreenState) {
        if let Ok(mut speeds) = self.inner.speeds.lock() {
            speeds.clear();
            if self.inner.still.load(Ordering::Acquire)
                && matches!(state, ScreenState::Downloading | ScreenState::Paused)
            {
                speeds.extend(demo_history());
            } else {
                speeds.extend(std::iter::repeat_n(0, HISTORY));
            }
        }
    }

    /// Walk the state machine to `target` through legal actions only. The
    /// intermediate states pass quickly and raise no toasts.
    pub fn goto(&self, target: ScreenState) {
        let Some(path) = path_to(self.control.current_state(), target) else {
            return;
        };
        if path.is_empty() {
            return;
        }
        if let Ok(mut quiet) = self.inner.quiet.lock() {
            *quiet = Some((target, Instant::now()));
        }
        for action in path {
            if self.control.apply(action).is_err() {
                break;
            }
        }
    }

    /// Whether a state change belongs to a quiet navigation (see [`Self::goto`]).
    pub fn take_quiet(&self, state: ScreenState) -> bool {
        let Ok(mut quiet) = self.inner.quiet.lock() else {
            return false;
        };
        match *quiet {
            Some((_, started)) if started.elapsed() > QUIET_WINDOW => {
                *quiet = None;
                false
            }
            Some((target, _)) if target == state => {
                *quiet = None;
                true
            }
            Some(_) => true,
            None => false,
        }
    }

    /// React to a new screen state and return the progress to display. Must
    /// be called from within the Tokio runtime.
    pub fn on_state(&self, state: ScreenState) -> u32 {
        let still = self.inner.still.load(Ordering::Acquire);
        match state {
            ScreenState::Paused => {
                self.inner.resume.store(true, Ordering::Release);
            }
            ScreenState::Downloading if self.inner.resume.swap(false, Ordering::AcqRel) => {}
            _ => {
                self.inner.resume.store(false, Ordering::Release);
                let start = if still { still_progress(state) } else { 0 };
                self.inner.progress.store(start, Ordering::Release);
                self.reset_history(state);
            }
        }
        if still && state == ScreenState::Paused {
            self.inner
                .progress
                .store(still_progress(state), Ordering::Release);
            self.reset_history(state);
        }
        // Any new state supersedes the previous timers.
        let ticket = self.inner.generation.fetch_add(1, Ordering::AcqRel) + 1;
        if !still && let Some((step, finish)) = plan(state) {
            self.run(state, ticket, step, finish);
        }
        self.progress()
    }

    fn run(&self, state: ScreenState, ticket: u64, step: u32, finish: ScreenAction) {
        let this = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(TICK).await;
                let superseded = this.inner.generation.load(Ordering::Acquire) != ticket;
                if superseded
                    || this.control.current_state() != state
                    || this.inner.still.load(Ordering::Acquire)
                {
                    break;
                }
                let next = (this.progress() + step).min(FULL);
                this.inner.progress.store(next, Ordering::Release);
                if state == ScreenState::Downloading
                    && let Ok(mut speeds) = this.inner.speeds.lock()
                {
                    speeds.pop_front();
                    speeds.push_back(speed_tenths(next));
                }
                this.publish(state);
                if next >= FULL {
                    let _ = this.control.apply(finish);
                    break;
                }
            }
        });
    }

    fn publish(&self, state: ScreenState) {
        let window = self.window.clone();
        let permille = self.progress();
        let history: Vec<u32> = self
            .inner
            .speeds
            .lock()
            .map(|speeds| speeds.iter().copied().collect())
            .unwrap_or_default();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(window) = window.upgrade() {
                crate::app_bridge::apply_progress(&window, state, permille, &history);
            }
        });
    }

    /// The speed samples, for metrics built on the UI thread.
    pub fn history(&self) -> Vec<u32> {
        self.inner
            .speeds
            .lock()
            .map(|speeds| speeds.iter().copied().collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_history_gives_zero_metrics() {
        let metrics = build_metrics(&[], 0, false, TaskKind::Update);
        assert_eq!(metrics.speed, "—");
        assert_eq!(metrics.eta, "—");
        assert_eq!(metrics.line, "");
        assert_eq!(metrics.fill, "");
        assert_eq!(metrics.size, "642 МБ");
    }

    #[test]
    fn metrics_follow_the_latest_sample() {
        let metrics = build_metrics(&[0, 300, 480, 462], 500, true, TaskKind::Update);
        assert_eq!(metrics.speed, "46,2");
        assert_eq!(metrics.done, "321 МБ");
        assert_eq!(metrics.files, "24\u{202f}105");
        assert!(metrics.line.starts_with("M0.0 "));
        assert!(metrics.fill.ends_with("L400 44 L0 44 Z"));
        assert_eq!(metrics.speed_tenths, 462);
    }

    #[test]
    fn chart_stays_inside_the_view_box() {
        let history = vec![5000; HISTORY];
        let metrics = build_metrics(&history, 100, true, TaskKind::Install);
        for token in metrics.line.split_whitespace() {
            let value: f32 = token.trim_start_matches(['M', 'L']).parse().unwrap_or(0.0);
            assert!((0.0..=400.0).contains(&value), "{token}");
        }
    }

    #[test]
    fn demo_history_stays_plausible() {
        let history = demo_history();
        assert_eq!(history.len(), HISTORY);
        assert!(history.iter().all(|v| (260..=720).contains(v)));
    }

    #[test]
    fn every_timed_state_finishes_in_bounded_ticks() {
        for state in [
            ScreenState::Detecting,
            ScreenState::Verifying,
            ScreenState::Launching,
            ScreenState::Downloading,
        ] {
            let (step, _) = plan(state).expect("timed state");
            assert!(step > 0);
            assert!(FULL.div_ceil(step) <= 80, "{state:?}");
        }
        assert!(Duration::from_secs(1).as_millis() / TICK.as_millis() <= 6);
    }

    #[test]
    fn only_working_states_have_a_plan() {
        assert!(plan(ScreenState::Ready).is_none());
        assert!(plan(ScreenState::Paused).is_none());
        assert!(plan(ScreenState::NotInstalled).is_none());
        assert_eq!(still_progress(ScreenState::Verifying), 340);
    }
}
