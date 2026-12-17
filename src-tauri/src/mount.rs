use crate::{
    core::{lock, Core, MountState},
    rclone,
};
use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

static STOPPING: AtomicBool = AtomicBool::new(false);

#[cfg(unix)]
fn mount_point() -> Option<PathBuf> {
    Some(dirs::home_dir()?.join("GoogleDrive"))
}

#[cfg(windows)]
fn root(drive: &Path) -> PathBuf {
    let mut text = drive.as_os_str().to_os_string();
    text.push("\\");
    PathBuf::from(text)
}

#[cfg(windows)]
fn mount_point() -> Option<PathBuf> {
    ('G'..='Z')
        .map(|letter| PathBuf::from(format!("{letter}:")))
        .find(|drive| !root(drive).exists())
}

#[cfg(unix)]
pub fn is_mounted(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let parent = path.parent().and_then(|parent| parent.metadata().ok());
    matches!((path.metadata(), parent), (Ok(own), Some(parent)) if own.dev() != parent.dev())
}

#[cfg(windows)]
pub fn is_mounted(path: &Path) -> bool {
    root(path).exists()
}

#[cfg(unix)]
fn release(path: &Path) {
    let run = |flag: &str| {
        std::process::Command::new("fusermount3")
            .arg(flag)
            .arg(path)
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    };
    if !run("-u") {
        run("-uz");
    }
}

#[cfg(unix)]
fn prepare(path: &Path) -> Result<(), String> {
    let broken = path
        .metadata()
        .is_err_and(|error| error.raw_os_error() == Some(libc::ENOTCONN));
    if broken {
        release(path);
    } else if is_mounted(path) {
        return Err(format!(
            "{} is already used by another mount",
            path.display()
        ));
    }
    std::fs::create_dir_all(path).map_err(|error| error.to_string())
}

#[cfg(windows)]
fn prepare(_path: &Path) -> Result<(), String> {
    Ok(())
}

fn set(core: &Core, state: MountState, error: Option<String>) {
    {
        let mut runtime = lock(&core.runtime);
        runtime.mount = state;
        runtime.mount_error = error;
    }
    core.publish();
}

pub fn start(core: Arc<Core>) {
    {
        let mut runtime = lock(&core.runtime);
        if matches!(runtime.mount, MountState::Mounting | MountState::Mounted) {
            return;
        }
        runtime.mount = MountState::Mounting;
        runtime.mount_error = None;
    }
    STOPPING.store(false, Ordering::SeqCst);
    core.publish();
    thread::spawn(move || {
        let result = serve(&core);
        if STOPPING.load(Ordering::SeqCst) {
            set(&core, MountState::Off, None);
        } else {
            let error = result.err().unwrap_or_else(|| "Drive was unmounted".into());
            set(&core, MountState::Error, Some(error));
        }
    });
}

fn serve(core: &Arc<Core>) -> Result<(), String> {
    let path = mount_point().ok_or("No free mount point")?;
    prepare(&path)?;
    lock(&core.runtime).mount_point = Some(path.clone());

    let mut command = rclone::command(&core.rclone_config()).map_err(|error| error.to_string())?;
    command
        .arg("mount")
        .arg(format!("{}:", rclone::REMOTE))
        .arg(&path)
        .args(["--vfs-cache-mode", "full", "--vfs-cache-max-size", "2G"])
        .args(["--vfs-cache-max-age", "24h", "--dir-cache-time", "24h"])
        .args(["--poll-interval", "1m", "--buffer-size", "8M"])
        .args(["--volname", "Google Drive"])
        .args(["--use-json-log", "--log-level", "NOTICE"])
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    if cfg!(windows) {
        command.arg("--network-mode");
    }
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    let stderr = child.stderr.take();
    core.mount_process.store(child);
    if STOPPING.load(Ordering::SeqCst) {
        core.mount_process.kill();
    }

    let watched = Arc::clone(core);
    let target = path.clone();
    thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(60);
        while Instant::now() < deadline && watched.mount_process.running() {
            if is_mounted(&target) {
                let mounting = lock(&watched.runtime).mount == MountState::Mounting;
                if mounting {
                    set(&watched, MountState::Mounted, None);
                }
                break;
            }
            thread::sleep(Duration::from_millis(200));
        }
    });

    let mut last_error = None;
    if let Some(stderr) = stderr {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            let error = rclone::error_line(&line).map(|(_, message)| message);
            last_error = error.or(last_error).or(Some(line));
        }
    }
    let status = core.mount_process.wait();
    if status.is_some_and(|status| status.success()) {
        Ok(())
    } else {
        Err(last_error.unwrap_or_else(|| "Mounting failed".into()))
    }
}

pub fn stop(core: &Core) {
    STOPPING.store(true, Ordering::SeqCst);
    #[cfg(unix)]
    {
        let path = lock(&core.runtime).mount_point.clone();
        if let Some(path) = path.filter(|path| is_mounted(path)) {
            release(&path);
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while core.mount_process.running() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(100));
        }
    }
    core.mount_process.kill();
    let failed = lock(&core.runtime).mount == MountState::Error;
    if failed {
        set(core, MountState::Off, None);
    }
}
