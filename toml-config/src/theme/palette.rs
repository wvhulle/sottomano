use color::{AlphaColor, DynamicColor, OpaqueColor, Srgb};
use serde::{
    Deserialize, Serialize,
    de::{Error as DeserializeError, Unexpected},
};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields, rename_all = "snake_case")]
pub struct Palette {
    #[serde(with = "css_color")]
    pub background: OpaqueColor<Srgb>,
    #[serde(with = "css_color")]
    pub text: OpaqueColor<Srgb>,
    #[serde(with = "css_color")]
    pub primary: OpaqueColor<Srgb>,
    #[serde(with = "css_color")]
    pub success: OpaqueColor<Srgb>,
    #[serde(with = "css_color")]
    pub warning: OpaqueColor<Srgb>,
    #[serde(with = "css_color")]
    pub danger: OpaqueColor<Srgb>,
    #[serde(with = "css_color")]
    pub background_weak: OpaqueColor<Srgb>,
    #[serde(with = "css_color")]
    pub background_strong: OpaqueColor<Srgb>,
    #[serde(with = "css_color")]
    pub secondary: OpaqueColor<Srgb>,
    #[serde(with = "css_color")]
    pub outline: OpaqueColor<Srgb>,
    #[serde(with = "css_color")]
    pub link: OpaqueColor<Srgb>,
    #[serde(with = "css_color")]
    pub highlight: OpaqueColor<Srgb>,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            background: css("#1d1d1d"),
            text: css("#c4cbcf"),
            primary: css("#b0d5df"),
            success: css("#b2cf87"),
            warning: css("#f4ce69"),
            danger: css("#f07c82"),
            background_weak: css("#282828"),
            background_strong: css("#373737"),
            secondary: css("#bdaead"),
            outline: css("#918072"),
            link: css("#8fb2c9"),
            highlight: css("#be9db9"),
        }
    }
}

impl Palette {
    #[must_use]
    pub fn light() -> Self {
        Self {
            background: css("#ffffff"),
            text: css("#4a4035"),
            primary: css("#2b73af"),
            success: css("#428675"),
            warning: css("#d6a01d"),
            danger: css("#c04851"),
            background_weak: css("#e0e0e0"),
            background_strong: css("#d6d6d6"),
            secondary: css("#918072"),
            outline: css("#80766e"),
            link: css("#815c94"),
            highlight: css("#c08eaf"),
        }
    }
}

fn css(css_color_text: &str) -> OpaqueColor<Srgb> {
    let parsed = color::parse_color(css_color_text).expect("invalid default color");
    in_srgb(parsed).discard_alpha()
}

fn in_srgb(dynamic: DynamicColor) -> AlphaColor<Srgb> {
    dynamic
        .convert(color::ColorSpaceTag::Srgb)
        .to_alpha_color::<Srgb>()
}

fn parsed_css_color<Failure: DeserializeError>(
    css_color_text: &str,
) -> Result<OpaqueColor<Srgb>, Failure> {
    let parsed = css_color_text
        .parse::<DynamicColor>()
        .map_err(Failure::custom)?;
    let (opaque, alpha) = in_srgb(parsed).split();
    if alpha < 1.0 {
        return Err(Failure::invalid_value(
            Unexpected::Str(css_color_text),
            &"an opaque color",
        ));
    }
    Ok(opaque)
}

mod css_color {
    use color::{OpaqueColor, Srgb};
    use serde::{Deserialize, Deserializer, Serializer};

    use super::parsed_css_color;

    pub fn serialize<S: Serializer>(
        srgb: &OpaqueColor<Srgb>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&format_args!("{:x}", srgb.to_rgba8()))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<OpaqueColor<Srgb>, D::Error> {
        parsed_css_color(&String::deserialize(deserializer)?)
    }
}

#[cfg(test)]
mod tests {
    use super::Palette;

    #[test]
    fn a_translucent_palette_color_is_rejected() {
        toml::from_str::<Palette>("background = \"#0b0e1480\"").unwrap_err();
    }

    #[test]
    fn an_opaque_palette_color_round_trips_without_alpha() {
        let palette = toml::from_str::<Palette>("background = \"#0b0e14ff\"").unwrap();
        let serialized = toml::to_string(&palette).unwrap();
        assert!(
            serialized.contains("background = \"#0b0e14\""),
            "{serialized}"
        );
    }
}
