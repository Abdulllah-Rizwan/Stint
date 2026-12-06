//! The coach decides when to show a nudge card: "4 min on YouTube, is this
//! work?", "time for a break?", "focus session complete", "welcome back".
//!
//! Pure logic with no Tauri types, so every rule is unit-tested. The watcher
//! (`nudge.rs`) feeds it a [`Snapshot`] every few seconds, and the card's
//! buttons feed it an [`Answer`]. Both return [`Effect`]s for the caller to apply.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::categories::Productivity;

/// Distraction interrupted for less than this (a quick look at another app,
/// a few seconds away) still counts as one stretch.
const GRACE_SECS: i64 = 45;
/// After "Thanks for the nudge", ask again this soon if still distracted.
pub const ASK_AGAIN_SECS: i64 = 60;
/// "Yes, it's work" without a valid end time silences an app for this long.
const DEFAULT_ALLOW_SECS: i64 = 4 * 3600;
const MAX_ALLOW_SECS: i64 = 36 * 3600;
/// "Not now" on a break suggestion, or ignoring it, waits this long.
const BREAK_SNOOZE_SECS: i64 = 20 * 60;
/// A break suggestion nobody answers goes away after this long.
const BREAK_CARD_SECS: i64 = 2 * 60;
/// How long the "welcome back" card stays up.
const WELCOME_CARD_SECS: i64 = 12;
/// Input this recent means the user is at the computer.
const ACTIVE_IDLE_SECS: i64 = 15;
/// Length of the focus session offered after a break.
pub const NEXT_FOCUS_MINUTES: u32 = 25;

/// What the card shows. Serialized for the nudge window as `{ "kind": ..., ... }`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Nudge {
    /// Time on distracting apps or sites. `focus_label` is set during a focus session.
    #[serde(rename_all = "camelCase")]
    Distracted {
        app: String,
        secs: i64,
        focus_label: Option<String>,
    },
    /// A long session without a break.
    #[serde(rename_all = "camelCase")]
    BreakDue {
        worked_secs: i64,
        break_minutes: u32,
    },
    /// The focus timer reached its target.
    #[serde(rename_all = "camelCase")]
    FocusDone {
        label: String,
        minutes: i64,
        break_minutes: u32,
    },
    /// A break ran its course and the user is back; tracking has resumed.
    #[serde(rename_all = "camelCase")]
    BreakOver { break_secs: i64 },
}

/// A button on the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Answer {
    /// "Thanks for the nudge", "Not now", "Keep going", "Got it".
    Dismiss,
    /// "Yes, it's work": stop asking about this app or site for a while.
    ItsWork,
    /// Start the suggested break.
    TakeBreak,
    /// Start a focus session.
    StartFocus,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Show(Nudge),
    Hide,
    StartBreak(u32),
    StartFocus(u32),
    EndBreak,
}

/// A running focus timer or break.
#[derive(Debug, Clone, Copy)]
pub struct Timer<'a> {
    pub id: i64,
    pub start: i64,
    pub target_minutes: i64,
    pub label: &'a str,
}

impl Timer<'_> {
    fn ends(&self) -> i64 {
        self.start + self.target_minutes * 60
    }
}

/// Everything the coach looks at, sampled every few seconds.
#[derive(Debug, Clone)]
pub struct Snapshot<'a> {
    pub now: i64,
    pub idle_secs: i64,
    /// Tracking paused by the user (not by a break).
    pub paused: bool,
    pub on_break: Option<Timer<'a>>,
    pub focus: Option<Timer<'a>>,
    /// The app or site in front, unless the user is away.
    pub current: Option<(&'a str, Productivity)>,
    /// Start of the current work session.
    pub session_start: Option<i64>,
    /// 0 turns distraction nudges off.
    pub distraction_after_secs: i64,
    /// 0 turns break suggestions off.
    pub break_after_secs: i64,
}

#[derive(Debug)]
struct Stretch {
    app: String,
    since: i64,
    last_seen: i64,
}

