use iced::Task;
use sottomano_bottom_start_zone::settings_menu::{
    menu_routing::SettingsMenuMessage, theme_group::ThemeGroupMessage,
};
use sottomano_panel_menus::{
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{NodeStateChange, NodeStateMessage, NodeTarget},
    group_menus::group_menu_state::{GroupMenuMessage, GroupMenuPin, PanelPin, PanelPinDuration},
};
use sottomano_shell_themes::shell_themes::ShellTheme;
use sottomano_surfaces::{
    hover_cards::{HoverTarget, PopupMessage},
    menu_handles::node_key::NodeKey,
};

use super::{PRESS_REPLY_LATENCY, PendingFixtureReply, ShowcaseState, scheme_palette};
use crate::{
    fixtures::press_replies,
    showcase_message::{ShowcaseInteraction, ShowcaseMessage},
};

impl ShowcaseState {
    pub(super) fn interact(&mut self, interaction: ShowcaseInteraction) -> Task<ShowcaseMessage> {
        match interaction {
            ShowcaseInteraction::Group(IndicatorGroupInteraction::GroupMenus(message)) => {
                self.update_group_menus(message)
            }
            ShowcaseInteraction::Group(group_interaction) => {
                let due = self.clock.instant + PRESS_REPLY_LATENCY;
                self.pending_press_replies.extend(
                    press_replies(&group_interaction, self.clock)
                        .into_iter()
                        .map(|reply| PendingFixtureReply { due, reply }),
                );
                let interaction_task =
                    self.group
                        .interact(group_interaction, &self.config, self.clock);
                if let Some(scheme) = self.group.color_scheme()
                    && scheme != self.scheme
                {
                    self.scheme = scheme;
                    self.appearance = self.shell_theme.appearance(scheme);
                    self.config.theme.palette = scheme_palette(&self.config, scheme);
                }
                interaction_task
            }
            ShowcaseInteraction::Popup(popup_message) => self.update_popup(popup_message),
            ShowcaseInteraction::Notification(message) => self.update_notification(message),
            ShowcaseInteraction::OutsideShowcase => Task::none(),
        }
    }

    pub(super) fn update_popup(&mut self, popup_message: PopupMessage) -> Task<ShowcaseMessage> {
        match popup_message {
            PopupMessage::HoverCard(hover_card) => self.update_hover_card(hover_card),
            PopupMessage::OutputWindows(window_interaction) => self.group.interact(
                IndicatorGroupInteraction::OutputWindows(window_interaction),
                &self.config,
                self.clock,
            ),
            PopupMessage::ReleaseFromPanel(panel_pin) => self.release_from_panel(panel_pin),
            PopupMessage::ToggleAlertWatch { indicator, current } => self.group.update(
                ShowcaseMessage::PanelMenus(PanelMenusMessage::Shared(
                    NodeStateMessage::Addressed(
                        NodeTarget::Row(indicator),
                        NodeStateChange::SetWatch(current.toggled()),
                    ),
                )),
                &self.config,
                self.clock,
            ),
            PopupMessage::TogglePanelPin(indicator) => self.group.update(
                ShowcaseMessage::PanelMenus(PanelMenusMessage::Shared(
                    NodeStateMessage::Addressed(
                        NodeTarget::Row(indicator),
                        NodeStateChange::TogglePin,
                    ),
                )),
                &self.config,
                self.clock,
            ),
            PopupMessage::CopyText(_)
            | PopupMessage::OpenUrl(_)
            | PopupMessage::FocusWindow(_)
            | PopupMessage::RefreshHoveredIndicator
            | PopupMessage::PreviewSound(_) => Task::none(),
        }
    }

    fn release_from_panel(&mut self, panel_pin: PanelPin) -> Task<ShowcaseMessage> {
        let PanelPin {
            entry, duration, ..
        } = panel_pin;
        let PanelPinDuration::Permanent = duration else {
            return Task::none();
        };
        let target = match entry {
            GroupMenuPin::Item(indicator) => NodeTarget::Row(indicator),
            GroupMenuPin::Group(group_key) => NodeTarget::Group(group_key),
        };
        self.dismiss_tooltip();
        self.dismiss_menu();
        self.group.update(
            ShowcaseMessage::PanelMenus(PanelMenusMessage::Shared(NodeStateMessage::Addressed(
                target,
                NodeStateChange::TogglePin,
            ))),
            &self.config,
            self.clock,
        )
    }

    pub(super) fn update_group_menus(
        &mut self,
        message: GroupMenuMessage,
    ) -> Task<ShowcaseMessage> {
        if let GroupMenuMessage::InspectRow { indicator, .. } = &message {
            self.schedule_hover_replies(&HoverTarget::Node(NodeKey::Row(indicator.clone())));
        }
        let _menu_action = self.group_menus.update(message, &self.config, self.clock);
        self.group.interact(
            IndicatorGroupInteraction::PanelMenus(PanelMenusMessage::Shared(
                NodeStateMessage::Focus(self.group_menus.focus()),
            )),
            &self.config,
            self.clock,
        )
    }
}

impl ShowcaseState {
    pub(super) fn choose_shell_theme(&mut self, theme: ShellTheme) -> Task<ShowcaseMessage> {
        self.shell_theme = theme;
        self.appearance = theme.appearance(self.scheme);
        self.group.interact(
            IndicatorGroupInteraction::PanelMenus(PanelMenusMessage::from(
                SettingsMenuMessage::Theme(ThemeGroupMessage::Selected(theme)),
            )),
            &self.config,
            self.clock,
        )
    }
}
