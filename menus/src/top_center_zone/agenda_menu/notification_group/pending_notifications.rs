use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_toml_config::Config;

use super::NotificationInput;
use crate::{
    group_indicators::{
        indicator_drawing::{ReadoutBadge, badged},
        node_tree::{
            HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage,
            PanelItem, PanelNode,
        },
    },
    top_center_zone::agenda_menu::quiet_schedule_group::quiet_window::QuietPhase,
};

pub(super) const PENDING_NOTIFICATIONS_NAME: &str = "Pending notifications";

#[derive(Debug, Clone, Copy)]
pub struct NotificationStatus {
    pub quiet_phase: QuietPhase,
    pub live: usize,
    pub held: usize,
}

pub struct PendingNotifications {
    pub state: IndicatorState,
}

impl PendingNotifications {
    #[must_use]
    pub fn icon_view<'node, Message: 'node>(
        config: &Config,
        status: NotificationStatus,
    ) -> Element<'node, Message> {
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

    #[must_use]
    pub fn value_view<'node, Message: 'node>(
        config: &Config,
        status: NotificationStatus,
    ) -> Element<'node, Message> {
        match status.live + status.held {
            0 => Space::new().into(),
            count => panel_text(&config.theme.font, count.to_string()).into(),
        }
    }
}

impl PanelNode for PendingNotifications {
    type Message = NodeStateMessage;
    type Input<'input> = NotificationInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: NotificationInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| Self::icon_view(config, input.status))
                    .value(Self::value_view(config, input.status))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(badged(
                config,
                Self::icon_view(config, input.status),
                match input.status.live + input.status.held {
                    0 => ReadoutBadge::Unbadged,
                    count => ReadoutBadge::Counted(count),
                },
                StatusLook::default(),
            ))
            .view(&self.state, config),
            NodePlace::Handle(_) => Self::value_view(config, input.status),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl HoverCarded for PendingNotifications {
    type CardInput<'input> = NotificationInput<'input>;

    fn name(&self) -> NodeName {
        NodeName::fixed(PENDING_NOTIFICATIONS_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let status = input.status;
        let sections = {
            match status.held {
                0 => Vec::new(),
                held => vec![Section::new(
                    "Counts",
                    dictionary_table([LabeledValue::new(
                        "Held until do not disturb ends",
                        Quantity::count(held),
                    )]),
                )],
            }
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
