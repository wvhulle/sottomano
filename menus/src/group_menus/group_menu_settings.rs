use corredo::popovers::{NestedMenuLayout, NestedMenuPresentation};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        glyph_headline::GlyphHeadline,
        indicator_drawing::NodeIcon,
        panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
        toggle_control::{IconToggle, SwitchPresses, ToggleIndicator},
    },
    group_menus::{
        group_menu_presentation::EmptyGroupListing,
        group_menu_state::{GroupMenuMessage, NodeStates},
    },
    panel_menus::menu_routing::PanelMenusMessage,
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

#[derive(Clone, Copy)]
pub struct GroupMenuSettingsPanel<'model> {
    pub node_states: &'model NodeStates,
}

impl<'model> PanelNode<'model> for GroupMenuSettingsPanel<'model> {
    type Message = PanelMenusMessage;
    type Interaction = GroupMenuMessage;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::GroupMenuSettings.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ListDashes(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let presentation = self.node_states.presentation;
        let accordion_only_indicator = move || {
            (presentation.layout == NestedMenuLayout::Accordion).then(|| {
                ErasedIndicator(ToggleIndicator {
                    toggle: keep_one_group_open_toggle(presentation),
                    interaction: GroupMenuMessage::SwitchPresentation(
                        presentation.with_open_limit_toggled(),
                    ),
                    card: Vec::new(),
                })
                .into()
            })
        };
        self.node_states
            .layer
            .nodes(GroupMenuMessage::Appearance)
            .into_iter()
            .chain([
                ErasedIndicator(ToggleIndicator {
                    toggle: accordion_layout_toggle(presentation),
                    interaction: GroupMenuMessage::SwitchPresentation(
                        presentation.with_layout_toggled(),
                    ),
                    card: Vec::new(),
                })
                .into(),
                ErasedIndicator(ToggleIndicator {
                    toggle: click_to_open_menus_toggle(presentation),
                    interaction: GroupMenuMessage::SwitchPresentation(
                        presentation.with_open_trigger_toggled(),
                    ),
                    card: Vec::new(),
                })
                .into(),
                ErasedIndicator(ToggleIndicator {
                    toggle: submenu_connector_toggle(presentation),
                    interaction: GroupMenuMessage::SwitchPresentation(
                        presentation.with_submenu_connector_toggled(),
                    ),
                    card: Vec::new(),
                })
                .into(),
                ErasedIndicator(ToggleIndicator {
                    toggle: empty_groups_toggle(self.node_states.empty_group_listing),
                    interaction: GroupMenuMessage::ToggleEmptyGroupListing,
                    card: Vec::new(),
                })
                .into(),
            ])
            .chain(accordion_only_indicator())
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for GroupMenuSettingsPanel<'model> {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::GroupMenuSettings)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::GroupMenuSettings.title()),
            status: StatusLook::default(),
        })
    }
}
