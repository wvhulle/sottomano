use iced::{Element, Subscription, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        IndicatorKey,
        hover_card_body::{Section, hover_card_source_delivery::SectionSource},
    },
};
use sottomano_toml_config::Config;

use super::{NoChildren, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode};
use crate::{
    group_indicators::{group_indicator::SectionSources, indicator_group_content::GroupEvent},
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::menu_routing::PanelMenusMessage,
};

pub(crate) fn section_source(
    source: &SectionSource,
    section_sources: &SectionSources<'_>,
    config: &Config,
) -> Subscription<PanelMenusMessage> {
    match source {
        SectionSource::Snapshot { source_name, .. } => section_sources(source_name, config),
        SectionSource::Local => Subscription::none(),
    }
}

pub struct SectionNode<'model> {
    pub(crate) card: IndicatorKey,
    pub(crate) section: Section,
    pub(crate) section_sources: SectionSources<'model>,
    pub(crate) config: &'model Config,
}

impl<'model> PanelNode<'model> for SectionNode<'model> {
    type Child = NoChildren;

    fn key(&self) -> NodeKey {
        NodeKey::Section {
            card: self.card.clone(),
            title: self.section.title.text().to_owned(),
        }
    }

    fn sources(&self, _clock: Clock) -> Subscription<PanelMenusMessage> {
        section_source(&self.section.source, &self.section_sources, self.config)
    }

    fn alerts(&self, _clock: Clock) -> NodeAlerts {
        NodeAlerts::default()
    }

    fn children(&self, _clock: Clock) -> Vec<NoChildren> {
        Vec::new()
    }

    fn view(self, _placement: NodePlacement, _clock: Clock) -> Element<'model, GroupEvent> {
        Space::new().into()
    }

    fn opening(&self, _group_menus: &GroupMenuState) -> NodeOpening {
        NodeOpening::Closed
    }
}
