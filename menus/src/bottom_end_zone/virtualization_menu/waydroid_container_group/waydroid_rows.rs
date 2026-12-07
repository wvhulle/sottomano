use std::borrow::Cow;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    container_run_state::ContainerRunState, container_runtime_facts::ContainerMemoryUse,
    waydroid_container::WaydroidReadout,
};
use sottomano_toml_config::Config;

use super::{WAYDROID_CONTAINER_UNIT, WaydroidReadings};
use crate::{
    bottom_end_zone::virtualization_menu::row_power::{power_switched, unit_switch_gestures},
    group_indicators::{
        node_tree::{
            HoverCarded, IndicatorState, Liveness, NodeAction, NodeCard, NodeGestures, NodePlace,
            NodeStateMessage, NodeValue, PanelItem, PanelNode, PlacedReading,
        },
        process_usage_cells::approximate_memory_text,
        toggle_control::SwitchPresses,
        unit_switch::{UnitSwitch, UnitSwitchFace, UnitSwitchMessage},
    },
};

pub const CONTAINER_ROW_NAME: &str = "Container";
pub const SESSION_ROW_NAME: &str = "Session";

pub(super) const CONTAINER_SWITCH_FACE: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("Android container"),
    icon: Phosphor::Package(Weight::Regular),
    presses: SwitchPresses {
        turning_on: "start the Android container",
        turning_off: "stop the Android container",
    },
};

fn container_glyph() -> IconGlyph {
    Phosphor::Package(Weight::Regular).into()
}

pub struct WaydroidContainerRow {
    pub container_switch: UnitSwitch,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum WaydroidContainerMessage {
    Pressed,
    Switch(UnitSwitchMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for WaydroidContainerMessage {
    fn from(message: NodeStateMessage) -> Self {
        WaydroidContainerMessage::State(message)
    }
}

impl WaydroidContainerRow {
    fn look(readings: &WaydroidReadings) -> StatusLook {
        match readings.shown_state() {
            Some(state) => state.container_run_state().into(),
            None => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    pub fn value_view<'node>(
        &'node self,
        config: &'node Config,
        input: PlacedReading<'node, WaydroidReadings>,
    ) -> Element<'node, WaydroidContainerMessage> {
        let readings = input.reading;
        let label = NodeValue::from(&readings.listing).view(config, |listing| {
            let text = match readings.detail.get() {
                Some(WaydroidReadout {
                    memory_in_use: ContainerMemoryUse::Measured(memory_in_use),
                    state,
                }) if state.container_run_state() == ContainerRunState::Running => {
                    approximate_memory_text(*memory_in_use)
                }
                Some(readout) => readout.state.container_run_state().label().to_owned(),
                None => listing.state.container_run_state().label().to_owned(),
            };
            panel_text(&config.theme.font, text).into()
        });
        power_switched(config, label, self.gestures(config, input).power_glyph())
    }
}

impl PanelNode for WaydroidContainerRow {
    type Message = WaydroidContainerMessage;
    type Input<'input> = PlacedReading<'input, WaydroidReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, WaydroidReadings>,
    ) -> Element<'node, WaydroidContainerMessage> {
        fn icon_view<'node>(
            config: &Config,
            readings: &WaydroidReadings,
        ) -> Element<'node, WaydroidContainerMessage> {
            status_glyph(
                container_glyph(),
                WaydroidContainerRow::look(readings),
                config.theme.font.icon_size_px,
            )
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, input)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(glyph_looks(
                            container_glyph(),
                            Self::look(input.reading),
                            config.theme.font.icon_size_px,
                        ))
                        .value(self.value_view(config, input))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, input.reading))
                .value(self.value_view(config, input))
                .pressed_by(self.gestures(config, input))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _input: PlacedReading<'node, WaydroidReadings>,
    ) -> NodeGestures<'node, WaydroidContainerMessage> {
        unit_switch_gestures(&self.container_switch, WaydroidContainerMessage::Pressed)
    }

    fn update(
        &mut self,
        message: WaydroidContainerMessage,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<WaydroidContainerMessage> {
        match message {
            WaydroidContainerMessage::Pressed => self
                .container_switch
                .press()
                .map(WaydroidContainerMessage::Switch)
                .into(),
            WaydroidContainerMessage::Switch(switch_message) => self
                .container_switch
                .update(switch_message, clock)
                .map(WaydroidContainerMessage::Switch)
                .into(),
            WaydroidContainerMessage::State(message) => {
                self.container_switch.adopt_buses(&message);
                self.state.update(message)
            }
        }
    }

    fn subscription(&self, _config: &Config) -> Subscription<WaydroidContainerMessage> {
        match self.state.liveness() {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Pinned | Liveness::Watched => self
                .container_switch
                .subscription()
                .map(WaydroidContainerMessage::Switch),
        }
    }
}

impl HoverCarded for WaydroidContainerRow {
    type CardInput<'input> = PlacedReading<'input, WaydroidReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(CONTAINER_ROW_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = 'sections: {
            let Some(state) = readings.shown_state() else {
                break 'sections Vec::new();
            };
            let mut detail_entries = vec![
                LabeledValue::new("State", state.container_run_state().label()),
                LabeledValue::new("Unit", WAYDROID_CONTAINER_UNIT),
            ];
            if let Some(WaydroidReadout {
                memory_in_use: ContainerMemoryUse::Measured(memory_in_use),
                ..
            }) = readings.detail.get()
            {
                detail_entries.push(LabeledValue::new(
                    "Memory use",
                    approximate_memory_text(*memory_in_use),
                ));
            }
            vec![Section::new("Status", dictionary_table(detail_entries))]
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
