use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::NodeName,
    shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{ErasedNode, Held, Indicator, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub struct GlyphHeadline {
    pub name: NodeName,
    pub status: StatusLook,
}

impl<'model> PanelNode<'model> for GlyphHeadline {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        self.name.clone()
    }

    fn status(&self) -> StatusLook {
        self.status
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        Vec::new()
    }
}

impl<'model> Indicator<'model> for GlyphHeadline {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }
}
