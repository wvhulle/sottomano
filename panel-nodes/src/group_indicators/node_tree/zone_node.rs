use iced::Subscription;
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::Config;

use super::{NodeAction, ZoneMenu, panel_node::PanelNode};

pub trait ZoneNode: PanelNode<Child: ZoneMenu<Self>> + Sized + 'static {
    fn update(
        &mut self,
        message: Self::Message,
        input: Self::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Self::Message>;

    fn subscription<'node>(
        &'node self,
        input: Self::ChildInput<'node>,
        config: &'node Config,
    ) -> Subscription<Self::Message> {
        Subscription::batch(
            self.child_keys()
                .map(|menu_key| self[menu_key].subscription(input, config)),
        )
    }
}
