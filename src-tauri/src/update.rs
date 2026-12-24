use crate::{
    badges,
    core::{lock, Core},
    mount, sync,
};
use std::{sync::Arc, thread, time::Duration};
use tauri::{async_runtime::block_on, Emitter};
use tauri_plugin_updater::UpdaterExt;

const FIRST_CHECK: Duration = Duration::from_secs(60);
const CHECK_PERIOD: Duration = Duration::from_secs(24 * 60 * 60);

pub fn supported() -> bool {
    cfg!(windows) || std::env::var_os("APPIMAGE").is_some()
}

pub fn start(core: Arc<Core>) {
    if !supported() {
        return;
    }
    thread::spawn(move || {
        thread::sleep(FIRST_CHECK);
        loop {
            if lock(&core.config).updates {
                check(&core);
            }
            thread::sleep(CHECK_PERIOD);
        }
    });
}

pub fn check_now(core: Arc<Core>) {
    thread::spawn(move || check(&core));
}

fn check(core: &Core) {
    let Ok(updater) = core.app.updater() else {
        return;
    };
    if let Ok(found) = block_on(updater.check()) {
        if lock(&core.config).updates {
            lock(&core.runtime).update = found.map(|update| update.version);
            core.publish();
        }
    }
}

pub fn install(core: Arc<Core>) {
    if lock(&core.runtime).updating {
        return;
    }
    lock(&core.runtime).updating = true;
    core.publish();
    thread::spawn(move || {
        if let Err(error) = download_and_install(&core) {
            lock(&core.runtime).updating = false;
            core.publish();
            let _ = core.app.emit("notice", format!("Cannot update. {error}"));
        }
    });
}

fn download_and_install(core: &Core) -> Result<(), String> {
    let updater = core.app.updater().map_err(|error| error.to_string())?;
    let update = block_on(updater.check())
        .map_err(|error| error.to_string())?
        .ok_or("DriveBridge is already up to date")?;
    let bytes = block_on(update.download(|_, _| {}, || {})).map_err(|error| error.to_string())?;
    sync::stop(core);
    mount::stop(core);
    core.auth_process.kill();
    badges::remove();
    let _ = update.install(bytes);
    core.app.restart();
}
