use std::fmt::{Display, Formatter, Result};

use sottomano_surfaces::{background_runtime::clock::Clock, hover_cards::hover_card_body::Section};
use sottomano_toml_config::Config;

use super::{
    Presence,
    indicator_node::{IndicatorNode, ParentInput},
};

pub struct SectionNode<Indicator: IndicatorNode> {
    pub title: &'static str,
    pub presence: for<'node> fn(&'node Indicator, ParentInput<'node, Indicator>) -> Presence,
    pub draw: for<'node> fn(
        &'node Indicator,
        ParentInput<'node, Indicator>,
        &'node Config,
        Clock,
    ) -> Section,
}

impl<Indicator: IndicatorNode> SectionNode<Indicator> {
    #[must_use]
    pub fn listed(
        title: &'static str,
        draw: for<'node> fn(
            &'node Indicator,
            ParentInput<'node, Indicator>,
            &'node Config,
            Clock,
        ) -> Section,
    ) -> Self {
        Self {
            title,
            presence: |_indicator, _input| Presence::Listed,
            draw,
        }
    }
}

impl<Indicator: IndicatorNode> Display for SectionNode<Indicator> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        formatter.write_str(self.title)
    }
}
