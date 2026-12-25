use corredo::popovers::{
    CascadeOrientation, OutsidePress, PopupEdgeClearance, PopupFraming, PopupRendering,
    cascade_row, dropped_anchor_watch,
};
use iced::{
    Element, Rectangle,
    widget::{container, mouse_area, stack},
};
use sottomano_shell_themes::layer_appearance::LayerAppearance;
use sottomano_toml_config::{Config, screen_edges::Position};

use super::{HoverCardHost, PopupSlot};
use crate::{
    background_runtime::clock::Clock,
    hover_cards::{
        HoverCardMessage, HoverTarget, PopupKind, PopupMessage,
        anchored_popup::{PopupMorph, PopupSurface, PressCatcher, anchored_popup},
        hover_card_body::shown_hover_card::ShownHoverCard,
        hover_card_content::HoverCardContent,
        hover_card_transition::{CardRetention, ShownTarget},
    },
    icon_catalog::window_icons::WindowAssets,
};

pub struct CascadingMenu<'view, Message> {
    pub primary: Element<'view, Message>,
    pub satellites: Vec<Element<'view, Message>>,
    pub orientation: CascadeOrientation,
}

impl<'view, Message: 'view> CascadingMenu<'view, Message> {
    fn rendered(
        self,
        rendering_of: impl FnOnce(Element<'view, Message>) -> PopupRendering<'view, Message>,
    ) -> PopupRendering<'view, Message> {
        let framing = PopupFraming::LeadingSurface(self.orientation);
        rendering_of(cascade_row(self.primary, self.satellites, self.orientation)).framing(framing)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HoverCardSurfaceStyle {
    pub tooltip: LayerAppearance,
    pub menu: LayerAppearance,
    pub edge_clearance: PopupEdgeClearance,
    pub float_offset_px: f32,
}

struct PopupLayer<'view, Message> {
    kind: PopupKind,
    press_catcher: PressCatcher<Message>,
    surface: PopupSurface,
    config: &'view Config,
    float_offset_px: f32,
}

