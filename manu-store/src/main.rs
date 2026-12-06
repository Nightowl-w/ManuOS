#![windows_subsystem = "windows"]

mod ai;
mod app;
mod backdrop;
mod catalog;
mod ghinstall;
mod ghstore;
mod github;
mod icons;
mod kit;
mod queue;
mod theme;
mod tray;
mod updater;
mod winget;

use eframe::egui;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Returns false (after focusing the running copy) when Manu Store is already open.
fn single_instance() -> bool {
    unsafe {
        let suffix = std::env::var("MANU_STORE_INSTANCE").unwrap_or_default(); // lets tests run side by side
        let name = wide(&format!("Local\\ManuStoreSingleInstance{suffix}"));
        let _handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr()); // intentionally kept for the process lifetime
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let title = wide("Manu Store");
            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
            return false;
        }
    }
    true
}

fn main() -> eframe::Result {
    if !single_instance() {
        return Ok(());
    }
    let icon = image::load_from_memory(include_bytes!("../assets/icon.png"))
        .ok()
        .map(|i| i.resize(64, 64, image::imageops::FilterType::Lanczos3).to_rgba8())
        .map(|i| egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() })
        .unwrap_or_default();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Manu Store")
            .with_inner_size([1240.0, 800.0])
            .with_min_inner_size([980.0, 620.0])
            .with_transparent(true)
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native("Manu Store", options, Box::new(|cc| Ok(Box::new(app::ManuStore::new(cc)))))
}




