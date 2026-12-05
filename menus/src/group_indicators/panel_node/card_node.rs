use iced::{Element, Subscription, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, PressAction, hover_card_body::Section},
    icon_catalog::window_icons::WindowAssets,
    shell_theme::shell_layer_appearance::LayerAppearance,
};
use sottomano_toml_config::Config;

use super::{NoChildren, NodeAlerts, NodeKey, NodePlacement, NodeSources, PanelNode};
use crate::{
    group_indicators::{group_indicator::SharedCard, indicator_group_content::GroupEvent},
    group_menus::group_menu_view::InspectionCard,
    panel_menus::menu_routing::PanelMenusMessage,
};

pub struct CardNode<'model> {
    pub(crate) indicator_key: IndicatorKey,
    pub(crate) card: SharedCard<'model>,
    pub(crate) card_sources: NodeSources<'model>,
    pub(crate) press_actions: Vec<PressAction>,
    pub(crate) config: &'model Config,
    pub(crate) assets: WindowAssets<'model>,
    pub(crate) card_appearance: LayerAppearance,
}

impl CardNode<'_> {
    #[must_use]
    pub fn sections(&self, clock: Clock) -> Vec<Section> {
        (self.card)(clock)
            .into_iter()
            .chain(Section::press_actions(self.press_actions.clone()))
            .collect()
    }
}

impl<'model> PanelNode<'model> for CardNode<'model> {
    type Child = NoChildren;

    fn key(&self) -> NodeKey {
        NodeKey::Card(self.indicator_key.clone())
    }

    fn sources(&self) -> Subscription<PanelMenusMessage> {
        (self.card_sources)(self.config)
    }

    fn alerts(&self, _clock: Clock) -> NodeAlerts {
        NodeAlerts::default()
    }

    fn children(&self) -> Vec<NoChildren> {
        Vec::new()
    }

    fn view(self, _placement: NodePlacement, clock: Clock) -> Element<'model, GroupEvent> {
        card_view(
            &self.sections(clock),
            self.config,
            self.assets,
            self.card_appearance,
            clock,
        )
    }
}

pub(crate) fn card_view<'model>(
    sections: &[Section],
    config: &'model Config,
    assets: WindowAssets<'model>,
    card_appearance: LayerAppearance,
    clock: Clock,
) -> Element<'model, GroupEvent> {
    InspectionCard {
        sections,
        card_appearance,
        assets,
        clock,
    }
    .view(config)
    .map_or_else(|| Space::new().into(), |card| card.map(GroupEvent::Popup))
}
