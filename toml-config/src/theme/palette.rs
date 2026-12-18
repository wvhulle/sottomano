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
            background: css("#0b0e14"),
            text: css("#e6e1cf"),
            primary: css("#95e6cb"),
            success: css("#aad94c"),
            warning: css("#ffb454"),
            danger: css("#f07178"),
            background_weak: css("#202229"),
            background_strong: css("#3e4b59"),
            secondary: css("#bfbdb6"),
            outline: css("#565b66"),
            link: css("#59c2ff"),
            highlight: css("#d2a6ff"),
        }
    }
}

impl Palette {
    #[must_use]
    pub fn light() -> Self {
        Self {
            background: css("#fcfcfc"),
            text: css("#5c6166"),
            primary: css("#4cbf99"),
            success: css("#86b300"),
            warning: css("#f2ae49"),
            danger: css("#e65050"),
            background_weak: css("#eceff1"),
            background_strong: css("#d3d7db"),
            secondary: css("#8a9199"),
            outline: css("#adaeb1"),
            link: css("#399ee6"),
            highlight: css("#a37acc"),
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
