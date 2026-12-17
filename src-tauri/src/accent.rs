#[cfg(unix)]
pub fn color() -> Option<String> {
    let output = std::process::Command::new("gdbus")
        .args(["call", "--session", "--timeout", "2"])
        .args(["--dest", "org.freedesktop.portal.Desktop"])
        .args(["--object-path", "/org/freedesktop/portal/desktop"])
        .args(["--method", "org.freedesktop.portal.Settings.Read"])
        .args(["org.freedesktop.appearance", "accent-color"])
        .output()
        .ok()?;
    parse(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(unix)]
fn parse(reply: &str) -> Option<String> {
    let inside = reply.rsplit_once('(')?.1.split_once(')')?.0;
    let channels: Vec<f64> = inside
        .split(',')
        .filter_map(|part| part.trim().parse().ok())
        .collect();
    match channels[..] {
        [red, green, blue] if channels.iter().all(|value| (0.0..=1.0).contains(value)) => {
            let byte = |value: f64| (value * 255.0).round() as u8;
            Some(format!(
                "#{:02x}{:02x}{:02x}",
                byte(red),
                byte(green),
                byte(blue)
            ))
        }
        _ => None,
    }
}

#[cfg(windows)]
pub fn color() -> Option<String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\DWM")
        .ok()?;
    let value: u32 = key.get_value("AccentColor").ok()?;
    let [red, green, blue, _] = value.to_le_bytes();
    Some(format!("#{red:02x}{green:02x}{blue:02x}"))
}

#[cfg(all(test, unix))]
mod tests {
    use super::parse;

    #[test]
    fn reads_portal_reply() {
        assert_eq!(
            parse("(<<(1.0, 0.0, 0.5)>>,)\n").as_deref(),
            Some("#ff0080")
        );
        assert_eq!(parse(""), None);
    }
}
