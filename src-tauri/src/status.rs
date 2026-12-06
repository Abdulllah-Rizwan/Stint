//! The live state shown by the sidebar and the session widget, and watched by
//! the coach: what's in front, the current session, focus and breaks.

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use serde::Serialize;

use crate::categories::{self, Productivity};
use crate::db::{self, Break, ManualSession};
use crate::summary::{self, Categorizer};
use crate::tracker::{unix_now, Current};
use crate::{lock, AppState};

/// How far back to look for the start of the current work session.
const SESSION_LOOKBACK_SECS: i64 = 86_400;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Span {
    pub start: i64,
    pub end: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub paused: bool,
    pub current: Option<Current>,
    pub current_category: Option<String>,
    pub current_productivity: Option<Productivity>,
    pub active_focus: Option<ManualSession>,
    pub active_break: Option<Break>,
    /// Start of the work session still going on: activity with no gap longer
    /// than the allowed interruption. `None` while away, paused or on a break.
    pub session_start: Option<i64>,
    /// The productive stretch still going on (see [`summary::focus_run`]).
    /// Once it lasts `focus_after_secs`, the user is in focus.
    pub focus_run: Option<Span>,
    pub in_focus: bool,
    pub focus_after_secs: i64,
    /// Suggest a break once the session lasts this long. 0 if turned off.
    pub break_after_secs: i64,
    /// A fullscreen app is in front, so the widget stays out of sight.
    pub fullscreen: bool,
    pub now: i64,
}

pub fn compute(state: &AppState) -> Result<Status, String> {
    let err = |e: rusqlite::Error| e.to_string();
    let now = unix_now();
    let paused = state.tracker.paused.load(Ordering::SeqCst);
    // Read the tracker before locking the database: the tracker locks them in that order.
    let current = state.tracker.current();
    let settings = state.tracker.settings();
    let gap = i64::from(settings.focus_break_tolerance_minutes) * 60;
    let focus_after_secs = i64::from(settings.focus_min_minutes) * 60;

    let conn = lock(&state.db);
    let active_focus = db::active_focus(&conn).map_err(err)?;
    let active_break = db::active_break(&conn).map_err(err)?;
    let overrides = db::category_overrides(&conn).map_err(err)?;
    let cats = Categorizer::new(&overrides);
    let mut productivity: HashMap<String, Productivity> = HashMap::new();
    let mut productivity_of = |app: &str| {
        *productivity
            .entry(app.to_string())
            .or_insert_with(|| categories::productivity_of(&cats.category(app)))
    };

    let (current_category, current_productivity) = match &current {
        Some(c) => {
            let category = cats.category(&c.app);
            let p = categories::productivity_of(&category);
            (Some(category), Some(p))
        }
        None => (None, None),
    };

    let (session_start, focus_run) = if paused || active_break.is_some() {
        (None, None)
    } else {
        let floor = db::last_break_end(&conn)
            .map_err(err)?
            .map_or(now - SESSION_LOOKBACK_SECS, |b| {
                b.max(now - SESSION_LOOKBACK_SECS)
            });
        let mut spans = db::spans_since_desc(&conn, floor).map_err(err)?;
        // The open span may not be on disk yet; it runs until now.
        if let Some(c) = &current {
            spans.insert(0, (c.since, now, c.app.clone()));
        }
        let session = summary::session_start(spans.iter().map(|s| (s.0, s.1)), now, gap, floor);
        let run = summary::focus_run(
            spans
                .iter()
                .map(|(s, e, app)| (*s, *e, productivity_of(app) == Productivity::Productive)),
            now,
            gap,
            floor,
        )
        .map(|(start, end)| Span { start, end });
        (session, run)
    };
    drop(conn);

    let in_focus = focus_run.is_some_and(|r| r.end - r.start >= focus_after_secs);
    Ok(Status {
        paused,
        current,
        current_category,
        current_productivity,
        active_focus,
        active_break,
        session_start,
        focus_run,
        in_focus,
        focus_after_secs,
        break_after_secs: i64::from(settings.break_reminder_minutes) * 60,
        fullscreen: state.fullscreen.load(Ordering::SeqCst),
        now,
    })
}
