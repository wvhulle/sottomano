use std::borrow::Cow;

use corredo::{
    popovers::{
        MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout, NestedMenuLayout,
        NestedMenuPresentation, RowToggles,
    },
    theming::text_color,
};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::MouseGesture,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey},
    menu_handles::node_key::NodeKey,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        node_tree::{CascadeGroup, GestureResponse, NodeGesture, NodeGestures, NodeStateMessage},
        toggle_control::{IconToggle, SwitchPresses},
    },
    group_menus::{
        group_menu_presentation::EmptyGroupListing,
        group_menu_state::{GroupMenuMessage, NodeStates},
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

struct PresentationSwitch {
    toggle: IconToggle,
    message: GroupMenuMessage,
}

pub struct GroupMenuSettingsPanel<'model> {
    pub node_states: &'model NodeStates,
}

fn toggle_item(
    config: &Config,
    layout: MenuRowLayout,
    switch: PresentationSwitch,
) -> MenuItem<'_, GroupMenuMessage> {
    let PresentationSwitch { toggle, message } = switch;
    let gestures = NodeGestures {
        gestures: vec![NodeGesture {
            gesture: MouseGesture::LeftClick,
            does: Cow::Borrowed(toggle.press_does()),
            response: GestureResponse::Switches {
                position: toggle.switch_position,
                message,
            },
        }],
    };
    let icon = toggle.icon.with_weight(Weight::Regular);
    let row = MenuRow::new(
        MenuRowContent::new(toggle.name.to_string())
            .icon(move |_engagement| {
                IconGlyph::from(icon).view(config.theme.font.icon_size_px, text_color)
            })
            .value(gestures.power_glyph().view(config)),
    );
    MenuItem::new(
        gestures.menu_row(row).view(layout, menu_metrics(config)),
        MenuRowEmphasis::Plain,
    )
}

fn settings_group_row<'model>(
    config: &'model Config,
    layout: MenuRowLayout,
    family: IndicatorGroupFamily,
    glyph: Phosphor,
    toggles: RowToggles<'model, NodeStateMessage>,
) -> Element<'model, NodeStateMessage> {
    MenuRow::new(
        MenuRowContent::new(family.title().to_string())
            .icon(move |_engagement| {
                IconGlyph::from(glyph).view(config.theme.font.icon_size_px, text_color)
            })
            .toggles(toggles),
    )
    .view(layout, menu_metrics(config))
}

impl<'model> GroupMenuSettingsPanel<'model> {
    #[must_use]
    pub fn cascade_groups(
        &self,
        config: &'model Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> [CascadeGroup<'model, GroupMenuMessage>; 2] {
        let node_states = self.node_states;
        let presentation = node_states.presentation;
        let accordion_only =
            (presentation.layout == NestedMenuLayout::Accordion).then(|| PresentationSwitch {
                toggle: keep_one_group_open_toggle(presentation),
                message: GroupMenuMessage::SwitchPresentation(
                    presentation.with_open_limit_toggled(),
                ),
            });
        let look_group = CascadeGroup::with_rows_when_open(
            IndicatorGroupKey::sole(IndicatorGroupFamily::Menus),
            settings_group_row(
                config,
                layout,
                IndicatorGroupFamily::Menus,
                Phosphor::ListDashes(Weight::Regular),
                node_states.settings_state.toggles(config, []),
            )
            .map(GroupMenuMessage::SettingsState),
            open_submenus,
            || {
                node_states
                    .layer
                    .rows_view(config, clock, layout, &node_states.settings_state)
                    .into_iter()
                    .map(|row| row.map(GroupMenuMessage::Appearance))
                    .collect()
            },
        );
        let behaviour_group = CascadeGroup::with_rows_when_open(
            IndicatorGroupKey::sole(IndicatorGroupFamily::GroupMenuBehaviour),
            settings_group_row(
                config,
                layout,
                IndicatorGroupFamily::GroupMenuBehaviour,
                Phosphor::CursorClick(Weight::Regular),
                node_states.behaviour_state.toggles(config, []),
            )
            .map(GroupMenuMessage::BehaviourState),
            open_submenus,
            || {
                [
                    PresentationSwitch {
                        toggle: accordion_layout_toggle(presentation),
                        message: GroupMenuMessage::SwitchPresentation(
                            presentation.with_layout_toggled(),
                        ),
                    },
                    PresentationSwitch {
                        toggle: click_to_open_menus_toggle(presentation),
                        message: GroupMenuMessage::SwitchPresentation(
                            presentation.with_open_trigger_toggled(),
                        ),
                    },
                    PresentationSwitch {
                        toggle: submenu_connector_toggle(presentation),
                        message: GroupMenuMessage::SwitchPresentation(
                            presentation.with_submenu_connector_toggled(),
                        ),
                    },
                    PresentationSwitch {
                        toggle: empty_groups_toggle(node_states.empty_group_listing),
                        message: GroupMenuMessage::ToggleEmptyGroupListing,
                    },
                ]
                .into_iter()
                .chain(accordion_only)
                .map(|switch| toggle_item(config, layout, switch))
                .collect()
            },
        );
        [look_group, behaviour_group]
    }
}
