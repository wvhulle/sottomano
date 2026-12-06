use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::MouseGesture,
    indicator_group_identity::NodeName, shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::Config;

use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon},
    panel_node::{ErasedNode, Held, Indicator, PanelNode, Press},
};

pub struct CardedRow<Row, Describe> {
    pub row: Row,
    pub describe: Describe,
}

impl<'model, Row, Describe> PanelNode<'model> for CardedRow<Row, Describe>
where
    Row: Indicator<'model, Reading = ()>,
    Describe: Fn() -> Vec<ErasedNode<'model>>,
{
    type Message = Row::Message;
    type Interaction = Row::Interaction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        self.row.name()
    }

    fn icon(&self, config: &Config) -> NodeIcon {
        self.row.icon(config)
    }

    fn status(&self) -> StatusLook {
        self.row.status()
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        (self.describe)()
    }
}

impl<'model, Row, Describe> Indicator<'model> for CardedRow<Row, Describe>
where
    Row: Indicator<'model, Reading = ()>,
    Describe: Fn() -> Vec<ErasedNode<'model>>,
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
        reading: &'model (),
        config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, Row::Interaction> {
        self.row.pressed(reading, config, gesture)
    }
}
