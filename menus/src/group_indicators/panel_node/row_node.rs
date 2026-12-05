use std::rc::Rc;

use corredo::popovers::{
    MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout, anchor_marker,
};
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        glyph_button::glyph_button,
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{HoverTarget, IndicatorKey},
    icon_catalog::window_icons::WindowAssets,
    indicator_group_identity::IndicatorGroupIdentity,
    shell_theme::{menu_row_metrics::menu_metrics, shell_layer_appearance::LayerAppearance},
};
use sottomano_toml_config::{Config, screen_edges::Position};

use super::{
    NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
    card_node::{CardNode, card_view},
};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, RowScroll},
        indicator_gestures::IndicatorGesture,
        indicator_group_content::{GroupEvent, GroupSources},
        indicator_group_interaction::IndicatorGroupInteraction,
    },
    group_menus::{
        group_menu_state::{
            AlertPromotion, GroupMenuMessage, GroupMenuPin, GroupMenuState, GroupMenuTopic,
            IndicatorPin, PanelPin, PanelPinDuration,
        },
        group_menu_view::menu_event,
        group_source_demand::{GroupSourceDemand, GroupSurface},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub struct RowNode<'model> {
    pub(crate) group: IndicatorGroupIdentity,
    pub(crate) indicator: GroupIndicator<'model>,
    pub(crate) sources: GroupSources<'model>,
    pub(crate) expand: IndicatorGroupInteraction,
    pub(crate) topic: GroupMenuTopic,
    pub(crate) config: &'model Config,
    pub(crate) group_menus: &'model GroupMenuState,
    pub(crate) assets: WindowAssets<'model>,
    pub(crate) card_appearance: LayerAppearance,
}

impl<'model> RowNode<'model> {
    #[must_use]
    pub fn indicator(&self) -> &GroupIndicator<'model> {
        &self.indicator
    }

    fn indicator_key(&self) -> IndicatorKey {
        self.indicator.indicator_key(&self.group)
    }

    fn indicator_pin(&self) -> IndicatorPin {
        self.group_menus.indicator_pin(
            self.topic,
            &self.group,
            &self.indicator,
            self.config.group_menus.alert_promotion_severity,
        )
    }

    pub(crate) fn pinned_view(
        self,
        panel_position: Position,
        clock: Clock,
    ) -> Option<Element<'model, GroupEvent>> {
        let IndicatorPin::Pinned(panel_pin) = self.indicator_pin() else {
            return None;
        };
        Some(self.indicator.view(
            self.config,
            clock,
            HoverTarget::PinnedOnPanel(Box::new(panel_pin)),
            panel_position,
        ))
    }

    fn menu_emphasis(&self) -> MenuRowEmphasis {
        match self.opening(self.group_menus) {
            NodeOpening::Opened => MenuRowEmphasis::Selected,
            NodeOpening::Closed => MenuRowEmphasis::Plain,
        }
    }

    pub(crate) fn menu_item(
        self,
        row_layout: MenuRowLayout,
        clock: Clock,
    ) -> MenuItem<'model, GroupEvent> {
        let emphasis = self.menu_emphasis();
        let indicator_key = self.indicator_key();
        let beside_card = match self.opening(self.group_menus) {
            NodeOpening::Opened => self
                .children()
                .into_iter()
                .next()
                .map(|card| card.view(NodePlacement::Card, clock)),
            NodeOpening::Closed => None,
        };
        let item = MenuItem::new(
            self.view(NodePlacement::InMenu(row_layout), clock),
            emphasis,
        )
        .wrapped(move |element| anchor_marker(element, indicator_key));
        match beside_card {
            Some(card) => item.beside(card),
            None => item,
        }
    }

    fn menu_row(self, row_layout: MenuRowLayout, clock: Clock) -> Element<'model, GroupEvent> {
        let emphasis = self.menu_emphasis();
        let config = self.config;
        let icon_size_px = config.theme.font.icon_size_px;
        let pin_button =
            |entry: GroupMenuPin, pin_weight, pin_color: fn(&iced::Theme) -> iced::Color| {
                anchor_marker(
                    glyph_button(
                        Phosphor::PushPin(pin_weight),
                        icon_size_px,
                        pin_color,
                        menu_event(GroupMenuMessage::TogglePin {
                            entry: entry.clone(),
                        }),
                    ),
                    entry,
                )
            };
        let indicator_pins = match self.indicator_pin() {
            IndicatorPin::Unpinnable => Vec::new(),
            IndicatorPin::Pinned(PanelPin {
                entry,
                duration: PanelPinDuration::Permanent,
                ..
            }) => vec![pin_button(entry, Weight::Fill, emphasis.text_color())],
            IndicatorPin::Pinned(PanelPin {
                duration: PanelPinDuration::ForcedByConfig { .. },
                ..
            }) => vec![
                IconGlyph::from(Phosphor::LockSimple(Weight::Fill))
                    .view(icon_size_px, emphasis.text_color()),
            ],
            IndicatorPin::Unpinned(entry)
            | IndicatorPin::Pinned(PanelPin {
                entry,
                duration: PanelPinDuration::UntilAlertEnds,
                ..
            }) => vec![pin_button(
                entry,
                Weight::Regular,
                emphasis.secondary_glyph_color(),
            )],
        };
        let indicator_key = self.indicator_key();
        let indicator = self.indicator;
        let content = MenuRowContent::new(indicator.indicator_name().into_owned())
            .icon(indicator.menu_icon(config))
            .value(indicator.menu_row_value(config, clock))
            .trailing(indicator_pins);
        let gestures = indicator.gestures.clone();
        let row = MenuRow::new(content).on_enter(menu_event(GroupMenuMessage::InspectRow {
            menu: self.topic,
            indicator: indicator_key,
        }));
        let row = match gestures.left {
            IndicatorGesture::Performs { message, .. } => {
                row.on_press(GroupEvent::Interaction(*message))
            }
            IndicatorGesture::Inert => row,
        };
        let row = match gestures.right {
            IndicatorGesture::Performs { message, .. } => {
                row.on_right_press(GroupEvent::Interaction(*message))
            }
            IndicatorGesture::Inert => row,
        };
        let row = match indicator.row_scroll() {
            RowScroll::AdjustsValue(adjust_by_scroll) => {
                row.on_scroll(move |delta| GroupEvent::Interaction(adjust_by_scroll(delta)))
            }
            RowScroll::Inert => row,
        };
        row.view(row_layout, menu_metrics(config))
    }
}

