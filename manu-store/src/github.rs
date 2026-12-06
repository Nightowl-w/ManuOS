//! GitHub search and release lookup (REST API, no account needed; an optional token raises limits).

use std::time::Duration;

use serde_json::Value;

#[derive(Clone, Debug, Default)]
pub struct GhRepo {
    pub full_name: String,
    pub description: String,
    pub stars: u64,
    pub forks: u64,
    pub language: String,
    pub license: String,
    pub topics: Vec<String>,
    pub homepage: String,
    pub html_url: String,
    pub updated: String,
}

impl GhRepo {
    pub fn id(&self) -> String {
        format!("gh:{}", self.full_name)
    }
    pub fn name(&self) -> &str {
        self.full_name.split('/').nth(1).unwrap_or(&self.full_name)
    }
    pub fn owner(&self) -> &str {
        self.full_name.split('/').next().unwrap_or("")
    }
    /// "12.3k stars  -  Rust  -  MIT"
    pub fn stats(&self) -> String {
        let mut s = format!("\u{2605} {}", human(self.stars));
        if !self.language.is_empty() {
            s.push_str(&format!("  -  {}", self.language));
        }
        if !self.license.is_empty() {
            s.push_str(&format!("  -  {}", self.license));
        }
        s
    }
}

pub fn human(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1e6)
    } else if n >= 1000 {
        format!("{:.1}k", n as f64 / 1e3)
    } else {
        n.to_string()
    }
}

#[derive(Clone, Debug)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub sha256: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Release {
    pub tag: String,
    pub assets: Vec<Asset>,
}

fn token() -> Option<String> {
    if let Ok(t) = std::env::var("GITHUB_TOKEN") {
        if !t.trim().is_empty() {
            return Some(t.trim().to_string());
        }
    }
    let p = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").ok()?).join("ManuStore").join("github-token.txt");
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn get_json(url: &str) -> Result<Value, String> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(15)).user_agent("ManuStore/1.0").build();
    let mut req = agent.get(url).set("Accept", "application/vnd.github+json").set("X-GitHub-Api-Version", "2022-11-28");
    if let Some(t) = token() {
        req = req.set("Authorization", &format!("Bearer {t}"));
    }
    match req.call() {
        Ok(r) => r.into_string().map_err(|e| e.to_string()).and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string())),
        Err(ureq::Error::Status(403, _)) | Err(ureq::Error::Status(429, _)) => {
            Err("GitHub rate limit reached. Wait a minute and try again (or add a token in %LOCALAPPDATA%\\ManuStore\\github-token.txt).".into())
        }
        Err(ureq::Error::Status(404, _)) => Err("Not found on GitHub.".into()),
        Err(ureq::Error::Status(c, _)) => Err(format!("GitHub returned HTTP {c}.")),
        Err(e) => Err(format!("Could not reach GitHub: {e}")),
    }
}

