//! Download / install queue. One worker runs winget jobs sequentially, independent of the UI,
//! so work continues while the window is hidden in the tray.

use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

use eframe::egui::Context;
use regex::Regex;

use crate::ghinstall;
use crate::ghstore::Record;
use crate::github::Asset;
use crate::winget::{self, CREATE_NO_WINDOW};

/// Extra data for jobs that are not plain winget operations.
#[derive(Clone, Debug)]
pub enum Payload {
    GhInstall { repo: String, tag: String, asset: Asset },
    GhRemove(Record),
    OllamaPull(String),
    OllamaRemove(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Install,
    Upgrade,
    Uninstall,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Queued,
    Running,
    Done,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug)]
pub struct Job {
    pub id: u64,
    pub pkg_id: String,
    pub name: String,
    pub kind: Kind,
    pub state: State,
    /// 0..=1 while a download size is known, `None` = indeterminate.
    pub percent: Option<f32>,
    pub status: String,
    pub detail: String,
    pub payload: Option<Payload>,
}

impl Job {
    pub fn active(&self) -> bool {
        matches!(self.state, State::Queued | State::Running)
    }
}

pub enum Event {
    Finished { pkg_id: String, name: String, kind: Kind, ok: bool },
}

#[derive(Default)]
struct Inner {
    jobs: Vec<Job>,
    waiting: VecDeque<u64>,
    pids: HashMap<u64, u32>,
    next_id: u64,
}

type Shared = Arc<(Mutex<Inner>, Condvar)>;

pub struct Queue {
    shared: Shared,
    events: Receiver<Event>,
}

fn size_regex() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| {
        Regex::new(r"(?i)(\d+(?:\.\d+)?)\s*(KB|MB|GB)\s*/\s*(\d+(?:\.\d+)?)\s*(KB|MB|GB)").unwrap()
    })
}

fn to_mb(n: &str, unit: &str) -> f64 {
    let v: f64 = n.parse().unwrap_or(0.0);
    match unit.to_ascii_uppercase().as_str() {
        "KB" => v / 1024.0,
        "GB" => v * 1024.0,
        _ => v,
    }
}

/// Maps a winget exit code to (success, message).
pub fn outcome(code: i32) -> (bool, &'static str) {
    match code {
        0 => (true, "Done"),
        3010 | 1641 => (true, "Done - restart required"),
        -1978335189 | -1978335188 | -1978335135 => (true, "Already up to date"),
        -1978335212 => (false, "Package not found"),
        -1978335226 => (false, "Installer was cancelled"),
        _ => (false, "Failed"),
    }
}

impl Queue {
    pub fn new(ctx: &Context) -> Self {
        let shared: Shared = Arc::new((Mutex::new(Inner::default()), Condvar::new()));
        let (tx, rx) = channel();
        let s = shared.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || worker(s, tx, ctx));
        Queue { shared, events: rx }
    }

    /// Queues a job; returns false if the package already has an active job.
    pub fn enqueue(&self, pkg_id: &str, name: &str, kind: Kind) -> bool {
        self.enqueue_with(pkg_id, name, kind, None)
    }

    pub fn enqueue_with(&self, pkg_id: &str, name: &str, kind: Kind, payload: Option<Payload>) -> bool {
        let (lock, cv) = &*self.shared;
        let mut g = lock.lock().unwrap();
        if g.jobs.iter().any(|j| j.active() && j.pkg_id.eq_ignore_ascii_case(pkg_id)) {
            return false;
        }
        g.next_id += 1;
        let id = g.next_id;
        g.jobs.push(Job {
            id,
            pkg_id: pkg_id.to_string(),
            name: name.to_string(),
            kind,
            state: State::Queued,
            percent: None,
            status: "Waiting in queue".into(),
            detail: String::new(),
            payload,
        });
        g.waiting.push_back(id);
        cv.notify_one();
        true
    }

    pub fn cancel(&self, id: u64) {
        let (lock, _) = &*self.shared;
        let mut g = lock.lock().unwrap();
        if let Some(pos) = g.waiting.iter().position(|w| *w == id) {
            g.waiting.remove(pos);
            if let Some(j) = g.jobs.iter_mut().find(|j| j.id == id) {
                j.state = State::Cancelled;
                j.status = "Cancelled".into();
            }
        } else if let Some(pid) = g.pids.get(&id).copied() {
            if let Some(j) = g.jobs.iter_mut().find(|j| j.id == id) {
                j.state = State::Cancelled;
                j.status = "Cancelled".into();
            }
            kill_tree(pid);
        } else if let Some(j) = g.jobs.iter_mut().find(|j| j.id == id && j.state == State::Running) {
            j.state = State::Cancelled; // GitHub downloads poll this flag
            j.status = "Cancelled".into();
        }
    }

    pub fn cancel_all(&self) {
        let ids: Vec<u64> = self.snapshot().iter().filter(|j| j.active()).map(|j| j.id).collect();
        for id in ids {
            self.cancel(id);
        }
    }

    pub fn clear_finished(&self) {
        let (lock, _) = &*self.shared;
        lock.lock().unwrap().jobs.retain(|j| j.active());
    }

    pub fn snapshot(&self) -> Vec<Job> {
        self.shared.0.lock().unwrap().jobs.clone()
    }

    pub fn active_for(&self, pkg_id: &str) -> Option<Job> {
        self.shared.0.lock().unwrap().jobs.iter().find(|j| j.active() && j.pkg_id.eq_ignore_ascii_case(pkg_id)).cloned()
    }

    pub fn pending_count(&self) -> usize {
        self.shared.0.lock().unwrap().jobs.iter().filter(|j| j.active()).count()
    }

    pub fn drain_events(&self) -> Vec<Event> {
        self.events.try_iter().collect()
    }
}

