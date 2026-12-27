use std::borrow::Cow;

use corredo::popovers::{ControlledValue, MenuRow, MenuRowContent};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeGestures,
        NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
    process_usage_cells::approximate_memory_text,
    toggle_control::SwitchPresses,
    unit_switch::{UnitSwitch, UnitSwitchFace, UnitSwitchMessage},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::combined_section,
        value_cells::LabeledValue,
    },
    indicator_group_key::NodeName,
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

use super::{WAYDROID_CONTAINER_UNIT, WaydroidRowFromParent};
use crate::virtualization_menu::row_power::{power_switched, unit_switch_gestures};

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
    fn look(row_input: WaydroidRowFromParent<'_>) -> StatusLook {
        match row_input.shown_state() {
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
        input: WaydroidRowFromParent<'node>,
    ) -> ControlledValue<'node, WaydroidContainerMessage> {
        let row_input = input;
        let label = NodeValue::from(row_input.listing).view(config, |listing| {
            let text = match row_input.detail.get() {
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
    type FromParent<'parent> = WaydroidRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, WaydroidContainerMessage> {
        fn icon_view<'node>(
            config: &Config,
            row_input: WaydroidRowFromParent<'_>,
        ) -> Element<'node, WaydroidContainerMessage> {
            status_glyph(
                container_glyph(),
                WaydroidContainerRow::look(row_input),
                config.theme.font.icon_size_px,
            )
        }

        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(glyph_looks(
                            container_glyph(),
                            Self::look(from_parent),
                            config.theme.font.icon_size_px,
                        ))
                        .controlled_value(self.value_view(config, from_parent))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, from_parent))
                .value(
                    self.value_view(config, from_parent)
                        .joined(config.theme.spacing.item_gap),
                )
                .pressed_by(self.gestures(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self
                .value_view(config, from_parent)
                .joined(config.theme.spacing.item_gap),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, WaydroidContainerMessage> {
        unit_switch_gestures(&self.container_switch, WaydroidContainerMessage::Pressed)
    }

    fn update(
        &mut self,
        message: WaydroidContainerMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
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
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<WaydroidContainerMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .container_switch
                .subscription()
                .map(WaydroidContainerMessage::Switch),
        }
    }
}

impl CardedNode for WaydroidContainerRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(CONTAINER_ROW_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let row_input = from_parent;
        let sections = 'sections: {
            let Some(state) = row_input.shown_state() else {
                break 'sections Vec::new();
            };
            let mut detail_entries = vec![
                LabeledValue::new("State", state.container_run_state().label()),
                LabeledValue::new("Unit", WAYDROID_CONTAINER_UNIT),
            ];
            if let Some(WaydroidReadout {
                memory_in_use: ContainerMemoryUse::Measured(memory_in_use),
                ..
            }) = row_input.detail.get()
            {
                detail_entries.push(LabeledValue::new(
                    "Memory use",
                    approximate_memory_text(*memory_in_use),
                ));
            }
            vec![combined_section(
                "Status",
                row_input.listing,
                row_input.detail,
                |_listing, _detail| SectionBody::from(dictionary_table(detail_entries)),
            )]
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
