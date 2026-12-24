use core::f32::consts::FRAC_1_SQRT_2;

use corredo::theming::{FrameStyle, OutlineTracing};
use diesel::{
    deserialize::{self, FromSql, FromSqlRow},
    expression::AsExpression,
    serialize::{self, IsNull, Output, ToSql},
    sql_types::Text,
    sqlite::{Sqlite, SqliteValue},
};
use sottomano_system_readings::sqlite_state_store::UnknownStoredName;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BackdropBlur {
    Blurred,
    #[default]
    Clear,
}

impl BackdropBlur {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            BackdropBlur::Blurred => BackdropBlur::Clear,
            BackdropBlur::Clear => BackdropBlur::Blurred,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, AsExpression, FromSqlRow)]
#[diesel(sql_type = Text)]
pub enum ShellLayer {
    Panels,
    Sidebar,
    Notifications,
    Tooltips,
    Menus,
}

impl ShellLayer {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            ShellLayer::Panels => "Panels",
            ShellLayer::Sidebar => "Sidebar",
            ShellLayer::Notifications => "Notification popups",
            ShellLayer::Tooltips => "Tooltips",
            ShellLayer::Menus => "Menus",
        }
    }

    #[must_use]
    pub const fn stored_name(self) -> &'static str {
        match self {
            ShellLayer::Panels => "panels",
            ShellLayer::Sidebar => "sidebar",
            ShellLayer::Notifications => "overlays",
            ShellLayer::Tooltips => "tooltips",
            ShellLayer::Menus => "menus",
        }
    }
}

impl TryFrom<String> for ShellLayer {
    type Error = UnknownStoredName;

    fn try_from(stored: String) -> Result<Self, Self::Error> {
        match stored.as_str() {
            "panels" => Ok(ShellLayer::Panels),
            "sidebar" => Ok(ShellLayer::Sidebar),
            "overlays" => Ok(ShellLayer::Notifications),
            "tooltips" => Ok(ShellLayer::Tooltips),
            "menus" => Ok(ShellLayer::Menus),
            _ => Err(UnknownStoredName {
                column: "shell layer",
                stored,
            }),
        }
    }
}

impl ToSql<Text, Sqlite> for ShellLayer {
    fn to_sql<'bytes>(&'bytes self, out: &mut Output<'bytes, '_, Sqlite>) -> serialize::Result {
        out.set_value(self.stored_name());
        Ok(IsNull::No)
    }
}

impl FromSql<Text, Sqlite> for ShellLayer {
    fn from_sql(value: SqliteValue<'_, '_, '_>) -> deserialize::Result<Self> {
        Ok(Self::try_from(
            <String as FromSql<Text, Sqlite>>::from_sql(value)?,
        )?)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerAppearance {
    pub frame: FrameStyle,
    pub backdrop_blur: BackdropBlur,
}

impl Default for LayerAppearance {
    fn default() -> Self {
        Self {
            frame: FrameStyle::default(),
            backdrop_blur: BackdropBlur::Blurred,
        }
    }
}

impl LayerAppearance {
    #[must_use]
    pub fn opacity(self, opacity: f32) -> Self {
        Self {
            frame: FrameStyle {
                opacity,
                ..self.frame
            },
            ..self
        }
    }

    #[must_use]
    pub fn backdrop_blur(self, backdrop_blur: BackdropBlur) -> Self {
        Self {
            backdrop_blur,
            ..self
        }
    }

    #[must_use]
    pub fn outline_tracing(self, outline_tracing: OutlineTracing) -> Self {
        Self {
            frame: FrameStyle {
                outline_tracing,
                ..self.frame
            },
            ..self
        }
    }

    #[must_use]
    pub fn with_background_faded(self, fade_level: f32) -> Self {
        let remaining = 1.0 - fade_level;
        Self {
            frame: FrameStyle {
                opacity: self.frame.opacity * remaining,
                shadow_opacity: self.frame.shadow_opacity * remaining,
                ..self.frame
            },
            backdrop_blur: if fade_level <= 0.0 {
                self.backdrop_blur
            } else {
                BackdropBlur::Clear
            },
        }
    }

    #[must_use]
    pub fn frame_corner_inset(&self) -> f32 {
        self.frame.corner_radius_px * (1.0 - FRAC_1_SQRT_2)
    }
}
