use eframe::egui::{self, Color32, Pos2, Rect, Stroke, StrokeKind, Vec2};
use image::RgbaImage;
use tiny_skia::{
    IntSize, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Rect as SkiaRect, Stroke as SkiaStroke,
    Transform,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Arrow,
    Line,
    Rectangle,
    Ellipse,
    Pencil,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Annotation {
    pub tool: Tool,
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub points: Vec<[f32; 2]>,
    pub color: [u8; 4],
    pub width: f32,
}

impl Annotation {
    pub fn new(tool: Tool, point: [f32; 2], color: [u8; 4], width: f32) -> Self {
        Self {
            tool,
            start: point,
            end: point,
            points: vec![point],
            color,
            width,
        }
    }

    pub fn extend_to(&mut self, point: [f32; 2]) {
        self.end = point;
        if self.tool == Tool::Pencil
            && self
                .points
                .last()
                .is_none_or(|last| distance_squared(*last, point) >= 1.0)
        {
            self.points.push(point);
        }
    }
}

pub fn paint_preview(
    painter: &egui::Painter,
    annotation: &Annotation,
    image_rect: Rect,
    scale: f32,
) {
    let color = Color32::from_rgba_unmultiplied(
        annotation.color[0],
        annotation.color[1],
        annotation.color[2],
        annotation.color[3],
    );
    let stroke = Stroke::new((annotation.width * scale).max(1.0), color);
    let map = |point: [f32; 2]| image_rect.min + Vec2::new(point[0] * scale, point[1] * scale);
    let start = map(annotation.start);
    let end = map(annotation.end);

    match annotation.tool {
        Tool::Arrow => {
            painter.line_segment([start, end], stroke);
            paint_arrow_head(painter, start, end, stroke.width, color);
        }
        Tool::Line => {
            painter.line_segment([start, end], stroke);
        }
        Tool::Rectangle => {
            let rect = Rect::from_two_pos(start, end);
            painter.rect_stroke(rect, 0.0, stroke, StrokeKind::Inside);
        }
        Tool::Ellipse => {
            let rect = Rect::from_two_pos(start, end);
            painter.add(egui::Shape::line(ellipse_points(rect), stroke));
        }
        Tool::Pencil => {
            if annotation.points.len() > 1 {
                let points = annotation.points.iter().map(|point| map(*point)).collect();
                painter.add(egui::Shape::line(points, stroke));
            } else {
                painter.circle_filled(start, stroke.width * 0.5, color);
            }
        }
    }
}

pub fn render(image: &RgbaImage, annotations: &[Annotation]) -> Result<RgbaImage, String> {
    let size = IntSize::from_wh(image.width(), image.height())
        .ok_or_else(|| "Screenshot dimensions are not supported".to_owned())?;
    let mut pixmap = Pixmap::from_vec(image.clone().into_raw(), size)
        .ok_or_else(|| "Could not prepare screenshot for annotation rendering".to_owned())?;

    for annotation in annotations {
        draw_annotation(&mut pixmap, annotation);
    }

    RgbaImage::from_raw(image.width(), image.height(), pixmap.data().to_vec())
        .ok_or_else(|| "Could not create annotated screenshot".to_owned())
}

fn draw_annotation(pixmap: &mut Pixmap, annotation: &Annotation) {
    let mut paint = Paint::default();
    paint.set_color_rgba8(
        annotation.color[0],
        annotation.color[1],
        annotation.color[2],
        annotation.color[3],
    );
    paint.anti_alias = true;

    let stroke = SkiaStroke {
        width: annotation.width.max(1.0),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    };
    let transform = Transform::identity();
    let start = annotation.start;
    let end = annotation.end;

    match annotation.tool {
        Tool::Arrow => {
            if let Some(path) = line_path(start, end) {
                pixmap.stroke_path(&path, &paint, &stroke, transform, None);
            }
            if let Some(path) = arrow_head_path(start, end, annotation.width.max(1.0)) {
                pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, transform, None);
            }
        }
        Tool::Line => {
            if let Some(path) = line_path(start, end) {
                pixmap.stroke_path(&path, &paint, &stroke, transform, None);
            }
        }
        Tool::Rectangle => {
            let (x, y, width, height) = normalized_rect(start, end);
            if let Some(rect) = SkiaRect::from_xywh(x, y, width, height) {
                let path = PathBuilder::from_rect(rect);
                pixmap.stroke_path(&path, &paint, &stroke, transform, None);
            }
        }
        Tool::Ellipse => {
            let (x, y, width, height) = normalized_rect(start, end);
            if let Some(rect) = SkiaRect::from_xywh(x, y, width, height) {
                let mut builder = PathBuilder::new();
                builder.push_oval(rect);
                if let Some(path) = builder.finish() {
                    pixmap.stroke_path(&path, &paint, &stroke, transform, None);
                }
            }
        }
        Tool::Pencil => {
            if annotation.points.len() == 1 {
                if let Some(path) = line_path(start, end) {
                    pixmap.stroke_path(&path, &paint, &stroke, transform, None);
                }
            } else {
                let mut builder = PathBuilder::new();
                builder.move_to(annotation.points[0][0], annotation.points[0][1]);
                for point in annotation.points.iter().skip(1) {
                    builder.line_to(point[0], point[1]);
                }
                if let Some(path) = builder.finish() {
                    pixmap.stroke_path(&path, &paint, &stroke, transform, None);
                }
            }
        }
    }
}

