use corredo::{popovers::ControlledValue, theming::secondary_text_color};
use iced::{
    Element,
    widget::{Space, container},
};
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::Source;
use sottomano_toml_config::{Config, severity::Severity};

use crate::group_indicators::indicator_drawing::failure_marker;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingCause {
    Awaiting,
    Absent,
    Failed,
}

impl MissingCause {
    #[must_use]
    pub const fn status_look(self) -> StatusLook {
        match self {
            MissingCause::Awaiting => StatusLook {
                activity: Activity::Pending,
                severity: Severity::Normal,
            },
            MissingCause::Absent => StatusLook {
                activity: Activity::Off,
                severity: Severity::Normal,
            },
            MissingCause::Failed => StatusLook {
                activity: Activity::Off,
                severity: Severity::Critical,
            },
        }
    }

    #[must_use]
    pub const fn presence(self) -> Presence {
        match self {
            MissingCause::Absent => Presence::Unlisted,
            MissingCause::Awaiting | MissingCause::Failed => Presence::Listed,
        }
    }
}

pub enum NodeValue<'node, Value> {
    Fresh(&'node Value),
    Stale(&'node Value),
    Missing(MissingCause),
}

impl<'node, S: Source> From<&'node LatestSourceValue<S>> for NodeValue<'node, S::Value> {
    fn from(latest: &'node LatestSourceValue<S>) -> Self {
        match latest {
            LatestSourceValue::Current { value, .. } => NodeValue::Fresh(value),
            LatestSourceValue::Stale { value, .. } => NodeValue::Stale(value),
            LatestSourceValue::Awaiting => NodeValue::Missing(MissingCause::Awaiting),
            LatestSourceValue::InputsMissing | LatestSourceValue::Absent(_) => {
                NodeValue::Missing(MissingCause::Absent)
            }
            LatestSourceValue::Failed(_) => NodeValue::Missing(MissingCause::Failed),
        }
    }
}

impl<'node, Value> NodeValue<'node, Value> {
    pub fn view<Message: 'node>(
        self,
        config: &'node Config,
        present: impl FnOnce(&'node Value) -> Element<'node, Message>,
    ) -> Element<'node, Message> {
        match self {
            NodeValue::Fresh(value) => present(value),
            NodeValue::Stale(value) => stale_dimmed(present(value)),
            NodeValue::Missing(MissingCause::Awaiting) => {
                IconGlyph::from(Phosphor::HourglassMedium(Weight::Thin))
                    .view(config.theme.font.icon_size_px, secondary_text_color)
            }
            NodeValue::Missing(cause @ MissingCause::Failed) => {
                failure_marker(config, cause.status_look())
            }
            NodeValue::Missing(MissingCause::Absent) => Space::new().into(),
        }
    }
}

fn stale_dimmed<'node, Message: 'node>(
    shown_value: Element<'node, Message>,
) -> Element<'node, Message> {
    container(shown_value)
        .style(|theme| container::Style {
            text_color: Some(secondary_text_color(theme)),
            ..container::Style::default()
        })
        .into()
}

impl<'node, Value> NodeValue<'node, Value> {
    pub fn controlled_view<Message: 'node>(
        self,
        config: &'node Config,
        present: impl FnOnce(&'node Value) -> ControlledValue<'node, Message>,
    ) -> ControlledValue<'node, Message> {
        match self {
            NodeValue::Fresh(value) => present(value),
            NodeValue::Stale(value) => match present(value) {
                ControlledValue::Absent => ControlledValue::Absent,
                ControlledValue::Uncontrolled(reading) => {
                    ControlledValue::Uncontrolled(stale_dimmed(reading))
                }
                ControlledValue::Controlled { reading, control } => ControlledValue::Controlled {
                    reading: stale_dimmed(reading),
                    control: stale_dimmed(control),
                },
            },
            missing @ NodeValue::Missing(_) => {
                ControlledValue::Uncontrolled(missing.view(config, |_| Space::new().into()))
            }
        }
    }

    pub fn presence(self, listed: impl FnOnce(&'node Value) -> Presence) -> Presence {
        match self {
            NodeValue::Fresh(value) | NodeValue::Stale(value) => listed(value),
            NodeValue::Missing(cause) => cause.presence(),
        }
    }

    #[must_use]
    pub fn unlisted_while_missing(self) -> Self {
        match self {
            NodeValue::Missing(_) => NodeValue::Missing(MissingCause::Absent),
            value @ (NodeValue::Fresh(_) | NodeValue::Stale(_)) => value,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Listed,
    Unlisted,
}
