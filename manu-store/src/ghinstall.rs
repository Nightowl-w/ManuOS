//! Downloads a GitHub release asset, verifies it when GitHub publishes a digest, and installs it.

use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::ghstore::{self, Record};
use crate::github::Asset;
use crate::winget::CREATE_NO_WINDOW;

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Runs a PowerShell snippet hidden and returns its exit code.
fn powershell(script: &str) -> Result<i32, String> {
    Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| e.to_string())
        .map(|s| s.code().unwrap_or(-1))
}

fn download(asset: &Asset, dest: &Path, progress: &mut dyn FnMut(Option<f32>, String), cancelled: &dyn Fn() -> bool) -> Result<(), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .user_agent("ManuStore/1.0")
        .build();
    let resp = agent.get(&asset.url).call().map_err(|e| format!("Download failed: {e}"))?;
    let total = resp.header("Content-Length").and_then(|v| v.parse::<u64>().ok()).unwrap_or(asset.size);
    let mut reader = resp.into_reader();
    let mut file = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 64 * 1024];
    let (mut done, mut last) = (0u64, Instant::now());
    loop {
        if cancelled() {
            drop(file);
            let _ = std::fs::remove_file(dest);
            return Err("Cancelled".into());
        }
        let n = reader.read(&mut buf).map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        if last.elapsed() > Duration::from_millis(120) {
            last = Instant::now();
            let mb = |b: u64| b as f64 / 1_048_576.0;
            if total > 0 {
                progress(Some((done as f32 / total as f32).min(1.0)), format!("Downloading  {:.1} MB / {:.1} MB", mb(done), mb(total)));
            } else {
                progress(None, format!("Downloading  {:.1} MB", mb(done)));
            }
        }
    }
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Picks the program to launch from an unzipped folder.
fn find_exe(dir: &Path, repo_name: &str) -> Option<PathBuf> {
    fn walk(dir: &Path, depth: u32, out: &mut Vec<(PathBuf, u64)>) {
        if depth > 3 {
            return;
        }
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, depth + 1, out);
                } else if p.extension().map(|x| x.eq_ignore_ascii_case("exe")).unwrap_or(false) {
                    out.push((p.clone(), e.metadata().map(|m| m.len()).unwrap_or(0)));
                }
            }
        }
    }
    let mut exes = Vec::new();
    walk(dir, 0, &mut exes);
    exes.retain(|(p, _)| {
        let n = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        !["unins", "uninstall", "update", "crash", "helper", "vc_redist", "setup"].iter().any(|b| n.contains(b))
    });
    let want = repo_name.to_lowercase().replace(['-', '_', ' '], "");
    exes.sort_by_key(|(p, size)| {
        let stem = p.file_stem().unwrap_or_default().to_string_lossy().to_lowercase().replace(['-', '_', ' '], "");
        (!(stem == want || stem.contains(&want) || want.contains(&stem)), std::cmp::Reverse(*size))
    });
    exes.into_iter().next().map(|(p, _)| p)
}

fn start_menu_link(name: &str) -> PathBuf {
    let appdata = std::env::var("APPDATA").unwrap_or_default();
    PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs").join(format!("{name}.lnk"))
}

pub fn install(
    repo: &str,
    tag: &str,
    asset: &Asset,
    progress: &mut dyn FnMut(Option<f32>, String),
    cancelled: &dyn Fn() -> bool,
) -> Result<Record, String> {
    let dl_dir = ghstore::data_dir().join("downloads");
    std::fs::create_dir_all(&dl_dir).map_err(|e| e.to_string())?;
    let file = dl_dir.join(&asset.name);
    download(asset, &file, progress, cancelled)?;

    if let Some(expected) = &asset.sha256 {
        progress(None, "Verifying checksum...".into());
        let got = sha256_file(&file)?;
        if &got != expected {
            let _ = std::fs::remove_file(&file);
            return Err("Checksum mismatch - the download was discarded".into());
        }
    }

    let path = file.to_string_lossy().to_string();
    let lower = asset.name.to_lowercase();
    let repo_name = repo.split('/').nth(1).unwrap_or(repo);
    let result = if lower.ends_with(".msi") {
        progress(None, "Installing... (approve the Windows prompt)".into());
        let script = format!(
            "$p = Start-Process msiexec.exe -ArgumentList '/i',{},'/qn','/norestart' -Verb RunAs -Wait -PassThru; exit $p.ExitCode",
            ps_quote(&format!("\"{path}\""))
        );
        match powershell(&script)? {
            0 | 3010 | 1641 => Ok(Record { repo: repo.into(), tag: tag.into(), kind: "installer".into(), path: String::new() }),
            c => Err(format!("The installer exited with code {c}")),
        }
    } else if lower.ends_with(".exe") {
        progress(None, "Installer opened - finish the setup window".into());
        let script = format!("$p = Start-Process -FilePath {} -Wait -PassThru; exit $p.ExitCode", ps_quote(&path));
        match powershell(&script)? {
            0 | 3010 => Ok(Record { repo: repo.into(), tag: tag.into(), kind: "installer".into(), path: String::new() }),
            c => Err(format!("The installer exited with code {c}")),
        }
    } else if lower.ends_with(".zip") {
        progress(None, "Unpacking...".into());
        let dest = ghstore::data_dir().join("apps").join(repo.replace('/', "-"));
        let _ = std::fs::remove_dir_all(&dest);
        std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
        let script = format!("Expand-Archive -LiteralPath {} -DestinationPath {} -Force", ps_quote(&path), ps_quote(&dest.to_string_lossy()));
        if powershell(&script)? != 0 {
            return Err("Could not unpack the archive".into());
        }
        let exe = find_exe(&dest, repo_name).ok_or("No program found inside the archive")?;
        let lnk = start_menu_link(repo_name);
        let script = format!(
            "$s = (New-Object -ComObject WScript.Shell).CreateShortcut({}); $s.TargetPath = {}; $s.WorkingDirectory = {}; $s.Save()",
            ps_quote(&lnk.to_string_lossy()),
            ps_quote(&exe.to_string_lossy()),
            ps_quote(&exe.parent().unwrap_or(&dest).to_string_lossy())
        );
        let _ = powershell(&script);
        Ok(Record { repo: repo.into(), tag: tag.into(), kind: "portable".into(), path: dest.to_string_lossy().to_string() })
    } else {
        let script = format!("Add-AppxPackage -Path {}", ps_quote(&path));
        match powershell(&script)? {
            0 => Ok(Record { repo: repo.into(), tag: tag.into(), kind: "installer".into(), path: String::new() }),
            _ => Err("Windows refused the package (it may be unsigned)".into()),
        }
    };
    let _ = std::fs::remove_file(&file);
    let rec = result?;
    ghstore::save(rec.clone());
    Ok(rec)
}

pub fn uninstall(rec: &Record) -> Result<(), String> {
    if rec.kind == "portable" {
        let name = rec.repo.split('/').nth(1).unwrap_or(&rec.repo);
        let _ = std::fs::remove_file(start_menu_link(name));
        let dir = PathBuf::from(&rec.path);
        // only ever delete inside our own apps folder
        if dir.starts_with(ghstore::data_dir().join("apps")) {
            std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
        }
    } else {
        let _ = Command::new("cmd").args(["/C", "start", "", "ms-settings:appsfeatures"]).creation_flags(CREATE_NO_WINDOW).spawn();
    }
    ghstore::remove(&rec.repo);
    Ok(())
}
