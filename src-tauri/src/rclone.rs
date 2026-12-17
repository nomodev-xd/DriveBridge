use crate::core::lock;
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::Mutex,
    time::SystemTime,
};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

pub const REMOTE: &str = "drive";
pub const MINIMUM_VERSION: &str = "1.60";

type Found = (PathBuf, Option<SystemTime>, String);
static FOUND: Mutex<Option<Found>> = Mutex::new(None);

#[derive(Default)]
pub struct Slot(Mutex<Option<Child>>);

impl Slot {
    pub fn store(&self, child: Child) {
        *lock(&self.0) = Some(child);
    }

    pub fn kill(&self) {
        if let Some(child) = lock(&self.0).as_mut() {
            let _ = child.kill();
        }
    }

    pub fn running(&self) -> bool {
        lock(&self.0).is_some()
    }

    pub fn wait(&self) -> Option<ExitStatus> {
        loop {
            {
                let mut slot = lock(&self.0);
                match slot.as_mut()?.try_wait() {
                    Ok(None) => {}
                    result => {
                        *slot = None;
                        return result.ok().flatten();
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    pub name: String,
    pub email: String,
    pub photo: String,
    pub total: Option<u64>,
    pub used: u64,
    pub trashed: u64,
    pub other: u64,
    pub free: Option<u64>,
}

pub fn binary() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "rclone.exe"
    } else {
        "rclone"
    };
    let beside = env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf));
    let search = env::var_os("PATH").unwrap_or_default();
    beside
        .into_iter()
        .chain(env::split_paths(&search))
        .map(|directory| directory.join(name))
        .find(|path| path.is_file())
}

pub fn version() -> Option<String> {
    let path = binary()?;
    let modified = fs::metadata(&path)
        .and_then(|metadata| metadata.modified())
        .ok();
    let mut found = lock(&FOUND);
    if let Some((cached, time, version)) = found.as_ref() {
        if *cached == path && *time == modified {
            return Some(version.clone());
        }
    }
    let output = hidden(Command::new(&path)).arg("version").output().ok();
    let version = output
        .and_then(|output| {
            let text = String::from_utf8_lossy(&output.stdout);
            let first = text.lines().next()?.strip_prefix("rclone v")?.trim();
            Some(first.to_string())
        })
        .unwrap_or_else(|| "unknown".into());
    *found = Some((path, modified, version.clone()));
    Some(version)
}

pub fn ready() -> bool {
    version().is_some_and(|version| recent(&version))
}

fn recent(version: &str) -> bool {
    let numbers = |text: &str| -> Vec<u32> {
        text.split(['.', '-'])
            .take(2)
            .map(|part| part.parse().unwrap_or(0))
            .collect()
    };
    numbers(version) >= numbers(MINIMUM_VERSION)
}

fn hidden(mut command: Command) -> Command {
    command.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

pub fn command(config: &Path) -> io::Result<Command> {
    let path = binary()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "rclone is not installed"))?;
    let mut command = hidden(Command::new(path));
    command.arg("--config").arg(config);
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        unsafe {
            command.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
    }
    Ok(command)
}

pub fn error_line(line: &str) -> Option<(Option<String>, String)> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let level = value["level"].as_str()?.to_ascii_lowercase();
    if !matches!(level.as_str(), "error" | "critical" | "fatal") {
        return None;
    }
    let message = value["msg"].as_str()?.trim().to_string();
    let object = value["object"].as_str().filter(|object| !object.is_empty());
    Some((object.map(str::to_string), message))
}

