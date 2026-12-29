use clap::{Args, Subcommand};
use sottomano_bus_contract::{
    bus_contract::ControlCallRefusal, panel_menu_hints::PanelMenuHints1Proxy,
    session_bus_reach::panel_delivery,
};
use zbus::{Connection, proxy::CacheProperties};

#[derive(Debug, Args)]
pub struct MenuHintsArguments {
    #[command(subcommand)]
    menus_action: MenusAction,
}

#[derive(Debug, Subcommand)]
enum MenusAction {
    #[command(about = "Letters on the menu handles, shown while Super and Ctrl are held.")]
    Hints {
        #[command(subcommand)]
        hint_action: HintAction,
    },
}

#[derive(Debug, Subcommand)]
enum HintAction {
    #[command(about = "Take the keyboard and show a letter on each menu handle.")]
    Show,
    #[command(about = "Hide the letters, keeping an open menu.")]
    Hide,
}

impl MenuHintsArguments {
    pub async fn send(self, connection: &Connection) -> Result<(), ControlCallRefusal> {
        let panel_menu_hints = PanelMenuHints1Proxy::builder(connection)
            .cache_properties(CacheProperties::No)
            .build()
            .await?;
        let MenusAction::Hints { hint_action } = self.menus_action;
        panel_delivery(match hint_action {
            HintAction::Show => panel_menu_hints.show().await,
            HintAction::Hide => panel_menu_hints.hide().await,
        })?;
        Ok(())
    }
}
