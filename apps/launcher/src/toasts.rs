//! Toast queue for the UI (prototype `store/toasts.ts`).
//!
//! Toasts live in a small model owned by the UI thread. Plain toasts expire
//! after 5.2 seconds; the timer pauses while a toast is hovered. Warnings and
//! errors that carry an action stay until closed. At most three are shown.
//! Nothing here blocks: expiry uses Slint timers.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, Timer, VecModel};

use crate::{MainWindow, ToastInfo, UiState};

/// How long a toast stays on screen.
pub const LIFETIME: Duration = Duration::from_millis(5200);
/// Number of toasts shown at once; the oldest is dropped first.
pub const MAX_VISIBLE: usize = 3;

/// Warnings and errors with an action persist until closed.
#[must_use]
pub fn is_sticky(tone: &str, action_label: &str) -> bool {
    !action_label.is_empty() && (tone == "warn" || tone == "error")
}

/// Remove the toast with `id` from `model`, if it is still there.
fn remove_by_id(model: &VecModel<ToastInfo>, id: i32) {
    let position =
        (0..model.row_count()).find(|row| model.row_data(*row).is_some_and(|toast| toast.id == id));
    if let Some(row) = position {
        model.remove(row);
    }
}

/// Append `toast`, dropping the oldest ones beyond [`MAX_VISIBLE`].
fn push_bounded(model: &VecModel<ToastInfo>, toast: ToastInfo) {
    model.push(toast);
    while model.row_count() > MAX_VISIBLE {
        model.remove(0);
    }
}

type Timers = Rc<RefCell<HashMap<i32, Timer>>>;

fn schedule(timers: &Timers, model: &Rc<VecModel<ToastInfo>>, id: i32) {
    let expiring = Rc::clone(model);
    let owner = Rc::clone(timers);
    let timer = Timer::default();
    timer.start(slint::TimerMode::SingleShot, LIFETIME, move || {
        remove_by_id(&expiring, id);
        owner.borrow_mut().remove(&id);
    });
    timers.borrow_mut().insert(id, timer);
}

/// Connect `UiState.notify`, `dismiss-toast` and `hold-toast` to a toast model.
pub fn bind(window: &MainWindow) {
    let ui = window.global::<UiState>();
    let model: Rc<VecModel<ToastInfo>> = Rc::new(VecModel::default());
    ui.set_toasts(ModelRc::from(model.clone()));
    let next_id = Rc::new(Cell::new(1_i32));
    let timers: Timers = Rc::new(RefCell::new(HashMap::new()));

    let notify_model = Rc::clone(&model);
    let notify_timers = Rc::clone(&timers);
    ui.on_notify(move |tone, title, text, action_label, action_target| {
        let id = next_id.get();
        next_id.set(id.wrapping_add(1));
        let sticky = is_sticky(tone.as_str(), action_label.as_str());
        push_bounded(
            &notify_model,
            ToastInfo {
                id,
                tone,
                title,
                text,
                action_label,
                action_target,
                sticky,
            },
        );
        if !sticky {
            schedule(&notify_timers, &notify_model, id);
        }
    });

    let hold_model = Rc::clone(&model);
    let hold_timers = Rc::clone(&timers);
    ui.on_hold_toast(move |id, held| {
        let sticky = (0..hold_model.row_count())
            .filter_map(|row| hold_model.row_data(row))
            .find(|toast| toast.id == id)
            .is_none_or(|toast| toast.sticky);
        if sticky {
            return;
        }
        hold_timers.borrow_mut().remove(&id);
        if !held {
            schedule(&hold_timers, &hold_model, id);
        }
    });

    ui.on_dismiss_toast(move |id| {
        timers.borrow_mut().remove(&id);
        remove_by_id(&model, id);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toast(id: i32) -> ToastInfo {
        ToastInfo {
            id,
            tone: "info".into(),
            title: "t".into(),
            text: "".into(),
            action_label: "".into(),
            action_target: "".into(),
            sticky: false,
        }
    }

    fn ids(model: &VecModel<ToastInfo>) -> Vec<i32> {
        (0..model.row_count())
            .filter_map(|row| model.row_data(row).map(|toast| toast.id))
            .collect()
    }

    #[test]
    fn keeps_only_the_newest_toasts() {
        let model = VecModel::default();
        for id in 1..=6 {
            push_bounded(&model, toast(id));
        }
        assert_eq!(ids(&model), vec![4, 5, 6]);
    }

    #[test]
    fn removes_a_toast_once() {
        let model = VecModel::default();
        for id in 1..=3 {
            push_bounded(&model, toast(id));
        }
        remove_by_id(&model, 2);
        remove_by_id(&model, 2);
        remove_by_id(&model, 99);
        assert_eq!(ids(&model), vec![1, 3]);
    }

    #[test]
    fn only_actionable_warnings_and_errors_stick() {
        assert!(is_sticky("warn", "Освободить место"));
        assert!(is_sticky("error", "Выбрать папку…"));
        assert!(!is_sticky("warn", ""));
        assert!(!is_sticky("info", "Открыть новость"));
    }
}
