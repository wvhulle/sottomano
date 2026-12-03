use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{HoverTarget, MenuHandleIndicator},
};
use sottomano_toml_config::{Config, screen_edges::Position};

use super::{GroupEvent, IndicatorGroupContent, group_panel_view::fixed_view};
use crate::group_menus::{
    group_menu_state::{GroupMenuState, GroupMenuTopic, IndicatorPin},
    menu_rows::group_menu_entries::GroupMenuEntry,
};

impl<'view> IndicatorGroupContent<'view> {
    pub(crate) fn panel_indicator_views(
        self,
        group_menus: &GroupMenuState,
        menu: GroupMenuTopic,
        config: &'view Config,
        panel_position: Position,
        clock: Clock,
    ) -> Vec<Element<'view, GroupEvent>> {
        let promotion_severity = config.group_menus.alert_promotion_severity;
        let content = self.alerts_shown();
        content
            .listing
            .iter()
            .filter_map(|indicator| {
                let IndicatorPin::Pinned(panel_pin) = group_menus.indicator_pin(
                    menu,
                    &content.group_identity,
                    indicator,
                    promotion_severity,
                ) else {
                    return None;
                };
                Some(fixed_view(
                    indicator,
                    HoverTarget::PinnedOnPanel(Box::new(panel_pin)),
                    indicator.alert_severity(),
                    MenuHandleIndicator::default(),
                    config,
                    panel_position,
                    clock,
                ))
            })
            .collect()
    }

    pub(crate) fn menu_entry(self) -> GroupMenuEntry<'view> {
        let IndicatorGroupContent {
            group_identity,
            group_title,
            headline_indicator,
            listing,
            ..
        } = self.alerts_shown();
        GroupMenuEntry {
            group_identity,
            group_title,
            headline_indicator,
            listing,
        }
    }
}