#[derive(Debug, Default)]
pub struct Coach {
    showing: Option<(Nudge, i64)>,
    distraction: Option<Stretch>,
    /// Don't repeat a distraction nudge before this time.
    ask_again_at: i64,
    /// Apps the user said are work, and until when.
    work_apps: HashMap<String, i64>,
    break_snoozed_until: i64,
    /// The focus timer whose completion was already announced.
    announced_focus: Option<i64>,
}

/// A break about a fifth as long as the work before it, in 5-minute steps (25 → 5, 50 → 10, 90 → 20).
pub fn suggested_break(work_minutes: i64) -> u32 {
    let m = ((work_minutes as f64 / 5.0 / 5.0).round() * 5.0) as i64;
    m.clamp(5, 30) as u32
}

/// Stint's own windows: looking at a nudge or the dashboard is neither work nor distraction.
fn is_stint(app: &str) -> bool {
    app.eq_ignore_ascii_case("stint")
}

impl Coach {
    pub fn showing(&self) -> Option<&Nudge> {
        self.showing.as_ref().map(|(n, _)| n)
    }

    fn show(&mut self, fx: &mut Vec<Effect>, nudge: Nudge, now: i64) {
        fx.push(Effect::Show(nudge.clone()));
        self.showing = Some((nudge, now));
    }

    fn hide(&mut self, fx: &mut Vec<Effect>) {
        if self.showing.take().is_some() {
            fx.push(Effect::Hide);
        }
    }

    fn showing_kind(&self, f: fn(&Nudge) -> bool) -> bool {
        self.showing.as_ref().is_some_and(|(n, _)| f(n))
    }

    /// Look at the current state and decide what the card should show.
    pub fn observe(&mut self, s: &Snapshot<'_>) -> Vec<Effect> {
        let mut fx = Vec::new();
        self.work_apps.retain(|_, until| *until > s.now);

        // On a break: once its time is up and the user is back, end it.
        // Otherwise a forgotten break would keep tracking paused all day.
        if let Some(b) = s.on_break {
            self.distraction = None;
            if s.now >= b.ends() && s.idle_secs < ACTIVE_IDLE_SECS {
                fx.push(Effect::EndBreak);
                self.show(
                    &mut fx,
                    Nudge::BreakOver {
                        break_secs: s.now - b.start,
                    },
                    s.now,
                );
            } else {
                self.hide(&mut fx);
            }
            return fx;
        }
        if let Some((Nudge::BreakOver { .. }, at)) = &self.showing {
            if s.now - at < WELCOME_CARD_SECS {
                return fx;
            }
            self.hide(&mut fx);
        }
        if s.paused {
            self.distraction = None;
            self.hide(&mut fx);
            return fx;
        }

        // The focus timer reached its target.
        if let Some(f) = s.focus {
            if s.now >= f.ends() && self.announced_focus != Some(f.id) {
                self.announced_focus = Some(f.id);
                let nudge = Nudge::FocusDone {
                    label: f.label.to_string(),
                    minutes: f.target_minutes,
                    break_minutes: suggested_break(f.target_minutes),
                };
                self.show(&mut fx, nudge, s.now);
                return fx;
            }
        }
        if self.showing_kind(|n| matches!(n, Nudge::FocusDone { .. })) {
            if s.focus.is_none() {
                self.hide(&mut fx);
            } else {
                return fx; // waiting for an answer
            }
        }

        if self.observe_distraction(s, &mut fx) {
            return fx;
        }
        self.observe_break(s, &mut fx);
        fx
    }

