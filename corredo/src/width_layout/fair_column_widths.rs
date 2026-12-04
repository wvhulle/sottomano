#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn fair_column_widths(natural_widths: &[f32], room: f32) -> Vec<f32> {
    let mut narrowest_first: Vec<usize> = (0..natural_widths.len()).collect();
    narrowest_first.sort_by(|left, right| natural_widths[*left].total_cmp(&natural_widths[*right]));
    let mut allotted = vec![0.0; natural_widths.len()];
    narrowest_first
        .iter()
        .enumerate()
        .fold(room.max(0.0), |remaining, (handed_out, index)| {
            let still_waiting = (natural_widths.len() - handed_out) as f32;
            let width = natural_widths[*index].min(remaining / still_waiting);
            allotted[*index] = width;
            remaining - width
        });
    allotted
}
