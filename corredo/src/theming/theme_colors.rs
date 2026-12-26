use iced::{Color, Theme};

#[must_use]
pub fn text_color(theme: &Theme) -> Color {
    theme.palette().text
}

#[must_use]
pub fn secondary_text_color(theme: &Theme) -> Color {
    theme.extended_palette().secondary.base.color
}

#[must_use]
pub fn background_color(theme: &Theme) -> Color {
    theme.palette().background
}

#[must_use]
pub fn background_weak_color(theme: &Theme) -> Color {
    theme.extended_palette().background.weak.color
}

#[must_use]
pub fn background_strong_color(theme: &Theme) -> Color {
    theme.extended_palette().background.strong.color
}

#[must_use]
pub fn outline_color(theme: &Theme) -> Color {
    theme.extended_palette().background.stronger.color
}

#[must_use]
pub fn primary_color(theme: &Theme) -> Color {
    theme.palette().primary
}

#[must_use]
pub fn primary_text_color(theme: &Theme) -> Color {
    theme.extended_palette().primary.base.text
}

#[must_use]
pub fn primary_weak_color(theme: &Theme) -> Color {
    theme.extended_palette().primary.weak.color
}

#[must_use]
pub fn primary_weak_text_color(theme: &Theme) -> Color {
    theme.extended_palette().primary.weak.text
}

#[must_use]
pub fn success_color(theme: &Theme) -> Color {
    theme.palette().success
}

#[must_use]
pub fn warning_color(theme: &Theme) -> Color {
    theme.palette().warning
}

#[must_use]
pub fn danger_color(theme: &Theme) -> Color {
    theme.palette().danger
}
