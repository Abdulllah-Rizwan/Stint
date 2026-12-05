//! Session state changes (pause, focus, breaks) shared by the UI commands,
//! the tray menu and the session widget menu, so they all behave the same.

use std::ops::RangeInclusive;
use std::sync::atomic::Ordering;

use tauri::{AppHandle, Emitter, Manager};

use crate::db::{self, Break, ManualSession};
use crate::settings::clean_text;
use crate::tracker::unix_now;
use crate::{lock, AppState};

/// Emitted to every window after the session state changes.
pub const STATUS_EVENT: &str = "status-changed";

pub const FOCUS_MINUTES: RangeInclusive<u32> = 1..=480;
pub const BREAK_MINUTES: RangeInclusive<u32> = 1..=120;
const MAX_LABEL_LEN: usize = 120;

type Res<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Pause or resume tracking. Resuming also ends a break.
pub fn set_paused(app: &AppHandle, paused: bool) -> Res<()> {
    let state = app.state::<AppState>();
    if !paused {
        db::stop_break(&lock(&state.db), unix_now()).map_err(err)?;
    }
    state.tracker.set_paused(&state.db, paused);
    notify(app);
    Ok(())
}

pub fn toggle_paused(app: &AppHandle) -> Res<()> {
    let paused = app
        .state::<AppState>()
        .tracker
        .paused
        .load(Ordering::SeqCst);
    set_paused(app, !paused)
}

/// Start a focus session. This ends a break and resumes tracking, since a
/// focus session is only meaningful while activity is recorded.
pub fn start_focus(app: &AppHandle, label: &str, target_minutes: u32) -> Res<ManualSession> {
    if !FOCUS_MINUTES.contains(&target_minutes) {
        return Err("Target must be between 1 and 480 minutes".into());
    }
    let label = clean_text(label, MAX_LABEL_LEN);
    let state = app.state::<AppState>();
    let now = unix_now();
    let session = {
        let conn = lock(&state.db);
        db::stop_break(&conn, now).map_err(err)?;
        db::start_focus(&conn, now, target_minutes, &label).map_err(err)?
    };
    state.tracker.set_paused(&state.db, false);
    notify(app);
    Ok(session)
}

pub fn stop_focus(app: &AppHandle) -> Res<()> {
    let state = app.state::<AppState>();
    db::stop_focus(&lock(&state.db), unix_now()).map_err(err)?;
    notify(app);
    Ok(())
}

/// Start a break: ends any focus session and pauses tracking until the break ends.
pub fn start_break(app: &AppHandle, target_minutes: u32) -> Res<Break> {
    if !BREAK_MINUTES.contains(&target_minutes) {
        return Err("Break must be between 1 and 120 minutes".into());
    }
    let state = app.state::<AppState>();
    let now = unix_now();
    let brk = {
        let conn = lock(&state.db);
        db::stop_focus(&conn, now).map_err(err)?;
        db::start_break(&conn, now, target_minutes).map_err(err)?
    };
    state.tracker.set_paused(&state.db, true);
    notify(app);
    Ok(brk)
}

/// End the break and resume tracking.
pub fn end_break(app: &AppHandle) -> Res<()> {
    set_paused(app, false)
}

/// Bring the tray labels up to date and tell every window to refresh.
pub fn notify(app: &AppHandle) {
    let state = app.state::<AppState>();
    let paused = state.tracker.paused.load(Ordering::SeqCst);
    let show_widget = state.tracker.settings().show_widget;
    if let Some(items) = lock(&state.tray_items).as_ref() {
        let _ = items.pause.set_text(if paused {
            "Resume tracking"
        } else {
            "Pause tracking"
        });
        let _ = items.widget.set_text(if show_widget {
            "Hide session widget"
        } else {
            "Show session widget"
        });
    }
    let _ = app.emit(STATUS_EVENT, ());
}
