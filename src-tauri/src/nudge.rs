//! The nudge card, and the watcher loop that drives it and the widget.
//!
//! The card is a small always-on-top window next to the session widget. It is
//! created once, kept shown, and made invisible and click-through while there is
//! nothing to say. Showing a nudge then only changes its content, so it never
//! activates the window or takes keyboard focus from the app in front (which a
//! window being shown can do on Windows).

use std::sync::atomic::Ordering;
use std::time::Duration;

use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

use crate::coach::{Effect, Nudge, Snapshot, Timer};
use crate::{control, fullscreen, lock, status, tracker, widget, AppState};

pub const LABEL: &str = "nudge";
/// Sent to the card with the nudge to show, or `null` to hide it.
const EVENT: &str = "nudge";
/// Window size in logical pixels, including a margin for the card's shadow.
const WIDTH: f64 = 380.0;
const HEIGHT: f64 = 156.0;
/// Space between the card and the widget, and the screen edge.
const GAP: f64 = 6.0;
const MARGIN: f64 = 16.0;

/// The watcher checks for fullscreen apps this often...
const WATCH_EVERY: Duration = Duration::from_secs(1);
/// ...and asks the coach every this many checks (the tracker samples every 5 s).
const COACH_EVERY: u32 = 5;

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    // Created visible and unfocused: Windows then shows it without activating it.
    let win = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("nudge.html".into()))
        .title("Stint")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .accept_first_mouse(true)
        .focused(false)
        .visible(true)
        .build()?;
    win.set_ignore_cursor_events(true)?;
    place(app, &win);
    Ok(())
}

/// Next to the session widget (on its left if there's room, else its right),
/// or in the bottom-right corner if the widget isn't around.
fn place(app: &AppHandle, win: &WebviewWindow) {
    let widget = app.get_webview_window(widget::LABEL);
    let anchor = widget.as_ref().and_then(|w| {
        let pos = w.outer_position().ok()?;
        let size = w.outer_size().ok()?;
        let monitor = w.current_monitor().ok().flatten()?;
        Some((pos, size, monitor))
    });
    let (monitor, widget_rect) = match anchor {
        Some((pos, size, m)) => (Some(m), Some((pos, size))),
        None => (app.primary_monitor().ok().flatten(), None),
    };
    let Some(monitor) = monitor else { return };

    let scale = monitor.scale_factor();
    let px = |v: f64| (v * scale).round() as i32;
    let (w, h) = (px(WIDTH), px(HEIGHT));
    let area = monitor.work_area();
    let (left, top) = (area.position.x, area.position.y);
    let (right, bottom) = (left + area.size.width as i32, top + area.size.height as i32);

    let (x, y) = match widget_rect {
        Some((pos, size)) => {
            let beside_left = pos.x - px(GAP) - w;
            let x = if beside_left >= left {
                beside_left
            } else {
                pos.x + size.width as i32 + px(GAP)
            };
            (x, pos.y + size.height as i32 / 2 - h / 2)
        }
        None => (right - w - px(MARGIN), bottom - h - px(MARGIN)),
    };
    let x = x.clamp(left, (right - w).max(left));
    let y = y.clamp(top, (bottom - h).max(top));
    let _ = win.set_position(PhysicalPosition::new(x, y));
}

fn show(app: &AppHandle, nudge: &Nudge) {
    if let Some(win) = app.get_webview_window(LABEL) {
        place(app, &win);
        let _ = win.set_ignore_cursor_events(false);
    }
    let _ = app.emit_to(LABEL, EVENT, Some(nudge));
}

fn hide(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = win.set_ignore_cursor_events(true);
    }
    let _ = app.emit_to(LABEL, EVENT, None::<Nudge>);
}

/// Carry out what the coach decided.
pub fn apply(app: &AppHandle, effects: Vec<Effect>) {
    for effect in effects {
        let result = match effect {
            Effect::Show(n) => {
                show(app, &n);
                Ok(())
            }
            Effect::Hide => {
                hide(app);
                Ok(())
            }
            Effect::StartBreak(m) => control::start_break(app, m).map(drop),
            Effect::StartFocus(m) => control::start_focus(app, "", m).map(drop),
            Effect::EndBreak => control::end_break(app),
        };
        if let Err(e) = result {
            eprintln!("stint: nudge action failed: {e}");
        }
    }
}

/// Start the watcher: fades the widget out during fullscreen apps and runs the coach.
pub fn spawn_watcher(app: AppHandle) {
    std::thread::Builder::new()
        .name("stint-watcher".into())
        .spawn(move || {
            let mut tick: u32 = 0;
            loop {
                // A panic in one check must not stop the watcher.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    watch_fullscreen(&app);
                    if tick.is_multiple_of(COACH_EVERY) {
                        coach(&app);
                    }
                }));
                tick = tick.wrapping_add(1);
                std::thread::sleep(WATCH_EVERY);
            }
        })
        .expect("failed to start watcher thread");
}

fn watch_fullscreen(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.tracker.settings();
    // Only look when it matters: the widget is on and should step aside.
    let fullscreen =
        settings.show_widget && settings.hide_widget_in_fullscreen && fullscreen::active(app);
    if state.fullscreen.swap(fullscreen, Ordering::SeqCst) != fullscreen {
        widget::set_concealed(app, fullscreen);
        control::notify(app);
    }
}

fn coach(app: &AppHandle) {
    let state = app.state::<AppState>();
    let st = match status::compute(&state) {
        Ok(st) => st,
        Err(e) => {
            eprintln!("stint: coach could not read the status: {e}");
            return;
        }
    };
    let settings = state.tracker.settings();
    let snapshot = Snapshot {
        now: st.now,
        idle_secs: tracker::idle_secs(),
        paused: st.paused && st.active_break.is_none(),
        on_break: st.active_break.as_ref().map(|b| Timer {
            id: b.id,
            start: b.start,
            target_minutes: b.target_minutes,
            label: "",
        }),
        focus: st.active_focus.as_ref().map(|f| Timer {
            id: f.id,
            start: f.start,
            target_minutes: f.target_minutes,
            label: &f.label,
        }),
        current: st
            .current
            .as_ref()
            .zip(st.current_productivity)
            .map(|(c, p)| (c.app.as_str(), p)),
        session_start: st.session_start,
        distraction_after_secs: i64::from(settings.distraction_nudge_minutes) * 60,
        break_after_secs: st.break_after_secs,
    };
    let effects = lock(&state.coach).observe(&snapshot);
    apply(app, effects);
}
