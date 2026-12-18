use image::{RgbaImage, imageops};
use xcap::Monitor;

pub fn capture_primary_monitor() -> Result<RgbaImage, String> {
    let monitors = Monitor::all().map_err(|error| format!("Could not list monitors: {error}"))?;
    let primary_index = monitors
        .iter()
        .position(|monitor| monitor.is_primary().unwrap_or(false))
        .unwrap_or(0);
    let monitor = monitors
        .into_iter()
        .nth(primary_index)
        .ok_or_else(|| "No monitors were found".to_owned())?;

    monitor
        .capture_image()
        .map_err(|error| format!("Could not capture the primary monitor: {error}"))
}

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

    compose_screens(screens)
}

fn compose_screens(screens: Vec<(i64, i64, RgbaImage)>) -> Result<RgbaImage, String> {
    if screens.is_empty() {
        return Err("No monitors were found".to_owned());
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

#[cfg(test)]
mod tests {
    use super::compose_screens;

    use image::{Rgba, RgbaImage};

    #[test]
    fn combines_monitors_left_of_the_primary_origin() {
        let primary = RgbaImage::from_pixel(2, 2, Rgba([255, 0, 0, 255]));
        let left = RgbaImage::from_pixel(2, 2, Rgba([0, 0, 255, 255]));

        let desktop = compose_screens(vec![(0, 0, primary), (-2, 0, left)]).unwrap();

        assert_eq!(desktop.dimensions(), (4, 2));
        assert_eq!(desktop.get_pixel(0, 0), &Rgba([0, 0, 255, 255]));
        assert_eq!(desktop.get_pixel(2, 0), &Rgba([255, 0, 0, 255]));
    }

    #[test]
    fn preserves_empty_space_between_monitor_rectangles() {
        let top = RgbaImage::from_pixel(2, 1, Rgba([255, 0, 0, 255]));
        let bottom = RgbaImage::from_pixel(2, 1, Rgba([0, 0, 255, 255]));

        let desktop = compose_screens(vec![(0, 0, top), (0, 2, bottom)]).unwrap();

        assert_eq!(desktop.dimensions(), (2, 3));
        assert_eq!(desktop.get_pixel(0, 0), &Rgba([255, 0, 0, 255]));
        assert_eq!(desktop.get_pixel(0, 1), &Rgba([0, 0, 0, 0]));
        assert_eq!(desktop.get_pixel(0, 2), &Rgba([0, 0, 255, 255]));
    }
}
