use corredo::theming::secondary_text_color;
use iced::{
    Element,
    widget::{Space, container},
};
use sottomano_surfaces::shell_theme::status_look::StatusLook;
use sottomano_system_readings::SnapshotSource;
use sottomano_toml_config::Config;

use crate::group_indicators::{
    indicator_drawing::failure_marker,
    snapshot_absence::{AbsenceCause, Staleness},
    subscribed_snapshot::SubscribedSnapshot,
};

pub struct MissingCause {
    pub status_look: StatusLook,
    pub presence: Presence,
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
        NodeValue::Missing(MissingCause {
            status_look: cause.shown_status_look(),
            presence: match cause {
                AbsenceCause::SourceAbsent(_) => Presence::Unlisted,
                AbsenceCause::Awaiting | AbsenceCause::FetchFailed(_) => Presence::Listed,
            },
        })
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
            NodeValue::Missing(cause) => failure_marker(config, cause.status_look),
            NodeValue::Valueless => Space::new().into(),
        }
    }
}

impl<Value> NodeValue<'_, Value> {
    #[must_use]
    pub fn unlisted_while_missing(self) -> Self {
        match self {
            NodeValue::Missing(cause) => NodeValue::Missing(MissingCause {
                presence: Presence::Unlisted,
                ..cause
            }),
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
