mod annotate;
mod capture;
mod clipboard;
mod hotkeys;
mod output;
mod selection;
mod settings;

use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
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
    let arguments: Vec<_> = std::env::args().collect();
    if arguments.iter().any(|argument| argument == "--select-area") {
        if let Err(error) = selection::run() {
            eprintln!("Area selection failed: {error}");
        }
        return;
    }
    if arguments.iter().any(|argument| argument == "--settings") {
        if let Err(error) = settings::run_settings_window() {
            eprintln!("Could not open settings: {error}");
        }
        return;
    }

    run_tray_app();
}

fn run_tray_app() {
    let preferences = settings::Settings::load();
    let area_hotkey = hotkeys::parse_ctrl_shift_hotkey(&preferences.area_hotkey)
        .unwrap_or_else(|| hotkeys::parse_ctrl_shift_hotkey("Ctrl+Shift+X").unwrap());
    let full_screen_hotkey = hotkeys::parse_ctrl_shift_hotkey(&preferences.full_screen_hotkey)
        .unwrap_or_else(|| hotkeys::parse_ctrl_shift_hotkey("Ctrl+Shift+F").unwrap());

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let area_item = MenuItem::new("Capture Selected Area", true, None);
    let full_screen_item = MenuItem::new("Capture Full Screen", true, None);
    let settings_item = MenuItem::new("Settings…", true, None);
    let quit_item = MenuItem::new("Quit Snapr", true, None);
    let area_id = area_item.id().clone();
    let full_screen_id = full_screen_item.id().clone();
    let settings_id = settings_item.id().clone();
    let quit_id = quit_item.id().clone();

    let menu = Menu::new();
    if let Err(error) = menu.append_items(&[
        &area_item,
        &full_screen_item,
        &PredefinedMenuItem::separator(),
        &settings_item,
        &quit_item,
    ]) {
        eprintln!("Could not create Snapr menu: {error}");
        return;
    }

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
                    .with_menu(Box::new(menu.clone()))
                    .with_tooltip("Snapr — Ctrl+Shift+X to select an area")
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
                    Ok(manager) => {
                        if let Err(error) = manager.register(area_hotkey) {
                            eprintln!("Could not register {}: {error}", preferences.area_hotkey);
                        }
                        if let Err(error) = manager.register(full_screen_hotkey) {
                            eprintln!(
                                "Could not register {}: {error}",
                                preferences.full_screen_hotkey
                            );
                        }
                        hotkey_manager = Some(manager);
                    }
                    Err(error) => eprintln!("Could not start global hotkeys: {error}"),
                }

                println!(
                    "Snapr is running in the system tray. {} selects an area; {} captures all screens.",
                    preferences.area_hotkey, preferences.full_screen_hotkey
                );
            }
            Event::UserEvent(AppEvent::Hotkey(event))
                if event.state == HotKeyState::Pressed && event.id == area_hotkey.id() =>
            {
                launch_child("--select-area");
            }
            Event::UserEvent(AppEvent::Hotkey(event))
                if event.state == HotKeyState::Pressed && event.id == full_screen_hotkey.id() =>
            {
                capture_and_copy();
            }
            Event::UserEvent(AppEvent::Menu(event)) if event.id == area_id => {
                launch_child("--select-area");
            }
            Event::UserEvent(AppEvent::Menu(event)) if event.id == full_screen_id => {
                capture_and_copy();
            }
            Event::UserEvent(AppEvent::Menu(event)) if event.id == settings_id => {
                launch_child("--settings");
            }
            Event::UserEvent(AppEvent::Menu(event)) if event.id == quit_id => {
                MenuEvent::set_event_handler(None);
                if let Some(manager) = hotkey_manager.take() {
                    let _ = manager.unregister(area_hotkey);
                    let _ = manager.unregister(full_screen_hotkey);
                }
                tray.take();
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

fn launch_child(argument: &str) {
    let result = std::env::current_exe()
        .map_err(|error| error.to_string())
        .and_then(|executable| {
            std::process::Command::new(executable)
                .arg(argument)
                .spawn()
                .map(|_| ())
                .map_err(|error| error.to_string())
        });

    if let Err(error) = result {
        eprintln!("Could not launch Snapr window: {error}");
    }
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
