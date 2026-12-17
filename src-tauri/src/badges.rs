use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

pub struct Folder<'a> {
    pub root: &'a Path,
    pub synced: bool,
    pub syncing: bool,
    pub skipped: &'a BTreeSet<String>,
    pub pending: &'a BTreeSet<String>,
    pub failed: &'a BTreeSet<String>,
}

#[cfg(unix)]
pub fn location() -> Option<PathBuf> {
    Some(dirs::runtime_dir()?.join("drivebridge.status"))
}

#[cfg(windows)]
pub fn location() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join("DriveBridge").join("status"))
}

pub fn render<'a>(folders: impl Iterator<Item = Folder<'a>>) -> String {
    let mut text = String::new();
    for folder in folders {
        let root = folder.root.to_string_lossy();
        if root.contains(['\t', '\n']) {
            continue;
        }
        let flag = |value: bool| if value { '1' } else { '0' };
        text.push_str(&format!(
            "F\t{root}\t{}\t{}\n",
            flag(folder.synced),
            flag(folder.syncing)
        ));
        for (kind, paths) in [
            ('S', folder.skipped),
            ('P', folder.pending),
            ('E', folder.failed),
        ] {
            for relative in paths.iter().filter(|path| !path.contains(['\t', '\n'])) {
                let mut full = folder.root.to_path_buf();
                full.extend(relative.split('/').filter(|part| !part.is_empty()));
                text.push_str(&format!("{kind}\t{}\n", full.to_string_lossy()));
            }
        }
    }
    text
}

pub fn write(text: &str) {
    let Some(path) = location() else { return };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let temporary = path.with_extension("new");
    if fs::write(&temporary, text)
        .and_then(|()| fs::rename(&temporary, &path))
        .is_err()
    {
        eprintln!("Cannot write {}", path.display());
    }
}

pub fn remove() {
    if let Some(path) = location() {
        let _ = fs::remove_file(path);
    }
}

#[cfg(windows)]
pub fn refresh_explorer(roots: &[PathBuf]) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_UPDATEDIR, SHCNF_PATHW};
    for root in roots {
        let wide: Vec<u16> = root.as_os_str().encode_wide().chain([0]).collect();
        unsafe {
            SHChangeNotify(
                SHCNE_UPDATEDIR as i32,
                SHCNF_PATHW,
                wide.as_ptr().cast(),
                std::ptr::null(),
            )
        };
    }
}
