//! Thin, testable wrapper around the `winget` command line client.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Package {
    pub id: String,
    pub name: String,
    pub version: String,
    pub available: String,
    pub source: String,
}

#[derive(Clone, Debug, Default)]
pub struct Details {
    pub version: String,
    pub publisher: String,
    pub description: String,
    pub homepage: String,
    pub license: String,
    pub stats: String,
    pub tags: Vec<String>,
}

/// Locates winget.exe (App Installer). Cached after the first lookup.
pub fn exe() -> Option<&'static PathBuf> {
    static EXE: OnceLock<Option<PathBuf>> = OnceLock::new();
    EXE.get_or_init(|| {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let p = PathBuf::from(local).join(r"Microsoft\WindowsApps\winget.exe");
            if p.exists() {
                return Some(p);
            }
        }
        std::env::var_os("PATH").and_then(|paths| {
            std::env::split_paths(&paths)
                .map(|d| d.join("winget.exe"))
                .find(|p| p.exists())
        })
    })
    .as_ref()
}

pub fn available() -> bool {
    exe().is_some()
}

/// Builds a hidden-window winget command.
pub fn command(args: &[&str]) -> Option<Command> {
    let mut c = Command::new(exe()?);
    c.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    Some(c)
}

/// Runs winget to completion and returns cleaned output lines
/// (progress redraws separated by `\r` are collapsed to their last state).
pub fn run_lines(args: &[&str]) -> Vec<String> {
    let Some(mut cmd) = command(args) else { return Vec::new() };
    let Ok(out) = cmd.output() else { return Vec::new() };
    clean_lines(&String::from_utf8_lossy(&out.stdout))
}

pub fn clean_lines(text: &str) -> Vec<String> {
    text.split('\n')
        .map(|l| {
            let l = l.trim_end_matches('\r');
            match l.rfind('\r') {
                Some(i) => l[i + 1..].to_string(),
                None => l.to_string(),
            }
        })
        .collect()
}

fn char_slice(s: &str, from: usize, to: Option<usize>) -> String {
    let it = s.chars().skip(from);
    match to {
        Some(t) if t > from => it.take(t - from).collect::<String>(),
        Some(_) => String::new(),
        None => it.collect::<String>(),
    }
    .trim()
    .to_string()
}

/// Start offset (in chars) of every column in a winget table header.
/// English headers are matched by title; other locales fall back to
/// "a column starts after two or more spaces".
fn header_columns(header: &str) -> Vec<(usize, String)> {
    const TITLES: [&str; 6] = ["Name", "Id", "Version", "Available", "Match", "Source"];
    let chars: Vec<char> = header.chars().collect();
    // word tokens with their start offsets
    let mut words: Vec<(usize, String)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == ' ' { i += 1; continue; }
        let s = i;
        while i < chars.len() && chars[i] != ' ' { i += 1; }
        words.push((s, chars[s..i].iter().collect()));
    }
    let known: Vec<(usize, String)> = words
        .iter()
        .filter(|(_, w)| TITLES.iter().any(|t| t.eq_ignore_ascii_case(w)))
        .cloned()
        .collect();
    if known.len() >= 3 && known[0].1.eq_ignore_ascii_case("Name") {
        return known;
    }
    let mut cols = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != ' ' && (i == 0 || (i >= 2 && chars[i - 1] == ' ' && chars[i - 2] == ' ')) {
            let mut j = i;
            while j < chars.len() && !(chars[j] == ' ' && j + 1 < chars.len() && chars[j + 1] == ' ') {
                j += 1;
            }
            cols.push((i, chars[i..j].iter().collect::<String>().trim().to_string()));
            i = j;
        } else {
            i += 1;
        }
    }
    cols
}
/// Parses the first fixed-width table in winget output (`search`, `list`, `upgrade`).
pub fn parse_table(lines: &[String]) -> Vec<Package> {
    // The separator line (-----) sits directly under the header.
    let Some(sep) = lines.iter().position(|l| l.len() > 20 && l.chars().all(|c| c == '-')) else {
        return Vec::new();
    };
    if sep == 0 {
        return Vec::new();
    }
    let cols = header_columns(&lines[sep - 1]);
    if cols.len() < 3 {
        return Vec::new();
    }
    let idx_of = |name: &str| cols.iter().position(|(_, t)| t.eq_ignore_ascii_case(name));
    let c_avail = idx_of("Available");
    let c_source = idx_of("Source").or_else(|| {
        // localized header: last column is the source unless it is the match column
        let last = cols.len() - 1;
        if last >= 3 && idx_of("Match") != Some(last) { Some(last) } else { None }
    });
    let end_of = |ci: usize| cols.get(ci + 1).map(|(s, _)| *s);

    let mut out = Vec::new();
    for line in &lines[sep + 1..] {
        if line.trim().is_empty() {
            if out.is_empty() { continue } else { break } // end of first table
        }
        let name = char_slice(line, cols[0].0, end_of(0));
        let id = char_slice(line, cols[1].0, end_of(1));
        if name.is_empty() || id.is_empty() || id.contains(' ') {
            continue;
        }
        let version = char_slice(line, cols[2].0, end_of(2));
        let available = c_avail.map(|c| char_slice(line, cols[c].0, end_of(c))).unwrap_or_default();
        let source = c_source.map(|c| char_slice(line, cols[c].0, end_of(c))).unwrap_or_default();
        out.push(Package { id, name, version, available, source });
    }
    out
}

