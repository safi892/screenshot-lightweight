use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Vec2,
};
use image::{RgbaImage, imageops};
use std::time::Instant;

use crate::{
    annotate::{self, Annotation, Tool},
    capture, output,
    settings::Settings,
};

pub fn run() -> eframe::Result {
    let capture_started = Instant::now();
    let screenshot = match capture::capture_primary_monitor() {
        Ok(screenshot) => screenshot,
        Err(error) => {
            eprintln!("Could not capture screen for area selection: {error}");
            return Ok(());
        }
    };
    eprintln!(
        "[SNAPR-PERF-20261218] primary capture: {} ms ({}x{})",
        capture_started.elapsed().as_millis(),
        screenshot.width(),
        screenshot.height()
    );

    let window_started = Instant::now();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_fullscreen(true)
            .with_decorations(false)
            .with_resizable(false)
            .with_window_level(egui::WindowLevel::AlwaysOnTop),
        ..Default::default()
    };

    eframe::run_native(
        "Snapr — Select Area",
        options,
        Box::new(move |creation_context| {
            Ok(Box::new(SnaprEditor::new(
                creation_context,
                screenshot,
                window_started,
            )))
        }),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditorMode {
    Selecting,
    Editing,
}

struct SnaprEditor {
    image: RgbaImage,
    texture: TextureHandle,
    settings: Settings,
    mode: EditorMode,
    selection_start: Option<Pos2>,
    selection_current: Option<Pos2>,
    tool: Tool,
    color: [u8; 4],
    stroke_width: f32,
    annotations: Vec<Annotation>,
    draft: Option<Annotation>,
    undo: Vec<Vec<Annotation>>,
    redo: Vec<Vec<Annotation>>,
    status: String,
    startup_started: Instant,
    first_frame_logged: bool,
}

impl SnaprEditor {
    fn new(
        creation_context: &eframe::CreationContext<'_>,
        image: RgbaImage,
        startup_started: Instant,
    ) -> Self {
        let settings = Settings::load();
        let texture_started = Instant::now();
        let texture = load_texture(&creation_context.egui_ctx, &image);
        eprintln!(
            "[SNAPR-PERF-20261218] preview texture setup: {} ms",
            texture_started.elapsed().as_millis()
        );
        Self {
            color: settings.annotation_color,
            stroke_width: settings.stroke_width,
            image,
            texture,
            settings,
            mode: EditorMode::Selecting,
            selection_start: None,
            selection_current: None,
            tool: Tool::Arrow,
            annotations: Vec::new(),
            draft: None,
            undo: Vec::new(),
            redo: Vec::new(),
            status: "Drag to select an area".to_owned(),
            startup_started,
            first_frame_logged: false,
        }
    }

    fn show_selection(&mut self, ui: &mut egui::Ui, context: &egui::Context) {
        if context.input(|input| input.key_pressed(egui::Key::Escape)) {
            context.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        let screen_rect = ui.max_rect();
        let response = ui.allocate_rect(screen_rect, Sense::click_and_drag());
        let painter = ui.painter_at(screen_rect);
        painter.image(
            self.texture.id(),
            screen_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );

        if response.drag_started() {
            self.selection_start = response.interact_pointer_pos();
            self.selection_current = self.selection_start;
        }
        if response.dragged() {
            self.selection_current = response.interact_pointer_pos();
        }

        if let (Some(start), Some(current)) = (self.selection_start, self.selection_current) {
            let selection = Rect::from_two_pos(start, current).intersect(screen_rect);
            draw_selection(&painter, screen_rect, selection);
            let scale_x = self.image.width() as f32 / screen_rect.width();
            let scale_y = self.image.height() as f32 / screen_rect.height();
            let width = (selection.width() * scale_x).round() as u32;
            let height = (selection.height() * scale_y).round() as u32;
            draw_dimension_label(&painter, selection, width, height);
        } else {
            draw_instruction(&painter, screen_rect);
        }

        if response.drag_stopped() {
            if let Some(end) = response.interact_pointer_pos() {
                self.selection_current = Some(end);
            }
            if let (Some(start), Some(end)) = (self.selection_start, self.selection_current) {
                if let Some(crop) =
                    crop_selection(&self.image, screen_rect, Rect::from_two_pos(start, end))
                {
                    self.image = crop;
                    self.texture = load_texture(context, &self.image);
                    self.mode = EditorMode::Editing;
                    self.status = "Area selected. Add annotations, then copy or save.".to_owned();
                    context.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                    context.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
                    context.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                        egui::WindowLevel::Normal,
                    ));
                    context.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(
                        1120.0, 780.0,
                    )));
                    context
                        .send_viewport_cmd(egui::ViewportCommand::Title("Snapr Editor".to_owned()));
                } else {
                    self.status = "Selection was too small; drag a larger area.".to_owned();
                }
            }
            self.selection_start = None;
            self.selection_current = None;
        }
    }

    fn show_editor(&mut self, ui: &mut egui::Ui, context: &egui::Context) {
        if context.input(|input| input.key_pressed(egui::Key::Escape)) {
            context.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        let command_keys = context.input(|input| {
            let modifiers = input.modifiers;
            (
                (modifiers.command || modifiers.ctrl) && input.key_pressed(egui::Key::C),
                (modifiers.command || modifiers.ctrl) && input.key_pressed(egui::Key::S),
                (modifiers.command || modifiers.ctrl)
                    && !modifiers.shift
                    && input.key_pressed(egui::Key::Z),
                (modifiers.command || modifiers.ctrl)
                    && modifiers.shift
                    && input.key_pressed(egui::Key::Z),
            )
        });
        if command_keys.0 {
            self.copy_capture();
        } else if command_keys.1 {
            self.save_capture();
        } else if command_keys.2 {
            self.undo();
        } else if command_keys.3 {
            self.redo();
        }

        let mut copy_clicked = false;
        let mut save_clicked = false;
        let mut settings_clicked = false;
        let mut close_clicked = false;

        ui.vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.tool, Tool::Arrow, "Arrow");
                ui.selectable_value(&mut self.tool, Tool::Line, "Line");
                ui.selectable_value(&mut self.tool, Tool::Rectangle, "Rectangle");
                ui.selectable_value(&mut self.tool, Tool::Ellipse, "Ellipse");
                ui.selectable_value(&mut self.tool, Tool::Pencil, "Pencil");

                ui.separator();
                self.color_picker(ui);
                ui.add(
                    egui::Slider::new(&mut self.stroke_width, 1.0..=16.0)
                        .text("Width")
                        .suffix(" px"),
                );
                ui.separator();
                if ui
                    .add_enabled(!self.undo.is_empty(), egui::Button::new("Undo"))
                    .clicked()
                {
                    self.undo();
                }
                if ui
                    .add_enabled(!self.redo.is_empty(), egui::Button::new("Redo"))
                    .clicked()
                {
                    self.redo();
                }
                if ui.button("Copy").clicked() {
                    copy_clicked = true;
                }
                if ui.button("Save…").clicked() {
                    save_clicked = true;
                }
                if ui.button("Settings").clicked() {
                    settings_clicked = true;
                }
                if ui.button("Close").clicked() {
                    close_clicked = true;
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{} × {} px",
                    self.image.width(),
                    self.image.height()
                ));
                ui.separator();
                ui.label(&self.status);
            });
            ui.add_space(6.0);

            let available = ui.available_rect_before_wrap();
            let image_size = fitted_size(
                self.image.width() as f32,
                self.image.height() as f32,
                available.size(),
            );
            let image_rect = Rect::from_center_size(available.center(), image_size);
            let response = ui.allocate_rect(image_rect, Sense::click_and_drag());
            let painter = ui.painter_at(image_rect);
            painter.image(
                self.texture.id(),
                image_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );

            let scale = image_size.x / self.image.width() as f32;
            for annotation in &self.annotations {
                annotate::paint_preview(&painter, annotation, image_rect, scale);
            }
            if let Some(draft) = &self.draft {
                annotate::paint_preview(&painter, draft, image_rect, scale);
            }

            if response.drag_started()
                && let Some(position) = response.interact_pointer_pos()
            {
                let point = screen_to_image(position, image_rect, &self.image);
                self.draft = Some(Annotation::new(
                    self.tool,
                    point,
                    self.color,
                    self.stroke_width,
                ));
            }
            if response.dragged()
                && let (Some(position), Some(draft)) =
                    (response.interact_pointer_pos(), self.draft.as_mut())
            {
                draft.extend_to(screen_to_image(position, image_rect, &self.image));
            }
            if response.drag_stopped()
                && let Some(annotation) = self.draft.take()
            {
                self.push_annotation(annotation);
            }
        });

        if copy_clicked {
            self.copy_capture();
        }
        if save_clicked {
            self.save_capture();
        }
        if settings_clicked {
            launch_settings_window();
        }
        if close_clicked {
            context.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn color_picker(&mut self, ui: &mut egui::Ui) {
        for color in [
            [235, 55, 55, 255],
            [40, 120, 245, 255],
            [35, 160, 95, 255],
            [245, 190, 35, 255],
            [255, 255, 255, 255],
            [20, 20, 20, 255],
        ] {
            let selected = self.color == color;
            let response = ui.add(
                egui::Button::new(" ")
                    .fill(Color32::from_rgba_unmultiplied(
                        color[0], color[1], color[2], color[3],
                    ))
                    .min_size(Vec2::new(22.0, 22.0))
                    .stroke(if selected {
                        Stroke::new(2.0, ui.visuals().strong_text_color())
                    } else {
                        Stroke::NONE
                    }),
            );
            if response.clicked() {
                self.color = color;
            }
        }
    }

    fn push_annotation(&mut self, annotation: Annotation) {
        self.undo.push(self.annotations.clone());
        if self.undo.len() > 50 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.annotations.push(annotation);
        self.status = format!("{} annotation(s)", self.annotations.len());
    }

    fn undo(&mut self) {
        if let Some(previous) = self.undo.pop() {
            self.redo.push(std::mem::take(&mut self.annotations));
            self.annotations = previous;
            self.status = format!("{} annotation(s)", self.annotations.len());
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::take(&mut self.annotations));
            self.annotations = next;
            self.status = format!("{} annotation(s)", self.annotations.len());
        }
    }

    fn copy_capture(&mut self) {
        self.status = match output::copy_annotated(&self.image, &self.annotations) {
            Ok(()) => "Copied annotated screenshot to clipboard".to_owned(),
            Err(error) => format!("Copy failed: {error}"),
        };
    }

    fn save_capture(&mut self) {
        self.status = match output::save_annotated(&self.image, &self.annotations, &self.settings) {
            Ok(Some(path)) => format!("Saved {}", path.display()),
            Ok(None) => "Save cancelled".to_owned(),
            Err(error) => format!("Save failed: {error}"),
        };
    }
}