fn kill_tree(pid: u32) {
    let _ = std::process::Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

fn update(shared: &Shared, id: u64, f: impl FnOnce(&mut Job)) {
    let mut g = shared.0.lock().unwrap();
    if let Some(j) = g.jobs.iter_mut().find(|j| j.id == id) {
        f(j);
    }
}

fn on_line(shared: &Shared, ctx: &Context, id: u64, line: &str) {
    let line = line.trim();
    if line.len() < 3 {
        return;
    }
    if let Some(m) = size_regex().captures(line) {
        let done = to_mb(&m[1], &m[2]);
        let total = to_mb(&m[3], &m[4]);
        if total > 0.0 {
            let (d, t) = (format!("{} {}", &m[1], m[2].to_uppercase()), format!("{} {}", &m[3], m[4].to_uppercase()));
            update(shared, id, |j| {
                if j.state == State::Running {
                    j.percent = Some(((done / total) as f32).clamp(0.0, 1.0));
                    j.status = format!("Downloading  {d} / {t}");
                }
            });
            ctx.request_repaint();
        }
        return;
    }
    let lower = line.to_ascii_lowercase();
    update(shared, id, |j| {
        if j.state != State::Running {
            return;
        }
        if lower.starts_with("downloading") {
            j.status = "Downloading...".into();
        } else if lower.contains("successfully verified installer hash") {
            j.status = "Verifying...".into();
            j.percent = None;
        } else if lower.contains("starting package install") {
            j.status = "Installing...".into();
            j.percent = None;
        } else if lower.contains("starting package uninstall") {
            j.status = "Removing...".into();
            j.percent = None;
        } else if lower.starts_with("found ") || lower.starts_with("this application") || lower.starts_with("license") {
            // informational noise
        } else {
            j.detail = line.to_string();
        }
    });
    ctx.request_repaint();
}

/// Reads a pipe and emits a "line" at every `\r` or `\n` (winget redraws progress with `\r`).
fn pump<R: Read>(mut r: R, mut on: impl FnMut(&str)) {
    let mut buf = [0u8; 4096];
    let mut acc: Vec<u8> = Vec::new();
    while let Ok(n) = r.read(&mut buf) {
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            if b == b'\r' || b == b'\n' {
                if !acc.is_empty() {
                    on(&String::from_utf8_lossy(&acc));
                    acc.clear();
                }
            } else {
                acc.push(b);
            }
        }
    }
    if !acc.is_empty() {
        on(&String::from_utf8_lossy(&acc));
    }
}

fn worker(shared: Shared, tx: Sender<Event>, ctx: Context) {
    loop {
        let id = {
            let (lock, cv) = &*shared;
            let mut g = lock.lock().unwrap();
            loop {
                if let Some(id) = g.waiting.pop_front() {
                    break id;
                }
                g = cv.wait(g).unwrap();
            }
        };
        let (pkg_id, name, kind, payload) = {
            let mut g = shared.0.lock().unwrap();
            let Some(j) = g.jobs.iter_mut().find(|j| j.id == id) else { continue };
            if j.state != State::Queued {
                continue;
            }
            j.state = State::Running;
            j.status = "Starting...".into();
            (j.pkg_id.clone(), j.name.clone(), j.kind, j.payload.clone())
        };
        ctx.request_repaint();
        let ok = match payload {
            Some(p @ (Payload::OllamaPull(_) | Payload::OllamaRemove(_))) => run_ollama(&shared, &ctx, id, p),
            Some(p) => run_gh(&shared, &ctx, id, p),
            None => run(&shared, &ctx, id, &pkg_id, kind),
        };
        let _ = tx.send(Event::Finished { pkg_id, name, kind, ok });
        ctx.request_repaint();
    }
}

