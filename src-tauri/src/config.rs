use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    fs, io,
    path::{Path, PathBuf},
};

const RECENT_LIMIT: usize = 60;
const HOURS_KEPT: u64 = 15 * 24;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    pub files: u64,
    pub bytes: u64,
    pub kinds: [u64; 5],
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Folder {
    pub id: u32,
    pub name: String,
    pub path: PathBuf,
    pub enabled: bool,
    #[serde(default)]
    pub mirror: bool,
    #[serde(default)]
    pub last_sync: Option<u64>,
    #[serde(default)]
    pub stats: Stats,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Config {
    pub folders: Vec<Folder>,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub upload_limit: u32,
    #[serde(default = "enabled")]
    pub mount: bool,
    #[serde(default = "enabled")]
    pub custom_titlebar: bool,
    #[serde(default = "enabled")]
    pub animations: bool,
    #[serde(default)]
    pub autostart_offered: bool,
    #[serde(default = "enabled")]
    pub updates: bool,
}

fn enabled() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        let known = [
            ("Desktop", dirs::desktop_dir()),
            ("Documents", dirs::document_dir()),
            ("Downloads", dirs::download_dir()),
            ("Music", dirs::audio_dir()),
            ("Pictures", dirs::picture_dir()),
            ("Videos", dirs::video_dir()),
        ];
        let folders = known
            .into_iter()
            .filter_map(|(name, path)| Some((name, path?)))
            .zip(1..)
            .map(|((name, path), id)| Folder::new(id, name.to_string(), path))
            .collect();
        Self {
            folders,
            paused: false,
            upload_limit: 0,
            mount: true,
            custom_titlebar: true,
            animations: true,
            autostart_offered: false,
            updates: true,
        }
    }
}

impl Folder {
    pub fn new(id: u32, name: String, path: PathBuf) -> Self {
        Self {
            id,
            name,
            path,
            enabled: true,
            mirror: false,
            last_sync: None,
            stats: Stats::default(),
        }
    }
}

impl Config {
    pub fn folder(&self, id: u32) -> Option<&Folder> {
        self.folders.iter().find(|folder| folder.id == id)
    }

    pub fn folder_mut(&mut self, id: u32) -> Option<&mut Folder> {
        self.folders.iter_mut().find(|folder| folder.id == id)
    }

    pub fn add_folder(&mut self, path: PathBuf) {
        let base = path
            .file_name()
            .map(|name| name.to_string_lossy().replace('\\', "-"));
        let base = base.unwrap_or_else(|| "Folder".into());
        let taken = |name: &str| {
            self.folders
                .iter()
                .any(|folder| folder.name.eq_ignore_ascii_case(name))
        };
        let mut name = base.clone();
        let mut number = 2;
        while taken(&name) {
            name = format!("{base} ({number})");
            number += 1;
        }
        let id = self
            .folders
            .iter()
            .map(|folder| folder.id)
            .max()
            .unwrap_or(0)
            + 1;
        self.folders.push(Folder::new(id, name, path));
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub time: u64,
    pub folder: String,
    pub path: String,
    pub size: u64,
    pub removed: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub hours: BTreeMap<u64, (u64, u64)>,
    pub recent: VecDeque<Entry>,
}

impl History {
    pub fn record(&mut self, entry: Entry) {
        let hour = entry.time / 3600;
        if !entry.removed {
            let total = self.hours.entry(hour).or_default();
            total.0 += 1;
            total.1 += entry.size;
        }
        self.hours.retain(|key, _| *key + HOURS_KEPT > hour);
        self.recent.push_front(entry);
        self.recent.truncate(RECENT_LIMIT);
    }
}

pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    fs::read(path)
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default()
}

pub fn save<T: Serialize>(path: &Path, value: &T) {
    let temporary = path.with_extension("tmp");
    let result = serde_json::to_vec(value)
        .map_err(io::Error::from)
        .and_then(|data| fs::write(&temporary, data))
        .and_then(|()| fs::rename(&temporary, path));
    if let Err(error) = result {
        eprintln!("Cannot save {}: {error}", path.display());
    }
}
