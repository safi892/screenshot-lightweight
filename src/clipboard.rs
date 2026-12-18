use std::borrow::Cow;

use arboard::{Clipboard, ImageData};
use image::RgbaImage;

pub fn copy_image(image: &RgbaImage) -> Result<(), String> {
    let mut clipboard =
        Clipboard::new().map_err(|error| format!("Could not open clipboard: {error}"))?;
    clipboard
        .set_image(ImageData {
            width: image.width() as usize,
            height: image.height() as usize,
            bytes: Cow::Borrowed(image.as_raw()),
        })
        .map_err(|error| format!("Could not copy screenshot: {error}"))
}
