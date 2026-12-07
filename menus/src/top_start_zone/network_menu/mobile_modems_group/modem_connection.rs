use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Alignment, Element, widget::row};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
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
use sottomano_system_commands::network_connectivity::network_manager_activations::toggle_mobile_modem;
use sottomano_system_readings::network_connectivity::{
    modem_manager_mobile::{ModemFailure, ModemState},
    network_manager_proxies::LinkPhase,
};
use sottomano_toml_config::Config;

use super::mobile_modem::MobileModemReadings;
use crate::group_indicators::node_tree::{
    GestureResponse, HoverCarded, IndicatorState, NodeAction, NodeCard, NodeGesture, NodeGestures,
    NodePlace, NodeStateMessage, PanelItem, PanelNode, PlacedReading,
};

pub struct ModemConnection {
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum ModemConnectionMessage {
    Toggle(String),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ModemConnectionMessage {
    fn from(message: NodeStateMessage) -> Self {
        ModemConnectionMessage::State(message)
    }
}

impl ModemConnection {
    pub const NAME: &str = "Connection";
}

impl PanelNode for ModemConnection {
    type Message = ModemConnectionMessage;
    type Input<'input> = PlacedReading<'input, MobileModemReadings>;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: PlacedReading<'node, MobileModemReadings>,
    ) -> NodeGestures<'node, ModemConnectionMessage> {
        let readings = input.reading;
        let link_state = readings.modem.link_state();
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: match link_state {
                    LinkPhase::Up => "disconnect this modem",
                    LinkPhase::Switching | LinkPhase::Down => "connect this modem",
                }
                .into(),
                response: GestureResponse::Switches {
                    position: link_state.into(),
                    message: ModemConnectionMessage::Toggle(readings.modem.modem_path.clone()),
                },
            }],
        }
    }

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, MobileModemReadings>,
    ) -> Element<'node, ModemConnectionMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node MobileModemReadings,
            gestures: &NodeGestures<'node, ModemConnectionMessage>,
        ) -> Element<'node, ModemConnectionMessage> {
            readings
                .freshness
                .value(&readings.modem)
                .view(config, |_| gestures.power_glyph().view(config))
        }

        fn icon_view<'node>(
            config: &Config,
            readings: &MobileModemReadings,
        ) -> Element<'node, ModemConnectionMessage> {
            let link_state = readings.modem.link_state();
            let glyph = match link_state {
                LinkPhase::Up => Phosphor::ToggleRight(Weight::Regular),
                LinkPhase::Switching | LinkPhase::Down => Phosphor::ToggleLeft(Weight::Regular),
            };
            status_glyph(
                glyph.into(),
                StatusLook::from(link_state),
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
        message: ModemConnectionMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ModemConnectionMessage> {
        match message {
            ModemConnectionMessage::Toggle(modem_path) => {
                logged_failure_task(format!("toggle modem {modem_path}"), async move {
                    toggle_mobile_modem(&modem_path).await
                })
                .into()
            }
            ModemConnectionMessage::State(message) => self.state.update(message),
        }
    }
}

impl HoverCarded for ModemConnection {
    type CardInput<'input> = PlacedReading<'input, MobileModemReadings>;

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
            let modem = &readings.modem;
            if modem.state == ModemState::Unreported {
                break 'sections Vec::new();
            }
            let connection_state = LabeledValue::new("Connection State", modem.state.label());
            let failure_reason = match modem.state {
                ModemState::Failed { reason } if reason != ModemFailure::Unspecified => {
                    vec![LabeledValue::new("Failure Reason", reason.label())]
                }
                _ => Vec::new(),
            };
            vec![Section::new(
                "Status",
                dictionary_table([connection_state].into_iter().chain(failure_reason)),
            )]
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
