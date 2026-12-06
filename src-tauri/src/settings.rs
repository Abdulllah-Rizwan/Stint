use serde::{Deserialize, Serialize};

/// User-configurable settings. Persisted as JSON in the `settings` table.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Seconds without keyboard/mouse input before the user counts as away.
    pub idle_threshold_secs: u32,
    /// Store window titles (e.g. document or tab names). Off by default for privacy.
    pub capture_titles: bool,
    /// App names that are never recorded (case-insensitive exact match).
    pub excluded_apps: Vec<String>,
    /// Minimum length of an automatically detected focus session.
    pub focus_min_minutes: u32,
    /// Interruptions shorter than this do not end a focus session.
    pub focus_break_tolerance_minutes: u32,
    /// Delete activity older than this many days. 0 keeps everything.
    pub retention_days: u32,
    /// Show the floating session widget (the always-on-top timer circle).
    pub show_widget: bool,
    /// Fade the widget out while a fullscreen app (a video, game or slideshow) is in front.
    pub hide_widget_in_fullscreen: bool,
    /// Recognize well-known sites (YouTube, GitHub, ...) from browser window
    /// titles. Titles are read in memory only; just the site name is stored.
    pub detect_sites: bool,
    /// Minutes on distracting apps and sites before a nudge asks whether it's work. 0 turns nudges off.
    pub distraction_nudge_minutes: u32,
    /// Suggest a break after working this many minutes without one. 0 turns it off.
    pub break_reminder_minutes: u32,
    /// Daily focus time goal, in minutes. 0 means no goal.
    pub daily_focus_goal_minutes: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            idle_threshold_secs: 300,
            capture_titles: false,
            // Lock screens and screen savers are not work.
            excluded_apps: vec![
                "loginwindow".into(),
                "ScreenSaverEngine".into(),
                "LockApp".into(),
            ],
            // Roughly how long it takes to settle into deep work.
            focus_min_minutes: 15,
            focus_break_tolerance_minutes: 5,
            retention_days: 0,
            show_widget: true,
            hide_widget_in_fullscreen: true,
            detect_sites: true,
            distraction_nudge_minutes: 3,
            break_reminder_minutes: 90,
            daily_focus_goal_minutes: 180,
        }
    }
}

pub const MAX_APP_NAME_LEN: usize = 128;
const MAX_EXCLUDED: usize = 200;

impl Settings {
    /// Reject out-of-range values coming from the UI.
    pub fn validate(&self) -> Result<(), String> {
        if !(30..=3600).contains(&self.idle_threshold_secs) {
            return Err("Idle threshold must be between 30 seconds and 60 minutes".into());
        }
        if !(5..=240).contains(&self.focus_min_minutes) {
            return Err("Minimum focus length must be between 5 and 240 minutes".into());
        }
        if !(1..=30).contains(&self.focus_break_tolerance_minutes) {
            return Err("Break tolerance must be between 1 and 30 minutes".into());
        }
        if self.distraction_nudge_minutes > 60 {
            return Err("Distraction nudges must come within 60 minutes".into());
        }
        if self.break_reminder_minutes != 0 && !(15..=240).contains(&self.break_reminder_minutes) {
            return Err("Break reminders must be between 15 and 240 minutes".into());
        }
        if self.daily_focus_goal_minutes > 720 {
            return Err("The daily focus goal must be at most 12 hours".into());
        }
        if self.retention_days > 3650 {
            return Err("Retention must be at most 3650 days".into());
        }
        if self.excluded_apps.len() > MAX_EXCLUDED {
            return Err(format!("At most {MAX_EXCLUDED} excluded apps are allowed"));
        }
        Ok(())
    }

    /// Trim, de-duplicate and cap the excluded app list.
    pub fn normalized(mut self) -> Self {
        let mut seen = std::collections::HashSet::new();
        self.excluded_apps = self
            .excluded_apps
            .into_iter()
            .map(|s| clean_text(&s, MAX_APP_NAME_LEN))
            .filter(|s| !s.is_empty() && seen.insert(s.to_lowercase()))
            .take(MAX_EXCLUDED)
            .collect();
        self
    }

    pub fn is_excluded(&self, app: &str) -> bool {
        self.excluded_apps
            .iter()
            .any(|e| e.eq_ignore_ascii_case(app))
    }
}

/// Remove control characters, trim, and cap length (by characters, not bytes).
pub fn clean_text(s: &str, max_chars: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(max_chars)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        assert!(Settings::default().validate().is_ok());
    }

    #[test]
    fn settings_saved_before_the_widget_existed_show_it() {
        let s: Settings = serde_json::from_str(r#"{"captureTitles":true}"#).unwrap();
        assert!(s.show_widget);
        assert!(s.capture_titles);
    }

    #[test]
    fn settings_saved_before_coaching_existed_get_defaults() {
        let s: Settings =
            serde_json::from_str(r#"{"focusMinMinutes":25,"showWidget":false}"#).unwrap();
        // Stored values are kept...
        assert_eq!(s.focus_min_minutes, 25);
        assert!(!s.show_widget);
        // ...and new ones start at their defaults.
        assert!(s.hide_widget_in_fullscreen && s.detect_sites);
        assert_eq!(s.distraction_nudge_minutes, 3);
        assert_eq!(s.break_reminder_minutes, 90);
        assert!(s.validate().is_ok());
    }

    #[test]
    fn coaching_ranges() {
        let ok = |f: fn(&mut Settings)| {
            let mut s = Settings::default();
            f(&mut s);
            s.validate().is_ok()
        };
        assert!(ok(|s| s.distraction_nudge_minutes = 0));
        assert!(ok(|s| s.break_reminder_minutes = 0));
        assert!(ok(|s| s.daily_focus_goal_minutes = 0));
        assert!(!ok(|s| s.break_reminder_minutes = 5));
        assert!(!ok(|s| s.distraction_nudge_minutes = 61));
        assert!(!ok(|s| s.daily_focus_goal_minutes = 721));
    }

    #[test]
    fn rejects_out_of_range() {
        let s = Settings {
            idle_threshold_secs: 1,
            ..Default::default()
        };
        assert!(s.validate().is_err());
    }

    #[test]
    fn normalizes_exclusions() {
        let s = Settings {
            excluded_apps: vec![
                " Slack ".into(),
                "slack".into(),
                "".into(),
                "a\u{0007}b".into(),
            ],
            ..Default::default()
        }
        .normalized();
        assert_eq!(s.excluded_apps, vec!["Slack".to_string(), "ab".to_string()]);
        assert!(s.is_excluded("SLACK"));
    }
}
