use crate::{
    core::{lock, Core},
    ignore::{Rules, TEMPLATE},
    rclone,
    sync::{self, Message},
};
use notify::{EventKind, RecursiveMode, Watcher};
use serde_json::json;
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{mpsc, Arc},
    thread,
    time::Duration,
};
use tauri::Emitter;
use tauri_plugin_opener::OpenerExt;

const LOCAL: &str = "skip-list.txt";
const SENT: &str = "skip-list.sent";
const SETTLE: Duration = Duration::from_millis(500);
const PREVIEW: usize = 8;
const DELETE_LIST: &str = "skip-delete.txt";

#[derive(Clone)]
pub struct Stale {
    folder: String,
    path: String,
    directory: bool,
}

pub fn edit(core: &Arc<Core>) -> Result<(), String> {
    let path = prepare(&core.rclone_config(), &core.directory)?;
    watch(core)?;
    core.app
        .opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|error| error.to_string())?;
    save(core);
    Ok(())
}

pub fn forget(core: &Core) {
    *lock(&core.skip_list) = None;
    lock(&core.stale).clear();
    let _ = fs::remove_file(core.directory.join(LOCAL));
    let _ = fs::remove_file(core.directory.join(SENT));
}

fn prepare(config: &Path, directory: &Path) -> Result<PathBuf, String> {
    let path = directory.join(LOCAL);
    if !unsent(directory) {
        let text =
            rclone::read_text(config, &sync::rules_file())?.unwrap_or_else(|| TEMPLATE.to_string());
        fs::write(&path, &text).map_err(|error| error.to_string())?;
        fs::write(directory.join(SENT), text).map_err(|error| error.to_string())?;
    }
    Ok(path)
}

fn unsent(directory: &Path) -> bool {
    match (
        fs::read_to_string(directory.join(LOCAL)),
        fs::read_to_string(directory.join(SENT)),
    ) {
        (Ok(local), Ok(sent)) => local != sent,
        _ => false,
    }
}

fn upload(config: &Path, directory: &Path) -> Result<bool, String> {
    if !unsent(directory) {
        return Ok(false);
    }
    let text = fs::read_to_string(directory.join(LOCAL)).map_err(|error| error.to_string())?;
    rclone::write_text(config, &sync::rules_file(), &text)?;
    fs::write(directory.join(SENT), text).map_err(|error| error.to_string())?;
    Ok(true)
}

fn save(core: &Core) {
    if !core.connected() {
        return;
    }
    let notice = match upload(&core.rclone_config(), &core.directory) {
        Ok(false) => return,
        Ok(true) => {
            sync::cancel(core);
            core.send(Message::RunAll);
            "Skip list saved to Google Drive".to_string()
        }
        Err(error) => format!("Cannot save the skip list. {error}"),
    };
    let _ = core.app.emit("notice", notice);
    if let Ok(text) = fs::read_to_string(core.directory.join(SENT)) {
        offer(core, &text);
    }
}

fn inspect(rules: &Rules, line: &str, seen: &mut HashSet<String>) -> Option<(String, bool)> {
    let directory = line.ends_with('/');
    let path = line.trim_end_matches('/');
    let part = rules.ignored_part(path, directory)?;
    seen.insert(part.to_string())
        .then(|| (part.to_string(), directory || part.len() < path.len()))
}

fn offer(core: &Core, text: &str) {
    let folders: Vec<String> = lock(&core.config)
        .folders
        .iter()
        .filter(|folder| folder.enabled)
        .map(|folder| folder.name.clone())
        .collect();
    let mut found = Vec::new();
    for name in folders {
        let rules = Rules::parse(text, &name);
        let mut seen = HashSet::new();
        let listed = rclone::list_all(&core.rclone_config(), &sync::remote_folder(&name), |line| {
            if let Some((path, directory)) = inspect(&rules, line, &mut seen) {
                found.push(Stale {
                    folder: name.clone(),
                    path,
                    directory,
                });
            }
        });
        if let Err(error) = listed {
            let message = format!("Cannot check Drive for skipped items. {error}");
            let _ = core.app.emit("notice", message);
            return;
        }
    }
    let items: Vec<String> = found
        .iter()
        .take(PREVIEW)
        .map(|stale| format!("{}/{}", stale.folder, stale.path))
        .collect();
    let total = found.len();
    *lock(&core.stale) = found;
    if total > 0 {
        let _ = core
            .app
            .emit("ignored", json!({ "total": total, "items": items }));
    }
}

fn safe(name: &str) -> bool {
    !name.is_empty()
        && name
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

pub fn delete(core: &Core) -> Result<(), String> {
    if !core.connected() {
        return Err("Sign in to delete files from Drive".into());
    }
    let stale = lock(&core.stale).clone();
    let mut folders: BTreeMap<&str, (Vec<&str>, Vec<String>)> = BTreeMap::new();
    for item in &stale {
        if !safe(&item.folder) || !safe(&item.path) {
            return Err("Refusing to delete this Drive path".into());
        }
        let entry = folders.entry(&item.folder).or_default();
        if item.directory {
            entry.1.push(item.path.clone());
        } else {
            entry.0.push(&item.path);
        }
    }
    let list = core.directory.join(DELETE_LIST);
    for (folder, (files, dirs)) in folders {
        let _ = fs::remove_file(&list);
        if !files.is_empty() {
            fs::write(&list, files.join("\n")).map_err(|error| error.to_string())?;
        }
        let result = rclone::remove(
            &core.rclone_config(),
            &sync::remote_folder(folder),
            &list,
            &dirs,
        );
        let _ = fs::remove_file(&list);
        result.map_err(|error| format!("Some items were not deleted from Drive. {error}"))?;
    }
    lock(&core.stale).clear();
    Ok(())
}

fn watch(core: &Arc<Core>) -> Result<(), String> {
    let (sender, receiver) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        let Ok(event) = event else { return };
        let written = !matches!(event.kind, EventKind::Access(_));
        if written && event.paths.iter().any(|path| path.ends_with(LOCAL)) {
            let _ = sender.send(());
        }
    })
    .map_err(|error| error.to_string())?;
    watcher
        .watch(&core.directory, RecursiveMode::NonRecursive)
        .map_err(|error| error.to_string())?;
    *lock(&core.skip_list) = Some(watcher);
    let core = Arc::clone(core);
    thread::spawn(move || {
        while receiver.recv().is_ok() {
            thread::sleep(SETTLE);
            while receiver.try_recv().is_ok() {}
            save(&core);
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str, lines: &[&str]) -> Vec<(String, bool)> {
        let rules = Rules::parse(text, "Documents");
        let mut seen = HashSet::new();
        lines
            .iter()
            .filter_map(|line| inspect(&rules, line, &mut seen))
            .collect()
    }

    #[test]
    fn finds_top_most_skipped_items_once() {
        let lines = [
            "a.txt",
            "app/",
            "app/node_modules/",
            "app/node_modules/x.js",
            "app/node_modules/y/",
            "disk.iso",
        ];
        let result = found("node_modules\n*.iso\n", &lines);
        assert_eq!(
            result,
            vec![
                ("app/node_modules".to_string(), true),
                ("disk.iso".to_string(), false)
            ]
        );
    }

    #[test]
    fn keeps_exceptions() {
        assert!(found("*.iso\n!keep.iso\n", &["keep.iso"]).is_empty());
    }

    #[test]
    fn refuses_unsafe_paths() {
        assert!(safe("a/b"));
        assert!(!safe("../a"));
        assert!(!safe("a//b"));
        assert!(!safe(""));
    }
}
