use crate::{
    accent,
    core::{folder_path, lock, Core, MountState, Status},
    mount,
    rclone::{self, ApiClient},
    skiplist,
    sync::{self, Message},
    update,
    web::{self, Contributor},
};
use std::{fs, path::Path, sync::Arc};
use tauri::{menu::CheckMenuItem, State, Wry};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

type Shared<'a> = State<'a, Arc<Core>>;

pub struct PauseItem(pub CheckMenuItem<Wry>);

#[tauri::command(async)]
pub fn get_status(core: Shared) -> Status {
    core.status()
}

#[tauri::command(async)]
pub fn accent_color() -> Option<String> {
    accent::color()
}

#[tauri::command(async)]
pub fn connect(core: Shared, client_id: String, client_secret: String) -> Result<(), String> {
    let (client_id, client_secret) = (client_id.trim(), client_secret.trim());
    if client_id.is_empty() != client_secret.is_empty() {
        return Err("Enter both the client ID and the client secret, or leave both empty".into());
    }
    if client_id
        .chars()
        .chain(client_secret.chars())
        .any(char::is_control)
    {
        return Err("The client ID or secret contains invalid characters".into());
    }
    {
        let mut runtime = lock(&core.runtime);
        if runtime.connecting {
            return Err("Sign-in is already in progress".into());
        }
        runtime.connecting = true;
    }
    core.publish();
    let result = rclone::authorize(
        &core.rclone_config(),
        client_id,
        client_secret,
        &core.auth_process,
        |url| {
            lock(&core.runtime).auth_url = Some(url.to_string());
            core.publish();
            let _ = core.app.opener().open_url(url, None::<&str>);
        },
    );
    lock(&core.runtime).auth_url = None;
    let cancelled = !std::mem::replace(&mut lock(&core.runtime).connecting, false);
    if result.is_ok() {
        let _ = fs::remove_file(core.client_config());
        apply_account(&core);
    }
    core.publish();
    if cancelled {
        return Ok(());
    }
    result
}

fn apply_account(core: &Arc<Core>) {
    sync::cancel(core);
    lock(&core.runtime).account = None;
    if lock(&core.config).mount {
        mount::stop(core);
        mount::start(Arc::clone(core));
    }
    core.send(Message::RunAll);
}

#[tauri::command(async)]
pub fn api_client(core: Shared) -> Option<ApiClient> {
    rclone::api_client(&core.client_config())
}

#[tauri::command(async)]
pub fn forget_api_client(core: Shared) {
    let _ = fs::remove_file(core.client_config());
}

#[tauri::command(async)]
pub fn edit_ignore(core: Shared) -> Result<(), String> {
    skiplist::edit(&core)
}

#[tauri::command(async)]
pub fn delete_ignored(core: Shared) -> Result<(), String> {
    skiplist::delete(&core)
}

#[tauri::command(async)]
pub fn open_sign_in(core: Shared) -> Result<(), String> {
    let url = lock(&core.runtime).auth_url.clone();
    let url = url.ok_or("No sign-in is in progress")?;
    core.app
        .opener()
        .open_url(url, None::<&str>)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn cancel_connect(core: Shared) {
    lock(&core.runtime).connecting = false;
    core.auth_process.kill();
    core.publish();
}

#[tauri::command(async)]
pub fn disconnect(core: Shared) -> Result<(), String> {
    mount::stop(&core);
    skiplist::forget(&core);
    if let Some(client) = rclone::api_client(&core.rclone_config()) {
        rclone::save_client(&core.client_config(), &client).map_err(|error| error.to_string())?;
    }
    fs::remove_file(core.rclone_config()).map_err(|error| error.to_string())?;
    sync::cancel(&core);
    core.update_config(|config| {
        config
            .folders
            .iter_mut()
            .for_each(|folder| folder.last_sync = None);
    });
    core.update_history(|history| *history = Default::default());
    lock(&core.runtime).account = None;
    core.send(Message::Reload);
    core.publish();
    Ok(())
}

#[tauri::command(async)]
pub fn refresh_account(core: Shared) -> Result<(), String> {
    if !core.connected() {
        return Ok(());
    }
    let account = rclone::account(&core.rclone_config())?;
    if core.connected() {
        lock(&core.runtime).account = Some(account);
        core.publish();
    }
    Ok(())
}

fn check_new_folder(core: &Core, path: &Path) -> Result<(), String> {
    let path = folder_path(path).ok_or("The home folder and drive roots cannot be synced")?;
    let mounted = lock(&core.runtime).mount_point.clone();
    let drive = dirs::home_dir().map(|home| home.join("GoogleDrive"));
    if [mounted, drive]
        .into_iter()
        .flatten()
        .any(|mount| path.starts_with(&mount) || mount.starts_with(&path))
    {
        return Err("The mounted Google Drive cannot be synced".into());
    }
    if core.directory.starts_with(&path) || path.starts_with(&core.directory) {
        return Err("This folder holds the DriveBridge sign-in and cannot be synced".into());
    }
    let config = lock(&core.config);
    let overlapping = config.folders.iter().find(|folder| {
        let other = folder_path(&folder.path).unwrap_or_else(|| folder.path.clone());
        path.starts_with(&other) || other.starts_with(&path)
    });
    match overlapping {
        Some(folder) => Err(format!("This folder overlaps with {}", folder.name)),
        None => Ok(()),
    }
}

#[tauri::command(async)]
pub fn add_folder(core: Shared) -> Result<(), String> {
    let Some(selected) = core.app.dialog().file().blocking_pick_folder() else {
        return Ok(());
    };
    let path = selected.into_path().map_err(|error| error.to_string())?;
    check_new_folder(&core, &path)?;
    core.update_config(|config| config.add_folder(path));
    core.send(Message::Reload);
    core.publish();
    Ok(())
}

#[tauri::command(async)]
pub fn update_folder(core: Shared, id: u32, enabled: bool, mirror: bool) {
    core.update_config(|config| {
        if let Some(folder) = config.folder_mut(id) {
            folder.enabled = enabled;
            folder.mirror = mirror;
        }
    });
    core.publish();
    sync::cancel_folder(&core, id);
    core.send(Message::Reload);
    core.send(Message::Run(id));
    core.publish();
}

#[tauri::command(async)]
pub fn remove_folder(core: Shared, id: u32, delete_remote: bool) -> Result<(), String> {
    let folder = lock(&core.config)
        .folder(id)
        .cloned()
        .ok_or("Unknown folder")?;
    if delete_remote {
        if !core.connected() {
            return Err("Sign in to delete files from Drive".into());
        }
        update_folder(core.clone(), id, false, folder.mirror);
        purge(&core, &folder.name)?;
    }
    core.update_config(|config| config.folders.retain(|folder| folder.id != id));
    sync::cancel_folder(&core, id);
    core.send(Message::Reload);
    core.publish();
    Ok(())
}

fn purge(core: &Core, name: &str) -> Result<(), String> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') {
        return Err("Refusing to delete this Drive folder".into());
    }
    let output = rclone::command(&core.rclone_config())
        .map_err(|error| error.to_string())?
        .args(["purge", &sync::remote_folder(name)])
        .args(["--retries", "1", "--contimeout", "15s", "--use-json-log"])
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() || output.status.code() == Some(3) {
        return Ok(());
    }
    let log = String::from_utf8_lossy(&output.stderr);
    let reason = log
        .lines()
        .rev()
        .find_map(rclone::error_line)
        .map(|(_, message)| message);
    Err(format!(
        "The folder was turned off but not deleted from Drive. {}",
        reason.unwrap_or_default()
    ))
}

