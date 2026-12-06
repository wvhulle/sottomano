use corredo::press_actions::MouseGesture;
use sottomano_surfaces::{
    indicator_group_identity::NodeName, shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::container_run_state::{ContainerRunState, RunChange};

use super::engine_containers::{START_HINT, STOP_HINT};
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode, Press},
        toggle_control::SwitchPosition,
    },
    panel_menus::{
        Clock, Config,
        menu_routing::PanelMenusMessage,
        virtualization_menu::engine_containers::{ContainerSwitchRequest, EngineContainerAddress},
    },
};
pub(crate) struct SwitchedContainer<Row, Interaction> {
    pub(crate) row: Row,
    pub(crate) run_state: ContainerRunState,
    pub(crate) address: EngineContainerAddress,
    pub(crate) switched: fn(ContainerSwitchRequest) -> Interaction,
}

impl<'model, Row, Interaction> PanelNode<'model> for SwitchedContainer<Row, Interaction>
where
    Row: Indicator<'model, Reading = ()>,
    Interaction: Into<IndicatorGroupInteraction> + Clone + 'model,
{
    type Message = PanelMenusMessage;
    type Interaction = Interaction;
    type Child = Row::Child;

    fn name(&self) -> NodeName {
        self.row.name()
    }

    fn icon(&self, config: &Config) -> NodeIcon {
        self.row.icon(config)
    }

    fn status(&self) -> StatusLook {
        self.row.status()
    }

    fn children(&self, config: &'model Config, clock: Clock) -> Vec<Row::Child> {
        self.row.children(config, clock)
    }
}

impl<'model, Row, Interaction> Indicator<'model> for SwitchedContainer<Row, Interaction>
where
    Row: Indicator<'model, Reading = ()>,
    Interaction: Into<IndicatorGroupInteraction> + Clone + 'model,
{
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        reading: &'model (),
        config: &'model Config,
        clock: Clock,
    ) -> IndicatorReadout {
        self.row.readout(reading, config, clock)
    }

    fn pressed(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, Interaction> {
        let MouseGesture::LeftClick = gesture else {
            return Press::Inert;
        };
        let container = self.address.clone();
        match self.run_state {
            ContainerRunState::Running => Press::Switches {
                position: SwitchPosition::On,
                does: STOP_HINT,
                interaction: (self.switched)(ContainerSwitchRequest {
                    container,
                    change: RunChange::Stop,
                }),
            },
            ContainerRunState::Stopped => Press::Switches {
                position: SwitchPosition::Off,
                does: START_HINT,
                interaction: (self.switched)(ContainerSwitchRequest {
                    container,
                    change: RunChange::Start,
                }),
            },
        }
    }
}