impl eframe::App for SnaprEditor {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.first_frame_logged {
            eprintln!(
                "[SNAPR-PERF-20261218] window startup to first UI frame: {} ms",
                self.startup_started.elapsed().as_millis()
            );
            self.first_frame_logged = true;
        }
        let context = ui.ctx().clone();
        match self.mode {
            EditorMode::Selecting => self.show_selection(ui, &context),
            EditorMode::Editing => self.show_editor(ui, &context),
        }
    }
}

fn load_texture(context: &egui::Context, image: &RgbaImage) -> TextureHandle {
    let preview = texture_preview(image);
    let color_image = egui::ColorImage::from_rgba_unmultiplied(
        [preview.width() as usize, preview.height() as usize],
        preview.as_raw(),
    );
    context.load_texture("snapr-capture", color_image, TextureOptions::LINEAR)
}

fn texture_preview(image: &RgbaImage) -> RgbaImage {
    const MAX_TEXTURE_SIDE: u32 = 2048;
    let longest_side = image.width().max(image.height());
    if longest_side <= MAX_TEXTURE_SIDE {
        return image.clone();
    }

    let scale = MAX_TEXTURE_SIDE as f32 / longest_side as f32;
    let width = ((image.width() as f32 * scale).round() as u32).clamp(1, MAX_TEXTURE_SIDE);
    let height = ((image.height() as f32 * scale).round() as u32).clamp(1, MAX_TEXTURE_SIDE);
    let source_width = image.width() as usize;
    let source_height = image.height() as usize;
    let target_width = width as usize;
    let target_height = height as usize;
    let mut preview = RgbaImage::new(width, height);
    let source = image.as_raw();
    let target = preview.as_mut();

    for y in 0..target_height {
        let source_y = y * source_height / target_height;
        for x in 0..target_width {
            let source_x = x * source_width / target_width;
            let source_offset = (source_y * source_width + source_x) * 4;
            let target_offset = (y * target_width + x) * 4;
            target[target_offset..target_offset + 4]
                .copy_from_slice(&source[source_offset..source_offset + 4]);
        }
    }

    preview
}

