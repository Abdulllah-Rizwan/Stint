//! IPC commands callable from the UI. Every argument is validated here:
//! the webview is treated as untrusted input.

use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;

use crate::categories::{self, Category, Productivity};
use crate::db::{self, Break, ManualSession};
use crate::settings::{clean_text, Settings, MAX_APP_NAME_LEN};
use crate::summary::{self, Categorizer, IntervalTotal, Summary};
use crate::tracker::{unix_now, Current};
use crate::{control, export, lock, widget, AppState};

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Upper bound on any queried range, to keep queries cheap.
const MAX_RANGE_SECS: i64 = 400 * 86_400;

fn check_range(from: i64, to: i64) -> CmdResult<()> {
    if to <= from || to - from > MAX_RANGE_SECS || from < 0 {
        return Err("Invalid time range".into());
    }
    Ok(())
}

fn build_summary(state: &AppState, from: i64, to: i64) -> CmdResult<Summary> {
    state.tracker.flush(&state.db);
    let settings = state.tracker.settings();
    let conn = lock(&state.db);
    let rows = db::activity_in_range(&conn, from, to).map_err(err)?;
    let manual = db::focus_in_range(&conn, from, to).map_err(err)?;
    let overrides = db::category_overrides(&conn).map_err(err)?;
    Ok(summary::compute(
        &rows,
        manual,
        &Categorizer::new(&overrides),
        &settings,
        from,
        to,
    ))
}

#[tauri::command]
pub fn get_summary(state: State<'_, AppState>, from: i64, to: i64) -> CmdResult<Summary> {
    check_range(from, to)?;
    build_summary(&state, from, to)
}

/// Totals for consecutive intervals given by `boundaries` (e.g. local midnights),
/// so the UI controls time zones and the backend stays time-zone agnostic.
#[tauri::command]
pub fn get_interval_totals(
    state: State<'_, AppState>,
    boundaries: Vec<i64>,
) -> CmdResult<Vec<IntervalTotal>> {
    if boundaries.len() < 2 || boundaries.len() > 400 {
        return Err("Invalid boundaries".into());
    }
    if boundaries.windows(2).any(|w| w[1] <= w[0]) {
        return Err("Boundaries must be increasing".into());
    }
    let (first, last) = (boundaries[0], boundaries[boundaries.len() - 1]);
    check_range(first, last)?;

    state.tracker.flush(&state.db);
    let settings = state.tracker.settings();
    let conn = lock(&state.db);
    let rows = db::activity_in_range(&conn, first, last).map_err(err)?;
    let overrides = db::category_overrides(&conn).map_err(err)?;
    drop(conn);
    let cats = Categorizer::new(&overrides);
    Ok(boundaries
        .windows(2)
        .map(|w| {
            let s = summary::compute(&rows, vec![], &cats, &settings, w[0], w[1]);
            IntervalTotal {
                from: w[0],
                to: w[1],
                total_secs: s.total_secs,
                productive_secs: s.productive_secs,
                focus_secs: s.focus_secs,
            }
        })
        .collect())
}

/// How far back to look for the start of the current work session.
const SESSION_LOOKBACK_SECS: i64 = 86_400;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    paused: bool,
    current: Option<Current>,
    current_category: Option<String>,
    current_productivity: Option<Productivity>,
    active_focus: Option<ManualSession>,
    active_break: Option<Break>,
    /// Start of the work session still going on: activity with no gap longer
    /// than the allowed interruption. `None` while away, paused or on a break.
    session_start: Option<i64>,
    now: i64,
}

#[tauri::command]
pub fn get_status(state: State<'_, AppState>) -> CmdResult<Status> {
    let now = unix_now();
    let paused = state
        .tracker
        .paused
        .load(std::sync::atomic::Ordering::SeqCst);
    // Read the tracker before locking the database: the tracker locks them in that order.
    let current = state.tracker.current();
    let gap = i64::from(state.tracker.settings().focus_break_tolerance_minutes) * 60;

    let conn = lock(&state.db);
    let active_focus = db::active_focus(&conn).map_err(err)?;
    let active_break = db::active_break(&conn).map_err(err)?;
    let (current_category, current_productivity) = match &current {
        Some(c) => {
            let overrides = db::category_overrides(&conn).map_err(err)?;
            let category = Categorizer::new(&overrides).category(&c.app);
            let productivity = categories::productivity_of(&category);
            (Some(category), Some(productivity))
        }
        None => (None, None),
    };
    let session_start = if paused || active_break.is_some() {
        None
    } else {
        let floor = db::last_break_end(&conn)
            .map_err(err)?
            .map_or(now - SESSION_LOOKBACK_SECS, |b| {
                b.max(now - SESSION_LOOKBACK_SECS)
            });
        let spans = db::spans_since_desc(&conn, floor).map_err(err)?;
        // The open span may not be on disk yet; it runs until now.
        let live = current.as_ref().map(|c| (c.since, now));
        summary::session_start(live.into_iter().chain(spans), now, gap, floor)
    };
    drop(conn);

    Ok(Status {
        paused,
        current,
        current_category,
        current_productivity,
        active_focus,
        active_break,
        session_start,
        now,
    })
}

