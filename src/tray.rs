use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem};
use tray_icon::{Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

const TRAY_ICON_SIZE: u32 = 32;
const TRAY_ICON_RGBA: &[u8] = include_bytes!("../assets/tray-icon-32.rgba");

pub enum TrayAction {
    OpenWindow,
    PauseAll,
    Quit,
}

pub struct TrayController {
    // Must stay alive for the process lifetime; dropping it removes the tray icon.
    _tray: Option<TrayIcon>,
    id_open: MenuId,
    id_pause_all: MenuId,
    id_quit: MenuId,
}

impl TrayController {
    pub fn new() -> Self {
        let menu = Menu::new();
        let item_open = MenuItem::new("Open RustLeech", true, None);
        let item_pause_all = MenuItem::new("Pause all", true, None);
        let item_quit = MenuItem::new("Quit", true, None);

        let id_open = item_open.id().clone();
        let id_pause_all = item_pause_all.id().clone();
        let id_quit = item_quit.id().clone();

        let _ = menu.append(&item_open);
        let _ = menu.append(&item_pause_all);
        let _ = menu.append(&item_quit);

        let icon = Icon::from_rgba(TRAY_ICON_RGBA.to_vec(), TRAY_ICON_SIZE, TRAY_ICON_SIZE)
            .expect("valid embedded tray icon");

        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("RustLeech")
            .with_icon(icon)
            .build()
            .ok();

        Self {
            _tray: tray,
            id_open,
            id_pause_all,
            id_quit,
        }
    }

    pub fn poll_actions(&self) -> Vec<TrayAction> {
        let mut actions = Vec::new();
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id == self.id_open {
                actions.push(TrayAction::OpenWindow);
            } else if ev.id == self.id_pause_all {
                actions.push(TrayAction::PauseAll);
            } else if ev.id == self.id_quit {
                actions.push(TrayAction::Quit);
            }
        }
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                ..
            } = ev
            {
                actions.push(TrayAction::OpenWindow);
            }
        }
        actions
    }
}
