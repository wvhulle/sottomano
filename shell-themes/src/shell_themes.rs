use std::fmt::{self, Display, Formatter};

use corredo::theming::{FrameBackground, FrameStyle, OutlineTracing, ShadowCasting};
use diesel::{
    deserialize::{self, FromSql, FromSqlRow},
    expression::AsExpression,
    serialize::{self, IsNull, Output, ToSql},
    sql_types::Text,
    sqlite::{Sqlite, SqliteValue},
};
use serde::{Deserialize, Serialize};
use sottomano_compositor_model::compositor_styling_model::EdgeShadowVisibility;
use sottomano_phosphor_icons::{Phosphor, Weight};
use sottomano_system_readings::{
    screen_brightness_color::solar_switch_schedule::ColorMode,
    sqlite_state_store::UnknownStoredName,
};

use crate::{
    layer_appearance::{BackdropBlur, LayerAppearance},
    shell_appearance::{
        PanelContrast, PanelFraming, PanelGroupFraming, PanelsAppearance, ScreenEdgeShadow,
        ShellAppearance,
    },
};

pub const SHELL_THEMES: [ShellTheme; 4] = [
    ShellTheme::Clear,
    ShellTheme::Frosted,
    ShellTheme::FloatingGlass,
    ShellTheme::Office,
];

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    AsExpression,
    FromSqlRow,
    Serialize,
    Deserialize,
)]
#[diesel(sql_type = Text)]
pub enum ShellTheme {
    #[default]
    Clear,
    Frosted,
    FloatingGlass,
    Office,
}

impl Display for ShellTheme {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

struct SchemeLooks {
    dark: ShellAppearance,
    light: ShellAppearance,
}

impl ShellTheme {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            ShellTheme::Clear => "Clear",
            ShellTheme::Office => "Office",
            ShellTheme::Frosted => "Frosted",
            ShellTheme::FloatingGlass => "Floating glass",
        }
    }

    #[must_use]
    pub const fn icon(self) -> Phosphor {
        match self {
            ShellTheme::Clear => Phosphor::CircleDashed(Weight::Regular),
            ShellTheme::Office => Phosphor::Buildings(Weight::Regular),
            ShellTheme::Frosted => Phosphor::Snowflake(Weight::Regular),
            ShellTheme::FloatingGlass => Phosphor::Sparkle(Weight::Regular),
        }
    }

    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            ShellTheme::Clear => "see-through panels; blurred glass sidebar, menus and popups",
            ShellTheme::Office => {
                "opaque panels, menus and popups with a hairline outline, no blur"
            }
            ShellTheme::Frosted => "translucent panels, menus and popups frosted with blur",
            ShellTheme::FloatingGlass => {
                "glassy blurred panels and notifications floating off the screen edge, outlined \
                 disconnected groups, no screen edge shadow"
            }
        }
    }

    #[must_use]
    pub const fn stored_name(self) -> &'static str {
        match self {
            ShellTheme::Clear => "clear",
            ShellTheme::Office => "office",
            ShellTheme::Frosted => "frosted",
            ShellTheme::FloatingGlass => "floating_glass",
        }
    }

    #[must_use]
    pub fn appearance(self, scheme: ColorMode) -> ShellAppearance {
        let looks = match self {
            ShellTheme::Clear => clear_looks(),
            ShellTheme::Office => office_looks(),
            ShellTheme::Frosted => frosted_looks(),
            ShellTheme::FloatingGlass => floating_glass_looks(),
        };
        match scheme {
            ColorMode::Dark => looks.dark,
            ColorMode::Light => looks.light,
        }
    }
}

impl TryFrom<String> for ShellTheme {
    type Error = UnknownStoredName;

    fn try_from(stored: String) -> Result<Self, Self::Error> {
        match stored.as_str() {
            "clear" => Ok(ShellTheme::Clear),
            "office" => Ok(ShellTheme::Office),
            "frosted" => Ok(ShellTheme::Frosted),
            "floating_glass" => Ok(ShellTheme::FloatingGlass),
            _ => Err(UnknownStoredName {
                column: "shell theme",
                stored,
            }),
        }
    }
}

impl ToSql<Text, Sqlite> for ShellTheme {
    fn to_sql<'bytes>(&'bytes self, out: &mut Output<'bytes, '_, Sqlite>) -> serialize::Result {
        out.set_value(self.stored_name());
        Ok(IsNull::No)
    }
}

impl FromSql<Text, Sqlite> for ShellTheme {
    fn from_sql(value: SqliteValue<'_, '_, '_>) -> deserialize::Result<Self> {
        Ok(Self::try_from(
            <String as FromSql<Text, Sqlite>>::from_sql(value)?,
        )?)
    }
}