#[tauri::command]
pub fn set_paused(app: AppHandle, paused: bool) -> CmdResult<()> {
    control::set_paused(&app, paused)
}

#[tauri::command]
pub fn start_focus(app: AppHandle, label: String, target_minutes: u32) -> CmdResult<ManualSession> {
    control::start_focus(&app, &label, target_minutes)
}

#[tauri::command]
pub fn stop_focus(app: AppHandle) -> CmdResult<()> {
    control::stop_focus(&app)
}

#[tauri::command]
pub fn start_break(app: AppHandle, target_minutes: u32) -> CmdResult<Break> {
    control::start_break(&app, target_minutes)
}

#[tauri::command]
pub fn end_break(app: AppHandle) -> CmdResult<()> {
    control::end_break(&app)
}

fn require_widget(window: &WebviewWindow) -> CmdResult<()> {
    if window.label() == widget::LABEL {
        Ok(())
    } else {
        Err("Only available in the session widget".into())
    }
}

/// Open the session menu at the cursor (called when the widget is clicked).
#[tauri::command]
pub fn widget_menu(window: WebviewWindow) -> CmdResult<()> {
    require_widget(&window)?;
    let w = window.clone();
    // Menus must be shown from the main thread; don't block this IPC call on it.
    window
        .run_on_main_thread(move || {
            if let Err(e) = widget::show_menu(&w) {
                eprintln!("stint: failed to show widget menu: {e}");
            }
        })
        .map_err(err)
}

/// Start moving the widget with the mouse (called when it's dragged).
#[tauri::command]
pub fn widget_drag(window: WebviewWindow) -> CmdResult<()> {
    require_widget(&window)?;
    window.start_dragging().map_err(err)
}

#[tauri::command]
pub fn open_main(app: AppHandle) {
    crate::show_main(&app);
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.tracker.settings()
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> CmdResult<Settings> {
    let settings = settings.normalized();
    settings.validate()?;
    let was_capturing = state.tracker.settings().capture_titles;
    {
        let conn = lock(&state.db);
        db::save_settings(&conn, &settings).map_err(err)?;
        db::apply_retention(&conn, settings.retention_days, unix_now()).map_err(err)?;
    }
    *state
        .tracker
        .settings
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = settings.clone();
    if was_capturing && !settings.capture_titles {
        state.tracker.drop_titles(&state.db);
    }
    widget::apply_visibility(&app, settings.show_widget);
    control::notify(&app);
    Ok(settings)
}

/// Permanently erase all stored window titles.
#[tauri::command]
pub fn clear_titles(state: State<'_, AppState>) -> CmdResult<()> {
    state.tracker.close(&state.db);
    let conn = lock(&state.db);
    db::clear_titles(&conn).map_err(err)?;
    conn.execute_batch("VACUUM;").map_err(err)
}

#[tauri::command]
pub fn list_categories() -> Vec<Category> {
    categories::CATEGORIES.to_vec()
}

#[tauri::command]
pub fn set_app_category(
    state: State<'_, AppState>,
    app: String,
    category: String,
) -> CmdResult<()> {
    let app = clean_text(&app, MAX_APP_NAME_LEN);
    if app.is_empty() {
        return Err("App name is empty".into());
    }
    if !categories::is_valid(&category) {
        return Err("Unknown category".into());
    }
    db::set_category(&lock(&state.db), &app, &category).map_err(err)
}

/// Writes an export file to the user's Downloads folder and returns its path.
#[tauri::command]
pub fn export_data(
    app: AppHandle,
    state: State<'_, AppState>,
    format: String,
) -> CmdResult<String> {
    let (ext, render): (&str, fn(&[db::ActivityRow], &_) -> String) = match format.as_str() {
        "csv" => ("csv", export::to_csv),
        "json" => ("json", export::to_json),
        _ => return Err("Unknown format".into()),
    };
    state.tracker.flush(&state.db);
    let (rows, overrides) = {
        let conn = lock(&state.db);
        (
            db::activity_in_range(&conn, i64::MIN, i64::MAX).map_err(err)?,
            db::category_overrides(&conn).map_err(err)?,
        )
    };
    let body = render(&rows, &overrides);

    let dir: PathBuf = app
        .path()
        .download_dir()
        .or_else(|_| app.path().app_data_dir())
        .map_err(err)?;
    std::fs::create_dir_all(&dir).map_err(err)?;
    let path = dir.join(format!("stint-export-{}.{ext}", unix_now()));
    crate::write_private_file(&path, body.as_bytes()).map_err(err)?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub fn delete_all_data(state: State<'_, AppState>) -> CmdResult<()> {
    state.tracker.close(&state.db);
    db::delete_all(&lock(&state.db)).map_err(err)
}

#[tauri::command]
pub fn get_autostart(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> CmdResult<()> {
    let al = app.autolaunch();
    if enabled { al.enable() } else { al.disable() }.map_err(err)
}
