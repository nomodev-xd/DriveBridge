use crate::{config::Stats, ignore::Rules};
use std::{fs, path::Path};

pub const SKIP_LIMIT: usize = 5000;
const KINDS: [&[&str]; 4] = [
    &[
        "jpg", "jpeg", "png", "gif", "webp", "heic", "svg", "bmp", "tif", "tiff", "raw",
    ],
    &["mp4", "mkv", "mov", "avi", "webm", "m4v"],
    &["mp3", "flac", "wav", "ogg", "m4a", "aac", "opus"],
    &[
        "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "txt", "md",
    ],
];

#[derive(Default)]
pub struct Scan {
    pub stats: Stats,
    pub skipped: Vec<String>,
}

pub fn scan(root: &Path, rules: &Rules) -> Scan {
    let mut result = Scan::default();
    visit(root, "", rules, &mut result);
    result
}

fn visit(directory: &Path, prefix: &str, rules: &Rules, result: &mut Scan) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let relative = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if kind.is_symlink() || rules.ignores(&relative, kind.is_dir()) {
            if result.skipped.len() < SKIP_LIMIT {
                result.skipped.push(relative);
            }
        } else if kind.is_dir() {
            visit(&entry.path(), &format!("{relative}/"), rules, result);
        } else if let Ok(metadata) = entry.metadata() {
            result.stats.files += 1;
            result.stats.bytes += metadata.len();
            result.stats.kinds[kind_of(&entry.path())] += metadata.len();
        }
    }
}

fn kind_of(path: &Path) -> usize {
    let extension = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    KINDS
        .iter()
        .position(|list| list.contains(&extension.as_str()))
        .unwrap_or(KINDS.len())
}
