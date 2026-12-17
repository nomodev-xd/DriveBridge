use crate::{
    badges,
    config::{self, Config, Folder, History},
    rclone::{Account, Slot},
    skiplist::Stale,
    sync::{self, Message},
};
use serde::Serialize;
use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::{mpsc::Sender, Mutex, MutexGuard},
};
use tauri::{AppHandle, Emitter};
use tauri_plugin_autostart::ManagerExt;

#[derive(Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FolderState {
    #[default]
    Idle,
    Pending,
    Syncing,
    Error,
}

#[derive(Clone, Default)]
pub struct Activity {
    pub state: FolderState,
    pub error: Option<String>,
    pub skipped: BTreeSet<String>,
    pub pending: BTreeSet<String>,
    pub failed: BTreeSet<String>,
}

#[derive(Clone, Default, Serialize)]
pub struct Progress {
    pub folder: u32,
    pub file: String,
    pub bytes: u64,
    pub total: u64,
    pub speed: f64,
    pub eta: Option<u64>,
    pub files: u64,
    pub total_files: u64,
}

#[derive(Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MountState {
    #[default]
    Off,
    Mounting,
    Mounted,
    Error,
}

#[derive(Default)]
pub struct Runtime {
    pub folders: HashMap<u32, Activity>,
    pub progress: Option<Progress>,
    pub account: Option<Account>,
    pub connecting: bool,
    pub auth_url: Option<String>,
    pub mount: MountState,
    pub mount_point: Option<PathBuf>,
    pub mount_error: Option<String>,
    pub badges: String,
    pub update: Option<String>,
    pub updating: bool,
}

#[derive(Clone, Serialize)]
pub struct FolderStatus {
    #[serde(flatten)]
    folder: Folder,
    exists: bool,
    state: FolderState,
    error: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct Status {
    rclone: bool,
    rclone_version: Option<String>,
    rclone_minimum: &'static str,
    connected: bool,
    connecting: bool,
    auth_url: Option<String>,
    account: Option<Account>,
    host: String,
    version: &'static str,
    repository: &'static str,
    paused: bool,
    upload_limit: u32,
    autostart: bool,
    custom_titlebar: bool,
    animations: bool,
    folders: Vec<FolderStatus>,
    history: History,
    progress: Option<Progress>,
    mount: MountState,
    mount_point: Option<PathBuf>,
    mount_error: Option<String>,
    updates: bool,
    update_supported: bool,
    update: Option<String>,
    updating: bool,
}

pub struct Core {
    pub app: AppHandle,
    pub directory: PathBuf,
    pub config: Mutex<Config>,
    pub history: Mutex<History>,
    pub runtime: Mutex<Runtime>,
    pub sender: Sender<Message>,
    pub sync_process: Slot,
    pub auth_process: Slot,
    pub mount_process: Slot,
    pub skip_list: Mutex<Option<notify::RecommendedWatcher>>,
    pub stale: Mutex<Vec<Stale>>,
}

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn folder_path(path: &Path) -> Option<PathBuf> {
    #[cfg(unix)]
    let path = path.canonicalize().ok()?;
    #[cfg(windows)]
    let path = path.to_path_buf();
    let home = dirs::home_dir()?;
    (path.is_dir() && path.parent().is_some() && !home.starts_with(&path)).then_some(path)
}

pub fn host_name() -> String {
    let name = gethostname::gethostname()
        .to_string_lossy()
        .replace(['/', '\\'], "-");
    if name.is_empty() {
        "computer".into()
    } else {
        name
    }
}

impl Core {
    pub fn rclone_config(&self) -> PathBuf {
        self.directory.join("rclone.conf")
    }

    pub fn client_config(&self) -> PathBuf {
        self.directory.join("client.conf")
    }

    pub fn connected(&self) -> bool {
        self.rclone_config().is_file()
    }

    pub fn update_config(&self, change: impl FnOnce(&mut Config)) {
        let mut current = lock(&self.config);
        change(&mut current);
        config::save(&self.directory.join("config.json"), &*current);
    }

    pub fn update_history(&self, change: impl FnOnce(&mut History)) {
        let mut history = lock(&self.history);
        change(&mut history);
        config::save(&self.directory.join("history.json"), &*history);
    }

    pub fn status(&self) -> Status {
        let config = lock(&self.config).clone();
        let history = lock(&self.history).clone();
        let autostart = self.app.autolaunch().is_enabled().unwrap_or(false);
        let runtime = lock(&self.runtime);
        let folders = config
            .folders
            .into_iter()
            .map(|folder| {
                let activity = runtime.folders.get(&folder.id);
                FolderStatus {
                    exists: folder_path(&folder.path).is_some(),
                    state: activity.map(|activity| activity.state).unwrap_or_default(),
                    error: activity.and_then(|activity| activity.error.clone()),
                    folder,
                }
            })
            .collect();
        let rclone_version = crate::rclone::version();
        Status {
            rclone: crate::rclone::ready(),
            rclone_version,
            rclone_minimum: crate::rclone::MINIMUM_VERSION,
            connected: self.connected(),
            connecting: runtime.connecting,
            auth_url: runtime.auth_url.clone(),
            account: runtime.account.clone(),
            host: host_name(),
            version: env!("CARGO_PKG_VERSION"),
            repository: crate::web::REPOSITORY,
            paused: config.paused,
            upload_limit: config.upload_limit,
            autostart,
            custom_titlebar: config.custom_titlebar,
            animations: config.animations,
            folders,
            history,
            progress: runtime.progress.clone(),
            mount: runtime.mount,
            mount_point: runtime.mount_point.clone(),
            mount_error: runtime.mount_error.clone(),
            updates: config.updates,
            update_supported: crate::update::supported(),
            update: runtime.update.clone(),
            updating: runtime.updating,
        }
    }

    pub fn publish(&self) {
        self.write_badges();
        let _ = self.app.emit("status", self.status());
    }

    pub fn publish_progress(&self) {
        let progress = lock(&self.runtime).progress.clone();
        let _ = self.app.emit("progress", progress);
    }

    fn write_badges(&self) {
        if sync::stopped() {
            return;
        }
        let folders = if self.connected() {
            lock(&self.config).folders.clone()
        } else {
            Vec::new()
        };
        let roots: Vec<(PathBuf, &Folder)> = folders
            .iter()
            .filter(|folder| folder.enabled)
            .filter_map(|folder| Some((folder_path(&folder.path)?, folder)))
            .collect();
        let mut runtime = lock(&self.runtime);
        let idle = Activity::default();
        let text = badges::render(roots.iter().map(|(root, folder)| {
            let activity = runtime.folders.get(&folder.id).unwrap_or(&idle);
            badges::Folder {
                root,
                synced: folder.last_sync.is_some(),
                syncing: activity.state == FolderState::Syncing,
                skipped: &activity.skipped,
                pending: &activity.pending,
                failed: &activity.failed,
            }
        }));
        if text != runtime.badges {
            badges::write(&text);
            runtime.badges = text;
            #[cfg(windows)]
            badges::refresh_explorer(
                &roots
                    .iter()
                    .map(|(root, _)| root.clone())
                    .collect::<Vec<_>>(),
            );
        }
    }

    pub fn send(&self, message: Message) {
        let _ = self.sender.send(message);
    }
}
