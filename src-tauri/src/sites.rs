//! Recognizes well-known websites from a browser's window title, so time in a
//! browser is split into "YouTube", "GitHub", "Facebook" and so on instead of
//! one big "Google Chrome".
//!
//! The title is only inspected in memory. What gets stored is the site's name
//! from the fixed list below, never the title itself (titles are stored only if
//! the user turns on "Record window titles").

use crate::categories;

pub struct Site {
    /// Stored as the activity's app name.
    pub name: &'static str,
    pub category: &'static str,
    /// Lowercase title segments that identify the site, e.g. the "YouTube" in
    /// "Some video - YouTube - Google Chrome".
    matches: &'static [&'static str],
}

const fn site(
    name: &'static str,
    category: &'static str,
    matches: &'static [&'static str],
) -> Site {
    Site {
        name,
        category,
        matches,
    }
}

pub const SITES: &[Site] = &[
    // Distracting
    site("YouTube", "Entertainment", &["youtube", "youtube music"]),
    site("Netflix", "Entertainment", &["netflix"]),
    site("Twitch", "Entertainment", &["twitch"]),
    site(
        "Prime Video",
        "Entertainment",
        &["prime video", "amazon prime video"],
    ),
    site("Disney+", "Entertainment", &["disney+"]),
    site("Hulu", "Entertainment", &["hulu"]),
    site("Facebook", "Social Media", &["facebook"]),
    site(
        "Instagram",
        "Social Media",
        &["instagram", "instagram photos and videos"],
    ),
    site("X (Twitter)", "Social Media", &["x", "twitter"]),
    site("Reddit", "Social Media", &["reddit"]),
    site("TikTok", "Social Media", &["tiktok"]),
    site("LinkedIn", "Social Media", &["linkedin"]),
    site("Pinterest", "Social Media", &["pinterest"]),
    site("Hacker News", "Social Media", &["hacker news"]),
    // Productive
    site("GitHub", "Coding", &["github"]),
    site("GitLab", "Coding", &["gitlab"]),
    site("Stack Overflow", "Coding", &["stack overflow"]),
    site("Jira", "Coding", &["jira"]),
    site("Linear", "Coding", &["linear"]),
    site("ChatGPT", "Research", &["chatgpt"]),
    site("Claude", "Research", &["claude"]),
    site("Wikipedia", "Research", &["wikipedia"]),
    site("Google Docs", "Writing", &["google docs"]),
    site("Google Sheets", "Writing", &["google sheets"]),
    site("Google Slides", "Writing", &["google slides"]),
    site("Figma", "Design", &["figma"]),
    site("Google Meet", "Meetings", &["meet", "google meet"]),
    // Neutral
    site("Gmail", "Communication", &["gmail"]),
    site("Outlook", "Communication", &["outlook"]),
    site("Slack", "Communication", &["slack"]),
    site("Discord", "Communication", &["discord"]),
    site("WhatsApp", "Communication", &["whatsapp"]),
];

/// Category of a recognized site, looked up by its stored name.
pub fn category_of(name: &str) -> Option<&'static str> {
    SITES
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case(name))
        .map(|s| s.category)
}

/// The site shown in a browser window, if it's one we know.
pub fn detect(app: &str, title: &str) -> Option<&'static str> {
    if title.is_empty() || !categories::is_browser(app) {
        return None;
    }
    let lower = title.to_lowercase();
    // The site name usually comes last ("Video - YouTube - Google Chrome"),
    // so the last matching segment wins.
    let mut found = None;
    for seg in segments(&lower) {
        if let Some(s) = SITES.iter().find(|s| s.matches.contains(&seg)) {
            found = Some(s.name);
        } else if is_subreddit(seg) {
            found = Some("Reddit");
        }
    }
    found
}

const SEPARATORS: [&str; 8] = [" - ", " — ", " – ", " | ", " / ", " · ", " • ", " : "];

