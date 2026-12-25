pub mod base16_scheme;
pub mod font;
pub mod line_widths;
pub mod palette;
pub mod spacing_tokens;

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{
    spacing::Spacing,
    theme::{
        base16_scheme::Base16Schemes,
        font::{FontChoice, ResolvedFont},
        line_widths::LineWidths,
        palette::Palette,
        spacing_tokens::SpacingTokens,
    },
};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ThemeChoice {
    #[serde(with = "crate::friendly_duration")]
    pub transition_duration: Duration,
    pub palette: Palette,
    #[serde(skip_serializing_if = "Base16Schemes::is_unused")]
    pub base16: Base16Schemes,
    pub font: FontChoice,
    pub spacing: SpacingTokens<Spacing>,
    pub line_widths: LineWidths<Spacing>,
}

impl Default for ThemeChoice {
    fn default() -> Self {
        Self {
            transition_duration: Duration::from_millis(160),
            palette: Palette::default(),
            base16: Base16Schemes::default(),
            font: FontChoice::default(),
            spacing: SpacingTokens::default(),
            line_widths: LineWidths::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub transition_duration: Duration,
    pub palette: Palette,
    pub dark_palette: Palette,
    pub light_palette: Palette,
    pub font: ResolvedFont,
    pub monospace_font: ResolvedFont,
    pub spacing: SpacingTokens,
    pub line_widths: LineWidths,
}
