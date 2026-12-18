use std::{path::PathBuf, time::SystemTime};

use image::{DynamicImage, ImageFormat, RgbaImage};

use crate::{
    annotate::{self, Annotation},
    clipboard,
    settings::Settings,
};

pub fn copy_annotated(image: &RgbaImage, annotations: &[Annotation]) -> Result<(), String> {
    let rendered = annotate::render(image, annotations)?;
    clipboard::copy_image(&rendered)
}

pub fn save_annotated(
    image: &RgbaImage,
    annotations: &[Annotation],
    settings: &Settings,
) -> Result<Option<PathBuf>, String> {
    let rendered = annotate::render(image, annotations)?;
    let file_name = format!(
        "snapr-{}.{}",
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        settings.default_format.extension()
    );
    let mut dialog = rfd::FileDialog::new().set_file_name(&file_name);
    if settings.save_directory.is_dir() {
        dialog = dialog.set_directory(&settings.save_directory);
    }
    dialog = dialog
        .add_filter("PNG image", &["png"])
        .add_filter("JPEG image", &["jpg", "jpeg"]);

    let Some(mut path) = dialog.save_file() else {
        return Ok(None);
    };

    let format = match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("jpg" | "jpeg") => settings::ScreenshotFormat::Jpeg,
        Some("png") => settings::ScreenshotFormat::Png,
        _ => settings.default_format,
    };
    path.set_extension(format.extension());

    match format {
        settings::ScreenshotFormat::Png => rendered
            .save_with_format(&path, ImageFormat::Png)
            .map_err(|error| format!("Could not save PNG: {error}"))?,
        settings::ScreenshotFormat::Jpeg => DynamicImage::ImageRgba8(rendered)
            .to_rgb8()
            .save_with_format(&path, ImageFormat::Jpeg)
            .map_err(|error| format!("Could not save JPEG: {error}"))?,
    }

    Ok(Some(path))
}

mod settings {
    pub use crate::settings::ScreenshotFormat;
}
