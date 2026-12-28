use iced::Task;
use sottomano_bottom_start_zone::settings_menu::menu_bar_switch_group::{
    MenuBarSwitchInput, MenuBarSwitchPress, WindowMenuBarSwitchMessage,
    menu_bar_switch::{WindowMenuBarLayout, WindowMenuBarUse},
};
use sottomano_panel_nodes::group_indicators::node_tree::{ChildEvent, KeyedChildEvent, NodeAction};
use sottomano_surfaces::background_runtime::{
    background_work::logged_failure_task, sqlite_singleton_flag,
};
use sottomano_system_readings::desktop_windows_apps::focused_window_menu_bar::FocusedMenuBar;

use super::WindowMenuBar;

impl WindowMenuBar {
    pub fn load() -> Task<WindowMenuBarSwitchMessage> {
        Task::batch([
            Task::perform(
                sqlite_singleton_flag::load(WindowMenuBarUse::default()),
                WindowMenuBarSwitchMessage::MenuBarUseLoaded,
            ),
            Task::perform(
                sqlite_singleton_flag::load(WindowMenuBarLayout::default()),
                WindowMenuBarSwitchMessage::MenuBarLayoutLoaded,
            ),
        ])
    }

    #[must_use]
    pub const fn switch_input(&self) -> MenuBarSwitchInput<'_> {
        MenuBarSwitchInput {
            menu_bar_use: self.menu_bar_use,
            menu_bar_layout: self.menu_bar_layout,
            focused_menu_bar: &self.focused_menu_bar,
        }
    }

    pub fn switch(
        &mut self,
        message: &WindowMenuBarSwitchMessage,
    ) -> NodeAction<WindowMenuBarSwitchMessage> {
        let saved = match message {
            WindowMenuBarSwitchMessage::MenuBarUseLoaded(menu_bar_use) => {
                self.menu_bar_use = *menu_bar_use;
                NodeAction::None
            }
            WindowMenuBarSwitchMessage::MenuBarLayoutLoaded(menu_bar_layout) => {
                self.menu_bar_layout = *menu_bar_layout;
                NodeAction::None
            }
            WindowMenuBarSwitchMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(MenuBarSwitchPress::MenuBarUse),
                ..
            }) => {
                self.menu_bar_use = self.menu_bar_use.toggled();
                logged_failure_task(
                    "singleton flag: save".to_owned(),
                    sqlite_singleton_flag::save(self.menu_bar_use),
                )
                .into()
            }
            WindowMenuBarSwitchMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(MenuBarSwitchPress::MenuBarLayout),
                ..
            }) => {
                self.menu_bar_layout = self.menu_bar_layout.toggled();
                logged_failure_task(
                    "singleton flag: save".to_owned(),
                    sqlite_singleton_flag::save(self.menu_bar_layout),
                )
                .into()
            }
            WindowMenuBarSwitchMessage::Indicator(_) | WindowMenuBarSwitchMessage::State(_) => {
                NodeAction::None
            }
        };
        if self.menu_bar_use == WindowMenuBarUse::Disabled {
            self.registered_menu_bars.clear();
            self.focused_menu_bar = FocusedMenuBar::NotExported;
        }
        saved
    }
}