pub fn apply_paused(core: &Core, paused: bool) {
    core.update_config(|config| config.paused = paused);
    if paused {
        sync::cancel(core);
    }
    core.send(Message::Reload);
    core.publish();
}

#[tauri::command(async)]
pub fn set_paused(core: Shared, item: State<PauseItem>, paused: bool) {
    let _ = item.0.set_checked(paused);
    apply_paused(&core, paused);
}

#[tauri::command(async)]
pub fn sync_now(core: Shared) {
    core.send(Message::RunAll);
}

#[tauri::command(async)]
pub fn set_upload_limit(core: Shared, limit: u32) {
    core.update_config(|config| config.upload_limit = limit);
    sync::cancel(&core);
    core.publish();
}

#[tauri::command(async)]
pub fn set_autostart(core: Shared, enabled: bool) -> Result<(), String> {
    let launcher = core.app.autolaunch();
    let result = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    core.publish();
    result.map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn set_custom_titlebar(core: Shared, enabled: bool) {
    core.update_config(|config| config.custom_titlebar = enabled);
    crate::rebuild_window(&core.app);
}

#[tauri::command(async)]
pub fn set_animations(core: Shared, enabled: bool) {
    core.update_config(|config| config.animations = enabled);
    core.publish();
}

#[tauri::command(async)]
pub fn set_updates(core: Shared, enabled: bool) {
    core.update_config(|config| config.updates = enabled);
    if enabled {
        update::check_now(Arc::clone(&core));
    } else {
        lock(&core.runtime).update = None;
    }
    core.publish();
}

#[tauri::command(async)]
pub fn install_update(core: Shared) {
    update::install(Arc::clone(&core));
}

#[tauri::command(async)]
pub fn set_mounted(core: Shared, mounted: bool) {
    core.update_config(|config| config.mount = mounted);
    if mounted {
        mount::start(Arc::clone(&core));
    } else {
        mount::stop(&core);
    }
}

#[tauri::command(async)]
pub fn open_mount(core: Shared) -> Result<(), String> {
    let runtime = lock(&core.runtime);
    let path = runtime
        .mount_point
        .clone()
        .filter(|_| runtime.mount == MountState::Mounted)
        .ok_or("Drive is not mounted")?;
    drop(runtime);
    let mut path = path.to_string_lossy().into_owned();
    path.push(std::path::MAIN_SEPARATOR);
    core.app
        .opener()
        .open_path(path, None::<&str>)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn contributors() -> Result<Vec<Contributor>, String> {
    web::contributors().ok_or_else(|| "Cannot reach GitHub".into())
}

#[tauri::command(async)]
pub fn open_link(core: Shared, url: String) -> Result<(), String> {
    if !url.starts_with("https://github.com/") {
        return Err("Only GitHub links can be opened".into());
    }
    core.app
        .opener()
        .open_url(url, None::<&str>)
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn open_drive(core: Shared) -> Result<(), String> {
    core.app
        .opener()
        .open_url("https://drive.google.com/drive/my-drive", None::<&str>)
        .map_err(|error| error.to_string())
}
