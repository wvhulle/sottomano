use std::rc::Rc;

use iced::{Element, Subscription, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        CardHeader, IndicatorKey, PressAction,
        hover_card_body::hover_card_source_delivery::{AlertLine, HoverCard},
    },
    icon_catalog::window_icons::WindowAssets,
    shell_theme::shell_layer_appearance::LayerAppearance,
};
use sottomano_toml_config::Config;

use super::{
    NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode, section_node::SectionNode,
};
use crate::{
    group_indicators::{
        group_indicator::{SectionSources, SharedCard},
        indicator_group_content::GroupEvent,
    },
    group_menus::{group_menu_state::GroupMenuState, group_menu_view::InspectionCard},
    panel_menus::menu_routing::PanelMenusMessage,
};

pub struct CardNode<'model> {
    pub(crate) indicator_key: IndicatorKey,
    pub(crate) card: SharedCard<'model>,
    pub(crate) section_sources: SectionSources<'model>,
    pub(crate) press_actions: Vec<PressAction>,
    pub(crate) alert_lines: Vec<AlertLine>,
    pub(crate) config: &'model Config,
    pub(crate) assets: WindowAssets<'model>,
    pub(crate) card_appearance: LayerAppearance,
}

impl CardNode<'_> {
    #[must_use]
    pub fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        HoverCard::new(
            (self.card)(clock),
            self.press_actions.clone(),
            self.alert_lines.clone(),
            CardHeader::Unheaded,
        )
    }
}

impl<'model> PanelNode<'model> for CardNode<'model> {
    type Child = SectionNode<'model>;

    fn key(&self) -> NodeKey {
        NodeKey::Card(self.indicator_key.clone())
    }

    fn sources(&self, _clock: Clock) -> Subscription<PanelMenusMessage> {
        Subscription::none()
    }

    fn alerts(&self, _clock: Clock) -> NodeAlerts {
        NodeAlerts::default()
    }

    fn children(&self, clock: Clock) -> Vec<SectionNode<'model>> {
        (self.card)(clock)
            .into_iter()
            .map(|section| SectionNode {
                card: self.indicator_key.clone(),
                section,
                section_sources: Rc::clone(&self.section_sources),
                config: self.config,
            })
            .collect()
    }

    fn opening(&self, _group_menus: &GroupMenuState) -> NodeOpening {
        NodeOpening::Opened
    }

    fn view(self, _placement: NodePlacement, clock: Clock) -> Element<'model, GroupEvent> {
        card_view(
            self.hover_card(clock),
            self.config,
            self.assets,
            self.card_appearance,
            clock,
        )
    }
}

pub(crate) fn card_view<'model>(
    hover_card: Option<HoverCard>,
    config: &'model Config,
    assets: WindowAssets<'model>,
    card_appearance: LayerAppearance,
    clock: Clock,
) -> Element<'model, GroupEvent> {
    let Some(hover_card) = hover_card else {
        return Space::new().into();
    };
    InspectionCard {
        hover_card: &hover_card,
        card_appearance,
        assets,
        clock,
    }
    .view(config)
    .map(GroupEvent::Popup)
}