impl HoverCardHost {
    pub fn view<'view, Message: From<PopupMessage> + Clone + 'view>(
        &'view self,
        output: &str,
        config: &'view Config,
        surface_style: HoverCardSurfaceStyle,
        assets: WindowAssets<'view>,
        tooltip_of: impl Fn(&HoverTarget) -> Option<ShownHoverCard> + 'view,
        menu_of: impl Fn(&HoverTarget) -> Option<CascadingMenu<'view, Message>> + 'view,
        clock: Clock,
    ) -> Element<'view, Message> {
        stack![
            self.tooltip_view(output, config, surface_style, assets, tooltip_of, clock),
            self.menu_view(output, config, surface_style, menu_of),
        ]
        .into()
    }

    fn tooltip_view<'view, Message: From<PopupMessage> + Clone + 'view>(
        &'view self,
        output: &str,
        config: &'view Config,
        surface_style: HoverCardSurfaceStyle,
        assets: WindowAssets<'view>,
        tooltip_of: impl Fn(&HoverTarget) -> Option<ShownHoverCard> + 'view,
        clock: Clock,
    ) -> Element<'view, Message> {
        let tooltip_frame = surface_style.tooltip.frame;
        let describe = move |shown_card: &ShownHoverCard,
                             panel_position: Position|
              -> Element<'view, Message> {
            let card_view = match shown_card {
                ShownHoverCard::Floating(card) => {
                    HoverCardContent::new(card, config, assets, clock)
                        .opened_from(panel_position)
                        .view(tooltip_frame)
                }
                ShownHoverCard::Pinned { breadcrumb, card } => {
                    HoverCardContent::new(card, config, assets, clock)
                        .opened_from(panel_position)
                        .pinned_view(breadcrumb, tooltip_frame)
                }
            };
            Element::from(card_view).map(Message::from)
        };
        let layer = PopupLayer {
            kind: PopupKind::Tooltip,
            press_catcher: PressCatcher::without_holes(OutsidePress::PassesThrough),
            surface: PopupSurface {
                appearance: surface_style.tooltip,
                edge_clearance: surface_style.edge_clearance,
            },
            config,
            float_offset_px: surface_style.float_offset_px,
        };
        self.popup_layer(&self.tooltip, output, layer, move || {
            let departed = self.tooltip.transition.previous().map(|previous| {
                PopupRendering::outgoing(describe(&previous.snapshot, previous.placement.position))
            });
            let arriving = self.tooltip.transition.current().and_then(|occupant| {
                let hover_card = tooltip_of(&occupant.target)?;
                Some(PopupRendering::incoming(hoverable_content(
                    describe(&hover_card, occupant.placement.position),
                    PopupKind::Tooltip,
                )))
            });
            departed.into_iter().chain(arriving).collect()
        })
    }

    fn menu_view<'view, Message: From<PopupMessage> + Clone + 'view>(
        &'view self,
        output: &str,
        config: &'view Config,
        surface_style: HoverCardSurfaceStyle,
        menu_of: impl Fn(&HoverTarget) -> Option<CascadingMenu<'view, Message>> + 'view,
    ) -> Element<'view, Message> {
        let layer = PopupLayer {
            kind: PopupKind::Menu,
            press_catcher: self.menu_press_catcher_on(output),
            surface: PopupSurface {
                appearance: surface_style.menu,
                edge_clearance: surface_style.edge_clearance,
            },
            config,
            float_offset_px: surface_style.float_offset_px,
        };
        self.popup_layer(&self.menu, output, layer, move || {
            let departed = self
                .menu
                .transition
                .previous()
                .and_then(|previous| menu_of(&previous.target))
                .map(|menu| menu.rendered(PopupRendering::outgoing));
            let arriving = self.menu.target().and_then(&menu_of).map(|menu| {
                menu.rendered(|row| {
                    PopupRendering::incoming(hoverable_content(row, PopupKind::Menu))
                })
            });
            departed.into_iter().chain(arriving).collect()
        })
    }

    fn menu_press_catcher_on<Message: From<PopupMessage>>(
        &self,
        output: &str,
    ) -> PressCatcher<Message> {
        if self.menu.transition.shown_retention() != CardRetention::UntilDismissed {
            return PressCatcher::without_holes(OutsidePress::PassesThrough);
        }
        PressCatcher {
            outside_press: OutsidePress::Dismisses {
                dismissal: Message::from(PopupMessage::HoverCard(
                    HoverCardMessage::DismissHeldOpen,
                )),
                reachable_below: self.laid_out_anchors.menu_handles_on(output),
            },
            catch_area_holes: self
                .toast_cards_by_output
                .get(output)
                .cloned()
                .unwrap_or_default(),
        }
    }

    fn popup_layer<'view, Snapshot, Message: From<PopupMessage> + Clone + 'view>(
        &self,
        slot: &PopupSlot<Snapshot>,
        output: &str,
        layer: PopupLayer<'view, Message>,
        renderings: impl Fn() -> Vec<PopupRendering<'view, Message>> + 'view,
    ) -> Element<'view, Message> {
        let PopupLayer {
            kind,
            press_catcher,
            surface,
            config,
            float_offset_px,
        } = layer;
        let settled = Message::from(PopupMessage::HoverCard(HoverCardMessage::MorphSettled(
            kind,
        )));
        let Some((placement, anchor)) = slot
            .transition
            .placement()
            .filter(|placement| placement.output == output)
            .zip(slot.shown_anchor(&self.laid_out_anchors))
        else {
            return anchored_popup(
                Vec::new,
                Rectangle::default(),
                Position::Top,
                PopupMorph {
                    duration: config.theme.transition_duration,
                    shown: ShownTarget::Nothing,
                    settled,
                },
                press_catcher,
                config,
                surface,
            );
        };
        let shown_presence = slot.transition.current().and_then(|current| {
            self.laid_out_anchors
                .widget_presence(&current.placement.output, &current.target)
        });
        let card = container(anchored_popup(
            renderings,
            anchor,
            placement.position,
            PopupMorph {
                duration: config.theme.transition_duration,
                shown: slot.transition.shown_target(),
                settled,
            },
            press_catcher,
            config,
            surface,
        ))
        .padding(float_offset_px);
        let Some(shown_presence) = shown_presence else {
            return card.into();
        };
        stack![
            card,
            dropped_anchor_watch(
                shown_presence,
                Message::from(PopupMessage::HoverCard(
                    HoverCardMessage::ShownWidgetDropped(kind)
                )),
            ),
        ]
        .into()
    }
}

fn hoverable_content<'view, Message: From<PopupMessage> + Clone + 'view>(
    content: Element<'view, Message>,
    kind: PopupKind,
) -> Element<'view, Message> {
    mouse_area(content)
        .on_enter(Message::from(PopupMessage::HoverCard(
            HoverCardMessage::EnterPopup(kind),
        )))
        .on_exit(Message::from(PopupMessage::HoverCard(
            HoverCardMessage::ExitPopup(kind),
        )))
        .into()
}
