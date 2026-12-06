mod categories;
mod coach;
mod commands;
mod control;
mod db;
mod export;
mod fullscreen;
mod nudge;
mod settings;
mod sites;
mod status;
mod summary;
mod tracker;
mod widget;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, WindowEvent, Wry};

pub struct AppState {
    pub db: Arc<Mutex<rusqlite::Connection>>,
    pub tracker: Arc<tracker::Shared>,
    tray_items: Mutex<Option<TrayItems>>,
    /// Last known widget position (physical pixels), saved shortly after it stops moving.
    widget_pos: Mutex<Option<(i32, i32)>>,
    widget_save_pending: AtomicBool,
    /// A fullscreen app is in front and the widget has stepped aside.
    pub fullscreen: AtomicBool,
    pub coach: Mutex<coach::Coach>,
}

/// Tray menu items whose labels follow the app state.
struct TrayItems {
    pause: MenuItem<Wry>,
    widget: MenuItem<Wry>,
}

/// Lock a mutex, recovering from poisoning (a panicked tick must not brick the app).
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Owner-only permissions on Unix (Windows: per-user AppData ACLs already apply).
fn restrict(path: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
    }
    #[cfg(not(unix))]
    let _ = (path, mode);
}

pub fn write_private_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    use std::io::Write;
    opts.open(path)?.write_all(bytes)
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Handles every menu event: the tray menu and the session widget menu share ids.
/// (Tauri delivers each menu event to every global listener, so there is exactly one.)
fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    let id = event.id().as_ref();
    let result = match id {
        "open" => {
            show_main(app);
            Ok(())
        }
        "pause" => control::toggle_paused(app),
        "end-focus" => control::stop_focus(app),
        "end-break" => control::end_break(app),
        "hide-widget" => widget::set_visible(app, false),
        "toggle-widget" => {
            let shown = app.state::<AppState>().tracker.settings().show_widget;
            widget::set_visible(app, !shown)
        }
        "quit" => {
            app.exit(0);
            Ok(())
        }
        _ => {
            if let Some(m) = id.strip_prefix("focus:").and_then(|m| m.parse().ok()) {
                control::start_focus(app, "", m).map(drop)
            } else if let Some(m) = id.strip_prefix("break:").and_then(|m| m.parse().ok()) {
                control::start_break(app, m).map(drop)
            } else {
                Ok(())
            }
        }
    };
    if let Err(e) = result {
        eprintln!("stint: menu action {id} failed: {e}");
    }
}

fn build_tray(app: &tauri::App) -> tauri::Result<TrayItems> {
    let open = MenuItem::with_id(app, "open", "Open Stint", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Pause tracking", true, None::<&str>)?;
    let widget = MenuItem::with_id(
        app,
        "toggle-widget",
        "Hide session widget",
        true,
        None::<&str>,
    )?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Stint", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &pause, &widget, &sep, &quit])?;

    let mut builder = TrayIconBuilder::with_id("main")
        .menu(&menu)
        .tooltip("Stint")
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(TrayItems { pause, widget })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must be first: a second launch just focuses the running instance,
        // so two trackers never write to the same database.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app)
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            restrict(&dir, 0o700);
            let db_path = dir.join("stint.sqlite3");
            let conn = db::open(&db_path)?;
            restrict(&db_path, 0o600);

            let settings = db::load_settings(&conn)?;
            db::apply_retention(&conn, settings.retention_days, tracker::unix_now())?;
            // A break survives restarts, and tracking stays paused until it ends.
            let on_break = db::active_break(&conn)?.is_some();

            let db = Arc::new(Mutex::new(conn));
            let shared = Arc::new(tracker::Shared::new(settings));
            shared.paused.store(on_break, Ordering::SeqCst);
            tracker::spawn(db.clone(), shared.clone());
            app.manage(AppState {
                db,
                tracker: shared,
                tray_items: Mutex::new(None),
                widget_pos: Mutex::new(None),
                widget_save_pending: AtomicBool::new(false),
                fullscreen: AtomicBool::new(false),
                coach: Mutex::default(),
            });

            app.on_menu_event(on_menu_event);
            let items = build_tray(app)?;
            *lock(&app.state::<AppState>().tray_items) = Some(items);
            widget::create(app.handle())?;
            nudge::create(app.handle())?;
            nudge::spawn_watcher(app.handle().clone());
            control::notify(app.handle());

            if !std::env::args().any(|a| a == "--minimized") {
                show_main(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            let is_widget = window.label() == widget::LABEL;
            match event {
                // Closing a window keeps tracking in the tray; quit from the tray menu.
                // (The nudge card never closes; it only goes blank.)
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    if is_widget {
                        let _ = widget::set_visible(window.app_handle(), false);
                    } else if window.label() != nudge::LABEL {
                        let _ = window.hide();
                    }
                }
                WindowEvent::Moved(pos) if is_widget => widget::moved(window.app_handle(), *pos),
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_summary,
            commands::get_interval_totals,
            commands::get_status,
            commands::set_paused,
            commands::start_focus,
            commands::stop_focus,
            commands::start_break,
            commands::end_break,
            commands::widget_menu,
            commands::widget_drag,
            commands::nudge_current,
            commands::nudge_answer,
            commands::open_main,
            commands::get_settings,
            commands::save_settings,
            commands::clear_titles,
            commands::list_categories,
            commands::set_app_category,
            commands::export_data,
            commands::delete_all_data,
            commands::get_autostart,
            commands::set_autostart,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Stint")
        .run(|app, event| match event {
            RunEvent::Exit => {
                widget::save_position(app);
                let state = app.state::<AppState>();
                state.tracker.close(&state.db);
            }
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => show_main(app),
            _ => {}
        });
}