    /// Returns true while distracted, so nothing else is suggested meanwhile.
    fn observe_distraction(&mut self, s: &Snapshot<'_>, fx: &mut Vec<Effect>) -> bool {
        let current = s.current.filter(|(app, _)| !is_stint(app));
        if s.current.is_some() && current.is_none() {
            // Looking at Stint itself (maybe at this very card): change nothing.
            return self.distraction.is_some();
        }
        let distracting = current
            .filter(|(app, p)| {
                *p == Productivity::Distracting && !self.work_apps.contains_key(*app)
            })
            .map(|(app, _)| app);

        let Some(app) = distracting.filter(|_| s.distraction_after_secs > 0) else {
            if s.distraction_after_secs == 0
                || self
                    .distraction
                    .as_ref()
                    .is_some_and(|d| s.now - d.last_seen > GRACE_SECS)
            {
                self.distraction = None;
                self.ask_again_at = 0;
            }
            // Back to work: the card has done its job.
            if self.showing_kind(|n| matches!(n, Nudge::Distracted { .. })) {
                self.hide(fx);
            }
            return false;
        };

        let stretch = match self.distraction.take() {
            Some(mut d) if s.now - d.last_seen <= GRACE_SECS => {
                d.app = app.to_string();
                d.last_seen = s.now;
                d
            }
            _ => {
                self.ask_again_at = 0;
                Stretch {
                    app: app.to_string(),
                    since: s.now,
                    last_seen: s.now,
                }
            }
        };
        let secs = s.now - stretch.since;
        self.distraction = Some(stretch);

        if secs >= s.distraction_after_secs && s.now >= self.ask_again_at {
            let replace = match &self.showing {
                None => true,
                // Moved from one distraction to another: update the card.
                Some((Nudge::Distracted { app: shown, .. }, _)) => shown != app,
                // A break suggestion can wait.
                Some((Nudge::BreakDue { .. }, _)) => true,
                Some(_) => false,
            };
            if replace {
                let nudge = Nudge::Distracted {
                    app: app.to_string(),
                    secs,
                    focus_label: s.focus.map(|f| f.label.to_string()),
                };
                self.show(fx, nudge, s.now);
            }
        }
        true
    }

    fn observe_break(&mut self, s: &Snapshot<'_>, fx: &mut Vec<Effect>) {
        let worked = s.session_start.map(|start| s.now - start);
        if let Some((Nudge::BreakDue { .. }, at)) = &self.showing {
            // Unanswered for a while, or the user stepped away anyway.
            if s.now - at >= BREAK_CARD_SECS || worked.is_none() || s.focus.is_some() {
                self.break_snoozed_until = s.now + BREAK_SNOOZE_SECS;
                self.hide(fx);
            }
            return;
        }
        // Don't interrupt a focus timer: its end is the natural break point.
        if s.break_after_secs == 0 || s.focus.is_some() || s.current.is_none() {
            return;
        }
        if let Some(worked) = worked {
            if worked >= s.break_after_secs
                && s.now >= self.break_snoozed_until
                && self.showing.is_none()
            {
                let nudge = Nudge::BreakDue {
                    worked_secs: worked,
                    break_minutes: suggested_break(s.break_after_secs / 60),
                };
                self.show(fx, nudge, s.now);
            }
        }
    }

    /// A button on the card was clicked. `until` is when "Yes, it's work"
    /// should expire (the UI sends the next local midnight).
    pub fn answer(&mut self, answer: Answer, now: i64, until: Option<i64>) -> Vec<Effect> {
        let Some((nudge, _)) = self.showing.take() else {
            return Vec::new();
        };
        let mut fx = vec![Effect::Hide];
        match (nudge, answer) {
            (Nudge::Distracted { app, .. }, Answer::ItsWork) => {
                let until = until
                    .filter(|u| *u > now && *u <= now + MAX_ALLOW_SECS)
                    .unwrap_or(now + DEFAULT_ALLOW_SECS);
                self.work_apps.insert(app, until);
                self.distraction = None;
            }
            (Nudge::Distracted { .. }, _) => self.ask_again_at = now + ASK_AGAIN_SECS,
            (Nudge::BreakDue { break_minutes, .. }, Answer::TakeBreak)
            | (Nudge::FocusDone { break_minutes, .. }, Answer::TakeBreak) => {
                fx.push(Effect::StartBreak(break_minutes));
            }
            (Nudge::BreakDue { .. }, _) => self.break_snoozed_until = now + BREAK_SNOOZE_SECS,
            (Nudge::BreakOver { .. }, Answer::StartFocus) => {
                fx.push(Effect::StartFocus(NEXT_FOCUS_MINUTES));
            }
            (Nudge::FocusDone { .. } | Nudge::BreakOver { .. }, _) => {}
        }
        fx
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Productivity::*;

    const M: i64 = 60;

    fn snap(now: i64, current: Option<(&str, Productivity)>) -> Snapshot<'_> {
        Snapshot {
            now,
            idle_secs: 0,
            paused: false,
            on_break: None,
            focus: None,
            current,
            session_start: Some(0),
            distraction_after_secs: 3 * M,
            break_after_secs: 0,
        }
    }