fn encode(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

pub fn parse_repos(v: &Value) -> Vec<GhRepo> {
    v.get("items")
        .and_then(|i| i.as_array())
        .map(|items| {
            items
                .iter()
                .map(|r| GhRepo {
                    full_name: s(r, "full_name"),
                    description: s(r, "description"),
                    stars: r.get("stargazers_count").and_then(|x| x.as_u64()).unwrap_or(0),
                    forks: r.get("forks_count").and_then(|x| x.as_u64()).unwrap_or(0),
                    language: s(r, "language"),
                    license: r.get("license").map(|l| s(l, "spdx_id")).filter(|x| x != "NOASSERTION").unwrap_or_default(),
                    topics: r.get("topics").and_then(|t| t.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).take(8).collect()).unwrap_or_default(),
                    homepage: s(r, "homepage"),
                    html_url: s(r, "html_url"),
                    updated: s(r, "pushed_at").chars().take(10).collect(),
                })
                .filter(|r| !r.full_name.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Searches repositories. `query` is a GitHub search expression.
pub fn search(query: &str) -> Result<Vec<GhRepo>, String> {
    let url = format!("https://api.github.com/search/repositories?q={}&sort=stars&order=desc&per_page=30", encode(query));
    Ok(parse_repos(&get_json(&url)?))
}

pub fn latest_release(full_name: &str) -> Result<Release, String> {
    let v = get_json(&format!("https://api.github.com/repos/{full_name}/releases/latest"))
        .map_err(|e| if e.starts_with("Not found") { "This project has no published releases to install.".to_string() } else { e })?;
    Ok(parse_release(&v))
}

pub fn parse_release(v: &Value) -> Release {
    let assets = v
        .get("assets")
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .map(|x| Asset {
                    name: s(x, "name"),
                    url: s(x, "browser_download_url"),
                    size: x.get("size").and_then(|n| n.as_u64()).unwrap_or(0),
                    sha256: x.get("digest").and_then(|d| d.as_str()).and_then(|d| d.strip_prefix("sha256:")).map(|h| h.to_lowercase()),
                })
                .filter(|a| !a.name.is_empty() && a.url.starts_with("https://"))
                .collect()
        })
        .unwrap_or_default();
    Release { tag: s(v, "tag_name"), assets }
}

/// Higher is better; `None` = not a Windows build we can install.
fn score(name: &str) -> Option<i32> {
    let n = name.to_lowercase();
    const BAD: [&str; 37] = [
        "linux", "macos", "darwin", "osx", ".dmg", ".deb", ".rpm", ".appimage", ".apk", "android", "ios", "arm64", "aarch64",
        "armv", "-arm", "_arm", ".sha", "sha256", ".sig", ".asc", ".txt", ".json", ".yml", ".yaml", "source", "symbols", ".pdb",
        ".blockmap", "wasm", "musl", "freebsd", ".pkg", ".snap", ".flatpak", ".tar", "-src", "src.",
    ];
    if BAD.iter().any(|b| n.contains(b)) {
        return None;
    }
    let ext = n.rsplit('.').next()?;
    let mut s = match ext {
        "msi" => 70,
        "exe" => 50,
        "zip" => 40,
        "msix" | "msixbundle" | "appx" | "appxbundle" => 30,
        _ => return None,
    };
    if n.contains("setup") || n.contains("install") {
        s += 15;
    }
    if n.contains("portable") {
        s -= 5;
    }
    if n.contains("x64") || n.contains("amd64") || n.contains("x86_64") || n.contains("win64") {
        s += 12;
    }
    if (n.contains("x86") && !n.contains("x86_64")) || n.contains("ia32") || n.contains("win32") {
        s -= 12;
    }
    if n.contains("win") {
        s += 8;
    }
    Some(s)
}

pub fn pick_asset(assets: &[Asset]) -> Option<&Asset> {
    assets.iter().filter_map(|a| score(&a.name).map(|s| (s, a))).max_by_key(|(s, _)| *s).map(|(_, a)| a)
}

pub const CATEGORIES: [(&str, &str); 7] = [
    ("Trending", "topic:windows-app stars:>500 archived:false"),
    ("Developer", "topic:developer-tools topic:windows stars:>500 archived:false"),
    ("Media", "topic:media-player stars:>800 archived:false"),
    ("Files & Utilities", "topic:file-manager stars:>800 archived:false"),
    ("Privacy", "topic:password-manager stars:>1000 archived:false"),
    ("Productivity", "topic:productivity topic:windows stars:>800 archived:false"),
    ("Terminal", "topic:terminal topic:windows stars:>1000 archived:false"),
];
/// Wraps free text into a safe repository search.
pub fn text_query(text: &str) -> String {
    let t: String = text.chars().filter(|c| c.is_alphanumeric() || " -_.".contains(*c)).collect();
    format!("{} in:name,description,topics fork:false archived:false", t.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(n: &str) -> Asset {
        Asset { name: n.into(), url: format!("https://x/{n}"), size: 1, sha256: None }
    }

    #[test]
    fn picks_windows_installer_over_other_platforms() {
        let assets = vec![
            a("app-1.0-linux-x64.tar.gz"),
            a("app-1.0.dmg"),
            a("app-1.0-win-arm64.zip"),
            a("app-1.0-win-x64.zip"),
            a("app-setup-1.0-x64.exe"),
            a("app-1.0-x64.msi"),
            a("checksums.sha256"),
        ];
        assert_eq!(pick_asset(&assets).unwrap().name, "app-1.0-x64.msi");
        let no_msi = vec![a("app-1.0.AppImage"), a("app-1.0-win-x64.zip"), a("app-setup.exe")];
        assert_eq!(pick_asset(&no_msi).unwrap().name, "app-setup.exe");
    }

    #[test]
    fn nothing_for_non_windows_releases() {
        assert!(pick_asset(&[a("src.zip"), a("app-linux-amd64.deb"), a("app-mac.dmg")]).is_none());
    }

    #[test]
    fn parses_search_and_release_json() {
        let v: Value = serde_json::from_str(
            r#"{"items":[{"full_name":"o/r","description":"d","stargazers_count":12300,"forks_count":4,"language":"Rust","license":{"spdx_id":"MIT"},"topics":["a"],"homepage":"","html_url":"https://github.com/o/r","pushed_at":"2025-01-02T00:00:00Z"}]}"#,
        )
        .unwrap();
        let r = parse_repos(&v);
        assert_eq!(r[0].stats(), "\u{2605} 12.3k  -  Rust  -  MIT");
        let rel: Value = serde_json::from_str(r#"{"tag_name":"v1","assets":[{"name":"a.msi","browser_download_url":"https://x/a.msi","size":5,"digest":"sha256:ABC"}]}"#).unwrap();
        let rel = parse_release(&rel);
        assert_eq!(rel.assets[0].sha256.as_deref(), Some("abc"));
    }

    #[test]
    fn text_query_is_sanitised() {
        assert_eq!(text_query("vlc\" OR x"), "vlc OR x in:name,description,topics fork:false archived:false");
    }
}


#[cfg(test)]
mod live {
    use super::*;

    /// Network check: `cargo test live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn search_and_pick_real_release() {
        let repos = search(&text_query("mpv")).expect("search");
        assert!(!repos.is_empty());
        for repo in ["mpvnet-player/mpv.net", "sharkdp/bat", "ShareX/ShareX"] {
            let rel = latest_release(repo).expect("release");
            let pick = pick_asset(&rel.assets).map(|a| a.name.clone());
            println!("{repo} {} -> {pick:?}", rel.tag);
            assert!(pick.is_some(), "no asset for {repo}");
        }
    }
}