fn screen_to_image(position: Pos2, image_rect: Rect, image: &RgbaImage) -> [f32; 2] {
    let scale_x = image.width() as f32 / image_rect.width();
    let scale_y = image.height() as f32 / image_rect.height();
    [
        ((position.x - image_rect.min.x) * scale_x).clamp(0.0, image.width() as f32),
        ((position.y - image_rect.min.y) * scale_y).clamp(0.0, image.height() as f32),
    ]
}

fn fitted_size(image_width: f32, image_height: f32, available: Vec2) -> Vec2 {
    let scale = (available.x / image_width)
        .min(available.y / image_height)
        .clamp(0.01, 1.0);
    Vec2::new(image_width * scale, image_height * scale)
}

fn launch_settings_window() {
    if let Ok(executable) = std::env::current_exe()
        && let Err(error) = std::process::Command::new(executable)
            .arg("--settings")
            .spawn()
    {
        eprintln!("Could not open settings: {error}");
    }
}

fn draw_instruction(painter: &egui::Painter, screen_rect: Rect) {
    let label_rect =
        Rect::from_min_size(screen_rect.min + Vec2::splat(16.0), Vec2::new(230.0, 36.0));
    painter.rect_filled(label_rect, 6.0, Color32::from_black_alpha(190));
    painter.text(
        label_rect.center(),
        Align2::CENTER_CENTER,
        "Drag to select · Esc to cancel",
        FontId::proportional(15.0),
        Color32::WHITE,
    );
}

