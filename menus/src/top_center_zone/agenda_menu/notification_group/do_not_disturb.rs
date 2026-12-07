use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Alignment, Element, widget::row};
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

use super::NotificationFromParent;
use crate::{
    group_indicators::node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
    },
    top_center_zone::agenda_menu::quiet_schedule_group::quiet_window::QuietPhase,
};

pub(super) const DO_NOT_DISTURB_NAME: &str = "Do not disturb";

pub struct DoNotDisturb {
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum DoNotDisturbMessage {
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for DoNotDisturbMessage {
    fn from(message: NodeStateMessage) -> Self {
        DoNotDisturbMessage::State(message)
    }
}

impl DoNotDisturb {}

impl PanelNode for DoNotDisturb {
    type Message = DoNotDisturbMessage;
    type FromParent<'parent> = NotificationFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, DoNotDisturbMessage> {
        fn icon_view<'node>(
            config: &Config,
            quiet_phase: QuietPhase,
        ) -> Element<'node, DoNotDisturbMessage> {
            status_glyph(
                Phosphor::Prohibit(Weight::Regular).into(),
                StatusLook::from(quiet_phase),
                config.theme.font.icon_size_px,
            )
        }

        let gestures = self.gestures(config, from_parent);
        let value: Element<'node, DoNotDisturbMessage> = gestures.power_glyph().view(config);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, from_parent.status.quiet_phase))
                        .value(value)
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![icon_view(config, from_parent.status.quiet_phase), value]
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
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, DoNotDisturbMessage> {
        let quiet_phase = from_parent.status.quiet_phase;
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(match quiet_phase {
                    QuietPhase::Active => "end do not disturb now",
                    QuietPhase::Inactive => "start do not disturb now",
                }),
                response: GestureResponse::Switches {
                    position: quiet_phase.into(),
                    message: DoNotDisturbMessage::Pressed,
                },
            }],
        }
    }

    fn update(
        &mut self,
        message: DoNotDisturbMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<DoNotDisturbMessage> {
        match message {
            DoNotDisturbMessage::Pressed => NodeAction::None,
            DoNotDisturbMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for DoNotDisturb {
    fn name(&self) -> NodeName {
        NodeName::fixed(DO_NOT_DISTURB_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let quiet_schedule = from_parent.quiet_schedule;
        let sections = { quiet_schedule.do_not_disturb_hover_card(clock) };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
