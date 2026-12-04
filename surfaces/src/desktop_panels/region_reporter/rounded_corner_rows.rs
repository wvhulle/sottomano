use iced::{Rectangle, border::Radius};
use iced_exwlshell::reexport::BlurRegion;

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn corner_inset(radius: i32, step: i32) -> i32 {
    if step >= radius {
        return 0;
    }
    let from_edge = (radius - step) as f32 - 0.5;
    let reach = (radius as f32)
        .mul_add(radius as f32, -from_edge * from_edge)
        .sqrt();
    (radius as f32 - reach).ceil() as i32
}

#[allow(clippy::cast_possible_truncation)]
pub fn rounded_blur_rows(rect: Rectangle, radius: Radius) -> Vec<BlurRegion> {
    let left_edge = rect.x.ceil() as i32;
    let top_edge = rect.y.ceil() as i32;
    let width = (rect.x + rect.width).floor() as i32 - left_edge;
    let height = (rect.y + rect.height).floor() as i32 - top_edge;
    if width <= 0 || height <= 0 {
        return Vec::new();
    }
    let fitted = |corner: f32| (corner.round() as i32).clamp(0, width.min(height) / 2);
    let top_left = fitted(radius.top_left);
    let top_right = fitted(radius.top_right);
    let bottom_left = fitted(radius.bottom_left);
    let bottom_right = fitted(radius.bottom_right);
    let row = |top: i32, left: i32, right: i32| BlurRegion {
        x: left_edge + left,
        y: top,
        width: width - left - right,
        height: 1,
    };
    let top_rows = top_left.max(top_right);
    let bottom_rows = bottom_left.max(bottom_right);
    let top_corner_rows = (0..top_rows).map(|step| {
        row(
            top_edge + step,
            corner_inset(top_left, step),
            corner_inset(top_right, step),
        )
    });
    let bottom_corner_rows = (0..bottom_rows).map(|step| {
        row(
            top_edge + height - 1 - step,
            corner_inset(bottom_left, step),
            corner_inset(bottom_right, step),
        )
    });
    top_corner_rows
        .chain(bottom_corner_rows)
        .chain([BlurRegion {
            x: left_edge,
            y: top_edge + top_rows,
            width,
            height: height - top_rows - bottom_rows,
        }])
        .filter(|row| row.width > 0 && row.height > 0)
        .collect()
}
