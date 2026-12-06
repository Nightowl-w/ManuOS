//! Self-update for Manu Store.
//!
//! Looks at the latest GitHub release of the Manu OS repository. The repository
//! is baked in at build time (`MANU_UPDATE_REPO`, set by CI) and can be
//! overridden by `%LOCALAPPDATA%\ManuStore\update-repo.txt`. For a private
//! repository put a token in `%LOCALAPPDATA%\ManuStore\update-token.txt`;
//! assets are downloaded through the API URL so that works too.

use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::time::Duration;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug)]
pub struct Info {
    pub version: String,
    pub notes: String,
    pub page: String,
    pub exe_url: String,
    pub exe_size: u64,
    pub playbook_url: Option<String>,
}

fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("ManuStore")
}

fn read_file(name: &str) -> Option<String> {
    let s = std::fs::read_to_string(data_dir().join(name)).ok()?;
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

pub fn repo() -> Option<String> {
    read_file("update-repo.txt").or_else(|| option_env!("MANU_UPDATE_REPO").filter(|r| !r.is_empty()).map(str::to_string))
}

fn token() -> Option<String> {
    read_file("update-token.txt")
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(60)).user_agent("ManuStore-Updater").build()
}

fn get(url: &str, accept: &str) -> Result<ureq::Response, String> {
    let mut req = agent().get(url).set("Accept", accept);
    if let Some(t) = token() {
        req = req.set("Authorization", &format!("Bearer {t}"));
    }
    req.call().map_err(|e| e.to_string())
}

/// Numeric parts of "v1.2.3" -> [1, 2, 3].
pub fn parse_version(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).map_while(|p| p.parse::<u64>().ok()).collect()
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    let (mut a, mut b) = (parse_version(candidate), parse_version(current));
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    a > b
}

/// Returns the newest release if it is newer than this build.
pub fn check() -> Result<Option<Info>, String> {
    let repo = match repo() {
        Some(r) => r,
        None => return Ok(None),
    };
    let body = get(&format!("https://api.github.com/repos/{repo}/releases/latest"), "application/vnd.github+json")?
        .into_string()
        .map_err(|e| e.to_string())?;
    parse_release(&body)
}

pub fn parse_release(body: &str) -> Result<Option<Info>, String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let tag = v["tag_name"].as_str().unwrap_or_default().to_string();
    if tag.is_empty() || !is_newer(&tag, VERSION) {
        return Ok(None);
    }
    let mut exe: Option<(String, u64)> = None;
    let mut playbook = None;
    for a in v["assets"].as_array().cloned().unwrap_or_default() {
        let name = a["name"].as_str().unwrap_or_default().to_lowercase();
        let url = a["url"].as_str().unwrap_or_default().to_string();
        if name == "manustore.exe" {
            exe = Some((url, a["size"].as_u64().unwrap_or(0)));
        } else if name.ends_with(".apbx") {
            playbook = Some(url);
        }
    }
    let Some((exe_url, exe_size)) = exe else { return Ok(None) };
    Ok(Some(Info {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        notes: v["body"].as_str().unwrap_or_default().trim().to_string(),
        page: v["html_url"].as_str().unwrap_or_default().to_string(),
        exe_url,
        exe_size,
        playbook_url: playbook,
    }))
}

/// Downloads the new exe, then starts a helper that swaps it in after this
/// process exits and relaunches the store. The caller should exit right after.
pub fn download_and_install(info: &Info, progress: impl Fn(f32)) -> Result<(), String> {
    let dir = data_dir().join("update");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let new_exe = dir.join("ManuStore.new.exe");

    let resp = get(&info.exe_url, "application/octet-stream")?;
    let total = info.exe_size.max(1) as f32;
    let mut reader = resp.into_reader();
    let mut file = std::fs::File::create(&new_exe).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        progress((done as f32 / total).min(1.0));
    }
    drop(file);
    if info.exe_size > 0 && done != info.exe_size {
        let _ = std::fs::remove_file(&new_exe);
        return Err("The download was incomplete. Try again.".into());
    }
    // Sanity check: must be a Windows executable.
    let head = std::fs::read(&new_exe).map_err(|e| e.to_string())?;
    if head.len() < 1024 * 1024 || &head[..2] != b"MZ" {
        let _ = std::fs::remove_file(&new_exe);
        return Err("The downloaded file is not a valid Manu Store build.".into());
    }

    let target = std::env::current_exe().map_err(|e| e.to_string())?;
    let script = format!(
        "$ErrorActionPreference='SilentlyContinue'; Wait-Process -Id {pid} -Timeout 30; \
         for ($i=0; $i -lt 20; $i++) {{ Copy-Item -LiteralPath '{src}' -Destination '{dst}' -Force; if ($?) {{ break }}; Start-Sleep -Milliseconds 500 }}; \
         Remove-Item -LiteralPath '{src}' -Force; Start-Process -FilePath '{dst}'",
        pid = std::process::id(),
        src = new_exe.display().to_string().replace('\'', "''"),
        dst = target.display().to_string().replace('\'', "''"),
    );
    let writable = target.parent().map(|d| {
        let probe = d.join(".manu-write-test");
        let ok = std::fs::write(&probe, b"").is_ok();
        let _ = std::fs::remove_file(&probe);
        ok
    });
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.creation_flags(CREATE_NO_WINDOW);
    if writable == Some(true) {
        cmd.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]);
        cmd.spawn().map_err(|e| e.to_string())?;
    } else {
        // Program Files needs elevation: one UAC prompt, then it relaunches.
        let ps1 = dir.join("apply-update.ps1");
        std::fs::write(&ps1, &script).map_err(|e| e.to_string())?;
        let arg = format!(
            "Start-Process powershell.exe -Verb RunAs -WindowStyle Hidden -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','{}'",
            ps1.display().to_string().replace('\'', "''")
        );
        cmd.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &arg]);
        cmd.spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare() {
        assert!(is_newer("v1.0.1", "1.0.0"));
        assert!(is_newer("1.1", "1.0.9"));
        assert!(is_newer("2.0.0", "1.9.9"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("v0.9.0", "1.0.0"));
        assert!(!is_newer("garbage", "1.0.0"));
    }

    #[test]
    fn parses_release() {
        let body = r#"{"tag_name":"v99.0.0","html_url":"https://x/y","body":"notes",
            "assets":[{"name":"ManuOS-Playbook.apbx","url":"https://api/1","size":10},
                      {"name":"ManuStore.exe","url":"https://api/2","size":5000000}]}"#;
        let i = parse_release(body).unwrap().unwrap();
        assert_eq!(i.version, "99.0.0");
        assert_eq!(i.exe_url, "https://api/2");
        assert_eq!(i.playbook_url.as_deref(), Some("https://api/1"));
        assert!(parse_release(r#"{"tag_name":"v0.0.1","assets":[]}"#).unwrap().is_none());
    }
}
