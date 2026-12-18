use image::{RgbaImage, imageops};
use xcap::Monitor;

pub fn capture_desktop() -> Result<RgbaImage, String> {
    let monitors = Monitor::all().map_err(|error| format!("Could not list monitors: {error}"))?;
    if monitors.is_empty() {
        return Err("No monitors were found".to_owned());
    }

    let mut screens = Vec::with_capacity(monitors.len());
    for monitor in monitors {
        let x = i64::from(
            monitor
                .x()
                .map_err(|error| format!("Could not read monitor position: {error}"))?,
        );
        let y = i64::from(
            monitor
                .y()
                .map_err(|error| format!("Could not read monitor position: {error}"))?,
        );
        let image = monitor
            .capture_image()
            .map_err(|error| format!("Could not capture a monitor: {error}"))?;
        screens.push((x, y, image));
    }

    let min_x = screens.iter().map(|(x, _, _)| *x).min().unwrap_or(0);
    let min_y = screens.iter().map(|(_, y, _)| *y).min().unwrap_or(0);
    let max_x = screens
        .iter()
        .map(|(x, _, image)| *x + i64::from(image.width()))
        .max()
        .unwrap_or(min_x);
    let max_y = screens
        .iter()
        .map(|(_, y, image)| *y + i64::from(image.height()))
        .max()
        .unwrap_or(min_y);

    let width = u32::try_from(max_x - min_x)
        .map_err(|_| "The combined desktop is too wide to capture".to_owned())?;
    let height = u32::try_from(max_y - min_y)
        .map_err(|_| "The combined desktop is too tall to capture".to_owned())?;
    let mut desktop = RgbaImage::new(width, height);

    for (x, y, screen) in screens {
        imageops::overlay(&mut desktop, &screen, x - min_x, y - min_y);
    }

    Ok(desktop)
}
