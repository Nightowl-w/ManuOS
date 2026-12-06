//! Background icon service: embedded catalog icons, disk cache, favicon / avatar lookup,
//! decoded into GPU textures on a small pool of worker threads.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};

use crate::catalog;
use crate::winget;

include!(concat!(env!("OUT_DIR"), "/embedded_icons.rs"));

const WORKERS: usize = 8;

#[derive(Default)]
struct Shared {
    textures: HashMap<String, TextureHandle>,
    pending: HashSet<String>,
    failed: HashSet<String>,
    stack: Vec<String>, // newest request is served first: it is the one on screen
}

#[derive(Clone)]
pub struct Icons {
    shared: Arc<(Mutex<Shared>, Condvar)>,
    dir: Arc<PathBuf>,
}

fn key(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() || "._+-".contains(c) { c } else { '_' }).collect()
}

impl Icons {
    pub fn new(ctx: &Context) -> Self {
        let base = std::env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
        let dir = base.join("ManuStore").join("icons");
        let _ = std::fs::create_dir_all(&dir);
        let icons = Icons { shared: Arc::new((Mutex::new(Shared::default()), Condvar::new())), dir: Arc::new(dir) };
        for _ in 0..WORKERS {
            let me = icons.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || me.worker(ctx));
        }
        // Decode every catalog icon up-front so the first screen is already complete.
        for e in catalog::ENTRIES {
            icons.request(e.id);
        }
        for e in crate::ai::ENTRIES {
            icons.request(e.id);
        }
        icons
    }

    fn request(&self, id: &str) {
        let (lock, cv) = &*self.shared;
        let mut s = lock.lock().unwrap();
        if s.textures.contains_key(id) || s.pending.contains(id) || s.failed.contains(id) {
            return;
        }
        s.pending.insert(id.to_string());
        s.stack.push(id.to_string());
        cv.notify_one();
    }

    /// Returns the texture if it is ready; otherwise queues a lookup (once).
    pub fn get(&self, id: &str) -> Option<TextureHandle> {
        if let Some(t) = self.shared.0.lock().unwrap().textures.get(id) {
            return Some(t.clone());
        }
        self.request(id);
        None
    }

    fn worker(&self, ctx: Context) {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(5))
            .timeout(Duration::from_secs(8))
            .user_agent("ManuStore/1.0")
            .build();
        loop {
            let id = {
                let (lock, cv) = &*self.shared;
                let mut s = lock.lock().unwrap();
                while s.stack.is_empty() {
                    s = cv.wait(s).unwrap();
                }
                s.stack.pop().unwrap()
            };
            let result = self.load_or_fetch(&agent, &id);
            let mut s = self.shared.0.lock().unwrap();
            s.pending.remove(&id);
            match result {
                Some(img) => {
                    let tex = ctx.load_texture(format!("icon:{id}"), img, TextureOptions::LINEAR);
                    s.textures.insert(id, tex);
                    ctx.request_repaint();
                }
                None => {
                    s.failed.insert(id);
                }
            }
        }
    }

    fn load_or_fetch(&self, agent: &ureq::Agent, id: &str) -> Option<ColorImage> {
        let k = key(id);
        if let Some((_, bytes)) = EMBEDDED.iter().find(|(name, _)| *name == k) {
            if let Some(img) = decode(bytes) {
                return Some(img);
            }
        }
        let png = self.dir.join(format!("{k}.png"));
        let none = self.dir.join(format!("{k}.none"));
        if let Ok(bytes) = std::fs::read(&png) {
            if let Some(img) = decode(&bytes) {
                return Some(img);
            }
        }
        if none.exists() {
            return None;
        }
        let Some(url) = icon_url(id) else {
            let _ = std::fs::write(&none, b"");
            return None;
        };
        let bytes = download(agent, &url)?; // network error: retry next launch, no negative cache
        match decode(&bytes) {
            Some(img) => {
                let _ = std::fs::write(&png, &bytes);
                Some(img)
            }
            None => {
                let _ = std::fs::write(&none, b"");
                None
            }
        }
    }
}

fn download(agent: &ureq::Agent, url: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let resp = agent.get(url).call().ok()?;
    let mut buf = Vec::new();
    resp.into_reader().take(2_000_000).read_to_end(&mut buf).ok()?;
    Some(buf)
}

fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?;
    if img.width() <= 16 {
        return None; // generic "globe" placeholder from the favicon service
    }
    let img = img.resize(96, 96, image::imageops::FilterType::Triangle).to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

/// Works out where to get an icon for a package id.
fn icon_url(id: &str) -> Option<String> {
    // GitHub repositories use the owner's avatar.
    if let Some(repo) = id.strip_prefix("gh:") {
        let owner = repo.split('/').next()?;
        return Some(format!("https://github.com/{owner}.png?size=128"));
    }
    if id.starts_with("ollama:") {
        return Some("https://www.google.com/s2/favicons?domain=ollama.com&sz=128".to_string());
    }
    let home = match catalog::site_for(id) {
        Some(s) => s.to_string(),
        None => {
            if id.contains('\\') {
                return None; // ARP / MSIX entries have no manifest
            }
            let d = winget::details(id);
            if d.homepage.is_empty() {
                return None;
            }
            d.homepage
        }
    };
    let h = home.trim().trim_start_matches("https://").trim_start_matches("http://");
    let mut parts = h.splitn(2, '/');
    let host = parts.next()?.to_lowercase();
    let path = parts.next().unwrap_or("");
    if host.is_empty() {
        return None;
    }
    if host == "github.com" || host == "www.github.com" {
        let owner = path.split('/').find(|s| !s.is_empty())?;
        return Some(format!("https://github.com/{owner}.png?size=128"));
    }
    Some(format!("https://www.google.com/s2/favicons?domain={host}&sz=128"))
}


