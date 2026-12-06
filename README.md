# Manu OS

A clean, fast, private Windows 11 playbook for [AME Wizard](https://ameliorated.io), with a Linux-style option, plus **Manu Store**, a dark winget-based app store (apps, AI tools, open-source apps from GitHub).

## Install

1. Download **AME Wizard** from its official site: https://ameliorated.io (it is a separate tool by its own authors, so it is linked here and not re-hosted).
2. Download `ManuOS-Playbook.apbx` from the [latest release](../../releases/latest).
3. Open AME Wizard and drag the `.apbx` file onto it. Pick your options and run.
4. Try it in a VM first. It changes system settings.

## Updates

- **Manu Store** checks this repository on start. When a new release exists, an **Update** button appears at the bottom of the sidebar. One click downloads and swaps in the new version.
- **Playbook** updates are new `.apbx` files on the Releases page.

## Publishing a new version (maintainer)

```powershell
git tag v1.0.1
git push origin v1.0.1
```

GitHub Actions builds `ManuStore.exe` and `ManuOS-Playbook.apbx` and publishes the release. The repository name is baked into the app at build time.

For a private repository later, users put a token in `%LOCALAPPDATA%\ManuStore\update-token.txt`, or point `update-repo.txt` at another repository.

## Layout

- `src/` playbook (`playbook.conf`, `Configuration/`, `Executables/`)
- `manu-store/` Manu Store (Rust, egui)
- `toolbox/` Manu Toolbox sources
- `build.ps1` builds the `.apbx` (needs 7-Zip)