fn draw_dimension_label(painter: &egui::Painter, selection: Rect, width: u32, height: u32) {
    let label = format!("{width} × {height} px");
    let position = Pos2::new(selection.min.x, (selection.min.y - 12.0).max(12.0));
    painter.text(
        position,
        Align2::LEFT_BOTTOM,
        label,
        FontId::proportional(14.0),
        Color32::WHITE,
    );
}

fn draw_selection(painter: &egui::Painter, screen_rect: Rect, selection_rect: Rect) {
    let selection_rect = selection_rect.intersect(screen_rect);
    let shade = Color32::from_black_alpha(115);
    let top = Rect::from_min_max(
        screen_rect.min,
        Pos2::new(screen_rect.max.x, selection_rect.min.y),
    );
    let bottom = Rect::from_min_max(
        Pos2::new(screen_rect.min.x, selection_rect.max.y),
        screen_rect.max,
    );
    let left = Rect::from_min_max(
        Pos2::new(screen_rect.min.x, selection_rect.min.y),
        Pos2::new(selection_rect.min.x, selection_rect.max.y),
    );
    let right = Rect::from_min_max(
        Pos2::new(selection_rect.max.x, selection_rect.min.y),
        Pos2::new(screen_rect.max.x, selection_rect.max.y),
    );

    for rect in [top, bottom, left, right] {
        if rect.is_positive() {
            painter.rect_filled(rect, 0.0, shade);
        }
    }
    painter.rect_stroke(
        selection_rect,
        0.0,
        Stroke::new(1.5, Color32::WHITE),
        StrokeKind::Inside,
    );
}

