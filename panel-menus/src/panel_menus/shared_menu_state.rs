use sottomano_bottom_start_zone::{
    BottomStartMessage, settings_menu::shell_settings::ShellSettings,
};
use sottomano_panel_nodes::group_indicators::node_tree::{NodeAction, NodeStateMessage};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;

use super::menu_routing::PanelMenusMessage;

pub struct SharedMenuState {
    pub shell_settings: ShellSettings,
}

impl From<CompositorRulesFile> for SharedMenuState {
    fn from(compositor_rules: CompositorRulesFile) -> Self {
        Self {
            shell_settings: ShellSettings::from(compositor_rules),
        }
    }
}

impl SharedMenuState {
    pub fn update(&mut self, message: &PanelMenusMessage) -> NodeAction<PanelMenusMessage> {
        match message {
            PanelMenusMessage::BottomStart(BottomStartMessage::Settings(message)) => self
                .shell_settings
                .update(message.clone())
                .map(PanelMenusMessage::from),
            PanelMenusMessage::Shared(NodeStateMessage::Focus(focus)) => {
                self.shell_settings.close_hidden_sliders(focus);
                NodeAction::None
            }
            _ => NodeAction::None,
        }
    }
}
