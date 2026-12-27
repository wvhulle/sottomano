use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        IndexedIndicator, IndicatorNode, IndicatorState, Presence, PressStates, SectionNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_figures,
    },
};
use sottomano_system_readings::ShellSource;
use sottomano_toml_config::Config;

use super::{NotificationGroup, NotificationIndicatorMessage, NotificationInput};
use crate::agenda_menu::quiet_schedule_group::quiet_window::QuietPhase;

#[derive(Debug, Clone, Copy)]
pub struct NotificationStatus {
    pub quiet_phase: QuietPhase,
    pub live: usize,
    pub held: usize,
}

impl ShellSource for NotificationStatus {}

fn held_notifications_body(
    status: &NotificationStatus,
    _config: &Config,
    _clock: Clock,
) -> SectionBody {
    SectionBody::from(dictionary_table([LabeledValue::new(
        "Held until do not disturb ends",
        Quantity::count(status.held),
    )]))
}

pub struct PendingNotifications;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PendingNotificationsSection {
    Counts,
}

#[must_use]
pub fn pending_notifications_indicator()
-> IndexedIndicator<PendingNotifications, PendingNotificationsSection, (), NotificationGroup> {
    IndexedIndicator {
        node: PendingNotifications,
        sections: BTreeMap::from([(
            PendingNotificationsSection::Counts,
            SectionNode::<PendingNotifications, NotificationGroup> {
                title: "Counts",
                presence: |_node, input| match input.status.held {
                    0 => Presence::Unlisted,
                    _ => Presence::Listed,
                },
                draw: |_node, input, config, clock| {
                    Section::shell(
                        "Counts",
                        &input.status,
                        config,
                        clock,
                        held_notifications_body,
                    )
                },
            },
        )]),
        press_states: PressStates::default(),
    }
}

impl Display for PendingNotifications {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Pending notifications")
    }
}

impl IndicatorNode<NotificationGroup> for PendingNotifications {
    fn icon<'node>(
        &'node self,
        input: NotificationInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, NotificationIndicatorMessage> {
        let status = input.status;
        let glyph = match status.quiet_phase {
            QuietPhase::Active => Phosphor::ChatCircleSlash(Weight::Regular),
            QuietPhase::Inactive => Phosphor::ChatCircle(Weight::Regular),
        };
        let look = match status.quiet_phase {
            QuietPhase::Inactive if status.live > 0 => StatusLook::default(),
            QuietPhase::Active | QuietPhase::Inactive => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        };
        status_glyph(glyph.into(), look, config.theme.font.icon_size_px)
    }

    fn value<'node>(
        &'node self,
        input: NotificationInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, NotificationIndicatorMessage> {
        ControlledValue::Uncontrolled(match input.status.live + input.status.held {
            0 => Space::new().into(),
            count => panel_figures(&config.theme.font, count.to_string()).into(),
        })
    }

    fn pinned_view<'node>(
        &'node self,
        input: NotificationInput<'node>,
        state: &IndicatorState,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, NotificationIndicatorMessage> {
        badged(
            config,
            self.icon(input, state, config, clock),
            match input.status.live + input.status.held {
                0 => ReadoutBadge::Unbadged,
                count => ReadoutBadge::Counted(count),
            },
            StatusLook::default(),
        )
    }
}