fn base_appearance() -> ShellAppearance {
    let unframed_glass = FrameStyle {
        shadow_casting: ShadowCasting::Omitted,
        outline_tracing: OutlineTracing::Omitted,
        ..FrameStyle::default()
    };
    let notifications = LayerAppearance {
        frame: FrameStyle {
            opacity: 0.85,
            ..unframed_glass
        },
        ..LayerAppearance::default()
    };
    ShellAppearance {
        panels: PanelsAppearance {
            look: LayerAppearance {
                frame: unframed_glass,
                ..LayerAppearance::default()
            },
            framing: PanelFraming {
                group_framing: PanelGroupFraming::Joined,
                float_offset_px: 0.0,
            },
            contrast: PanelContrast::Regular,
        },
        sidebar: LayerAppearance {
            frame: FrameStyle {
                opacity: 0.9,
                ..unframed_glass
            },
            ..LayerAppearance::default()
        },
        notifications,
        tooltips: notifications,
        menus: LayerAppearance {
            frame: FrameStyle {
                background: FrameBackground::Weak,
                ..notifications.frame
            },
            ..notifications
        },
        screen_edge_shadow: ScreenEdgeShadow::default(),
    }
}

fn clear_looks() -> SchemeLooks {
    let base = base_appearance();
    let dark = ShellAppearance {
        panels: PanelsAppearance {
            look: base
                .panels
                .look
                .opacity(0.0)
                .backdrop_blur(BackdropBlur::Clear),
            ..base.panels
        },
        sidebar: base
            .sidebar
            .opacity(0.55)
            .backdrop_blur(BackdropBlur::Blurred),
        notifications: base
            .notifications
            .opacity(0.75)
            .backdrop_blur(BackdropBlur::Blurred),
        tooltips: base
            .tooltips
            .opacity(0.75)
            .backdrop_blur(BackdropBlur::Blurred),
        menus: base
            .menus
            .opacity(0.75)
            .backdrop_blur(BackdropBlur::Blurred),
        ..base
    };
    let light = ShellAppearance {
        panels: PanelsAppearance {
            contrast: PanelContrast::Inverted,
            ..dark.panels
        },
        ..dark
    };
    SchemeLooks { dark, light }
}

fn office_looks() -> SchemeLooks {
    let base = base_appearance();
    let solid_outlined = |layer: LayerAppearance| {
        layer
            .opacity(1.0)
            .backdrop_blur(BackdropBlur::Clear)
            .outline_tracing(OutlineTracing::Drawn)
    };
    let light = ShellAppearance {
        panels: PanelsAppearance {
            look: solid_outlined(base.panels.look),
            ..base.panels
        },
        sidebar: solid_outlined(base.sidebar),
        notifications: solid_outlined(base.notifications),
        tooltips: solid_outlined(base.tooltips),
        menus: solid_outlined(base.menus),
        ..base
    };
    SchemeLooks { dark: light, light }
}

fn frosted_looks() -> SchemeLooks {
    let base = base_appearance();
    let dark = ShellAppearance {
        panels: PanelsAppearance {
            look: base
                .panels
                .look
                .opacity(0.8)
                .backdrop_blur(BackdropBlur::Blurred),
            ..base.panels
        },
        sidebar: base
            .sidebar
            .opacity(0.9)
            .backdrop_blur(BackdropBlur::Blurred),
        notifications: base
            .notifications
            .opacity(0.7)
            .backdrop_blur(BackdropBlur::Blurred),
        tooltips: base
            .tooltips
            .opacity(0.7)
            .backdrop_blur(BackdropBlur::Blurred),
        menus: base.menus.opacity(0.7).backdrop_blur(BackdropBlur::Blurred),
        ..base
    };
    SchemeLooks { dark, light: dark }
}

fn floating_glass_looks() -> SchemeLooks {
    let base = base_appearance();
    let dark = ShellAppearance {
        panels: PanelsAppearance {
            look: base
                .panels
                .look
                .opacity(0.3)
                .backdrop_blur(BackdropBlur::Blurred)
                .outline_tracing(OutlineTracing::Drawn),
            framing: PanelFraming {
                group_framing: PanelGroupFraming::Disconnected,
                float_offset_px: 12.0,
            },
            contrast: base.panels.contrast,
        },
        sidebar: base
            .sidebar
            .opacity(0.8)
            .backdrop_blur(BackdropBlur::Blurred),
        notifications: base
            .notifications
            .opacity(0.3)
            .backdrop_blur(BackdropBlur::Blurred),
        tooltips: base
            .tooltips
            .opacity(0.8)
            .backdrop_blur(BackdropBlur::Blurred),
        menus: base.menus.opacity(0.8).backdrop_blur(BackdropBlur::Blurred),
        screen_edge_shadow: ScreenEdgeShadow {
            visibility: EdgeShadowVisibility::Hidden,
            ..base.screen_edge_shadow
        },
    };
    SchemeLooks { dark, light: dark }
}