/// Finds ollama.exe on PATH or in its default per-user install folder.
pub fn ollama_exe() -> Option<std::path::PathBuf> {
    if let Some(paths) = std::env::var_os("PATH") {
        if let Some(p) = std::env::split_paths(&paths).map(|d| d.join("ollama.exe")).find(|p| p.exists()) {
            return Some(p);
        }
    }
    let local = std::env::var("LOCALAPPDATA").ok()?;
    let p = std::path::PathBuf::from(local).join(r"Programs\Ollama\ollama.exe");
    p.exists().then_some(p)
}

fn ansi_regex() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"\x1b\[[0-9;?]*[A-Za-z]").unwrap())
}

fn percent_regex() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| Regex::new(r"(\d{1,3})%.*?(\d+(?:\.\d+)?\s?[KMG]B/\d+(?:\.\d+)?\s?[KMG]B)?\s*$").unwrap())
}

fn run_ollama(shared: &Shared, ctx: &Context, id: u64, payload: Payload) -> bool {
    let (verb, model) = match &payload {
        Payload::OllamaPull(m) => ("pull", m.clone()),
        Payload::OllamaRemove(m) => ("rm", m.clone()),
        _ => return false,
    };
    let fail = |msg: &str| {
        update(shared, id, |j| {
            j.state = State::Failed;
            j.status = msg.to_string();
        });
        false
    };
    let Some(exe) = ollama_exe() else { return fail("Ollama is not installed. Install it first (AI > Local runners).") };

    // `ollama pull` needs the background server; start it if it is not answering.
    let alive = std::process::Command::new(&exe).arg("list").creation_flags(CREATE_NO_WINDOW).output().map(|o| o.status.success()).unwrap_or(false);
    if !alive {
        update(shared, id, |j| j.status = "Starting Ollama...".into());
        let _ = std::process::Command::new(&exe).arg("serve").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).creation_flags(CREATE_NO_WINDOW).spawn();
        std::thread::sleep(std::time::Duration::from_secs(4));
    }

    let mut cmd = std::process::Command::new(&exe);
    cmd.args([verb, &model]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).creation_flags(CREATE_NO_WINDOW);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return fail(&format!("Could not start Ollama: {e}")),
    };
    shared.0.lock().unwrap().pids.insert(id, child.id());
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let handle = |s: Shared, c: Context| {
        move |raw: &str| {
            let line = ansi_regex().replace_all(raw, "").trim().to_string();
            if line.is_empty() {
                return;
            }
            let lower = line.to_ascii_lowercase();
            update(&s, id, |j| {
                if j.state != State::Running {
                    return;
                }
                if let Some(m) = percent_regex().captures(&line) {
                    let p: f32 = m[1].parse().unwrap_or(0.0);
                    j.percent = Some((p / 100.0).clamp(0.0, 1.0));
                    j.status = match m.get(2) {
                        Some(sz) => format!("Downloading  {}%  -  {}", &m[1], sz.as_str()),
                        None => format!("Downloading  {}%", &m[1]),
                    };
                } else if lower.contains("verifying") {
                    j.status = "Verifying...".into();
                    j.percent = None;
                } else if lower.contains("writing manifest") {
                    j.status = "Finishing...".into();
                    j.percent = None;
                } else if lower.starts_with("pulling manifest") {
                    j.status = "Connecting...".into();
                } else {
                    j.detail = line.clone();
                }
            });
            c.request_repaint();
        }
    };
    let (h1, h2) = (handle(shared.clone(), ctx.clone()), handle(shared.clone(), ctx.clone()));
    let t1 = std::thread::spawn(move || {
        if let Some(o) = out {
            pump(o, h1);
        }
    });
    let t2 = std::thread::spawn(move || {
        if let Some(e) = err {
            pump(e, h2);
        }
    });
    let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
    let _ = t1.join();
    let _ = t2.join();
    shared.0.lock().unwrap().pids.remove(&id);

    let mut success = false;
    update(shared, id, |j| {
        if j.state == State::Cancelled {
            return;
        }
        if code == 0 {
            j.state = State::Done;
            j.percent = Some(1.0);
            j.status = if verb == "rm" { "Removed".into() } else { "Ready - run it from Ollama, LM Studio or Open WebUI".into() };
            success = true;
        } else {
            j.state = State::Failed;
            j.status = if j.detail.is_empty() { format!("Failed (code {code})") } else { j.detail.clone() };
        }
    });
    success
}