pub fn authorize(
    config: &Path,
    client_id: &str,
    client_secret: &str,
    slot: &Slot,
    open: impl Fn(&str),
) -> Result<(), String> {
    let mut command = command(config).map_err(|error| error.to_string())?;
    command.args(["authorize", REMOTE, "--auth-no-open-browser"]);
    if !client_id.is_empty() {
        command.args([client_id, client_secret]);
    }
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let mut stdout = child.stdout.take().ok_or("No output from rclone")?;
    let stderr = child.stderr.take().ok_or("No output from rclone")?;
    slot.store(child);

    let mut last_line = String::new();
    for line in BufReader::new(stderr).lines().map_while(Result::ok) {
        if let Some(start) = line
            .find("http://127.0.0.1")
            .filter(|_| line.contains("/auth?state="))
        {
            open(line[start..].trim());
        }
        last_line = line;
    }
    let mut output = String::new();
    stdout
        .read_to_string(&mut output)
        .map_err(|error| error.to_string())?;
    if !slot.wait().is_some_and(|status| status.success()) {
        return Err(format!("Sign-in was not completed. {last_line}"));
    }

    let token = output
        .split_once("--->")
        .and_then(|(_, rest)| rest.split_once("<---"))
        .map(|(token, _)| token.trim())
        .filter(|token| token.starts_with('{'))
        .ok_or("Google did not return an access token")?;
    write_config(config, client_id, client_secret, token).map_err(|error| error.to_string())
}

#[derive(Serialize)]
pub struct ApiClient {
    pub id: String,
    pub secret: String,
}

pub fn api_client(config: &Path) -> Option<ApiClient> {
    let text = fs::read_to_string(config).ok()?;
    let value = |key: &str| {
        text.lines()
            .filter_map(|line| line.split_once('='))
            .find(|(name, _)| name.trim() == key)
            .map(|(_, value)| value.trim().to_string())
    };
    Some(ApiClient {
        id: value("client_id")?,
        secret: value("client_secret")?,
    })
}

fn remote_command(config: &Path, arguments: &[&str]) -> Result<Command, String> {
    let mut command = command(config).map_err(|error| error.to_string())?;
    command.args(arguments).args([
        "--contimeout",
        "15s",
        "--timeout",
        "30s",
        "--retries",
        "1",
        "--use-json-log",
    ]);
    Ok(command)
}

fn failure(log: &[u8]) -> String {
    String::from_utf8_lossy(log)
        .lines()
        .rev()
        .find_map(error_line)
        .map(|(_, message)| message)
        .unwrap_or_default()
}

pub fn read_text(config: &Path, remote: &str) -> Result<Option<String>, String> {
    let output = remote_command(config, &["cat", remote])?
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(Some(String::from_utf8_lossy(&output.stdout).into_owned()))
    } else if output.status.code() == Some(3) {
        Ok(None)
    } else {
        Err(failure(&output.stderr))
    }
}

pub fn write_text(config: &Path, remote: &str, text: &str) -> Result<(), String> {
    let mut child = remote_command(config, &["rcat", remote])?
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    if let Some(mut input) = child.stdin.take() {
        input
            .write_all(text.as_bytes())
            .map_err(|error| error.to_string())?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(failure(&output.stderr))
    }
}

pub fn list_all(config: &Path, remote: &str, mut each: impl FnMut(&str)) -> Result<(), String> {
    let mut child = remote_command(config, &["lsf", "-R", "--fast-list", remote])?
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    if let Some(output) = child.stdout.take() {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            each(&line);
        }
    }
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    if output.status.success() || output.status.code() == Some(3) {
        Ok(())
    } else {
        Err(failure(&output.stderr))
    }
}

pub fn remove(config: &Path, base: &str, files: &Path, dirs: &[String]) -> Result<(), String> {
    let mut jobs: Vec<Vec<String>> = Vec::new();
    if files.is_file() {
        let list = files.to_string_lossy().into_owned();
        jobs.push(vec![
            "delete".into(),
            base.into(),
            "--files-from-raw".into(),
            list,
        ]);
    }
    for dir in dirs {
        jobs.push(vec!["purge".into(), format!("{base}/{dir}")]);
    }
    for job in jobs {
        let arguments: Vec<&str> = job.iter().map(String::as_str).collect();
        let output = remote_command(config, &arguments)?
            .output()
            .map_err(|error| error.to_string())?;
        if !output.status.success() && output.status.code() != Some(3) {
            return Err(failure(&output.stderr));
        }
    }
    Ok(())
}

