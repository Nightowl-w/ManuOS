//! System tray icon so downloads keep running when the window is closed.

use std::sync::mpsc::Sender;

use eframe::egui::{Context, ViewportCommand};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::app::Msg;

pub struct Tray {
    icon: TrayIcon,
}

fn show_window(ctx: &Context) {
    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
    ctx.request_repaint();
}

pub fn build(tx: Sender<Msg>, ctx: Context, rgba: Vec<u8>, w: u32, h: u32) -> Option<Tray> {
    let icon = Icon::from_rgba(rgba, w, h).ok()?;
    let open = MenuItem::new("Open Manu Store", true, None);
    let quit = MenuItem::new("Quit", true, None);
    let menu = Menu::new();
    menu.append_items(&[&open, &PredefinedMenuItem::separator(), &quit]).ok()?;
    let (open_id, quit_id) = (open.id().clone(), quit.id().clone());

    let (tx1, ctx1) = (tx.clone(), ctx.clone());
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        if e.id == open_id {
            show_window(&ctx1);
            let _ = tx1.send(Msg::Show);
        } else if e.id == quit_id {
            let _ = tx1.send(Msg::Quit);
            ctx1.request_repaint();
        }
    }));
    let (tx2, ctx2) = (tx, ctx);
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            show_window(&ctx2);
            let _ = tx2.send(Msg::Show);
        }
    }));

    let icon = TrayIconBuilder::new()
        .with_tooltip("Manu Store")
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .ok()?;
    Some(Tray { icon })
}

impl Tray {
    pub fn set_tooltip(&self, text: &str) {
        let _ = self.icon.set_tooltip(Some(text));
    }
}
