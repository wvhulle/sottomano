use iced::{
    Color, Theme,
    theme::{
        self,
        palette::{Extended, Pair},
    },
};
use sottomano_toml_config::theme::palette::Palette;

const THEME_NAME: &str = "sottomano";

#[must_use]
pub fn configured_theme(palette: &Palette) -> Theme {
    let text = Color::from(palette.text.components);
    let background_weak = Color::from(palette.background_weak.components);
    let background_strong = Color::from(palette.background_strong.components);
    let secondary = Color::from(palette.secondary.components);
    Theme::custom_with_fn(
        THEME_NAME,
        theme::Palette {
            background: Color::from(palette.background.components),
            text,
            primary: Color::from(palette.primary.components),
            success: Color::from(palette.success.components),
            warning: Color::from(palette.warning.components),
            danger: Color::from(palette.danger.components),
        },
        move |base| {
            let mut extended = Extended::generate(base);
            extended.background.weak = Pair::new(background_weak, text);
            extended.background.strong = Pair::new(background_strong, text);
            extended.secondary.base = Pair::new(secondary, base.background);
            extended
        },
    )
}
