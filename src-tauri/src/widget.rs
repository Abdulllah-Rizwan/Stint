//! The session widget: a small always-on-top circle that shows how long the
//! current session (focus, break, or plain work) has been running. Clicking it
//! opens a native menu with the session controls; dragging it moves it.

use std::sync::atomic::Ordering;
use std::time::Duration;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{
    AppHandle, Manager, PhysicalPosition, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

use crate::tracker::unix_now;
use crate::{control, db, lock, AppState};

pub const LABEL: &str = "widget";
/// Window size in logical pixels. The circle inside is slightly smaller to leave room for its shadow.
const SIZE: f64 = 64.0;
/// Default distance from the right and bottom edges of the screen's work area.
const MARGIN_RIGHT: f64 = 24.0;
const MARGIN_BOTTOM: f64 = 96.0;
/// Wait this long after the widget stops moving before saving its position.
const SAVE_DELAY: Duration = Duration::from_millis(1500);

const FOCUS_CHOICES: [u32; 3] = [25, 50, 90];
const BREAK_CHOICES: [u32; 4] = [5, 10, 15, 30];

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let win = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("widget.html".into()))
        .title("Stint session")
        .inner_size(SIZE, SIZE)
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
        .visible(false)
        .build()?;

    let state = app.state::<AppState>();
    let saved = db::load_widget_position(&lock(&state.db)).ok().flatten();
    place(app, &win, saved);
    if state.tracker.settings().show_widget {
        win.show()?;
    }
    Ok(())
}

/// Put the widget where it was left, if that spot is still on a screen;
/// otherwise near the bottom-right corner of the primary screen.
fn place<R: Runtime>(app: &AppHandle<R>, win: &WebviewWindow<R>, saved: Option<(i32, i32)>) {
    let monitors = app.available_monitors().unwrap_or_default();
    let (w, h) = win
        .outer_size()
        .map(|s| (s.width as i32, s.height as i32))
        .unwrap_or((SIZE as i32, SIZE as i32));

    if let Some((x, y)) = saved {
        let (cx, cy) = (x + w / 2, y + h / 2);
        let visible = monitors.iter().any(|m| {
            let a = m.work_area();
            let (left, top) = (a.position.x, a.position.y);
            (left..left + a.size.width as i32).contains(&cx)
                && (top..top + a.size.height as i32).contains(&cy)
        });
        if visible {
            let _ = win.set_position(PhysicalPosition::new(x, y));
            return;
        }
    }

    let monitor = app
        .primary_monitor()
        .ok()
        .flatten()
        .or_else(|| monitors.into_iter().next());
    if let Some(m) = monitor {
        let a = m.work_area();
        let scale = m.scale_factor();
        let x = a.position.x + a.size.width as i32 - w - (MARGIN_RIGHT * scale) as i32;
        let y = a.position.y + a.size.height as i32 - h - (MARGIN_BOTTOM * scale) as i32;
        let _ = win.set_position(PhysicalPosition::new(x, y));
    }
}

/// Remember where the widget was moved to. Saving is delayed until it has
/// stopped moving, so a drag doesn't write to the database on every pixel.
pub fn moved(app: &AppHandle, pos: PhysicalPosition<i32>) {
    let state = app.state::<AppState>();
    *lock(&state.widget_pos) = Some((pos.x, pos.y));
    if state.widget_save_pending.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(SAVE_DELAY);
        let state = app.state::<AppState>();
        state.widget_save_pending.store(false, Ordering::SeqCst);
        save_position(&app);
    });
}

pub fn save_position(app: &AppHandle) {
    let state = app.state::<AppState>();
    let pos = *lock(&state.widget_pos);
    if let Some(pos) = pos {
        if let Err(e) = db::save_widget_position(&lock(&state.db), pos) {
            eprintln!("stint: failed to save widget position: {e}");
        }
    }
}

/// Show or hide the widget and remember the choice.
pub fn set_visible(app: &AppHandle, visible: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    let mut settings = state.tracker.settings();
    if settings.show_widget != visible {
        settings.show_widget = visible;
        db::save_settings(&lock(&state.db), &settings).map_err(|e| e.to_string())?;
        *state
            .tracker
            .settings
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = settings;
    }
    apply_visibility(app, visible);
    control::notify(app);
    Ok(())
}

