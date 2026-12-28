use sottomano_panel_nodes::group_indicators::node_tree::{
    MenuNode, NodeAction, NodeStateMessage, share_state_change,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, menu_handles::menu_group_keys::SessionGroupKey,
};
use sottomano_toml_config::Config;

use super::{
    SessionInput, SessionMenu, SessionParentState, clipboard_group::ClipboardMessage,
    idle_pause_groups::IdlePauseMessage, login_session_group::LoginSessionMessage,
    tray_group::TrayMessage,
};
use crate::BottomEndZone;

#[derive(Debug, Clone)]
pub enum SessionMenuMessage {
    Clipboard(ClipboardMessage),
    IdlePause(IdlePauseMessage),
    LoginSession(LoginSessionMessage),
    Tray(TrayMessage),
    Shared(NodeStateMessage),
}

impl MenuNode for SessionMenu {
    type Zone = BottomEndZone;

    fn child_input<'node>(
        &'node self,
        parent_state: SessionParentState<'node>,
        config: &'node Config,
    ) -> Self::ChildInput<'node> {
        parent_state.menu_input(config)
    }

    fn update(
        &mut self,
        message: SessionMenuMessage,
        parent_state: SessionParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SessionMenuMessage> {
        let input = parent_state.menu_input(config);
        let key = match &message {
            SessionMenuMessage::Clipboard(_) => SessionGroupKey::Clipboard,
            SessionMenuMessage::IdlePause(_) => SessionGroupKey::IdlePause,
            SessionMenuMessage::LoginSession(_) => SessionGroupKey::LoginSession,
            SessionMenuMessage::Tray(_) => SessionGroupKey::Tray,
            SessionMenuMessage::Shared(shared) => {
                return share_state_change(&mut self.groups, shared, input, config, clock);
            }
        };
        match self.groups.get_mut(&key) {
            Some(group) => group.update(key, message, input, config, clock),
            None => NodeAction::None,
        }
    }
}

impl<'parent> SessionParentState<'parent> {
    #[must_use]
    pub const fn menu_input(self, config: &'parent Config) -> SessionInput<'parent> {
        SessionInput {
            chain_state: self.chain_state,
            tray: self.tray,
            tray_config: &config.panel_menus.session.tray,
            icon_catalog: self.icon_catalog,
            window_placement: self.window_placement,
        }
    }
}
