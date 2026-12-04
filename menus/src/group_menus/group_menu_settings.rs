use corredo::popovers::{NestedMenuLayout, NestedMenuPresentation};
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_group_content::{IndicatorGroupContent, IndicatorListing},
        toggle_control::{IconToggle, SwitchPresses},
    },
    group_menus::{
        group_menu_presentation::EmptyGroupListing,
        group_menu_state::{GroupMenuMessage, GroupMenuState},
    },
};

fn accordion_layout_toggle(presentation: NestedMenuPresentation) -> IconToggle {
    IconToggle::new(
        "Accordion menus",
        Phosphor::Rows(Weight::Regular),
        presentation.layout,
        SwitchPresses {
            turning_on: "open a group's items below its row",
            turning_off: "open a group's items in a panel beside its row",
        },
    )
}

fn click_to_open_menus_toggle(presentation: NestedMenuPresentation) -> IconToggle {
    IconToggle::new(
        "Click to open menus",
        Phosphor::CursorClick(Weight::Regular),
        presentation.open_trigger,
        SwitchPresses {
            turning_on: "open a menu by clicking its panel icon, until clicked away",
            turning_off: "open a menu by hovering its panel icon, until the pointer leaves",
        },
    )
}

fn keep_one_group_open_toggle(presentation: NestedMenuPresentation) -> IconToggle {
    IconToggle::new(
        "Keep one group open",
        Phosphor::ListDashes(Weight::Regular),
        presentation.accordion_open_limit,
        SwitchPresses {
            turning_on: "close the open group when another opens",
            turning_off: "keep groups open until pressed again",
        },
    )
}

fn submenu_connector_toggle(presentation: NestedMenuPresentation) -> IconToggle {
    IconToggle::new(
        "Submenu connector",
        Phosphor::ChatTeardrop(Weight::Regular),
        presentation.submenu_connector,
        SwitchPresses {
            turning_on: "join a panel beside a row to that row with a pointed connector",
            turning_off: "set a panel beside a row apart, without a connector",
        },
    )
}

fn empty_groups_toggle(empty_group_listing: EmptyGroupListing) -> IconToggle {
    IconToggle::new(
        "Show empty groups",
        Phosphor::Empty(Weight::Regular),
        empty_group_listing,
        SwitchPresses {
            turning_on: "list groups that have nothing in them",
            turning_off: "leave out groups that have nothing in them",
        },
    )
}

impl GroupMenuState {
    #[must_use]
    pub fn settings_content<'view>(
        &'view self,
        config: &'view Config,
    ) -> IndicatorGroupContent<'view> {
        let presentation = self.presentation;
        let accordion_only_indicator =
            (presentation.layout == NestedMenuLayout::Accordion).then(|| {
                GroupIndicator::toggle(
                    keep_one_group_open_toggle(presentation),
                    GroupMenuMessage::SwitchPresentation(presentation.with_open_limit_toggled()),
                )
            });
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::GroupMenuSettings,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::GroupMenuSettings.title(),
                Phosphor::ListDashes(Weight::Regular).into(),
            ),
            &self.settings_expansion,
            GroupMenuMessage::SettingsExpansion,
            IndicatorListing::Listed(
                self.layer
                    .indicators(config, GroupMenuMessage::Appearance)
                    .into_iter()
                    .chain([
                        GroupIndicator::toggle(
                            accordion_layout_toggle(presentation),
                            GroupMenuMessage::SwitchPresentation(
                                presentation.with_layout_toggled(),
                            ),
                        ),
                        GroupIndicator::toggle(
                            click_to_open_menus_toggle(presentation),
                            GroupMenuMessage::SwitchPresentation(
                                presentation.with_open_trigger_toggled(),
                            ),
                        ),
                        GroupIndicator::toggle(
                            submenu_connector_toggle(presentation),
                            GroupMenuMessage::SwitchPresentation(
                                presentation.with_submenu_connector_toggled(),
                            ),
                        ),
                        GroupIndicator::toggle(
                            empty_groups_toggle(self.empty_group_listing),
                            GroupMenuMessage::ToggleEmptyGroupListing,
                        ),
                    ])
                    .chain(accordion_only_indicator)
                    .collect(),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use corredo::popovers::{NestedMenuAction, NestedMenuLayout, OpenGroupLimit};

    use super::{GroupMenuMessage, GroupMenuState, NestedMenuPresentation};

    #[test]
    fn switching_presentation_keeps_only_the_first_open_group_at_a_limit_of_one() {
        use sottomano_surfaces::indicator_group_identity::{
            IndicatorGroupFamily, IndicatorGroupIdentity,
        };

        use crate::group_menus::group_menu_state::GroupMenuTopic;
        let several_open = NestedMenuPresentation {
            layout: NestedMenuLayout::Accordion,
            ..NestedMenuPresentation::default()
        };
        let mut group_menus = GroupMenuState::default();
        let _ = group_menus.update(GroupMenuMessage::PresentationLoaded(several_open));
        let _ = group_menus.update(GroupMenuMessage::Menu {
            menu: GroupMenuTopic::Hardware,
            action: NestedMenuAction::Opened(
                [IndicatorGroupFamily::Gpu, IndicatorGroupFamily::Compute]
                    .map(IndicatorGroupIdentity::sole)
                    .to_vec(),
            ),
        });
        assert_eq!(
            group_menus
                .inspection
                .open_groups(GroupMenuTopic::Hardware)
                .len(),
            2
        );
        let _ = group_menus.update(GroupMenuMessage::PresentationLoaded(
            NestedMenuPresentation {
                accordion_open_limit: OpenGroupLimit::One,
                ..several_open
            },
        ));
        assert_eq!(
            group_menus
                .inspection
                .open_groups(GroupMenuTopic::Hardware)
                .len(),
            1
        );
    }

    #[test]
    fn a_loaded_presentation_reads_back_unchanged() {
        let stored = NestedMenuPresentation {
            layout: NestedMenuLayout::Accordion,
            ..NestedMenuPresentation::default()
        };
        let mut group_menus = GroupMenuState::default();
        let _ = group_menus.update(GroupMenuMessage::PresentationLoaded(stored));
        assert_eq!(group_menus.presentation, stored);
    }
}