pub fn search(query: &str) -> Vec<Package> {
    let q: String = query.chars().filter(|c| *c != '"').collect();
    let q = q.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let mut p = parse_table(&run_lines(&["search", q, "--source", "winget", "--accept-source-agreements", "--disable-interactivity"]));
    p.truncate(60);
    p
}

pub fn installed() -> Vec<Package> {
    parse_table(&run_lines(&["list", "--accept-source-agreements", "--disable-interactivity"]))
}

pub fn upgrades() -> Vec<Package> {
    parse_table(&run_lines(&["upgrade", "--accept-source-agreements", "--disable-interactivity"]))
}

pub fn details(id: &str) -> Details {
    parse_details(&run_lines(&["show", "-e", "--id", id, "--source", "winget", "--accept-source-agreements", "--disable-interactivity"]))
}

pub fn parse_details(lines: &[String]) -> Details {
    let mut d = Details::default();
    let mut key = String::new();
    let mut in_tags = false;
    for raw in lines {
        let indented = raw.starts_with(' ') || raw.starts_with('\t');
        let t = raw.trim();
        if t.is_empty() {
            continue;
        }
        if !indented {
            in_tags = false;
            if let Some((k, v)) = t.split_once(':') {
                key = k.trim().to_string();
                let v = v.trim().to_string();
                match key.as_str() {
                    "Version" => d.version = v,
                    "Publisher" => d.publisher = v,
                    "Description" => d.description = v,
                    "Homepage" => d.homepage = v,
                    "Publisher Url" if d.homepage.is_empty() => d.homepage = v,
                    "License" => d.license = v,
                    "Tags" => in_tags = true,
                    _ => {}
                }
            }
        } else if key == "Description" {
            if !d.description.is_empty() {
                d.description.push(' ');
            }
            d.description.push_str(t);
        } else if in_tags {
            d.tags.push(t.to_string());
        }
    }
    d.tags.truncate(8);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(s: &str) -> Vec<String> {
        clean_lines(s)
    }

    #[test]
    fn parses_search_table() {
        let out = "Name                       Id                         Version    Match\n\
                   -----------------------------------------------------------------------------\n\
                   VLC media player           VideoLAN.VLC               3.0.24     Moniker: vlc\n\
                   pympress                   Cimbali.pympress           1.8.6\n";
        let p = parse_table(&lines(out));
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].id, "VideoLAN.VLC");
        assert_eq!(p[0].name, "VLC media player");
        assert_eq!(p[0].version, "3.0.24");
        assert!(p[0].source.is_empty());
    }

    #[test]
    fn parses_upgrade_table_and_stops_at_footer() {
        let out = "Name                    Id                       Version    Available Source\n\
                   ---------------------------------------------------------------------------\n\
                   App Installer           Microsoft.AppInstaller   1.29.379.0 1.29.380  winget\n\
                   Git                     Git.Git                  2.50.0     2.51.0    winget\n\
                   \n\
                   2 upgrades available.\n";
        let p = parse_table(&lines(out));
        assert_eq!(p.len(), 2);
        assert_eq!(p[1].id, "Git.Git");
        assert_eq!(p[1].available, "2.51.0");
        assert_eq!(p[1].source, "winget");
    }

    #[test]
    fn ignores_progress_noise_before_table() {
        let out = "   - \r   \\ \r\nName   Id    Version\n------------------------------\nFoo    A.Foo 1.0\n";
        let p = parse_table(&lines(out));
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].name, "Foo");
    }

    #[test]
    fn parses_details() {
        let out = "Found Git [Git.Git]\nVersion: 2.51.0\nPublisher: The Git Development Community\nDescription: Git for\n  Windows distributed VCS\nHomepage: https://git-scm.com\nLicense: GPL-2.0\nTags:\n  git\n  vcs\nInstaller:\n  Type: inno\n";
        let d = parse_details(&lines(out));
        assert_eq!(d.version, "2.51.0");
        assert_eq!(d.description, "Git for Windows distributed VCS");
        assert_eq!(d.homepage, "https://git-scm.com");
        assert_eq!(d.tags, vec!["git", "vcs"]);
    }
}


