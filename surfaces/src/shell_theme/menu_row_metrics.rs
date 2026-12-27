use corredo::popovers::MenuRowMetrics;
use sottomano_toml_config::Config;

use crate::shell_theme::themed_text::resolved_text_face;

#[must_use]
pub fn menu_metrics(config: &Config) -> MenuRowMetrics {
    MenuRowMetrics {
        face: resolved_text_face(&config.theme.font),
        row_height_px: config.desktop_panels.height + config.theme.spacing.item_gap,
        icon_slot_px: config.desktop_panels.height,
        item_spacing_px: config.theme.spacing.group_gap,
        side_inset_px: config.theme.spacing.surface_inset,
        highlight_inset_px: config.theme.spacing.item_gap,
        label_mark_gap_px: config.theme.spacing.item_gap,
        indent_step_px: config.theme.font.icon_size_px,
        outline_width_px: config.theme.line_widths.outlines_and_dividers,
    }
}
