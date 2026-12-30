use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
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

use super::{
    NotificationGroup, NotificationIndicatorMessage, NotificationInput, alert_sound::AlertSound,
};
use crate::agenda_menu::quiet_schedule_group::quiet_window::QuietPhase;

#[derive(Debug, Clone, Copy)]
pub struct NotificationStatus {
    pub alert_sound: AlertSound,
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

pub struct PendingNotifications {
    pub state: ChildState,
    pub sections: BTreeMap<PendingNotificationsSection, SectionNode<PendingNotifications>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PendingNotificationsSection {
    Counts,
}

impl Default for PendingNotifications {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                PendingNotificationsSection::Counts,
                SectionNode::<PendingNotifications> {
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
        }
    }
}

impl Display for PendingNotifications {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Pending notifications")
    }
}

impl Index<PendingNotificationsSection> for PendingNotifications {
    type Output = SectionNode<PendingNotifications>;

    fn index(&self, section: PendingNotificationsSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for PendingNotifications {
    type ChildKey = PendingNotificationsSection;
    type Child = SectionNode<PendingNotifications>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = NotificationInput<'parent>;
    type Message = NotificationIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = PendingNotificationsSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<NotificationGroup> for PendingNotifications {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::ChatCircle(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: NotificationInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, NotificationIndicatorMessage> {
        let status = input.status;
        let glyph = match input.quiet_schedule.phase {
            QuietPhase::Active => Phosphor::ChatCircleSlash(Weight::Regular).into(),
            QuietPhase::Inactive => self.node_glyph(),
        };
        let look = match input.quiet_schedule.phase {
            QuietPhase::Inactive if status.live > 0 => StatusLook::default(),
            QuietPhase::Active | QuietPhase::Inactive => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        };
        status_glyph(glyph, look, config.theme.font.icon_size_px)
    }

    fn value<'node>(
        &'node self,
        input: NotificationInput<'node>,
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
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, NotificationIndicatorMessage> {
        badged(
            config,
            self.icon(input, config, clock),
            match input.status.live + input.status.held {
                0 => ReadoutBadge::Unbadged,
                count => ReadoutBadge::Counted(count),
            },
            StatusLook::default(),
        )
    }
}