    fn shown(fx: &[Effect]) -> Option<&Nudge> {
        fx.iter().find_map(|e| match e {
            Effect::Show(n) => Some(n),
            _ => None,
        })
    }

    /// Observe every 5 s from `from` to `to` (inclusive), like the watcher does.
    fn run(
        c: &mut Coach,
        from: i64,
        to: i64,
        current: Option<(&str, Productivity)>,
    ) -> Vec<Effect> {
        let mut fx = Vec::new();
        for t in (from..=to).step_by(5) {
            fx.extend(c.observe(&snap(t, current)));
        }
        fx
    }

    #[test]
    fn nudges_after_three_minutes_of_distraction() {
        let mut c = Coach::default();
        let yt = Some(("YouTube", Distracting));
        assert!(run(&mut c, 0, 3 * M - 5, yt).is_empty());
        let fx = c.observe(&snap(3 * M, yt));
        assert_eq!(
            shown(&fx),
            Some(&Nudge::Distracted {
                app: "YouTube".into(),
                secs: 3 * M,
                focus_label: None
            })
        );
        // Still there: the card stays up, it isn't shown again.
        assert!(run(&mut c, 3 * M + 5, 5 * M, yt).is_empty());
        assert!(c.showing().is_some());
    }

    #[test]
    fn dismissing_asks_again_a_minute_later() {
        let mut c = Coach::default();
        let fb = Some(("Facebook", Distracting));
        run(&mut c, 0, 3 * M, fb);
        assert_eq!(c.answer(Answer::Dismiss, 3 * M, None), vec![Effect::Hide]);
        assert!(run(&mut c, 3 * M + 5, 4 * M - 5, fb).is_empty());
        let fx = c.observe(&snap(4 * M, fb));
        assert!(matches!(shown(&fx), Some(Nudge::Distracted { secs, .. }) if *secs == 4 * M));
    }

    #[test]
    fn its_work_silences_that_app_until_the_given_time() {
        let mut c = Coach::default();
        let yt = Some(("YouTube", Distracting));
        let fb = Some(("Facebook", Distracting));
        run(&mut c, 0, 3 * M, yt);
        c.answer(Answer::ItsWork, 3 * M, Some(10 * M));
        assert!(run(&mut c, 3 * M + 5, 9 * M, yt).is_empty());
        // Another distracting site is still noticed.
        assert!(shown(&run(&mut c, 9 * M + 5, 12 * M + 5, fb)).is_some());

        // And YouTube is fair game again once the time is up.
        let mut c = Coach::default();
        run(&mut c, 0, 3 * M, yt);
        c.answer(Answer::ItsWork, 3 * M, Some(10 * M));
        assert!(run(&mut c, 3 * M + 5, 13 * M - 5, yt).is_empty());
        assert!(shown(&c.observe(&snap(13 * M, yt))).is_some());
    }

    #[test]
    fn invalid_expiry_falls_back_to_a_few_hours() {
        let mut c = Coach::default();
        run(&mut c, 0, 3 * M, Some(("YouTube", Distracting)));
        c.answer(Answer::ItsWork, 3 * M, Some(i64::MAX));
        assert_eq!(c.work_apps["YouTube"], 3 * M + DEFAULT_ALLOW_SECS);
    }

