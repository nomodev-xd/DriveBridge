#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod accent;
mod badges;
mod commands;
mod config;
mod core;
mod ignore;
mod mount;
mod rclone;
mod scan;
mod skiplist;
mod sync;
mod update;
mod web;

use crate::{
    commands::PauseItem,
    config::Config,
    core::{lock, Core, Runtime},
    sync::Message,
};
use std::{
    fs,
    sync::{mpsc, Arc, Mutex},
    thread,
    time::Duration,
};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, Wry,
};
use tauri_plugin_autostart::ManagerExt;

fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let custom_titlebar = lock(&app.state::<Arc<Core>>().config).custom_titlebar;
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title("DriveBridge")
        .inner_size(900.0, 620.0)
        .min_inner_size(760.0, 520.0)
        .center()
        .decorations(!custom_titlebar)
        .transparent(custom_titlebar && !cfg!(windows))
        .build();
    if let Err(error) = window {
        eprintln!("Cannot open the window: {error}");
    }
}

pub fn rebuild_window(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.destroy();
        }
        for _ in 0..100 {
            if app.get_webview_window("main").is_none() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        show_window(&app);
    });
}

fn reopen_window(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || show_window(&app));
}

fn quit(app: &AppHandle) {
    let core = Arc::clone(&app.state::<Arc<Core>>());
    thread::spawn(move || {
        sync::stop(&core);
        mount::stop(&core);
        core.auth_process.kill();
        badges::remove();
        core.app.exit(0);
    });
}

fn create_tray(app: &AppHandle, paused: bool) -> tauri::Result<CheckMenuItem<Wry>> {
    let open = MenuItem::with_id(app, "open", "Open DriveBridge", true, None::<&str>)?;
    let sync = MenuItem::with_id(app, "sync", "Sync now", true, None::<&str>)?;
    let pause = CheckMenuItem::with_id(app, "pause", "Pause syncing", true, paused, None::<&str>)?;
    let exit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &sync, &pause, &exit])?;
    let item = pause.clone();
    let mut tray = TrayIconBuilder::new()
        .tooltip("DriveBridge")
        .menu(&menu)
        .on_menu_event(move |app, event| {
            let core = Arc::clone(&app.state::<Arc<Core>>());
            match event.id.as_ref() {
                "open" => reopen_window(app),
                "sync" => core.send(Message::RunAll),
                "pause" => {
                    let paused = item.is_checked().unwrap_or(false);
                    thread::spawn(move || commands::apply_paused(&core, paused));
                }
                "quit" => quit(app),
                _ => {}
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(pause)
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let directory = app.path().app_config_dir()?;
    fs::create_dir_all(&directory)?;
    let settings: Config = config::load(&directory.join("config.json"));
    let history = config::load(&directory.join("history.json"));
    let (sender, receiver) = mpsc::channel();
    let paused = settings.paused;
    let mount_on_start = settings.mount;
    let core = Arc::new(Core {
        app: handle.clone(),
        directory,
        config: Mutex::new(settings),
        history: Mutex::new(history),
        runtime: Mutex::new(Runtime::default()),
        sender,
        sync_process: Default::default(),
        auth_process: Default::default(),
        mount_process: Default::default(),
        skip_list: Default::default(),
        stale: Default::default(),
    });
    core.update_config(|config| {
        if !cfg!(debug_assertions) && !config.autostart_offered {
            config.autostart_offered = handle.autolaunch().enable().is_ok();
        }
    });
    badges::remove();
    app.manage(Arc::clone(&core));
    app.manage(PauseItem(create_tray(&handle, paused)?));

    let worker = Arc::clone(&core);
    thread::spawn(move || sync::run(worker, receiver));
    if update::supported() {
        handle.plugin(tauri_plugin_updater::Builder::new().build())?;
    }
    update::start(Arc::clone(&core));
    if mount_on_start && core.connected() {
        mount::start(core);
    }
    if !std::env::args().any(|argument| argument == "--hidden") {
        show_window(&handle);
    }
    Ok(())
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            reopen_window(app)
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg("--hidden")
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::accent_color,
            commands::connect,
            commands::cancel_connect,
            commands::open_sign_in,
            commands::api_client,
            commands::forget_api_client,
            commands::edit_ignore,
            commands::delete_ignored,
            commands::disconnect,
            commands::refresh_account,
            commands::add_folder,
            commands::update_folder,
            commands::remove_folder,
            commands::set_paused,
            commands::sync_now,
            commands::set_upload_limit,
            commands::set_autostart,
            commands::set_custom_titlebar,
            commands::set_animations,
            commands::set_mounted,
            commands::set_updates,
            commands::install_update,
            commands::contributors,
            commands::open_link,
            commands::open_mount,
            commands::open_drive,
        ])
        .build(tauri::generate_context!())
        .expect("Cannot start DriveBridge");
    app.run(|app, event| match event {
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        RunEvent::Exit => {
            lock(&app.state::<Arc<Core>>().runtime).badges.clear();
            badges::remove();
        }
        _ => {}
    });
}
