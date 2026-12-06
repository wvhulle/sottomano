use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::MouseGesture,
    indicator_group_identity::NodeName, shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode, Press},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub struct PressedRow<'model, Row, Interaction> {
    pub row: Row,
    pub left_click: Press<'model, Interaction>,
}

impl<'model, Row, Interaction> PanelNode<'model> for PressedRow<'model, Row, Interaction>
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

impl<'model, Row, Interaction> Indicator<'model> for PressedRow<'model, Row, Interaction>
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

    fn alert(&self, reading: &'model (), config: &'model Config, clock: Clock) -> IndicatorAlert {
        self.row.alert(reading, config, clock)
    }

    fn pressed(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, Interaction> {
        match gesture {
            MouseGesture::LeftClick => self.left_click.clone(),
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}
