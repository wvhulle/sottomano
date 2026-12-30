use std::collections::BTreeMap;

use corredo::press_actions::PressAction;
use sottomano_surfaces::{
    glyph_icons::icon_glyph::IconGlyph, indicator_group_key::IndicatorGroupFamily,
    menu_handles::menu_paths::MenuPath,
};

use super::{IndicatorNode, PressStates, SectionNode, panel_node::PanelNode};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedIndicator {
    pub glyph: IconGlyph,
    pub title: String,
    pub press_actions: Vec<PressAction>,
    pub section_titles: Vec<&'static str>,
}

impl ListedIndicator {
    #[must_use]
    pub fn discovered<Node: PanelNode, SectionKey>(
        glyph: IconGlyph,
        title: &str,
        sections: BTreeMap<SectionKey, SectionNode<Node>>,
    ) -> Self {
        Self {
            glyph,
            title: title.to_owned(),
            press_actions: Vec::new(),
            section_titles: sections
                .into_values()
                .map(|section| section.title)
                .collect(),
        }
    }

    #[must_use]
    pub fn pressed<Node: PanelNode, State: Copy + Ord>(
        mut self,
        press_states: &PressStates<Node, State>,
    ) -> Self {
        self.press_actions.extend(press_states.press_actions());
        self
    }
}

impl<Group: PanelNode> From<&dyn IndicatorNode<Group>> for ListedIndicator {
    fn from(indicator: &dyn IndicatorNode<Group>) -> Self {
        Self {
            glyph: indicator.node_glyph(),
            title: indicator.to_string(),
            press_actions: indicator.press_actions(),
            section_titles: indicator.section_titles(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedGroup {
    pub family: IndicatorGroupFamily,
    pub glyph: IconGlyph,
    pub title: String,
    pub indicators: Vec<ListedIndicator>,
}

impl ListedGroup {
    #[must_use]
    pub fn discovered<Group: PanelNode>(
        family: IndicatorGroupFamily,
        glyph: IconGlyph,
        indicators: &BTreeMap<Group::ChildKey, Box<dyn IndicatorNode<Group>>>,
    ) -> Self {
        Self {
            family,
            glyph,
            title: family.title().to_owned(),
            indicators: indicators
                .values()
                .map(|indicator| ListedIndicator::from(indicator.as_ref()))
                .collect(),
        }
    }

    #[must_use]
    pub fn with_discovered(mut self, discovered: Vec<ListedIndicator>) -> Self {
        self.indicators.extend(discovered);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedMenu {
    pub path: MenuPath,
    pub groups: Vec<ListedGroup>,
}