fn line_path(start: [f32; 2], end: [f32; 2]) -> Option<tiny_skia::Path> {
    let mut builder = PathBuilder::new();
    builder.move_to(start[0], start[1]);
    builder.line_to(end[0], end[1]);
    builder.finish()
}

fn arrow_head_path(start: [f32; 2], end: [f32; 2], width: f32) -> Option<tiny_skia::Path> {
    let dx = end[0] - start[0];
    let dy = end[1] - start[1];
    let length = (dx * dx + dy * dy).sqrt();
    if length < 1.0 {
        return None;
    }

    let ux = dx / length;
    let uy = dy / length;
    let head_length = (width * 4.0).clamp(10.0, 24.0);
    let head_half_width = head_length * 0.45;
    let base_x = end[0] - ux * head_length;
    let base_y = end[1] - uy * head_length;
    let perp_x = -uy * head_half_width;
    let perp_y = ux * head_half_width;

    let mut builder = PathBuilder::new();
    builder.move_to(end[0], end[1]);
    builder.line_to(base_x + perp_x, base_y + perp_y);
    builder.line_to(base_x - perp_x, base_y - perp_y);
    builder.close();
    builder.finish()
}

fn paint_arrow_head(painter: &egui::Painter, start: Pos2, end: Pos2, width: f32, color: Color32) {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let length = (dx * dx + dy * dy).sqrt();
    if length < 1.0 {
        return;
    }

    let ux = dx / length;
    let uy = dy / length;
    let head_length = (width * 4.0).clamp(10.0, 24.0);
    let half_width = head_length * 0.45;
    let base = Pos2::new(end.x - ux * head_length, end.y - uy * head_length);
    let perpendicular = Vec2::new(-uy * half_width, ux * half_width);
    painter.add(egui::Shape::convex_polygon(
        vec![end, base + perpendicular, base - perpendicular],
        color,
        Stroke::NONE,
    ));
}

fn ellipse_points(rect: Rect) -> Vec<Pos2> {
    let center = rect.center();
    let radius = rect.size() * 0.5;
    (0..=64)
        .map(|step| {
            let angle = step as f32 * std::f32::consts::TAU / 64.0;
            Pos2::new(
                center.x + radius.x * angle.cos(),
                center.y + radius.y * angle.sin(),
            )
        })
        .collect()
}

fn normalized_rect(start: [f32; 2], end: [f32; 2]) -> (f32, f32, f32, f32) {
    (
        start[0].min(end[0]),
        start[1].min(end[1]),
        (end[0] - start[0]).abs().max(1.0),
        (end[1] - start[1]).abs().max(1.0),
    )
}

fn distance_squared(left: [f32; 2], right: [f32; 2]) -> f32 {
    (right[0] - left[0]).powi(2) + (right[1] - left[1]).powi(2)
}

#[cfg(test)]
mod tests {
    use super::{Annotation, Tool, render};
    use image::{Rgba, RgbaImage};

    #[test]
    fn renders_rectangle_annotation_onto_screenshot() {
        let image = RgbaImage::from_pixel(32, 32, Rgba([0, 0, 0, 255]));
        let mut rectangle = Annotation::new(Tool::Rectangle, [4.0, 4.0], [255, 0, 0, 255], 2.0);
        rectangle.extend_to([24.0, 24.0]);

        let rendered = render(&image, &[rectangle]).unwrap();

        assert_eq!(rendered.dimensions(), image.dimensions());
        assert!(rendered.get_pixel(4, 12)[0] > 0);
        assert_eq!(rendered.get_pixel(12, 12), &Rgba([0, 0, 0, 255]));
    }
}
