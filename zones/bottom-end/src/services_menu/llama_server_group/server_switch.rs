use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, IndicatorNode, NodeGestures, Presence, PressStates, SectionNode,
        panel_node::PanelNode, press_states::PressOffer,
    },
    unit_switch::unit_switch_response,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_keys::llama_server_indicators::LlamaServerKey,
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    systemd_units_journal::{
        ScopedSystemdUnit,
        unit_active_state::{UnitActiveStateSource, UnitActivity},
    },
};
use sottomano_toml_config::Config;

use super::{
    LlamaServerGroup, ServerSwitchPressed,
    server_readings::{LlamaServerReadings, SERVER_SWITCH},
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ServerSwitchSection {
    Service,
}

pub struct ServerSwitch {
    pub state: ChildState,
    pub title: String,
    pub unit: ScopedSystemdUnit,
    pub sections: BTreeMap<ServerSwitchSection, SectionNode<ServerSwitch>>,
    pub press_states: PressStates<ServerSwitch, UnitActivity>,
}

impl ServerSwitch {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::PlugsConnected(Weight::Regular).into()
    }

    pub(crate) fn listed_sections() -> BTreeMap<ServerSwitchSection, SectionNode<ServerSwitch>> {
        BTreeMap::from([(
            ServerSwitchSection::Service,
            SectionNode::<ServerSwitch>::listed(
                UnitActiveStateSource::NAME,
                |node, input, _config, _clock| {
                    let reading = &input.servers[&node.unit];
                    reading.switch.section(reading.readiness())
                },
            ),
        )])
    }

    pub(crate) fn listed_presses() -> PressStates<ServerSwitch, UnitActivity> {
        PressStates::<ServerSwitch, UnitActivity>::unit_switched(
            |node, input| match input.servers[&node.unit].switch.activity() {
                Some(activity) => PressOffer::Offered(activity),
                None => PressOffer::Unoffered,
            },
            SERVER_SWITCH.presses,
            |_node, activity, _input, _config| unit_switch_response(activity, ServerSwitchPressed),
        )
    }
}

impl From<&LlamaServerKey> for ServerSwitch {
    fn from(key: &LlamaServerKey) -> Self {
        Self {
            state: ChildState::default(),
            title: key.to_string(),
            unit: key.unit.clone(),
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }
}

impl Display for ServerSwitch {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.title)
    }
}

impl Index<ServerSwitchSection> for ServerSwitch {
    type Output = SectionNode<ServerSwitch>;

    fn index(&self, section: ServerSwitchSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ServerSwitch {
    type ChildKey = ServerSwitchSection;
    type Child = SectionNode<ServerSwitch>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent LlamaServerReadings;
    type Message = ServerSwitchPressed;

    fn child_keys(&self) -> impl Iterator<Item = ServerSwitchSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<LlamaServerGroup> for ServerSwitch {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &LlamaServerReadings, _clock: Clock) -> Presence {
        match input.servers[&self.unit].switch.activity() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn icon<'node>(
        &'node self,
        input: &'node LlamaServerReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ServerSwitchPressed> {
        let reading = &input.servers[&self.unit];
        let look = reading
            .switch
            .switch_indicator(reading.readiness())
            .map_or_else(StatusLook::default, |indicator| {
                indicator.shown_status_look()
            });
        status_glyph(self.node_glyph(), look, config.theme.font.icon_size_px)
    }

    fn value<'node>(
        &'node self,
        input: &'node LlamaServerReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ServerSwitchPressed> {
        ControlledValue::Uncontrolled(
            self.press_states
                .offered(self, input, config)
                .power_glyph()
                .view(config),
        )
    }

    fn gestures<'node>(
        &'node self,
        input: &'node LlamaServerReadings,
        config: &'node Config,
    ) -> NodeGestures<'node, ServerSwitchPressed> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
