//! Curated catalog shown on the Explore page. Every id is a real winget package id.

use crate::winget::Package;

pub struct Entry {
    pub category: &'static str,
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    /// Website used to look up the app icon.
    pub site: &'static str,
}

pub const CATEGORIES: [&str; 9] = [
    "All", "Browsers", "Media", "Utilities", "Developer", "Gaming & Chat", "Productivity", "Creative", "Security",
];

macro_rules! e {
    ($c:expr, $id:expr, $n:expr, $d:expr, $s:expr) => {
        Entry { category: $c, id: $id, name: $n, desc: $d, site: $s }
    };
}

pub static ENTRIES: &[Entry] = &[
    e!("Browsers", "Brave.Brave", "Brave", "Fast, private browser with built-in ad blocking", "brave.com"),
    e!("Browsers", "Mozilla.Firefox", "Firefox", "Open-source browser from Mozilla", "mozilla.org"),
    e!("Browsers", "Google.Chrome", "Google Chrome", "The most popular web browser", "chrome.com"),
    e!("Browsers", "Vivaldi.Vivaldi", "Vivaldi", "Highly customisable browser", "vivaldi.com"),
    e!("Media", "VideoLAN.VLC", "VLC media player", "Plays almost every video and audio format", "videolan.org"),
    e!("Media", "clsid2.mpc-hc", "MPC-HC", "Light and classic video player", "github.com/clsid2"),
    e!("Media", "Daum.PotPlayer", "PotPlayer", "Powerful video player with many options", "potplayer.daum.net"),
    e!("Media", "PeterPawlowski.foobar2000", "foobar2000", "Light and fast music player", "foobar2000.org"),
    e!("Media", "Spotify.Spotify", "Spotify", "Music streaming", "spotify.com"),
    e!("Media", "HandBrake.HandBrake", "HandBrake", "Convert and compress videos", "handbrake.fr"),
    e!("Media", "OBSProject.OBSStudio", "OBS Studio", "Screen recording and live streaming", "obsproject.com"),
    e!("Media", "Audacity.Audacity", "Audacity", "Free audio editor and recorder", "audacityteam.org"),
    e!("Media", "XBMCFoundation.Kodi", "Kodi", "Home theater media center", "kodi.tv"),
    e!("Utilities", "7zip.7zip", "7-Zip", "File archiver with a high compression ratio", "7-zip.org"),
    e!("Utilities", "Microsoft.PowerToys", "PowerToys", "Power-user tools from Microsoft", "microsoft.com"),
    e!("Utilities", "voidtools.Everything", "Everything", "Instant file search", "voidtools.com"),
    e!("Utilities", "ShareX.ShareX", "ShareX", "Screenshots, screen recording and sharing", "getsharex.com"),
    e!("Utilities", "Notepad++.Notepad++", "Notepad++", "Fast, light text and code editor", "notepad-plus-plus.org"),
    e!("Utilities", "SumatraPDF.SumatraPDF", "SumatraPDF", "Minimal PDF and ebook reader", "sumatrapdfreader.org"),
    e!("Utilities", "Flow-Launcher.Flow-Launcher", "Flow Launcher", "Quick app launcher and search", "flowlauncher.com"),
    e!("Utilities", "qBittorrent.qBittorrent", "qBittorrent", "Open-source torrent client", "qbittorrent.org"),
    e!("Utilities", "WinDirStat.WinDirStat", "WinDirStat", "See what is using your disk space", "windirstat.net"),
    e!("Utilities", "REALiX.HWiNFO", "HWiNFO", "Detailed hardware monitoring", "hwinfo.com"),
    e!("Utilities", "Rufus.Rufus", "Rufus", "Create bootable USB drives", "rufus.ie"),
    e!("Utilities", "Balena.Etcher", "balenaEtcher", "Flash OS images to USB and SD cards", "etcher.balena.io"),
    e!("Utilities", "AutoHotkey.AutoHotkey", "AutoHotkey", "Automation and custom shortcuts", "autohotkey.com"),
    e!("Utilities", "CPUID.CPU-Z", "CPU-Z", "CPU, RAM and motherboard info", "cpuid.com"),
    e!("Utilities", "Greenshot.Greenshot", "Greenshot", "Light screenshot tool", "getgreenshot.org"),
    e!("Developer", "Microsoft.VisualStudioCode", "Visual Studio Code", "The popular code editor", "code.visualstudio.com"),
    e!("Developer", "Git.Git", "Git", "Distributed version control", "git-scm.com"),
    e!("Developer", "Python.Python.3.13", "Python 3.13", "Python programming language", "python.org"),
    e!("Developer", "OpenJS.NodeJS.LTS", "Node.js LTS", "JavaScript runtime with npm", "nodejs.org"),
    e!("Developer", "Microsoft.WindowsTerminal", "Windows Terminal", "Modern terminal with tabs", "microsoft.com"),
    e!("Developer", "GitHub.GitHubDesktop", "GitHub Desktop", "Simple Git client", "desktop.github.com"),
    e!("Developer", "Docker.DockerDesktop", "Docker Desktop", "Containers on your PC", "docker.com"),
    e!("Developer", "Postman.Postman", "Postman", "API testing", "postman.com"),
    e!("Developer", "WinSCP.WinSCP", "WinSCP", "SFTP and FTP client", "winscp.net"),
    e!("Developer", "PuTTY.PuTTY", "PuTTY", "SSH and telnet client", "putty.org"),
    e!("Developer", "Rustlang.Rustup", "Rust (rustup)", "Rust toolchain installer", "rust-lang.org"),
    e!("Developer", "GoLang.Go", "Go", "Go programming language", "go.dev"),
    e!("Gaming & Chat", "Valve.Steam", "Steam", "The biggest PC game store", "steampowered.com"),
    e!("Gaming & Chat", "EpicGames.EpicGamesLauncher", "Epic Games Launcher", "Epic game store and free games", "epicgames.com"),
    e!("Gaming & Chat", "GOG.Galaxy", "GOG Galaxy", "DRM-free game library", "gog.com"),
    e!("Gaming & Chat", "Ubisoft.Connect", "Ubisoft Connect", "Ubisoft game launcher", "ubisoft.com"),
    e!("Gaming & Chat", "Discord.Discord", "Discord", "Voice, video and text chat", "discord.com"),
    e!("Gaming & Chat", "Telegram.TelegramDesktop", "Telegram", "Fast, secure messaging", "telegram.org"),
    e!("Gaming & Chat", "Zoom.Zoom", "Zoom", "Video meetings", "zoom.us"),
    e!("Productivity", "Notion.Notion", "Notion", "Notes, docs and projects", "notion.so"),
    e!("Productivity", "Obsidian.Obsidian", "Obsidian", "Markdown notes and knowledge base", "obsidian.md"),
    e!("Productivity", "TheDocumentFoundation.LibreOffice", "LibreOffice", "Free office suite", "libreoffice.org"),
    e!("Productivity", "Adobe.Acrobat.Reader.64-bit", "Adobe Acrobat Reader", "PDF reader", "adobe.com"),
    e!("Productivity", "Google.GoogleDrive", "Google Drive", "Cloud storage sync", "drive.google.com"),
    e!("Productivity", "Dropbox.Dropbox", "Dropbox", "Cloud storage sync", "dropbox.com"),
    e!("Creative", "GIMP.GIMP", "GIMP", "Free image editor", "gimp.org"),
    e!("Creative", "BlenderFoundation.Blender", "Blender", "3D modelling, animation and rendering", "blender.org"),
    e!("Creative", "Inkscape.Inkscape", "Inkscape", "Vector graphics editor", "inkscape.org"),
    e!("Creative", "KDE.Krita", "Krita", "Digital painting", "krita.org"),
    e!("Creative", "Figma.Figma", "Figma", "Interface design", "figma.com"),
    e!("Security", "Bitwarden.Bitwarden", "Bitwarden", "Open-source password manager", "bitwarden.com"),
    e!("Security", "KeePassXCTeam.KeePassXC", "KeePassXC", "Offline password manager", "keepassxc.org"),
    e!("Security", "Malwarebytes.Malwarebytes", "Malwarebytes", "Malware scanner", "malwarebytes.com"),
    e!("Security", "WireGuard.WireGuard", "WireGuard", "Fast, modern VPN", "wireguard.com"),
    e!("Security", "Proton.ProtonVPN", "Proton VPN", "Privacy-focused VPN", "protonvpn.com"),
    e!("Security", "WiresharkFoundation.Wireshark", "Wireshark", "Network packet analyzer", "wireshark.org"),
    e!("Security", "Insecure.Nmap", "Nmap", "Network scanner", "nmap.org"),
];

pub fn find(id: &str) -> Option<&'static Entry> {
    ENTRIES.iter().find(|e| e.id.eq_ignore_ascii_case(id))
}

pub fn site_for(id: &str) -> Option<&'static str> {
    find(id).map(|e| e.site).or_else(|| crate::ai::site_for(id))
}

pub fn package(e: &Entry) -> Package {
    Package { id: e.id.into(), name: e.name.into(), ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_categories_known() {
        let mut seen = std::collections::HashSet::new();
        for e in ENTRIES {
            assert!(seen.insert(e.id.to_lowercase()), "duplicate id {}", e.id);
            assert!(CATEGORIES.contains(&e.category), "unknown category {}", e.category);
            assert!(!e.site.is_empty());
        }
    }
}

