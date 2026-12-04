const SMALLEST_FRACTION_OF_TARGET: f32 = 0.75;

#[must_use]
pub fn crisp_icon_side_px(design_side_px: f32, target_side_px: f32) -> f32 {
    if design_side_px <= target_side_px {
        return design_side_px * (target_side_px / design_side_px).floor();
    }
    let whole_fraction_px = design_side_px / (design_side_px / target_side_px).ceil();
    if whole_fraction_px >= target_side_px * SMALLEST_FRACTION_OF_TARGET {
        whole_fraction_px
    } else {
        target_side_px
    }
}
