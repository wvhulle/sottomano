use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Alignment, Element, widget::row};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_toml_config::Config;

use super::quiet_window::QuietScheduleAdherence;

pub(super) const FOLLOW_SCHEDULE_NAME: &str = "Follow schedule";

pub struct FollowSchedule {
    pub schedule_adherence: QuietScheduleAdherence,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum FollowScheduleMessage {
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for FollowScheduleMessage {
    fn from(message: NodeStateMessage) -> Self {
        FollowScheduleMessage::State(message)
    }
}

impl FollowSchedule {
    fn icon_view<'node>(&self, config: &Config) -> Element<'node, FollowScheduleMessage> {
        status_glyph(
            Phosphor::Repeat(Weight::Regular).into(),
            StatusLook::from(SwitchPosition::from(self.schedule_adherence)),
            config.theme.font.icon_size_px,
        )
    }
}

impl PanelNode for FollowSchedule {
    type Message = FollowScheduleMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, FollowScheduleMessage> {
        let gestures = self.gestures(config, ());
        let value: Element<'node, FollowScheduleMessage> = gestures.power_glyph().view(config);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(value)
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![self.icon_view(config), value]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value,
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, FollowScheduleMessage> {
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(match self.schedule_adherence {
                    QuietScheduleAdherence::Followed => "stop following the daily quiet schedule",
                    QuietScheduleAdherence::Ignored => {
                        "start and end do not disturb on the daily schedule"
                    }
                }),
                response: GestureResponse::Switches {
                    position: self.schedule_adherence.into(),
                    message: FollowScheduleMessage::Pressed,
                },
            }],
        }
    }

    fn update(
        &mut self,
        message: FollowScheduleMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<FollowScheduleMessage> {
        match message {
            FollowScheduleMessage::Pressed => {
                self.schedule_adherence = self.schedule_adherence.toggled();
                NodeAction::None
            }
            FollowScheduleMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for FollowSchedule {
    fn name(&self) -> NodeName {
        NodeName::fixed(FOLLOW_SCHEDULE_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card(Vec::new())
    }
}
