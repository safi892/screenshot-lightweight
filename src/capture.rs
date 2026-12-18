use image::{RgbaImage, imageops};
use xcap::{Monitor, Window};

#[derive(Clone, Copy, Debug)]
pub struct OverlayGeometry {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug)]
pub struct WindowBounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub label: String,
}

pub fn capture_primary_monitor() -> Result<(RgbaImage, OverlayGeometry), String> {
    let monitors = Monitor::all().map_err(|error| format!("Could not list monitors: {error}"))?;
    let primary_index = monitors
        .iter()
        .position(|monitor| monitor.is_primary().unwrap_or(false))
        .unwrap_or(0);
    let monitor = monitors
        .into_iter()
        .nth(primary_index)
        .ok_or_else(|| "No monitors were found".to_owned())?;
    let geometry = overlay_geometry(&monitor)?;
    let image = monitor
        .capture_image()
        .map_err(|error| format!("Could not capture the primary monitor: {error}"))?;

    Ok((image, geometry))
}

pub fn primary_monitor_overlay_geometry() -> Result<OverlayGeometry, String> {
    let monitors = Monitor::all().map_err(|error| format!("Could not list monitors: {error}"))?;
    let monitor = monitors
        .iter()
        .find(|monitor| monitor.is_primary().unwrap_or(false))
        .or_else(|| monitors.first())
        .ok_or_else(|| "No monitors were found".to_owned())?;

    overlay_geometry(monitor)
}

fn overlay_geometry(monitor: &Monitor) -> Result<OverlayGeometry, String> {
    let x = monitor
        .x()
        .map_err(|error| format!("Could not read primary monitor position: {error}"))?;
    let y = monitor
        .y()
        .map_err(|error| format!("Could not read primary monitor position: {error}"))?;
    let width = monitor
        .width()
        .map_err(|error| format!("Could not read primary monitor width: {error}"))?;
    let height = monitor
        .height()
        .map_err(|error| format!("Could not read primary monitor height: {error}"))?;
    #[cfg(target_os = "windows")]
    let scale = monitor.scale_factor().unwrap_or(1.0).max(1.0);

    #[cfg(target_os = "windows")]
    let (x, y, width, height) = (
        x as f32 / scale,
        y as f32 / scale,
        width as f32 / scale,
        height as f32 / scale,
    );
    #[cfg(not(target_os = "windows"))]
    let (x, y, width, height) = (x as f32, y as f32, width as f32, height as f32);

    Ok(OverlayGeometry {
        x,
        y,
        width,
        height,
    })
}

pub fn primary_monitor_window_bounds(image: &RgbaImage) -> Vec<WindowBounds> {
    let Ok(monitors) = Monitor::all() else {
        return Vec::new();
    };
    let Some(monitor) = monitors
        .iter()
        .find(|monitor| monitor.is_primary().unwrap_or(false))
        .or_else(|| monitors.first())
    else {
        return Vec::new();
    };
    let (Ok(monitor_x), Ok(monitor_y), Ok(monitor_width), Ok(monitor_height)) =
        (monitor.x(), monitor.y(), monitor.width(), monitor.height())
    else {
        return Vec::new();
    };
    if monitor_width == 0 || monitor_height == 0 {
        return Vec::new();
    }

    let Ok(windows) = Window::all() else {
        return Vec::new();
    };
    let mapping = MonitorImageMap {
        origin_x: monitor_x,
        origin_y: monitor_y,
        scale_x: image.width() as f32 / monitor_width as f32,
        scale_y: image.height() as f32 / monitor_height as f32,
        image_width: image.width(),
        image_height: image.height(),
    };

    windows
        .into_iter()
        .filter_map(|window| {
            if window.is_minimized().unwrap_or(false) {
                return None;
            }
            let (Ok(x), Ok(y), Ok(width), Ok(height)) =
                (window.x(), window.y(), window.width(), window.height())
            else {
                return None;
            };
            if width < 48 || height < 32 {
                return None;
            }

            let title = window.title().unwrap_or_default().trim().to_owned();
            let app_name = window.app_name().unwrap_or_default().trim().to_owned();
            let label = match (app_name.is_empty(), title.is_empty()) {
                (false, false) => format!("{app_name} — {title}"),
                (false, true) => app_name,
                (true, false) => title,
                (true, true) => return None,
            };

            mapping.window_bounds(x, y, width, height, label)
        })
        .collect()
}

#[derive(Clone, Copy)]
struct MonitorImageMap {
    origin_x: i32,
    origin_y: i32,
    scale_x: f32,
    scale_y: f32,
    image_width: u32,
    image_height: u32,
}

impl MonitorImageMap {
    fn window_bounds(
        self,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        label: String,
    ) -> Option<WindowBounds> {
        let x = (i64::from(x) - i64::from(self.origin_x)) as f32 * self.scale_x;
        let y = (i64::from(y) - i64::from(self.origin_y)) as f32 * self.scale_y;
        let left = x.max(0.0);
        let top = y.max(0.0);
        let right = (x + width as f32 * self.scale_x).min(self.image_width as f32);
        let bottom = (y + height as f32 * self.scale_y).min(self.image_height as f32);
        if right - left < 2.0 || bottom - top < 2.0 {
            return None;
        }

        Some(WindowBounds {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
            label,
        })
    }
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
    use super::{MonitorImageMap, compose_screens};

    use image::{Rgba, RgbaImage};

    #[test]
    fn window_bounds_convert_logical_coordinates_to_retina_image_pixels() {
        let mapping = MonitorImageMap {
            origin_x: -200,
            origin_y: 10,
            scale_x: 2.0,
            scale_y: 2.0,
            image_width: 1000,
            image_height: 800,
        };
        let bounds = mapping
            .window_bounds(-150, 30, 200, 100, "Browser".to_owned())
            .unwrap();

        assert_eq!(bounds.x, 100.0);
        assert_eq!(bounds.y, 40.0);
        assert_eq!(bounds.width, 400.0);
        assert_eq!(bounds.height, 200.0);
    }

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
