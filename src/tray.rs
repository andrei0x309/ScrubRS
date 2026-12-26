use std::thread;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum TrayAction {
    Show,
    Exit,
}

pub fn load_embedded_icon_rgba() -> Option<(Vec<u8>, u32, u32)> {
    let bytes = include_bytes!("../assets/icon.ico");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

pub fn setup_tray<F>(on_action: F) -> Option<TrayIcon>
where
    F: Fn(TrayAction) + Send + 'static,
{
    let menu = Menu::new();
    let show_item = MenuItem::new("Show UI", true, None);
    let exit_item = MenuItem::new("Exit App", true, None);

    let show_id = show_item.id().clone();
    let exit_id = exit_item.id().clone();

    let _ = menu.append(&show_item);
    let _ = menu.append(&exit_item);

    let (rgba, w, h) = load_embedded_icon_rgba()?;
    let icon = Icon::from_rgba(rgba, w, h).ok()?;

    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("ScrubRS")
        .with_icon(icon)
        .build()
        .ok()?;

    let menu_rx = MenuEvent::receiver();
    let tray_rx = TrayIconEvent::receiver();

    thread::spawn(move || {
        loop {
            while let Ok(event) = menu_rx.try_recv() {
                if event.id == show_id {
                    on_action(TrayAction::Show);
                } else if event.id == exit_id {
                    on_action(TrayAction::Exit);
                }
            }

            while let Ok(event) = tray_rx.try_recv() {
                if matches!(
                    event,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                ) {
                    on_action(TrayAction::Show);
                }
            }

            thread::sleep(std::time::Duration::from_millis(50));
        }
    });

    Some(tray)
}
