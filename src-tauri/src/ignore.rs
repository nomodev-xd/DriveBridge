use globset::{GlobBuilder, GlobMatcher};

pub const TEMPORARY: [&str; 7] = [
    "*.part",
    "*.crdownload",
    "*.tmp",
    "~$*",
    ".~lock.*",
    "desktop.ini",
    "Thumbs.db",
];

pub const TEMPLATE: &str = "# DriveBridge skips everything listed here. One rule per line.
#
# node_modules           any file or folder with this name
# *.iso                  any file with this extension
# Documents/GitHub       only the GitHub folder inside Documents
# !keep.iso              an exception to an earlier rule
";

struct Rule {
    include: bool,
    anchored: bool,
    directory_only: bool,
    pattern: String,
    matcher: GlobMatcher,
}

impl Rule {
    fn new(include: bool, anchored: bool, directory_only: bool, pattern: &str) -> Option<Self> {
        let glob = GlobBuilder::new(pattern)
            .literal_separator(true)
            .backslash_escape(true)
            .build()
            .ok()?;
        Some(Self {
            include,
            anchored,
            directory_only,
            pattern: pattern.to_string(),
            matcher: glob.compile_matcher(),
        })
    }

    fn parse(line: &str, folder: &str) -> Option<Self> {
        let line = line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') {
            return None;
        }
        let (include, line) = match line.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => (false, line),
        };
        let directory_only = line.ends_with('/');
        let mut line = line.trim_end_matches('/');
        let mut floating = false;
        while let Some(rest) = line.strip_prefix("**/") {
            line = rest;
            floating = true;
        }
        if line.is_empty() {
            return None;
        }
        if floating || !line.contains('/') {
            return Self::new(include, false, directory_only, line);
        }
        let line = line.trim_start_matches('/');
        let (first, rest) = line.split_once('/').unwrap_or((line, "**"));
        if first == "**" {
            return Self::new(include, false, directory_only, rest);
        }
        let matches_folder = first == "*" || first.to_lowercase() == folder.to_lowercase();
        matches_folder.then(|| Self::new(include, true, directory_only, rest))?
    }

    fn filter(&self) -> String {
        let pattern = self
            .pattern
            .trim_start_matches('/')
            .replace('{', "\\{")
            .replace('}', "\\}");
        let root = if self.anchored { "/" } else { "" };
        format!("{root}{pattern}")
    }

    fn matches(&self, path: &str, name: &str, directory: bool) -> bool {
        (directory || !self.directory_only)
            && self
                .matcher
                .is_match(if self.anchored { path } else { name })
    }
}

pub struct Rules(Vec<Rule>);

impl Rules {
    pub fn parse(text: &str, folder: &str) -> Self {
        let temporary = TEMPORARY
            .iter()
            .filter_map(|pattern| Rule::new(false, false, false, pattern));
        let custom = text.lines().filter_map(|line| Rule::parse(line, folder));
        Self(custom.chain(temporary).collect())
    }

    fn excluded(&self, path: &str, name: &str, directory: bool) -> bool {
        let temporary = self.0.len() - TEMPORARY.len();
        if self.0[temporary..]
            .iter()
            .any(|rule| rule.matches(path, name, directory))
        {
            return true;
        }
        self.0[..temporary]
            .iter()
            .rev()
            .find(|rule| rule.matches(path, name, directory))
            .is_some_and(|rule| !rule.include)
    }

    pub fn ignores(&self, relative: &str, directory: bool) -> bool {
        self.ignored_part(relative, directory).is_some()
    }

    pub fn ignored_part<'a>(&self, relative: &'a str, directory: bool) -> Option<&'a str> {
        let mut start = 0;
        loop {
            let end = relative[start..]
                .find('/')
                .map_or(relative.len(), |offset| start + offset);
            let last = end == relative.len();
            if self.excluded(&relative[..end], &relative[start..end], directory || !last) {
                return Some(&relative[..end]);
            }
            if last {
                return None;
            }
            start = end + 1;
        }
    }

    pub fn filters(&self) -> Vec<String> {
        let custom = self.0.len() - TEMPORARY.len();
        let (custom, temporary) = self.0.split_at(custom);
        let precedence: Vec<&Rule> = temporary.iter().chain(custom.iter().rev()).collect();
        let mut filters = Vec::new();
        let reincluded = |rule: &Rule, earlier: &[&Rule]| {
            earlier
                .iter()
                .any(|other| other.include && other.pattern == rule.pattern)
        };
        for (index, rule) in precedence.iter().enumerate() {
            if rule.include && rule.directory_only {
                break;
            }
            if !rule.include && rule.pattern != "**" && !reincluded(rule, &precedence[..index]) {
                filters.push(format!("- {}/**", rule.filter()));
            }
        }
        for rule in precedence {
            let sign = if rule.include { '+' } else { '-' };
            let pattern = rule.filter();
            let whole = rule.pattern == "**";
            if !rule.directory_only || whole {
                filters.push(format!("{sign} {pattern}"));
            }
            let below = format!("{sign} {pattern}/**");
            if !whole && !filters.contains(&below) {
                filters.push(below);
            }
        }
        filters
    }
}

#[cfg(test)]
mod tests {
    use super::Rules;

    fn rules(text: &str) -> Rules {
        Rules::parse(text, "Documents")
    }

    #[test]
    fn names_match_at_any_depth() {
        let rules = rules("node_modules\n*.iso\n");
        assert!(rules.ignores("a/node_modules/b.js", false));
        assert!(rules.ignores("disk.iso", false));
        assert!(!rules.ignores("a/disk.img", false));
    }

    #[test]
    fn paths_start_at_the_folder_name() {
        let rules = rules("Documents/GitHub\nPictures/raw\n");
        assert!(rules.ignores("GitHub", true));
        assert!(rules.ignores("GitHub/app/main.rs", false));
        assert!(!rules.ignores("work/GitHub/main.rs", false));
        assert!(!rules.ignores("raw/a.png", false));
    }

    #[test]
    fn later_exceptions_win() {
        let rules = rules("*.iso\n!keep.iso\n");
        assert!(!rules.ignores("keep.iso", false));
        assert!(rules.ignores("other.iso", false));
    }

    #[test]
    fn directory_rules_keep_files() {
        let rules = rules("build/\n");
        assert!(!rules.ignores("build", false));
        assert!(rules.ignores("build/out", false));
    }

    #[test]
    fn temporary_files_cannot_be_included() {
        assert!(rules("!a.part\n").ignores("a.part", false));
    }

    #[test]
    fn folders_are_pruned_before_exceptions() {
        let filters = rules("node_modules\n!keep.iso\n").filters();
        let position = |filter: &str| filters.iter().position(|item| item == filter).unwrap();
        assert!(position("- node_modules/**") < position("+ keep.iso"));
    }
}
