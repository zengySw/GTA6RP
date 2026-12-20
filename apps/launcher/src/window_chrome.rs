//! Platform adapter for the window frame («chrome»).
//!
//! The design draws the top bar edge to edge. Each operating system gets the
//! frame that is correct for it, without a double title bar and without fake
//! buttons:
//!
//! * **Windows, Linux (X11 and Wayland):** frameless window. The top bar has
//!   its own minimize / maximize-restore / close buttons that call the real
//!   window functions; empty bar areas move the window (`WindowMoveArea`, which
//!   uses winit `drag_window`), a double click maximizes or restores, and the
//!   window edges resize it (`resize-border-width`, winit `drag_resize_window`).
//!   On Windows the frameless window keeps the system shadow and rounded
//!   corners (`with_undecorated_shadow`).
//! * **macOS:** the native traffic lights stay, over a transparent full-size
//!   title bar (title hidden). The design's caption buttons are hidden and the
//!   top bar leaves room for the traffic lights. Native fullscreen works.
//! * **Fallback:** `GTA6RP_WINDOW_FRAME=native`, or a backend other than
//!   winit, keeps the ordinary system frame and hides the custom buttons.
//!
//! Everything platform specific lives here; the UI code is shared.

use slint::ComponentHandle;
use slint::winit_030::{EventResult, WinitWindowAccessor, winit};

use crate::{MainWindow, UiState};

/// Which frame the window uses.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Chrome {
    /// Frameless window with the design's own caption buttons.
    Custom,
    /// macOS: native traffic lights over a transparent title bar.
    Mac,
    /// The system frame (fallback).
    Native,
}

impl Chrome {
    /// Value of `UiState.chrome`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Custom => "custom",
            Self::Mac => "mac",
            Self::Native => "native",
        }
    }
}

/// Horizontal room for the macOS traffic lights (logical px).
const MAC_TRAFFIC_LIGHTS: f32 = 76.0;

/// The frame this platform should use.
#[must_use]
pub fn platform_chrome(force_native: bool) -> Chrome {
    if force_native {
        Chrome::Native
    } else if cfg!(target_os = "macos") {
        Chrome::Mac
    } else {
        Chrome::Custom
    }
}

#[cfg(target_os = "macos")]
fn platform_attributes(
    attributes: winit::window::WindowAttributes,
    chrome: Chrome,
) -> winit::window::WindowAttributes {
    use winit::platform::macos::WindowAttributesExtMacOS;
    if chrome == Chrome::Mac {
        attributes
            .with_titlebar_transparent(true)
            .with_title_hidden(true)
            .with_fullsize_content_view(true)
    } else {
        attributes
    }
}

#[cfg(target_os = "windows")]
fn platform_attributes(
    attributes: winit::window::WindowAttributes,
    chrome: Chrome,
) -> winit::window::WindowAttributes {
    use winit::platform::windows::WindowAttributesExtWindows;
    if chrome == Chrome::Custom {
        attributes
            .with_decorations(false)
            .with_undecorated_shadow(true)
    } else {
        attributes
    }
}

#[cfg(target_os = "linux")]
fn platform_attributes(
    attributes: winit::window::WindowAttributes,
    chrome: Chrome,
) -> winit::window::WindowAttributes {
    use winit::platform::wayland::WindowAttributesExtWayland;
    // The application id lets Wayland compositors and docks match the window.
    let attributes = WindowAttributesExtWayland::with_name(attributes, "dreamrp", "DreamRP");
    if chrome == Chrome::Custom {
        attributes.with_decorations(false)
    } else {
        attributes
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn platform_attributes(
    attributes: winit::window::WindowAttributes,
    _chrome: Chrome,
) -> winit::window::WindowAttributes {
    attributes
}

/// Select the winit backend with the platform window attributes. Must run
/// before the first window is created. Falls back to the system frame when
/// the winit backend cannot be selected.
pub fn select_backend() -> Chrome {
    let force_native = std::env::var("GTA6RP_WINDOW_FRAME").is_ok_and(|value| value == "native");
    let chrome = platform_chrome(force_native);
    let selected = slint::BackendSelector::new()
        .backend_name("winit".into())
        .with_winit_window_attributes_hook(move |attributes| {
            platform_attributes(attributes, chrome)
        })
        .select();
    match selected {
        Ok(()) => chrome,
        Err(error) => {
            eprintln!("winit backend unavailable, using the system frame: {error}");
            Chrome::Native
        }
    }
}

fn sync_window_state(window: &slint::Window, ui: &UiState<'_>, chrome: Chrome) {
    ui.set_maximized(window.is_maximized());
    if chrome == Chrome::Mac {
        let inset = if window.is_fullscreen() {
            0.0
        } else {
            MAC_TRAFFIC_LIGHTS
        };
        ui.set_chrome_inset(inset);
    }
}

/// Wire the caption buttons and keep the maximized / fullscreen flags in sync.
pub fn bind(window: &MainWindow, chrome: Chrome) {
    let ui = window.global::<UiState>();
    ui.set_chrome(chrome.id().into());
    sync_window_state(window.window(), &ui, chrome);

    let weak = window.as_weak();
    ui.on_window_minimize(move || {
        if let Some(window) = weak.upgrade() {
            window.window().set_minimized(true);
        }
    });

    let weak = window.as_weak();
    ui.on_window_toggle_maximize(move || {
        if let Some(window) = weak.upgrade() {
            let native = window.window();
            native.set_maximized(!native.is_maximized());
            sync_window_state(native, &window.global::<UiState>(), chrome);
        }
    });

    let weak = window.as_weak();
    window.window().on_winit_window_event(move |native, event| {
        if matches!(
            event,
            winit::event::WindowEvent::Resized(_)
                | winit::event::WindowEvent::ScaleFactorChanged { .. }
        ) && let Some(window) = weak.upgrade()
        {
            sync_window_state(native, &window.global::<UiState>(), chrome);
        }
        EventResult::Propagate
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forcing_the_native_frame_wins() {
        assert_eq!(platform_chrome(true), Chrome::Native);
    }

    #[test]
    fn each_platform_gets_its_frame() {
        let expected = if cfg!(target_os = "macos") {
            Chrome::Mac
        } else {
            Chrome::Custom
        };
        assert_eq!(platform_chrome(false), expected);
        assert_eq!(Chrome::Custom.id(), "custom");
        assert_eq!(Chrome::Mac.id(), "mac");
        assert_eq!(Chrome::Native.id(), "native");
    }
}
