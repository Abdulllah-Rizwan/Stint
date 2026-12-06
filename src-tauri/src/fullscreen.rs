//! Is a fullscreen app (a video, a game, a slideshow) in front? The session
//! widget fades out while one is, so it never sits on top of a movie.

use tauri::{AppHandle, Runtime};

/// Windows keeps track of this itself (it's how it holds back notifications
/// during presentations and games), so ask the shell rather than guess from
/// window sizes. Unlike a size check, this never mistakes a maximized window
/// for a fullscreen one, even with an auto-hiding taskbar.
#[cfg(windows)]
pub fn active<R: Runtime>(_app: &AppHandle<R>) -> bool {
    use windows_sys::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE,
        QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    let mut state = 0;
    // SAFETY: the call only writes the state through the pointer, which is valid for the call.
    let hr = unsafe { SHQueryUserNotificationState(&mut state) };
    hr >= 0
        && matches!(
            state,
            QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE
        )
}

/// Elsewhere, a fullscreen window is one exactly the size of a monitor.
/// (Maximized windows leave the menu bar or panels visible, so they don't match.)
#[cfg(not(windows))]
pub fn active<R: Runtime>(app: &AppHandle<R>) -> bool {
    let Ok(w) = active_win_pos_rs::get_active_window() else {
        return false;
    };
    // Desktop windows cover the whole screen but have no title.
    if w.title.trim().is_empty() || w.title == "Desktop" {
        return false;
    }
    let monitors: Vec<Screen> = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| Screen {
            x: f64::from(m.position().x),
            y: f64::from(m.position().y),
            width: f64::from(m.size().width),
            height: f64::from(m.size().height),
            scale: m.scale_factor(),
        })
        .collect();
    let p = &w.position;
    covers_a_screen((p.x, p.y, p.width, p.height), &monitors)
}

/// A monitor's bounds in physical pixels.
#[cfg_attr(windows, allow(dead_code))]
#[derive(Debug, Clone, Copy)]
pub struct Screen {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
}

/// Whether a window `(x, y, width, height)` exactly covers one of the screens.
/// Window bounds are physical pixels on Linux but points on macOS, so both are tried.
#[cfg_attr(windows, allow(dead_code))]
pub fn covers_a_screen(win: (f64, f64, f64, f64), screens: &[Screen]) -> bool {
    const TOLERANCE: f64 = 2.0;
    let near = |a: f64, b: f64| (a - b).abs() <= TOLERANCE;
    let (x, y, w, h) = win;
    screens.iter().any(|s| {
        [1.0, s.scale].iter().any(|&k| {
            near(x, s.x / k) && near(y, s.y / k) && near(w, s.width / k) && near(h, s.height / k)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: Screen = Screen {
        x: 0.0,
        y: 0.0,
        width: 2880.0,
        height: 1800.0,
        scale: 2.0,
    };
    const SIDE: Screen = Screen {
        x: 2880.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
        scale: 1.0,
    };

    #[test]
    fn detects_fullscreen_windows() {
        let screens = [MAIN, SIDE];
        // macOS reports points: a fullscreen video on the Retina screen.
        assert!(covers_a_screen((0.0, 0.0, 1440.0, 900.0), &screens));
        // Physical pixels, on the second monitor.
        assert!(covers_a_screen((2880.0, 0.0, 1920.0, 1080.0), &screens));
    }

    #[test]
    fn ignores_other_windows() {
        let screens = [MAIN, SIDE];
        // Maximized below the menu bar.
        assert!(!covers_a_screen((0.0, 25.0, 1440.0, 875.0), &screens));
        // An ordinary window.
        assert!(!covers_a_screen((100.0, 100.0, 800.0, 600.0), &screens));
        assert!(!covers_a_screen((0.0, 0.0, 1440.0, 900.0), &[]));
    }
}
