use corredo::theming::secondary_text_color;
use iced::{
    Element,
    widget::{Space, container},
};
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::SnapshotSource;
use sottomano_toml_config::{Config, severity::Severity};

use crate::group_indicators::{
    indicator_drawing::failure_marker,
    snapshot_absence::{AbsenceCause, Staleness},
    subscribed_snapshot::SubscribedSnapshot,
};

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

impl<S: SnapshotSource> From<&AbsenceCause<S>> for MissingCause {
    fn from(cause: &AbsenceCause<S>) -> Self {
        match cause {
            AbsenceCause::Awaiting => MissingCause::Awaiting,
            AbsenceCause::SourceAbsent(_) => MissingCause::Absent,
            AbsenceCause::FetchFailed(_) => MissingCause::Failed,
        }
    }
}

pub enum NodeValue<'node, Value> {
    Fresh(&'node Value),
    Stale(&'node Value),
    Missing(MissingCause),
    Valueless,
}

impl<'node, Value: SnapshotSource> From<&'node SubscribedSnapshot<Value>>
    for NodeValue<'node, Value>
{
    fn from(snapshot: &'node SubscribedSnapshot<Value>) -> Self {
        match snapshot {
            SubscribedSnapshot::Available {
                snapshot,
                staleness: Staleness::Current,
                ..
            } => NodeValue::Fresh(snapshot),
            SubscribedSnapshot::Available {
                snapshot,
                staleness: Staleness::StaleAfterFailure(_),
                ..
            } => NodeValue::Stale(snapshot),
            SubscribedSnapshot::Unavailable { cause } => NodeValue::from(cause),
        }
    }
}

impl<'node, Value: SnapshotSource> From<&'node AbsenceCause<Value>> for NodeValue<'node, Value> {
    fn from(cause: &'node AbsenceCause<Value>) -> Self {
        NodeValue::Missing(MissingCause::from(cause))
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
            NodeValue::Stale(value) => container(present(value))
                .style(|theme| container::Style {
                    text_color: Some(secondary_text_color(theme)),
                    ..container::Style::default()
                })
                .into(),
            NodeValue::Missing(MissingCause::Awaiting) => {
                IconGlyph::from(Phosphor::HourglassMedium(Weight::Thin))
                    .view(config.theme.font.icon_size_px, secondary_text_color)
            }
            NodeValue::Missing(cause @ MissingCause::Failed) => {
                failure_marker(config, cause.status_look())
            }
            NodeValue::Missing(MissingCause::Absent) | NodeValue::Valueless => Space::new().into(),
        }
    }
}

impl<Value> NodeValue<'_, Value> {
    #[must_use]
    pub fn unlisted_while_missing(self) -> Self {
        match self {
            NodeValue::Missing(_) => NodeValue::Missing(MissingCause::Absent),
            value @ (NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless) => value,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Listed,
    Unlisted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertDeclaration {
    Declared,
    Undeclared,
}