fn crop_selection(image: &RgbaImage, image_rect: Rect, selection: Rect) -> Option<RgbaImage> {
    if !image_rect.is_positive() || image.width() == 0 || image.height() == 0 {
        return None;
    }

    let selection = selection.intersect(image_rect);
    if !selection.is_positive() {
        return None;
    }

    let scale_x = image.width() as f32 / image_rect.width();
    let scale_y = image.height() as f32 / image_rect.height();
    let left = ((selection.min.x - image_rect.min.x) * scale_x)
        .floor()
        .clamp(0.0, image.width() as f32) as u32;
    let top = ((selection.min.y - image_rect.min.y) * scale_y)
        .floor()
        .clamp(0.0, image.height() as f32) as u32;
    let right = ((selection.max.x - image_rect.min.x) * scale_x)
        .ceil()
        .clamp(0.0, image.width() as f32) as u32;
    let bottom = ((selection.max.y - image_rect.min.y) * scale_y)
        .ceil()
        .clamp(0.0, image.height() as f32) as u32;

    if right <= left || bottom <= top {
        return None;
    }

    Some(imageops::crop_imm(image, left, top, right - left, bottom - top).to_image())
}

#[cfg(test)]
mod tests {
    use super::{crop_selection, fitted_size, texture_preview};
    use eframe::egui::{Pos2, Rect, Vec2};
    use image::{Rgba, RgbaImage};

    #[test]
    fn crop_selection_maps_drag_coordinates_to_image_pixels() {
        let image = RgbaImage::from_fn(10, 10, |x, y| Rgba([x as u8, y as u8, 0, 255]));
        let image_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(10.0, 10.0));
        let selection = Rect::from_two_pos(Pos2::new(8.0, 9.0), Pos2::new(2.0, 3.0));

        let crop = crop_selection(&image, image_rect, selection).unwrap();

        assert_eq!(crop.dimensions(), (6, 6));
        assert_eq!(crop.get_pixel(0, 0), &Rgba([2, 3, 0, 255]));
    }

    #[test]
    fn crop_selection_clips_to_screen_bounds() {
        let image = RgbaImage::from_pixel(10, 10, Rgba([5, 10, 15, 255]));
        let image_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(10.0, 10.0));
        let selection = Rect::from_two_pos(Pos2::new(-2.0, 3.0), Pos2::new(4.0, 12.0));

        let crop = crop_selection(&image, image_rect, selection).unwrap();

        assert_eq!(crop.dimensions(), (4, 7));
    }

    #[test]
    fn texture_preview_downscales_large_retina_screens_without_touching_source() {
        let image = RgbaImage::from_pixel(3584, 2240, Rgba([20, 40, 60, 255]));

        let preview = texture_preview(&image);

        assert_eq!(image.dimensions(), (3584, 2240));
        assert_eq!(preview.dimensions(), (2048, 1280));
    }

    #[test]
    fn texture_preview_samples_even_coordinates_when_halving_dimensions() {
        let image = RgbaImage::from_fn(4096, 4, |x, y| Rgba([x as u8, y as u8, 0, 255]));

        let preview = texture_preview(&image);

        assert_eq!(preview.dimensions(), (2048, 2));
        assert_eq!(preview.get_pixel(1, 0), &Rgba([2, 0, 0, 255]));
        assert_eq!(preview.get_pixel(2047, 1), &Rgba([254, 2, 0, 255]));
    }

    #[test]
    fn fitted_size_preserves_aspect_ratio_and_stays_inside_available_area() {
        let size = fitted_size(1920.0, 1080.0, Vec2::new(800.0, 500.0));

        assert_eq!(size, Vec2::new(800.0, 450.0));
    }
}
