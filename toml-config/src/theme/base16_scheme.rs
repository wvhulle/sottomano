use std::{
    collections::BTreeMap,
    error, fmt, fs, io,
    path::{Path, PathBuf},
    str::FromStr,
};

use color::{AlphaColor, DynamicColor, Srgb};
use serde::{Deserialize, Serialize};

use super::palette::Palette;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Base16Schemes {
    #[default]
    #[serde(skip)]
    Unused,
    Paired {
        dark: PathBuf,
        light: PathBuf,
    },
}

impl Base16Schemes {
    #[must_use]
    pub fn is_unused(&self) -> bool {
        *self == Base16Schemes::Unused
    }
}

#[derive(Debug, Clone)]
pub enum PaletteVariants {
    Fixed,
    FollowColorScheme {
        dark: Box<Palette>,
        light: Box<Palette>,
    },
}

#[derive(Debug)]
pub enum Base16SchemeError {
    Unreadable {
        scheme_file: PathBuf,
        source: io::Error,
    },
    MissingSlot {
        scheme_file: PathBuf,
        slot_name: &'static str,
    },
    InvalidColor {
        scheme_file: PathBuf,
        slot_name: &'static str,
        color_text: String,
    },
}

impl fmt::Display for Base16SchemeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable {
                scheme_file,
                source,
            } => write!(
                formatter,
                "theme.base16: cannot read {}: {source}",
                scheme_file.display()
            ),
            Self::MissingSlot {
                scheme_file,
                slot_name,
            } => write!(
                formatter,
                "theme.base16: {} has no {slot_name}",
                scheme_file.display()
            ),
            Self::InvalidColor {
                scheme_file,
                slot_name,
                color_text,
            } => write!(
                formatter,
                "theme.base16: {slot_name} in {} is not a color: {color_text:?}",
                scheme_file.display()
            ),
        }
    }
}

impl error::Error for Base16SchemeError {}

fn scheme_slots(scheme_text: &str) -> BTreeMap<String, String> {
    scheme_text
        .lines()
        .filter_map(|line| line.trim().split_once(':'))
        .filter(|(slot_name, _)| slot_name.starts_with("base0") && slot_name.len() == 6)
        .map(|(slot_name, slot_value)| {
            let without_comment = slot_value.split(" #").next().unwrap_or(slot_value);
            let color_digits = without_comment
                .trim()
                .trim_matches(|quote| quote == '"' || quote == '\'')
                .trim_start_matches('#');
            (slot_name.to_owned(), color_digits.to_owned())
        })
        .collect()
}

struct SchemeFile {
    scheme_file: PathBuf,
    slots: BTreeMap<String, String>,
}

impl SchemeFile {
    fn color(&self, slot_name: &'static str) -> Result<AlphaColor<Srgb>, Base16SchemeError> {
        let Some(color_digits) = self.slots.get(slot_name) else {
            return Err(Base16SchemeError::MissingSlot {
                scheme_file: self.scheme_file.clone(),
                slot_name,
            });
        };
        let parsed = DynamicColor::from_str(&format!("#{color_digits}")).map_err(|_| {
            Base16SchemeError::InvalidColor {
                scheme_file: self.scheme_file.clone(),
                slot_name,
                color_text: color_digits.clone(),
            }
        })?;
        Ok(parsed
            .convert(color::ColorSpaceTag::Srgb)
            .to_alpha_color::<Srgb>())
    }

    fn palette(&self) -> Result<Palette, Base16SchemeError> {
        Ok(Palette {
            background: self.color("base00")?,
            background_weak: self.color("base02")?,
            background_strong: self.color("base03")?,
            secondary: self.color("base04")?,
            text: self.color("base05")?,
            danger: self.color("base08")?,
            warning: self.color("base0A")?,
            success: self.color("base0B")?,
            primary: self.color("base0C")?,
        })
    }
}

fn scheme_palette(scheme_file: &Path) -> Result<Palette, Base16SchemeError> {
    let scheme_text =
        fs::read_to_string(scheme_file).map_err(|source| Base16SchemeError::Unreadable {
            scheme_file: scheme_file.to_path_buf(),
            source,
        })?;
    SchemeFile {
        scheme_file: scheme_file.to_path_buf(),
        slots: scheme_slots(&scheme_text),
    }
    .palette()
}

impl TryFrom<&Base16Schemes> for PaletteVariants {
    type Error = Base16SchemeError;

    fn try_from(schemes: &Base16Schemes) -> Result<Self, Self::Error> {
        match schemes {
            Base16Schemes::Unused => Ok(PaletteVariants::Fixed),
            Base16Schemes::Paired { dark, light } => Ok(PaletteVariants::FollowColorScheme {
                dark: Box::new(scheme_palette(dark)?),
                light: Box::new(scheme_palette(light)?),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fmt::Write, fs, process};

    use super::{Base16Schemes, PaletteVariants};

    #[test]
    fn a_base16_scheme_pair_gives_a_dark_and_a_light_palette() {
        let scheme_dir = env::temp_dir().join(format!("sottomano-base16-{}", process::id()));
        fs::create_dir_all(&scheme_dir).unwrap();
        let slot_lines = |background: &str| {
            [
                ("base00", background),
                ("base02", "222222"),
                ("base03", "333333"),
                ("base04", "444444"),
                ("base05", "555555"),
                ("base08", "880000"),
                ("base0A", "aa0000"),
                ("base0B", "00bb00"),
                ("base0C", "0000cc"),
            ]
            .iter()
            .fold(String::new(), |mut lines, (slot_name, digits)| {
                writeln!(lines, "  {slot_name}: \"#{digits}\" # role").unwrap();
                lines
            })
        };
        let dark_file = scheme_dir.join("dark.yaml");
        let light_file = scheme_dir.join("light.yaml");
        fs::write(&dark_file, format!("palette:\n{}", slot_lines("000000"))).unwrap();
        fs::write(&light_file, format!("palette:\n{}", slot_lines("ffffff"))).unwrap();
        let variants = PaletteVariants::try_from(&Base16Schemes::Paired {
            dark: dark_file,
            light: light_file,
        })
        .unwrap();
        let PaletteVariants::FollowColorScheme { dark, light } = variants else {
            panic!("a scheme pair follows the color scheme");
        };
        assert_eq!(dark.background.to_rgba8().to_u8_array(), [0, 0, 0, 255]);
        assert_eq!(
            light.background.to_rgba8().to_u8_array(),
            [255, 255, 255, 255]
        );
        assert_eq!(dark.primary.to_rgba8().to_u8_array(), [0, 0, 204, 255]);
    }
}
