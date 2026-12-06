use std::borrow::Cow;

use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::hover_card_body::Section,
    indicator_group_identity::NodeName,
};
use sottomano_toml_config::Config;

use super::{DynPanelNode, DynSection, ErasedNode, PanelNode};
use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon, indicator_group_interaction::IndicatorGroupInteraction,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub trait CardSection<'model>: PanelNode<'model> {
    fn section(&self, clock: Clock) -> Section;
}

pub struct ErasedSection<Node>(pub Node);

impl<'model, Node: CardSection<'model> + 'model> From<ErasedSection<Node>> for ErasedNode<'model> {
    fn from(section: ErasedSection<Node>) -> Self {
        ErasedNode::Section(Box::new(section))
    }
}

impl<'model, Node: CardSection<'model> + 'model> DynPanelNode<'model> for ErasedSection<Node> {
    fn name(&self) -> NodeName {
        self.0.name()
    }

    fn icon(&self, config: &Config) -> NodeIcon {
        self.0.icon(config)
    }

    fn source(&self, config: &Config) -> Subscription<PanelMenusMessage> {
        self.0.source(config).map(Into::into)
    }

    fn children(&self, config: &'model Config, clock: Clock) -> Vec<ErasedNode<'model>> {
        self.0
            .children(config, clock)
            .into_iter()
            .map(Into::into)
            .collect()
    }
}

impl<'model, Node: CardSection<'model> + 'model> DynSection<'model> for ErasedSection<Node> {
    fn section(&self, clock: Clock) -> Section {
        self.0.section(clock)
    }
}

pub struct ReadingSection {
    pub section: Section,
}

impl<'model> PanelNode<'model> for ReadingSection {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.section.title.text().to_owned()))
    }
}

impl CardSection<'_> for ReadingSection {
    fn section(&self, _clock: Clock) -> Section {
        self.section.clone()
    }
}

impl From<Section> for ErasedNode<'_> {
    fn from(section: Section) -> Self {
        ErasedSection(ReadingSection { section }).into()
    }
}
