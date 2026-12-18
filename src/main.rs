mod capture;
mod clipboard;

use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};
use tao::{
    event::{Event, StartCause},
    event_loop::{ControlFlow, EventLoopBuilder},
};
use tray_icon::{
    Icon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

#[derive(Debug)]
enum AppEvent {
    Hotkey(GlobalHotKeyEvent),
    Menu(MenuEvent),
}

fn main() {
    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let capture_item = MenuItem::new("Capture Full Screen", true, None);
    let quit_item = MenuItem::new("Quit Snapr", true, None);
    let capture_id = capture_item.id().clone();
    let quit_id = quit_item.id().clone();

    let menu = Menu::new();
    if let Err(error) =
        menu.append_items(&[&capture_item, &PredefinedMenuItem::separator(), &quit_item])
    {
        eprintln!("Could not create Snapr menu: {error}");
        return;
    }

    let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyF);

    let mut tray = None;
    let mut hotkey_manager = None;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::NewEvents(StartCause::Init) => {
                let icon = match create_icon() {
                    Ok(icon) => icon,
                    Err(error) => {
                        eprintln!("Could not create Snapr tray icon: {error}");
                        *control_flow = ControlFlow::Exit;
                        return;
                    }
                };

                match TrayIconBuilder::new()
                    .with_menu(Box::new(menu))
                    .with_tooltip("Snapr — Ctrl+Shift+F to capture")
                    .with_icon(icon)
                    .build()
                {
                    Ok(icon) => tray = Some(icon),
                    Err(error) => {
                        eprintln!("Could not start Snapr tray icon: {error}");
                        *control_flow = ControlFlow::Exit;
                        return;
                    }
                }

                let menu_proxy = proxy.clone();
                MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event| {
                    let _ = menu_proxy.send_event(AppEvent::Menu(event));
                })));

                let hotkey_proxy = proxy.clone();
                GlobalHotKeyEvent::set_event_handler(Some(move |event| {
                    let _ = hotkey_proxy.send_event(AppEvent::Hotkey(event));
                }));

                match GlobalHotKeyManager::new() {
                    Ok(manager) => match manager.register(hotkey) {
                        Ok(()) => hotkey_manager = Some(manager),
                        Err(error) => {
                            eprintln!("Could not register Ctrl+Shift+F: {error}");
                            hotkey_manager = Some(manager);
                        }
                    },
                    Err(error) => eprintln!("Could not start global hotkeys: {error}"),
                }

                println!("Snapr is running in the system tray. Press Ctrl+Shift+F to capture.");
            }
            Event::UserEvent(AppEvent::Hotkey(event))
                if event.id == hotkey.id() && event.state == HotKeyState::Pressed =>
            {
                capture_and_copy();
            }
            Event::UserEvent(AppEvent::Menu(event)) if event.id == capture_id => {
                capture_and_copy();
            }
            Event::UserEvent(AppEvent::Menu(event)) if event.id == quit_id => {
                MenuEvent::set_event_handler(None);
                if let Some(manager) = hotkey_manager.take() {
                    let _ = manager.unregister(hotkey);
                }
                tray.take();
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

fn capture_and_copy() {
    match capture::capture_desktop().and_then(|image| {
        clipboard::copy_image(&image)?;
        Ok((image.width(), image.height()))
    }) {
        Ok((width, height)) => println!("Copied {width}×{height} screenshot to clipboard"),
        Err(error) => eprintln!("Screenshot failed: {error}"),
    }
}

fn create_icon() -> Result<Icon, tray_icon::BadIcon> {
    const SIZE: u32 = 32;
    let mut rgba = vec![0; (SIZE * SIZE * 4) as usize];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as i32 - 16;
            let dy = y as i32 - 16;
            let in_badge = dx * dx + dy * dy <= 225;
            let camera_body = (8..24).contains(&x) && (12..23).contains(&y);
            let camera_bump = (12..20).contains(&x) && (9..12).contains(&y);
            let lens = (x as i32 - 16).pow(2) + (y as i32 - 17).pow(2) <= 16;

            if in_badge {
                let color = if camera_body || camera_bump {
                    [255, 255, 255, 255]
                } else {
                    [44, 107, 237, 255]
                };
                let index = ((y * SIZE + x) * 4) as usize;
                rgba[index..index + 4].copy_from_slice(&color);
            }

            if in_badge && camera_body && lens {
                let index = ((y * SIZE + x) * 4) as usize;
                rgba[index..index + 4].copy_from_slice(&[44, 107, 237, 255]);
            }
        }
    }

    Icon::from_rgba(rgba, SIZE, SIZE)
}