pub fn save_client(path: &Path, client: &ApiClient) -> io::Result<()> {
    let mut file = private_file(path)?;
    writeln!(
        file,
        "client_id = {}\nclient_secret = {}",
        client.id, client.secret
    )
}

fn private_file(path: &Path) -> io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn write_config(path: &Path, client_id: &str, client_secret: &str, token: &str) -> io::Result<()> {
    let mut file = private_file(path)?;
    writeln!(file, "[{REMOTE}]\ntype = drive\nscope = drive")?;
    if !client_id.is_empty() {
        writeln!(
            file,
            "client_id = {client_id}\nclient_secret = {client_secret}"
        )?;
    }
    writeln!(file, "token = {token}")
}

pub fn account(config: &Path) -> Result<Account, String> {
    let output = command(config)
        .map_err(|error| error.to_string())?
        .args([
            "about",
            &format!("{REMOTE}:"),
            "--json",
            "--contimeout",
            "15s",
            "--timeout",
            "30s",
        ])
        .args([
            "--retries",
            "1",
            "--low-level-retries",
            "2",
            "--use-json-log",
        ])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        let log = String::from_utf8_lossy(&output.stderr);
        return Err(log
            .lines()
            .rev()
            .find_map(error_line)
            .map(|(_, message)| message)
            .unwrap_or_else(|| "Cannot read account information".into()));
    }
    let mut account: Account =
        serde_json::from_slice(&output.stdout).map_err(|error| error.to_string())?;
    if let Some(user) = access_token(config).and_then(|token| user(&token)) {
        account.name = user.display_name;
        account.email = user.email_address;
        account.photo = larger(&user.photo_link);
    }
    Ok(account)
}

fn larger(photo: &str) -> String {
    match photo.rsplit_once("=s") {
        Some((base, size)) if size.starts_with(|first: char| first.is_ascii_digit()) => {
            format!("{base}=s256")
        }
        _ => photo.to_string(),
    }
}

fn access_token(config: &Path) -> Option<String> {
    let text = fs::read_to_string(config).ok()?;
    let token = text
        .lines()
        .find_map(|line| line.strip_prefix("token = "))?;
    let token: serde_json::Value = serde_json::from_str(token).ok()?;
    Some(token["access_token"].as_str()?.to_string())
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct User {
    display_name: String,
    email_address: String,
    photo_link: String,
}

#[derive(Deserialize)]
struct About {
    user: User,
}

fn user(token: &str) -> Option<User> {
    let body = ureq::get("https://www.googleapis.com/drive/v3/about?fields=user")
        .header("Authorization", &format!("Bearer {token}"))
        .config()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(std::time::Duration::from_secs(15)))
        .build()
        .call()
        .ok()?
        .body_mut()
        .read_to_string()
        .ok()?;
    Some(serde_json::from_str::<About>(&body).ok()?.user)
}

#[cfg(test)]
mod tests {
    use super::{api_client, recent, save_client, ApiClient};

    #[test]
    fn compares_versions() {
        assert!(recent("1.76.1"));
        assert!(recent("1.60.0-DEV"));
        assert!(recent("2.0"));
        assert!(!recent("1.53.3"));
        assert!(!recent("unknown"));
    }

    #[test]
    fn keeps_api_client() {
        let path = std::env::temp_dir().join(format!("drivebridge-client-{}", std::process::id()));
        let client = ApiClient {
            id: "id".into(),
            secret: "se=cret".into(),
        };
        save_client(&path, &client).unwrap();
        let saved = api_client(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!((saved.id, saved.secret), (client.id, client.secret));
    }
}