    #[test]
    fn going_back_to_work_hides_the_card_and_resets() {
        let mut c = Coach::default();
        let yt = Some(("YouTube", Distracting));
        let code = Some(("Code", Productive));
        run(&mut c, 0, 3 * M, yt);
        assert_eq!(c.observe(&snap(3 * M + 5, code)), vec![Effect::Hide]);
        // A quick look back within the grace period continues the stretch.
        assert!(shown(&c.observe(&snap(3 * M + 20, yt))).is_some());
        // After real work, it starts over.
        run(&mut c, 3 * M + 25, 5 * M, code);
        assert!(run(&mut c, 5 * M + 5, 8 * M, yt).is_empty());
        assert!(shown(&c.observe(&snap(8 * M + 5, yt))).is_some());
    }

    #[test]
    fn hopping_between_distractions_is_one_stretch() {
        let mut c = Coach::default();
        assert!(run(&mut c, 0, 2 * M, Some(("YouTube", Distracting))).is_empty());
        let fx = run(&mut c, 2 * M + 5, 3 * M, Some(("Reddit", Distracting)));
        assert!(matches!(shown(&fx), Some(Nudge::Distracted { app, .. }) if app == "Reddit"));
    }

    #[test]
    fn looking_at_stint_changes_nothing() {
        let mut c = Coach::default();
        run(&mut c, 0, 3 * M, Some(("YouTube", Distracting)));
        // Clicking the card brings Stint to the front; the card must not vanish under the cursor.
        assert!(c
            .observe(&snap(3 * M + 5, Some(("Stint", Neutral))))
            .is_empty());
        assert!(c.showing().is_some());
    }

    #[test]
    fn nudges_off_means_no_nudges() {
        let mut c = Coach::default();
        let mut s = snap(0, Some(("YouTube", Distracting)));
        s.distraction_after_secs = 0;
        for t in (0..=20 * M).step_by(5) {
            s.now = t;
            assert!(c.observe(&s).is_empty());
        }
    }

    #[test]
    fn mentions_the_focus_session() {
        let mut c = Coach::default();
        let mut s = snap(0, Some(("YouTube", Distracting)));
        s.focus = Some(Timer {
            id: 1,
            start: 0,
            target_minutes: 50,
            label: "Write proposal",
        });
        let mut fx = Vec::new();
        for t in (0..=3 * M).step_by(5) {
            s.now = t;
            fx.extend(c.observe(&s));
        }
        assert!(matches!(
            shown(&fx),
            Some(Nudge::Distracted { focus_label: Some(l), .. }) if l == "Write proposal"
        ));
    }

    #[test]
    fn suggests_a_break_after_a_long_session() {
        let mut c = Coach::default();
        let code = Some(("Code", Productive));
        let mut s = snap(89 * M, code);
        s.break_after_secs = 90 * M;
        assert!(c.observe(&s).is_empty());
        s.now = 90 * M;
        assert_eq!(
            shown(&c.observe(&s)),
            Some(&Nudge::BreakDue {
                worked_secs: 90 * M,
                break_minutes: 20
            })
        );
        // Taking it starts the break.
        assert_eq!(
            c.answer(Answer::TakeBreak, 90 * M, None),
            vec![Effect::Hide, Effect::StartBreak(20)]
        );
    }

    #[test]
    fn break_suggestion_snoozes_and_times_out() {
        let mut c = Coach::default();
        let code = Some(("Code", Productive));
        let mut s = snap(90 * M, code);
        s.break_after_secs = 90 * M;
        c.observe(&s);
        c.answer(Answer::Dismiss, 90 * M, None);
        s.now = 100 * M;
        assert!(c.observe(&s).is_empty());
        s.now = 110 * M;
        assert!(shown(&c.observe(&s)).is_some());
        // Left unanswered, it goes away by itself.
        s.now = 112 * M;
        assert_eq!(c.observe(&s), vec![Effect::Hide]);
        s.now = 120 * M;
        assert!(c.observe(&s).is_empty());
    }