/// Title pieces between separators, trimmed of notification counts like "(3) "
/// and Edge's " and 2 more pages".
fn segments(title: &str) -> Vec<&str> {
    let mut parts = vec![title];
    for sep in SEPARATORS {
        parts = parts.into_iter().flat_map(|p| p.split(sep)).collect();
    }
    parts.into_iter().map(clean_segment).collect()
}

fn clean_segment(seg: &str) -> &str {
    let mut s = seg.trim_matches(|c: char| c.is_whitespace() || c == '\u{200b}');
    // "(3) Facebook", "(99+) Facebook"
    if let Some(rest) = s.strip_prefix('(') {
        if let Some((count, after)) = rest.split_once(')') {
            if !count.is_empty()
                && count
                    .trim_end_matches('+')
                    .chars()
                    .all(|c| c.is_ascii_digit())
            {
                s = after.trim_start();
            }
        }
    }
    // Edge: "Home / X and 2 more pages"
    if let Some(i) = s.rfind(" and ") {
        let tail = &s[i + 5..];
        let more = tail.split_once(' ').is_some_and(|(n, rest)| {
            n.chars().all(|c| c.is_ascii_digit()) && rest.starts_with("more page")
        });
        if more {
            s = s[..i].trim_end();
        }
    }
    s
}

/// "r/rust", as in a Reddit post title "Some post : r/rust".
fn is_subreddit(seg: &str) -> bool {
    seg.strip_prefix("r/").is_some_and(|name| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHROME: &str = "Google Chrome";

    #[test]
    fn recognizes_common_titles() {
        let cases = [
            (
                "(12) Lo-fi beats to study to - YouTube - Google Chrome",
                Some("YouTube"),
            ),
            ("(3) Facebook - Google Chrome", Some("Facebook")),
            ("(99+) Facebook", Some("Facebook")),
            ("Some Group | Facebook - Google Chrome", Some("Facebook")),
            ("(2) Home / X - Google Chrome", Some("X (Twitter)")),
            (
                "Why is my borrow checker angry? : r/rust - Google Chrome",
                Some("Reddit"),
            ),
            (
                "Reddit - Dive into anything - Google Chrome",
                Some("Reddit"),
            ),
            ("(3) Feed | LinkedIn - Google Chrome", Some("LinkedIn")),
            (
                "Issues · tauri-apps/tauri · GitHub - Google Chrome",
                Some("GitHub"),
            ),
            (
                "rust - How do I split a string? - Stack Overflow - Google Chrome",
                Some("Stack Overflow"),
            ),
            (
                "Project plan - Google Docs - Google Chrome",
                Some("Google Docs"),
            ),
            (
                "Inbox (4) - me@example.com - Gmail - Google Chrome",
                Some("Gmail"),
            ),
            ("Meet - abc-defg-hij - Google Chrome", Some("Google Meet")),
            ("New Tab - Google Chrome", None),
            ("Rust Programming Language - Google Chrome", None),
            ("", None),
        ];
        for (title, want) in cases {
            assert_eq!(detect(CHROME, title), want, "{title}");
        }
    }

    #[test]
    fn handles_other_browsers() {
        assert_eq!(
            detect("Firefox", "Some video - YouTube — Mozilla Firefox"),
            Some("YouTube")
        );
        assert_eq!(
            detect(
                "Microsoft Edge",
                "Home / X and 2 more pages - Personal - Microsoft\u{200b} Edge"
            ),
            Some("X (Twitter)")
        );
    }

    #[test]
    fn last_match_wins() {
        // A YouTube video called "GitHub" is still YouTube.
        assert_eq!(
            detect(CHROME, "GitHub - YouTube - Google Chrome"),
            Some("YouTube")
        );
    }

    #[test]
    fn only_in_browsers() {
        assert_eq!(detect("Code", "notes - YouTube - Visual Studio Code"), None);
        assert_eq!(detect("Slack", "general - Facebook"), None);
    }

    #[test]
    fn sites_have_valid_categories_and_resolve() {
        for s in SITES {
            assert!(categories::is_valid(s.category), "{}", s.name);
            assert_eq!(categories::guess(s.name), s.category, "{}", s.name);
        }
    }
}
