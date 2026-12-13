use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table, shown_hover_card::HoverCard},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_figures,
    },
};
use sottomano_system_readings::ShellSource;
use sottomano_toml_config::Config;

use super::NotificationFromParent;
use crate::agenda_menu::quiet_schedule_group::quiet_window::QuietPhase;

pub(super) const PENDING_NOTIFICATIONS_NAME: &str = "Pending notifications";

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
            count => panel_figures(&config.theme.font, count.to_string()).into(),
        }
    }
}

impl PanelNode for PendingNotifications {
    type Message = NodeStateMessage;
    type FromParent<'parent> = NotificationFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| Self::icon_view(config, from_parent.status))
                    .value(Self::value_view(config, from_parent.status))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(badged(
                config,
                Self::icon_view(config, from_parent.status),
                match from_parent.status.live + from_parent.status.held {
                    0 => ReadoutBadge::Unbadged,
                    count => ReadoutBadge::Counted(count),
                },
                StatusLook::default(),
            ))
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Self::value_view(config, from_parent.status),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for PendingNotifications {
    fn name(&self) -> NodeName {
        NodeName::fixed(PENDING_NOTIFICATIONS_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let status = from_parent.status;
        let sections = match status.held {
            0 => Vec::new(),
            _ => vec![Section::shell(
                "Counts",
                &status,
                config,
                clock,
                held_notifications_body,
            )],
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
