//! Remembers which GitHub projects were installed through Manu Store (tab separated file).

use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub repo: String,
    pub tag: String,
    /// "portable" (unzipped by us, removable) or "installer" (removed via Windows Settings).
    pub kind: String,
    pub path: String,
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
    base.join("ManuStore")
}

fn file() -> PathBuf {
    data_dir().join("github-apps.tsv")
}

pub fn parse(text: &str) -> HashMap<String, Record> {
    text.lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            (p.len() == 4 && !p[0].is_empty()).then(|| {
                (p[0].to_lowercase(), Record { repo: p[0].into(), tag: p[1].into(), kind: p[2].into(), path: p[3].into() })
            })
        })
        .collect()
}

pub fn load() -> HashMap<String, Record> {
    parse(&std::fs::read_to_string(file()).unwrap_or_default())
}

fn write_all(map: &HashMap<String, Record>) {
    let _ = std::fs::create_dir_all(data_dir());
    let mut rows: Vec<&Record> = map.values().collect();
    rows.sort_by(|a, b| a.repo.cmp(&b.repo));
    let text: String = rows.iter().map(|r| format!("{}\t{}\t{}\t{}\n", r.repo, r.tag, r.kind, r.path)).collect();
    let _ = std::fs::write(file(), text);
}

pub fn save(rec: Record) {
    let mut m = load();
    m.insert(rec.repo.to_lowercase(), rec);
    write_all(&m);
}

pub fn remove(repo: &str) {
    let mut m = load();
    m.remove(&repo.to_lowercase());
    write_all(&m);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_rows() {
        let m = parse("Owner/Repo\tv1\tportable\tC:\\x\n\nbroken line\n");
        assert_eq!(m.len(), 1);
        assert_eq!(m["owner/repo"].kind, "portable");
    }
}