/// Show or hide the widget window without touching the saved setting.
pub fn apply_visibility(app: &AppHandle, visible: bool) {
    if let Some(win) = app.get_webview_window(LABEL) {
        if visible {
            let _ = win.show();
        } else {
            let _ = win.hide();
        }
    }
}

/// Step aside for a fullscreen app: the page fades the circle out (it reads
/// `fullscreen` from the status) and here the window stops catching clicks, so
/// the video's own controls underneath keep working. The window isn't hidden:
/// showing it again could take focus from the app in front.
pub fn set_concealed(app: &AppHandle, concealed: bool) {
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = win.set_ignore_cursor_events(concealed);
    }
}

/// `12:34` under an hour, `1h 05m` above.
fn fmt_secs(secs: i64) -> String {
    let secs = secs.max(0);
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    if h > 0 {
        format!("{h}h {m:02}m")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// A one-line description of a timed session: `12:34 left` or `03:10 over`.
fn countdown(start: i64, target_minutes: i64, now: i64) -> String {
    let left = start + target_minutes * 60 - now;
    if left >= 0 {
        format!("{} left", fmt_secs(left))
    } else {
        format!("{} over", fmt_secs(-left))
    }
}

/// Build the menu for the current state and show it at the cursor.
pub fn show_menu(win: &WebviewWindow) -> tauri::Result<()> {
    let app = win.app_handle();
    let state = app.state::<AppState>();
    let paused = state.tracker.paused.load(Ordering::SeqCst);
    let (focus, brk) = {
        let conn = lock(&state.db);
        (
            db::active_focus(&conn).ok().flatten(),
            db::active_break(&conn).ok().flatten(),
        )
    };
    let now = unix_now();

    let header = if let Some(f) = &focus {
        let label = if f.label.is_empty() {
            "Focus session"
        } else {
            f.label.as_str()
        };
        format!("{label} · {}", countdown(f.start, f.target_minutes, now))
    } else if let Some(b) = &brk {
        format!("On a break · {}", countdown(b.start, b.target_minutes, now))
    } else if paused {
        "Tracking paused".to_string()
    } else {
        "Tracking".to_string()
    };

    let menu = Menu::new(app)?;
    menu.append(&MenuItem::new(app, header, false, None::<&str>)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;

    if focus.is_some() {
        menu.append(&MenuItem::with_id(
            app,
            "end-focus",
            "End focus",
            true,
            None::<&str>,
        )?)?;
    } else {
        menu.append(&choices(app, "Start focus", "focus", &FOCUS_CHOICES)?)?;
    }
    if brk.is_some() {
        menu.append(&MenuItem::with_id(
            app,
            "end-break",
            "End break",
            true,
            None::<&str>,
        )?)?;
    } else {
        menu.append(&choices(app, "Start break", "break", &BREAK_CHOICES)?)?;
    }

    menu.append(&PredefinedMenuItem::separator(app)?)?;
    if brk.is_none() {
        let text = if paused {
            "Resume tracking"
        } else {
            "Pause tracking"
        };
        menu.append(&MenuItem::with_id(app, "pause", text, true, None::<&str>)?)?;
    }
    menu.append(&MenuItem::with_id(
        app,
        "open",
        "Open Stint",
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        "hide-widget",
        "Hide widget",
        true,
        None::<&str>,
    )?)?;

    win.popup_menu(&menu)
}

/// A submenu of durations, with ids like `focus:25`.
fn choices(
    app: &AppHandle,
    text: &str,
    prefix: &str,
    minutes: &[u32],
) -> tauri::Result<Submenu<tauri::Wry>> {
    let sub = Submenu::new(app, text, true)?;
    for m in minutes {
        sub.append(&MenuItem::with_id(
            app,
            format!("{prefix}:{m}"),
            format!("{m} minutes"),
            true,
            None::<&str>,
        )?)?;
    }
    Ok(sub)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_times() {
        assert_eq!(fmt_secs(0), "00:00");
        assert_eq!(fmt_secs(754), "12:34");
        assert_eq!(fmt_secs(3900), "1h 05m");
        assert_eq!(fmt_secs(-5), "00:00");
        assert_eq!(countdown(0, 25, 60), "24:00 left");
        assert_eq!(countdown(0, 1, 70), "00:10 over");
    }
}
