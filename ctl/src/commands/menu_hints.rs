use clap::{Args, Subcommand};
use sottomano_ctl::shell_integration::ShellIntegrationProxy;
use zbus::{Connection, proxy::CacheProperties};

use crate::session_bus_reach::panel_delivery;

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
    pub async fn send(self, connection: &Connection) -> zbus::Result<()> {
        let shell_integration = ShellIntegrationProxy::builder(connection)
            .cache_properties(CacheProperties::No)
            .build()
            .await?;
        let MenusAction::Hints { hint_action } = self.menus_action;
        panel_delivery(match hint_action {
            HintAction::Show => shell_integration.show_menu_hints().await,
            HintAction::Hide => shell_integration.hide_menu_hints().await,
        })?;
        Ok(())
    }
}
