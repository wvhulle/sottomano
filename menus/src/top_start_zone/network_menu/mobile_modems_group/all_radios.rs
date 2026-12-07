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
use sottomano_system_commands::network_connectivity::network_manager_activations::toggle_mobile_radio;
use sottomano_system_readings::network_connectivity::network_manager_proxies::RadioPower;
use sottomano_toml_config::Config;

use super::mobile_modem::MobileModemReadings;
use crate::group_indicators::{
    node_tree::{
        GestureResponse, HoverCarded, IndicatorState, NodeAction, NodeCard, NodeGesture,
        NodeGestures, NodePlace, NodeStateMessage, PanelItem, PanelNode, PlacedReading,
    },
    toggle_control::SwitchPosition,
};

pub(super) const ALL_MOBILE_RADIOS_NAME: &str = "All mobile radios";

pub struct AllMobileRadios {
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum AllMobileRadiosMessage {
    Toggle,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for AllMobileRadiosMessage {
    fn from(message: NodeStateMessage) -> Self {
        AllMobileRadiosMessage::State(message)
    }
}

impl AllMobileRadios {}

impl PanelNode for AllMobileRadios {
    type Message = AllMobileRadiosMessage;
    type Input<'input> = PlacedReading<'input, MobileModemReadings>;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: PlacedReading<'node, MobileModemReadings>,
    ) -> NodeGestures<'node, AllMobileRadiosMessage> {
        let readings = input.reading;
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: match readings.any_radio_power {
                    RadioPower::On => "turn all mobile radios off",
                    RadioPower::Off => "turn all mobile radios on",
                }
                .into(),
                response: GestureResponse::Switches {
                    position: readings.any_radio_power.into(),
                    message: AllMobileRadiosMessage::Toggle,
                },
            }],
        }
    }

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, MobileModemReadings>,
    ) -> Element<'node, AllMobileRadiosMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node MobileModemReadings,
            gestures: &NodeGestures<'node, AllMobileRadiosMessage>,
        ) -> Element<'node, AllMobileRadiosMessage> {
            readings
                .freshness
                .value(&readings.any_radio_power)
                .view(config, |_| gestures.power_glyph().view(config))
        }

        fn icon_view<'node>(
            config: &Config,
            readings: &MobileModemReadings,
        ) -> Element<'node, AllMobileRadiosMessage> {
            let glyph = match readings.any_radio_power {
                RadioPower::On => Phosphor::CellSignalFull(Weight::Regular),
                RadioPower::Off => Phosphor::CellSignalSlash(Weight::Regular),
            };
            status_glyph(
                glyph.into(),
                StatusLook::from(SwitchPosition::from(readings.any_radio_power)),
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
        message: AllMobileRadiosMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<AllMobileRadiosMessage> {
        match message {
            AllMobileRadiosMessage::Toggle => {
                logged_failure_task("toggle all mobile radios".to_owned(), toggle_mobile_radio())
                    .into()
            }
            AllMobileRadiosMessage::State(message) => self.state.update(message),
        }
    }
}

impl HoverCarded for AllMobileRadios {
    type CardInput<'input> = PlacedReading<'input, MobileModemReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(ALL_MOBILE_RADIOS_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = {
            vec![Section::new(
                "Status",
                dictionary_table([LabeledValue::new(
                    ALL_MOBILE_RADIOS_NAME,
                    readings.any_radio_power.label(),
                )]),
            )]
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
