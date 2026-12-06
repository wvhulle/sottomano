use std::marker::PhantomData;

use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::MouseGesture,
    indicator_group_identity::NodeName, shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::Config;

use super::{ContainerFamily, ContainerFamilyInteraction, ContainerFamilyMessage};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode, Press},
        toggle_control::SwitchPosition,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub enum RowPower<PowerRequest> {
    SwitchedOn(PowerRequest),
    SwitchedOff(PowerRequest),
    Stoppable(PowerRequest),
}

pub struct FamilyMember<Family: ContainerFamily, Row> {
    pub row: Row,
    pub power: RowPower<Family::PowerRequest>,
    pub family: PhantomData<Family>,
}

impl<Family: ContainerFamily, Row> FamilyMember<Family, Row> {
    pub fn new(row: Row, power: RowPower<Family::PowerRequest>) -> Self {
        Self {
            row,
            power,
            family: PhantomData,
        }
    }
}

impl<'model, Family, Row> PanelNode<'model> for FamilyMember<Family, Row>
where
    Family: ContainerFamily,
    Row: Indicator<'model, Reading = ()>,
    ContainerFamilyInteraction<Family>: Into<IndicatorGroupInteraction>,
    ContainerFamilyMessage<Family>: Into<PanelMenusMessage>,
{
    type Message = ContainerFamilyMessage<Family>;
    type Interaction = ContainerFamilyInteraction<Family>;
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

impl<'model, Family, Row> Indicator<'model> for FamilyMember<Family, Row>
where
    Family: ContainerFamily,
    Row: Indicator<'model, Reading = ()>,
    ContainerFamilyInteraction<Family>: Into<IndicatorGroupInteraction>,
    ContainerFamilyMessage<Family>: Into<PanelMenusMessage>,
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

    fn alert(&self, reading: &'model (), config: &'model Config, clock: Clock) -> IndicatorAlert {
        self.row.alert(reading, config, clock)
    }

    fn pressed(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, ContainerFamilyInteraction<Family>> {
        let MouseGesture::LeftClick = gesture else {
            return Press::Inert;
        };
        match &self.power {
            RowPower::SwitchedOn(request) => Press::Switches {
                position: SwitchPosition::On,
                does: Family::STOP_HINT,
                interaction: ContainerFamilyInteraction::Stop(request.clone()),
            },
            RowPower::SwitchedOff(request) => Press::Switches {
                position: SwitchPosition::Off,
                does: Family::START_HINT,
                interaction: ContainerFamilyInteraction::Start(request.clone()),
            },
            RowPower::Stoppable(request) => Press::Stops {
                does: Family::STOP_HINT,
                interaction: ContainerFamilyInteraction::Stop(request.clone()),
            },
        }
    }
}