fn run_gh(shared: &Shared, ctx: &Context, id: u64, payload: Payload) -> bool {
    let result: Result<String, String> = match payload {
        Payload::GhInstall { repo, tag, asset } => {
            let mut progress = |p: Option<f32>, status: String| {
                update(shared, id, |j| {
                    if j.state == State::Running {
                        j.percent = p;
                        j.status = status;
                    }
                });
                ctx.request_repaint();
            };
            let cancelled = || shared.0.lock().unwrap().jobs.iter().any(|j| j.id == id && j.state == State::Cancelled);
            ghinstall::install(&repo, &tag, &asset, &mut progress, &cancelled).map(|r| if r.kind == "portable" { "Installed - find it in the Start menu".to_string() } else { "Installed".to_string() })
        }
        Payload::OllamaPull(_) | Payload::OllamaRemove(_) => unreachable!(),
        Payload::GhRemove(rec) => ghinstall::uninstall(&rec).map(|_| if rec.kind == "portable" { "Uninstalled".to_string() } else { "Remove it in Windows Settings > Apps".to_string() }),
    };
    let mut success = false;
    update(shared, id, |j| {
        if j.state == State::Cancelled {
            return;
        }
        match &result {
            Ok(msg) => {
                j.state = State::Done;
                j.percent = Some(1.0);
                j.status = msg.clone();
                success = true;
            }
            Err(e) => {
                j.state = if e == "Cancelled" { State::Cancelled } else { State::Failed };
                j.status = e.clone();
            }
        }
    });
    success
}

fn run(shared: &Shared, ctx: &Context, id: u64, pkg_id: &str, kind: Kind) -> bool {
    let verb = match kind {
        Kind::Install => "install",
        Kind::Upgrade => "upgrade",
        Kind::Uninstall => "uninstall",
    };
    let mut args = vec![verb, "-e", "--id", pkg_id, "--silent", "--accept-source-agreements", "--disable-interactivity"];
    if kind != Kind::Uninstall {
        args.push("--accept-package-agreements");
    }
    let Some(mut cmd) = winget::command(&args) else {
        update(shared, id, |j| {
            j.state = State::Failed;
            j.status = "winget was not found on this PC".into();
        });
        return false;
    };
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            update(shared, id, |j| {
                j.state = State::Failed;
                j.status = format!("Could not start winget: {e}");
            });
            return false;
        }
    };
    shared.0.lock().unwrap().pids.insert(id, child.id());
    let out = child.stdout.take();
    let err = child.stderr.take();
    let (s1, c1) = (shared.clone(), ctx.clone());
    let t1 = std::thread::spawn(move || {
        if let Some(o) = out {
            pump(o, |l| on_line(&s1, &c1, id, l));
        }
    });
    let (s2, c2) = (shared.clone(), ctx.clone());
    let t2 = std::thread::spawn(move || {
        if let Some(e) = err {
            pump(e, |l| on_line(&s2, &c2, id, l));
        }
    });
    let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
    let _ = t1.join();
    let _ = t2.join();
    shared.0.lock().unwrap().pids.remove(&id);

    let (ok, msg) = outcome(code);
    let mut success = ok;
    update(shared, id, |j| {
        if j.state == State::Cancelled {
            success = false;
            return;
        }
        if ok {
            j.state = State::Done;
            j.percent = Some(1.0);
            j.status = if code == 0 && kind == Kind::Uninstall { "Uninstalled".into() } else { msg.into() };
        } else {
            j.state = State::Failed;
            j.status = if j.detail.is_empty() { format!("{msg} (code {code})") } else { format!("{msg} - {}", j.detail) };
        }
    });
    success
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_regex_reads_sizes() {
        let c = size_regex().captures("  ████░░░░  12.5 MB / 48.0 MB").unwrap();
        assert_eq!(&c[1], "12.5");
        assert_eq!(&c[4], "MB");
        assert!((to_mb("512", "KB") - 0.5).abs() < 1e-9);
    }

    #[test]
    fn exit_codes() {
        assert!(outcome(0).0);
        assert!(outcome(-1978335189).0);
        assert!(!outcome(1).0);
    }
}





