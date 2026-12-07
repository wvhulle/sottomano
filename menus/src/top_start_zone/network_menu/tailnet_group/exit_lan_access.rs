use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Alignment, Element, widget::row};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::network_connectivity::tailscale_exit_nodes::{
    ExitNodeChoices, ExitNodeLanAccess, TailscaleExitNodes,
};
use sottomano_toml_config::Config;

use super::{
    TailnetReadings,
    tailnet_presses::{TailnetPress, TailnetRowMessage},
};
use crate::group_indicators::{
    node_tree::{
        GestureResponse, HoverCarded, IndicatorState, NodeAction, NodeCard, NodeGesture,
        NodeGestures, NodePlace, NodeValue, PanelItem, PanelNode, PlacedReading,
    },
    toggle_control::SwitchPosition,
};

pub fn lan_access_entry(exit_node_choices: &ExitNodeChoices) -> LabeledValue {
    LabeledValue::new(
        "Local network",
        match exit_node_choices.lan_access {
            ExitNodeLanAccess::Allowed => "stays reachable through an exit node",
            ExitNodeLanAccess::Blocked => "unreachable through an exit node",
        },
    )
}

pub fn running_exit_node_choices(readings: &TailnetReadings) -> Option<&ExitNodeChoices> {
    match readings.exit_nodes.get()? {
        TailscaleExitNodes::Running(exit_node_choices) => Some(exit_node_choices),
        TailscaleExitNodes::NotRunning => None,
    }
}

pub struct ExitLanAccess {
    pub state: IndicatorState,
}

impl ExitLanAccess {
    pub const NAME: &str = "LAN while exiting";
}

impl PanelNode for ExitLanAccess {
    type Message = TailnetRowMessage;
    type Input<'input> = PlacedReading<'input, TailnetReadings>;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: PlacedReading<'node, TailnetReadings>,
    ) -> NodeGestures<'node, TailnetRowMessage> {
        let readings = input.reading;
        let Some(exit_node_choices) = running_exit_node_choices(readings) else {
            return NodeGestures::default();
        };
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: match exit_node_choices.lan_access {
                    ExitNodeLanAccess::Allowed => "cut local network access through exit nodes",
                    ExitNodeLanAccess::Blocked => "keep local network access through exit nodes",
                }
                .into(),
                response: GestureResponse::Switches {
                    position: exit_node_choices.lan_access.into(),
                    message: TailnetRowMessage::Press(TailnetPress::SwitchExitRouting(
                        exit_node_choices.lan_access_switch(),
                    )),
                },
            }],
        }
    }

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, TailnetReadings>,
    ) -> Element<'node, TailnetRowMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node TailnetReadings,
            gestures: &NodeGestures<'node, TailnetRowMessage>,
        ) -> Element<'node, TailnetRowMessage> {
            NodeValue::from(&readings.exit_nodes)
                .view(config, |_| gestures.power_glyph().view(config))
        }

        fn icon_view<'node>(
            config: &Config,
            readings: &TailnetReadings,
        ) -> Element<'node, TailnetRowMessage> {
            let look = match running_exit_node_choices(readings) {
                Some(exit_node_choices) => {
                    StatusLook::from(SwitchPosition::from(exit_node_choices.lan_access))
                }
                None => StatusLook::default(),
            };
            status_glyph(
                Phosphor::HouseLine(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let gestures = self.gestures(config, input);
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, input.reading))
                        .value(value_view(config, input.reading, &gestures))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(
                row![
                    icon_view(config, input.reading),
                    value_view(config, input.reading, &gestures)
                ]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading, &gestures),
        }
    }

    fn update(
        &mut self,
        message: TailnetRowMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<TailnetRowMessage> {
        match message {
            TailnetRowMessage::Press(_) => NodeAction::None,
            TailnetRowMessage::State(message) => self.state.update(message),
        }
    }
}

impl HoverCarded for ExitLanAccess {
    type CardInput<'input> = PlacedReading<'input, TailnetReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(Self::NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = 'sections: {
            let Some(exit_node_choices) = running_exit_node_choices(readings) else {
                break 'sections Vec::new();
            };
            readings.exit_nodes.hover_card_with(vec![Section::new(
                "Status",
                dictionary_table([lan_access_entry(exit_node_choices)]),
            )])
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
