#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Badge {
    Synced,
    Syncing,
    Error,
}

fn inside(path: &str, parent: &str) -> bool {
    path.strip_prefix(parent.trim_end_matches('\\'))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
}

pub fn badge(status: &str, path: &str) -> Option<Badge> {
    let path = path.to_lowercase();
    let mut lines = status
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .peekable();
    while let Some(folder) = lines.next() {
        let ["f", root, synced, syncing] = folder[..] else {
            continue;
        };
        if !inside(&path, root) {
            continue;
        }
        let (mut skipped, mut pending, mut failed) = (false, false, false);
        while let Some(entry) = lines.next_if(|line| line.len() == 2) {
            let related = inside(&path, entry[1]) || inside(entry[1], &path);
            match entry[0] {
                "s" => skipped |= inside(&path, entry[1]),
                "p" => pending |= related,
                "e" => failed |= related,
                _ => {}
            }
        }
        return match () {
            _ if skipped => None,
            _ if failed => Some(Badge::Error),
            _ if pending || (synced == "0" && syncing == "1") => Some(Badge::Syncing),
            _ if synced == "1" => Some(Badge::Synced),
            _ => None,
        };
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{badge, Badge};

    const STATUS: &str = "F\tC:\\Users\\a\\Documents\t1\t0\nS\tC:\\Users\\a\\Documents\\GitHub\nP\tC:\\Users\\a\\Documents\\work\\new.txt\nE\tC:\\Users\\a\\Documents\\bad.bin\n";

    fn of(path: &str) -> Option<Badge> {
        badge(&STATUS.to_lowercase(), path)
    }

    #[test]
    fn follows_the_status_file() {
        assert_eq!(of("c:\\users\\a\\documents\\a.txt"), Some(Badge::Synced));
        assert_eq!(of("C:\\Users\\a\\Documents\\work"), Some(Badge::Syncing));
        assert_eq!(of("C:\\Users\\a\\Documents\\bad.bin"), Some(Badge::Error));
        assert_eq!(of("C:\\Users\\a\\Documents"), Some(Badge::Error));
        assert_eq!(of("C:\\Users\\a\\Documents\\GitHub\\x"), None);
        assert_eq!(of("C:\\Users\\a\\DocumentsOld"), None);
    }
}