impl<'model> PanelNode<'model> for RowNode<'model> {
    type Child = CardNode<'model>;

    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator_key())
    }

    fn sources(&self) -> Subscription<PanelMenusMessage> {
        Subscription::batch([
            (self.sources)(GroupSourceDemand::showing(GroupSurface::AllRows)),
            (self.indicator.row_sources)(self.config),
        ])
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        let promotion_severity = self.config.group_menus.alert_promotion_severity;
        let panel_raises = match self.indicator.alert_promotion(promotion_severity) {
            AlertPromotion::Promoted => self.indicator.menu_pin(&self.group).into_iter().collect(),
            AlertPromotion::Unpromoted => Vec::new(),
        };
        NodeAlerts {
            severity: self.indicator.alert_severity(),
            toasts: self.indicator.toast_requests(
                &self.group,
                self.expand.clone(),
                self.config.calendar.locale,
                clock,
            ),
            panel_raises,
        }
    }

    fn children(&self) -> Vec<CardNode<'model>> {
        vec![CardNode {
            indicator_key: self.indicator_key(),
            card: Rc::clone(&self.indicator.card),
            card_sources: Rc::clone(&self.indicator.card_sources),
            press_actions: self.indicator.press_actions(),
            config: self.config,
            assets: self.assets,
            card_appearance: self.card_appearance,
        }]
    }

    fn view(self, placement: NodePlacement, clock: Clock) -> Element<'model, GroupEvent> {
        match placement {
            NodePlacement::OnPanel(panel_position) => {
                let hover_target = HoverTarget::Node(NodeKey::Row(self.indicator_key()));
                self.indicator
                    .view(self.config, clock, hover_target, panel_position)
            }
            NodePlacement::InMenu(row_layout) => self.menu_row(row_layout, clock),
            NodePlacement::Card => card_view(
                &self.indicator.card_with_actions(clock),
                self.config,
                self.assets,
                self.card_appearance,
                clock,
            ),
        }
    }
}
