use crate::{
    config::{Config, Entry, Folder},
    core::{folder_path, host_name, lock, Core, FolderState, Progress},
    ignore::{Rules, TEMPLATE},
    rclone,
    scan::{scan, SKIP_LIMIT},
};
use notify::{event::AccessKind, event::AccessMode, EventKind, RecursiveMode, Watcher};
use serde_json::Value;
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender},
        Arc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const QUIET_PERIOD: Duration = Duration::from_secs(30);
const LONGEST_DELAY: Duration = Duration::from_secs(5 * 60);
const RESCAN_PERIOD: Duration = Duration::from_secs(6 * 60 * 60);
const UNWATCHED_RESCAN_PERIOD: Duration = Duration::from_secs(15 * 60);
const RETRY_DELAY: Duration = Duration::from_secs(5 * 60);
const LONGEST_RETRY: Duration = Duration::from_secs(60 * 60);
const RULES_LIFETIME: Duration = Duration::from_secs(60);
const PENDING_LIMIT: usize = 500;

static CANCELLED: AtomicBool = AtomicBool::new(false);
static STOPPED: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicU32 = AtomicU32::new(0);

pub enum Message {
    Reload,
    Run(u32),
    RunAll,
    Changed(u32, Vec<String>),
}

#[derive(Default)]
struct Schedule {
    due: Option<Instant>,
    changed_since: Option<Instant>,
    failures: u32,
    full: bool,
    path: Option<PathBuf>,
    rules: Option<Rules>,
    watcher: Option<notify::RecommendedWatcher>,
}

#[derive(Default)]
struct Engine {
    schedules: HashMap<u32, Schedule>,
    rules: String,
    rules_read: Option<Instant>,
}

enum Outcome {
    Done,
    Cancelled,
    Failed(String),
}

pub fn cancel(core: &Core) {
    CANCELLED.store(true, Ordering::SeqCst);
    core.sync_process.kill();
}

