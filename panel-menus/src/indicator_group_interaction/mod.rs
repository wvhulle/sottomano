use std::rc::Rc;

use iced::mouse::ScrollDelta;
use sottomano_panel_nodes::{
    app_launcher_menu::AppLauncherMessage, group_menus::group_menu_state::GroupMenuMessage,
};
use sottomano_surfaces::window_list::OutputWindowsInteraction;

use crate::panel_menus::{
    menu_routing::PanelMenusMessage, window_menu_bar::WindowMenuBarInteraction,
};

#[derive(Debug, Clone)]
pub enum IndicatorGroupInteraction {
    PanelMenus(PanelMenusMessage),
    WindowMenuBar(WindowMenuBarInteraction),
    OutputWindows(OutputWindowsInteraction),
    AppLauncher(AppLauncherMessage),
    GroupMenus(GroupMenuMessage),
}

impl From<WindowMenuBarInteraction> for IndicatorGroupInteraction {
    fn from(interaction: WindowMenuBarInteraction) -> Self {
        IndicatorGroupInteraction::WindowMenuBar(interaction)
    }
}

impl From<OutputWindowsInteraction> for IndicatorGroupInteraction {
    fn from(interaction: OutputWindowsInteraction) -> Self {
        IndicatorGroupInteraction::OutputWindows(interaction)
    }
}

impl From<AppLauncherMessage> for IndicatorGroupInteraction {
    fn from(interaction: AppLauncherMessage) -> Self {
        IndicatorGroupInteraction::AppLauncher(interaction)
    }
}

impl From<GroupMenuMessage> for IndicatorGroupInteraction {
    fn from(interaction: GroupMenuMessage) -> Self {
        IndicatorGroupInteraction::GroupMenus(interaction)
    }
}

type AdjustByScroll<'view> = Rc<dyn Fn(ScrollDelta) -> IndicatorGroupInteraction + 'view>;

pub enum RowScroll<'view> {
    Inert,
    AdjustsValue(AdjustByScroll<'view>),
}
