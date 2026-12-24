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
pub fn palette_theme(palette: &Palette) -> Theme {
    let text = Color::from(palette.text.components);
    let background_weak = Color::from(palette.background_weak.components);
    let background_strong = Color::from(palette.background_strong.components);
    let outline = Color::from(palette.outline.components);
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
            extended.background.stronger = Pair::new(outline, text);
            extended.secondary.base = Pair::new(secondary, base.background);
            extended
        },
    )
}

#[must_use]
pub fn inverted_palette_theme(palette: &Palette) -> Theme {
    palette_theme(&Palette {
        background: palette.text,
        text: palette.background,
        ..palette.clone()
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use sottomano_toml_config::theme::{base16_scheme::Base16Schemes, palette::Palette};

    use super::{inverted_palette_theme, palette_theme};

    const FIXTURE_SCHEMES: [&str; 4] = [
        "chinoiserie-night",
        "chinoiserie",
        "flexoki-dark",
        "flexoki-light",
    ];

    fn fixture_scheme(scheme_name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("src/palette_fixtures")
            .join(format!("{scheme_name}.yaml"))
    }

    #[test]
    fn the_inverted_theme_swaps_text_and_background_of_the_same_palette() {
        let palette = Base16Schemes::Paired {
            dark: fixture_scheme("flexoki-light"),
            light: fixture_scheme("flexoki-light"),
        }
        .light_palette(&Palette::default())
        .unwrap();
        let regular = palette_theme(&palette).palette();
        let inverted = inverted_palette_theme(&palette).palette();
        assert_eq!(inverted.text, regular.background);
        assert_eq!(inverted.background, regular.text);
        assert_eq!(inverted.primary, regular.primary);
    }

    #[test]
    fn text_is_readable_on_every_fill_of_the_fixture_schemes() {
        FIXTURE_SCHEMES.iter().for_each(|scheme_name| {
            let palette = Base16Schemes::Paired {
                dark: fixture_scheme(scheme_name),
                light: fixture_scheme(scheme_name),
            }
            .dark_palette(&Palette::default())
            .unwrap();
            let theme = palette_theme(&palette);
            let text = theme.palette().text;
            let background = theme.extended_palette().background;
            [
                background.base.color,
                background.weak.color,
                background.strong.color,
            ]
            .iter()
            .for_each(|fill| {
                assert!(
                    text.is_readable_on(*fill),
                    "{scheme_name}: text on {fill:?}"
                );
            });
        });
    }
}