    #[test]
    fn no_break_suggestion_during_a_focus_timer() {
        let mut c = Coach::default();
        let mut s = snap(120 * M, Some(("Code", Productive)));
        s.break_after_secs = 90 * M;
        s.focus = Some(Timer {
            id: 1,
            start: 100 * M,
            target_minutes: 50,
            label: "",
        });
        assert!(c.observe(&s).is_empty());
    }

    #[test]
    fn announces_the_end_of_a_focus_timer_once() {
        let mut c = Coach::default();
        let focus = Timer {
            id: 7,
            start: 0,
            target_minutes: 50,
            label: "Deep work",
        };
        let mut s = snap(49 * M, Some(("Code", Productive)));
        s.focus = Some(focus);
        assert!(c.observe(&s).is_empty());
        s.now = 50 * M;
        assert_eq!(
            shown(&c.observe(&s)),
            Some(&Nudge::FocusDone {
                label: "Deep work".into(),
                minutes: 50,
                break_minutes: 10
            })
        );
        assert_eq!(c.answer(Answer::Dismiss, 50 * M, None), vec![Effect::Hide]);
        s.now = 55 * M;
        assert!(c.observe(&s).is_empty());
    }

    #[test]
    fn ending_the_timer_elsewhere_hides_its_card() {
        let mut c = Coach::default();
        let mut s = snap(25 * M, Some(("Code", Productive)));
        s.focus = Some(Timer {
            id: 1,
            start: 0,
            target_minutes: 25,
            label: "",
        });
        c.observe(&s);
        s.focus = None;
        s.now += 5;
        assert_eq!(c.observe(&s), vec![Effect::Hide]);
    }

    #[test]
    fn ends_a_finished_break_when_the_user_is_back() {
        let mut c = Coach::default();
        let brk = Timer {
            id: 1,
            start: 0,
            target_minutes: 10,
            label: "",
        };
        let mut s = snap(5 * M, None);
        s.on_break = Some(brk);
        s.session_start = None;
        s.idle_secs = 0;
        // Before the break is up: nothing, even if active.
        assert!(c.observe(&s).is_empty());
        // Up, but nobody at the keyboard yet.
        s.now = 11 * M;
        s.idle_secs = 6 * M;
        assert!(c.observe(&s).is_empty());
        // Back.
        s.now = 17 * M;
        s.idle_secs = 2;
        assert_eq!(
            c.observe(&s),
            vec![
                Effect::EndBreak,
                Effect::Show(Nudge::BreakOver { break_secs: 17 * M })
            ]
        );
        // The welcome card can start a focus session.
        assert_eq!(
            c.answer(Answer::StartFocus, 17 * M, None),
            vec![Effect::Hide, Effect::StartFocus(NEXT_FOCUS_MINUTES)]
        );
    }

    #[test]
    fn welcome_card_goes_away_by_itself() {
        let mut c = Coach::default();
        let mut s = snap(10 * M, None);
        s.on_break = Some(Timer {
            id: 1,
            start: 0,
            target_minutes: 10,
            label: "",
        });
        c.observe(&s);
        s.on_break = None;
        s.now += 5;
        assert!(c.observe(&s).is_empty());
        s.now += WELCOME_CARD_SECS;
        assert_eq!(c.observe(&s), vec![Effect::Hide]);
    }

    #[test]
    fn pausing_hides_everything() {
        let mut c = Coach::default();
        let yt = Some(("YouTube", Distracting));
        run(&mut c, 0, 3 * M, yt);
        let mut s = snap(3 * M + 5, yt);
        s.paused = true;
        assert_eq!(c.observe(&s), vec![Effect::Hide]);
    }

    #[test]
    fn answers_without_a_card_do_nothing() {
        let mut c = Coach::default();
        assert!(c.answer(Answer::TakeBreak, 0, None).is_empty());
    }

    #[test]
    fn break_lengths() {
        assert_eq!(suggested_break(25), 5);
        assert_eq!(suggested_break(50), 10);
        assert_eq!(suggested_break(90), 20);
        assert_eq!(suggested_break(5), 5);
        assert_eq!(suggested_break(480), 30);
    }
}
