use std::fmt::{Display, Formatter, Result};

use sottomano_surfaces::{background_runtime::clock::Clock, hover_cards::hover_card_body::Section};
use sottomano_toml_config::Config;

use super::{Presence, panel_node::PanelNode};

pub type SectionDrawing<Indicator> = for<'node> fn(
    &'node Indicator,
    <Indicator as PanelNode>::ChildInput<'node>,
    &'node Config,
    Clock,
) -> Section;

pub struct SectionNode<Indicator: PanelNode> {
    pub title: &'static str,
    pub presence: for<'node> fn(&'node Indicator, Indicator::ChildInput<'node>) -> Presence,
    pub draw: SectionDrawing<Indicator>,
}

impl<Indicator: PanelNode> SectionNode<Indicator> {
    #[must_use]
    pub fn listed(title: &'static str, draw: SectionDrawing<Indicator>) -> Self {
        Self {
            title,
            presence: |_indicator, _input| Presence::Listed,
            draw,
        }
    }
}

impl<Indicator: PanelNode> Display for SectionNode<Indicator> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter.write_str(self.title)
    }
}

pub trait IndexedSections<Group: PanelNode> {
    fn sections<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Vec<Section>;

    fn section_titles(&self) -> Vec<&'static str>;
}

impl<Group, Indicator> IndexedSections<Group> for Indicator
where
    Group: PanelNode,
    Indicator: PanelNode<Child = SectionNode<Indicator>>
        + for<'parent> PanelNode<ChildInput<'parent> = Group::ChildInput<'parent>>,
{
    fn sections<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Vec<Section> {
        self.child_keys()
            .map(|key| &self[key])
            .filter(|section| (section.presence)(self, input) == Presence::Listed)
            .map(|section| (section.draw)(self, input, config, clock).titled(section.title))
            .collect()
    }

    fn section_titles(&self) -> Vec<&'static str> {
        self.child_keys().map(|key| self[key].title).collect()
    }
}