pub fn cancel_folder(core: &Core, id: u32) {
    if ACTIVE.load(Ordering::SeqCst) != id {
        return;
    }
    cancel(core);
    while ACTIVE.load(Ordering::SeqCst) == id {
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn stopped() -> bool {
    STOPPED.load(Ordering::SeqCst)
}

pub fn stop(core: &Core) {
    STOPPED.store(true, Ordering::SeqCst);
    cancel(core);
}

pub fn remote_folder(name: &str) -> String {
    format!("{}:DriveBridge/{}/{name}", rclone::REMOTE, host_name())
}

pub fn rules_file() -> String {
    format!("{}:DriveBridge/.ignore", rclone::REMOTE)
}

pub fn run(core: Arc<Core>, receiver: Receiver<Message>) {
    let mut engine = Engine::default();
    reload(&core, &mut engine);
    loop {
        while let Ok(message) = receiver.try_recv() {
            handle(&core, &mut engine, message);
        }
        let message = match next_due(&core, &engine) {
            Some((id, due)) => match due.checked_duration_since(Instant::now()) {
                Some(wait) => receiver.recv_timeout(wait),
                None => {
                    ACTIVE.store(id, Ordering::SeqCst);
                    synchronize(&core, &mut engine, id);
                    ACTIVE.store(0, Ordering::SeqCst);
                    continue;
                }
            },
            None => receiver.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match message {
            Ok(message) => handle(&core, &mut engine, message),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn next_due(core: &Core, engine: &Engine) -> Option<(u32, Instant)> {
    if STOPPED.load(Ordering::SeqCst)
        || !core.connected()
        || !rclone::ready()
        || lock(&core.config).paused
    {
        return None;
    }
    engine
        .schedules
        .iter()
        .filter_map(|(id, schedule)| Some((*id, schedule.due?)))
        .min_by_key(|(id, due)| (*due, *id))
}

fn handle(core: &Arc<Core>, engine: &mut Engine, message: Message) {
    match message {
        Message::Reload => reload(core, engine),
        Message::Run(id) => request(core, engine, &[id]),
        Message::RunAll => {
            engine.rules_read = None;
            reload(core, engine);
            let ids: Vec<u32> = engine.schedules.keys().copied().collect();
            request(core, engine, &ids);
        }
        Message::Changed(id, paths) => changed(core, engine, id, paths),
    }
}

fn request(core: &Core, engine: &mut Engine, ids: &[u32]) {
    for id in ids {
        if let Some(schedule) = engine.schedules.get_mut(id) {
            schedule.due = Some(Instant::now());
            schedule.full = true;
            lock(&core.runtime).folders.entry(*id).or_default().state = FolderState::Pending;
        }
    }
    core.publish();
}

fn changed(core: &Core, engine: &mut Engine, id: u32, paths: Vec<String>) {
    let Some(schedule) = engine.schedules.get_mut(&id) else {
        return;
    };
    let Some(root) = schedule.path.clone() else {
        return;
    };
    if schedule.rules.is_none() {
        let Some(name) = lock(&core.config)
            .folder(id)
            .map(|folder| folder.name.clone())
        else {
            return;
        };
        schedule.rules = Some(Rules::parse(&engine.rules, &name));
    }
    let Some(rules) = &schedule.rules else { return };
    let (mut relevant, mut news) = (false, false);
    {
        let mut runtime = lock(&core.runtime);
        let activity = runtime.folders.entry(id).or_default();
        for path in paths {
            let ignored = (!path.is_empty())
                .then(|| rules.ignored_part(&path, root.join(&path).is_dir()))
                .flatten();
            if let Some(part) = ignored {
                if activity.skipped.len() < SKIP_LIMIT && !activity.skipped.contains(part) {
                    news |= activity.skipped.insert(part.to_string());
                }
                continue;
            }
            relevant = true;
            if !activity.pending.contains("") {
                news |= activity.pending.insert(path);
                if activity.pending.len() > PENDING_LIMIT {
                    activity.pending = BTreeSet::from([String::new()]);
                }
            }
        }
        if relevant {
            news |= activity.state != FolderState::Pending;
            activity.state = FolderState::Pending;
        }
    }
    if relevant {
        let now = Instant::now();
        let since = *schedule.changed_since.get_or_insert(now);
        schedule.due = Some((now + QUIET_PERIOD).min(since + LONGEST_DELAY));
    }
    if news {
        core.publish();
    }
}

fn reload(core: &Arc<Core>, engine: &mut Engine) {
    let folders = lock(&core.config).folders.clone();
    let connected = core.connected();
    let active: HashMap<u32, PathBuf> = folders
        .iter()
        .filter(|folder| connected && folder.enabled)
        .filter_map(|folder| Some((folder.id, folder_path(&folder.path)?)))
        .collect();
    engine.schedules.retain(|id, _| active.contains_key(id));
    lock(&core.runtime)
        .folders
        .retain(|id, _| active.contains_key(id));
    if !connected {
        engine.rules.clear();
        engine.rules_read = None;
    }
    for (id, path) in active {
        let schedule = engine.schedules.entry(id).or_default();
        if schedule.path.as_ref() == Some(&path) {
            continue;
        }
        match watch(&path, id, core.sender.clone()) {
            Ok(watcher) => schedule.watcher = Some(watcher),
            Err(error) => eprintln!("Cannot watch {}: {error}", path.display()),
        }
        schedule.path = Some(path);
        schedule.due = Some(Instant::now());
        schedule.full = true;
        lock(&core.runtime).folders.entry(id).or_default().state = FolderState::Pending;
    }
    core.publish();
}

fn watch(
    root: &Path,
    id: u32,
    sender: Sender<Message>,
) -> notify::Result<notify::RecommendedWatcher> {
    let base = root.to_path_buf();
    let handler = move |event: notify::Result<notify::Event>| {
        let Ok(event) = event else { return };
        let modified = matches!(
            event.kind,
            EventKind::Create(_)
                | EventKind::Modify(_)
                | EventKind::Remove(_)
                | EventKind::Access(AccessKind::Close(AccessMode::Write))
        );
        if event.need_rescan() {
            let _ = sender.send(Message::Changed(id, vec![String::new()]));
        } else if modified {
            let paths = event
                .paths
                .iter()
                .filter_map(|path| path.strip_prefix(&base).ok())
                .map(|path| {
                    path.to_string_lossy()
                        .replace(std::path::MAIN_SEPARATOR, "/")
                })
                .collect();
            let _ = sender.send(Message::Changed(id, paths));
        }
    };
    let config = notify::Config::default().with_follow_symlinks(false);
    let mut watcher = notify::RecommendedWatcher::new(handler, config)?;
    watcher.watch(root, RecursiveMode::Recursive)?;
    Ok(watcher)
}

fn synchronize(core: &Core, engine: &mut Engine, id: u32) {
    CANCELLED.store(false, Ordering::SeqCst);
    let config = lock(&core.config).clone();
    let Some(schedule) = engine.schedules.get_mut(&id) else {
        return;
    };
    let folder = config.folder(id).filter(|folder| folder.enabled);
    let (Some(folder), Some(path)) = (folder, schedule.path.clone().filter(|path| path.is_dir()))
    else {
        engine.schedules.remove(&id);
        lock(&core.runtime).folders.remove(&id);
        core.publish();
        return;
    };
    lock(&core.runtime).folders.entry(id).or_default().state = FolderState::Syncing;
    core.publish();

    let pending = lock(&core.runtime)
        .folders
        .get(&id)
        .map(|activity| activity.pending.clone())
        .unwrap_or_default();
    let full = schedule.full || folder.last_sync.is_none();
    let outcome = refresh_rules(core, &mut engine.rules, &mut engine.rules_read).map(|()| {
        let rules = Rules::parse(&engine.rules, &folder.name);
        schedule.rules = None;
        let found = scan(&path, &rules);
        lock(&core.runtime).folders.entry(id).or_default().skipped =
            found.skipped.into_iter().collect();
        core.update_config(|config| {
            if let Some(folder) = config.folder_mut(id) {
                folder.stats = found.stats;
            }
        });
        core.publish();
        let changes = (!full)
            .then(|| changed_files(&path, folder.mirror, &pending, &rules))
            .flatten();
        transfer(core, &config, folder, &path, &rules, changes.as_deref())
    });
    let outcome = outcome.unwrap_or_else(Outcome::Failed);
    let outcome = if CANCELLED.load(Ordering::SeqCst) {
        Outcome::Cancelled
    } else {
        outcome
    };

    lock(&core.runtime).progress = None;
    let Some(schedule) = engine.schedules.get_mut(&id) else {
        return;
    };
    match outcome {
        Outcome::Done => {
            schedule.changed_since = None;
            schedule.failures = 0;
            schedule.full = false;
            let period = if schedule.watcher.is_some() {
                RESCAN_PERIOD
            } else {
                UNWATCHED_RESCAN_PERIOD
            };
            schedule.due = Some(Instant::now() + period);
            if core.connected() {
                core.update_config(|config| {
                    if let Some(folder) = config.folder_mut(id) {
                        folder.last_sync = Some(now());
                    }
                });
            }
            let mut runtime = lock(&core.runtime);
            let activity = runtime.folders.entry(id).or_default();
            activity.state = FolderState::Idle;
            activity.error = None;
            activity.pending.clear();
            activity.failed.clear();
        }
        Outcome::Cancelled => {
            schedule.due = Some(Instant::now());
            lock(&core.runtime).folders.entry(id).or_default().state = FolderState::Pending;
        }
        Outcome::Failed(error) => {
            let delay = RETRY_DELAY * 2u32.pow(schedule.failures.min(4));
            schedule.failures += 1;
            schedule.full = true;
            schedule.due = Some(Instant::now() + delay.min(LONGEST_RETRY));
            let mut runtime = lock(&core.runtime);
            let activity = runtime.folders.entry(id).or_default();
            activity.state = FolderState::Error;
            activity.error = Some(error);
            if folder.last_sync.is_none() && activity.failed.is_empty() {
                activity.failed.insert(String::new());
            }
        }
    }
    core.publish();
}

fn refresh_rules(
    core: &Core,
    rules: &mut String,
    read: &mut Option<Instant>,
) -> Result<(), String> {
    if read.is_some_and(|read| read.elapsed() < RULES_LIFETIME) {
        return Ok(());
    }
    let config = core.rclone_config();
    let remote = rules_file();
    match rclone::read_text(&config, &remote) {
        Ok(Some(text)) => *rules = text,
        Ok(None) => {
            rules.clear();
            let _ = rclone::write_text(&config, &remote, TEMPLATE);
        }
        Err(reason) => return Err(format!("Cannot read DriveBridge/.ignore. {reason}")),
    }
    *read = Some(Instant::now());
    Ok(())
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_secs())
        .unwrap_or(0)
}

fn changed_files(
    root: &Path,
    mirror: bool,
    pending: &BTreeSet<String>,
    rules: &Rules,
) -> Option<Vec<String>> {
    if pending.is_empty() || pending.contains("") {
        return None;
    }
    let mut files = Vec::new();
    for path in pending {
        if path.contains(['\n', '\r']) {
            return None;
        }
        match fs::symlink_metadata(root.join(path)) {
            Ok(metadata) if metadata.is_dir() => return None,
            Ok(metadata) if metadata.is_file() => {
                if !rules.ignores(path, false) {
                    files.push(path.clone());
                }
            }
            Ok(_) => {}
            Err(_) if mirror => return None,
            Err(_) => {}
        }
    }
    Some(files)
}

fn transfer(
    core: &Core,
    config: &Config,
    folder: &Folder,
    path: &Path,
    rules: &Rules,
    changes: Option<&[String]>,
) -> Outcome {
    if STOPPED.load(Ordering::SeqCst) || config.paused || !core.connected() {
        return Outcome::Cancelled;
    }
    if changes.is_some_and(<[String]>::is_empty) {
        return Outcome::Done;
    }
    let mut command = match rclone::command(&core.rclone_config()) {
        Ok(command) => command,
        Err(error) => return Outcome::Failed(error.to_string()),
    };
    let list = core.directory.join(format!("changes-{}.txt", folder.id));
    let mode = if folder.mirror && changes.is_none() {
        "sync"
    } else {
        "copy"
    };
    command
        .arg(mode)
        .arg(path)
        .arg(remote_folder(&folder.name))
        .args(["--use-json-log", "--log-level", "INFO"])
        .args(["--stats", "1s", "--stats-log-level", "NOTICE"])
        .args(["--transfers", "2", "--checkers", "4", "--skip-links"])
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    if let Some(changes) = changes {
        if let Err(error) = fs::write(&list, changes.join("\n") + "\n") {
            return Outcome::Failed(error.to_string());
        }
        command
            .arg("--files-from-raw")
            .arg(&list)
            .arg("--no-traverse");
    } else {
        command.args(["--fast-list", "--create-empty-src-dirs"]);
        for filter in rules.filters() {
            command.arg("--filter").arg(filter);
        }
    }
    if config.upload_limit > 0 {
        command
            .arg("--bwlimit")
            .arg(format!("{}M:off", config.upload_limit));
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        unsafe {
            command.pre_exec(|| {
                libc::nice(10);
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
        command.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
    }

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            let _ = fs::remove_file(&list);
            return Outcome::Failed(error.to_string());
        }
    };
    let stderr = child.stderr.take();
    core.sync_process.store(child);
    if CANCELLED.load(Ordering::SeqCst) {
        core.sync_process.kill();
    }

    let mut last_error = None;
    let mut entries = Vec::new();
    if let Some(stderr) = stderr {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if let Some(progress) = progress(&line, folder.id) {
                lock(&core.runtime).progress = Some(progress);
                if record(core, &mut entries) {
                    core.publish();
                } else {
                    core.publish_progress();
                }
            } else if let Some(entry) = entry(&line, &folder.name) {
                entries.push(entry);
            } else if let Some((object, message)) = rclone::error_line(&line) {
                if let Some(object) = object {
                    last_error = Some(format!("{object}: {message}"));
                    lock(&core.runtime)
                        .folders
                        .entry(folder.id)
                        .or_default()
                        .failed
                        .insert(object);
                } else {
                    last_error = Some(message);
                }
            }
        }
    }
    record(core, &mut entries);
    let success = core
        .sync_process
        .wait()
        .is_some_and(|status| status.success());
    let _ = fs::remove_file(&list);
    if success {
        Outcome::Done
    } else {
        Outcome::Failed(last_error.unwrap_or_else(|| "Upload failed".into()))
    }
}

fn record(core: &Core, entries: &mut Vec<Entry>) -> bool {
    if entries.is_empty() {
        return false;
    }
    core.update_history(|history| entries.drain(..).for_each(|entry| history.record(entry)));
    true
}

fn entry(line: &str, folder: &str) -> Option<Entry> {
    let value: Value = serde_json::from_str(line).ok()?;
    let message = value["msg"].as_str()?;
    let removed = message.starts_with("Deleted") || message.starts_with("Moved into");
    if !removed && !message.starts_with("Copied") {
        return None;
    }
    Some(Entry {
        time: now(),
        folder: folder.to_string(),
        path: value["object"].as_str()?.to_string(),
        size: value["size"].as_u64().unwrap_or(0),
        removed,
    })
}

fn progress(line: &str, folder: u32) -> Option<Progress> {
    let value: Value = serde_json::from_str(line).ok()?;
    let stats = value.get("stats")?;
    let number = |key: &str| stats[key].as_u64().unwrap_or(0);
    Some(Progress {
        folder,
        file: stats["transferring"][0]["name"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        bytes: number("bytes"),
        total: number("totalBytes"),
        speed: stats["speed"].as_f64().unwrap_or(0.0),
        eta: stats["eta"].as_u64(),
        files: number("transfers"),
        total_files: number("totalTransfers"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pending(paths: &[&str]) -> BTreeSet<String> {
        paths.iter().map(|path| path.to_string()).collect()
    }

    #[test]
    fn lists_only_changed_files() {
        let root = std::env::temp_dir().join(format!("drivebridge-changes-{}", std::process::id()));
        fs::create_dir_all(root.join("dir")).unwrap();
        fs::write(root.join("dir/a.txt"), "a").unwrap();
        fs::write(root.join("b.iso"), "b").unwrap();
        let rules = Rules::parse("*.iso\n", "Documents");

        let files = changed_files(
            &root,
            false,
            &pending(&["dir/a.txt", "b.iso", "gone.txt"]),
            &rules,
        );
        let in_dir = changed_files(&root, false, &pending(&["dir"]), &rules);
        let mirrored = changed_files(&root, true, &pending(&["dir/a.txt", "gone.txt"]), &rules);
        let everything = changed_files(&root, false, &pending(&[""]), &rules);
        fs::remove_dir_all(&root).unwrap();

        assert_eq!(files, Some(vec!["dir/a.txt".to_string()]));
        assert_eq!(in_dir, None);
        assert_eq!(mirrored, None);
        assert_eq!(everything, None);
    }
}
