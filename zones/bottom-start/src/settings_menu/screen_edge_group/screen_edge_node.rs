use corredo::{popovers::MenuRowEmphasis, theming::text_color};
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{DrawPlacement, NodeAction, NodeOpening, NodeStateMessage, PanelNode},
        slider_control::Action as SliderAction,
    },
    setting_rows::{
        pinned_view,
        setting_slider_row::SliderRowMessage,
        setting_switch_row::{SwitchRowFromParent, SwitchRowMessage},
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
};
use sottomano_toml_config::Config;

use super::{ScreenEdgeGroup, ScreenEdgeMessage};
use crate::settings_menu::settings_group_header::{settings_group_header, settings_panel_strip};

impl ScreenEdgeGroup {
    fn pinned_rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
    ) -> Vec<Element<'node, ScreenEdgeMessage>> {
        let place = DrawPlacement::PanelItem;
        pinned_view(self.edge_shadow.state.effective_pin(&self.state), || {
            self.edge_shadow
                .view(
                    config,
                    clock,
                    place,
                    SwitchRowFromParent {
                        setting: self.visibility,
                    },
                    &self.state,
                )
                .map(ScreenEdgeMessage::EdgeShadow)
        })
        .into_iter()
        .chain(pinned_view(
            self.edge_shadow_opacity.state.effective_pin(&self.state),
            || {
                self.edge_shadow_opacity
                    .view(config, clock, place, (), &self.state)
                    .map(ScreenEdgeMessage::EdgeShadowOpacity)
            },
        ))
        .chain(pinned_view(
            self.edge_shadow_reach.state.effective_pin(&self.state),
            || {
                self.edge_shadow_reach
                    .view(config, clock, place, (), &self.state)
                    .map(ScreenEdgeMessage::EdgeShadowReach)
            },
        ))
        .collect()
    }
}

impl PanelNode for ScreenEdgeGroup {
    type Message = ScreenEdgeMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ScreenEdgeMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => {
                settings_group_header(
                    config,
                    layout,
                    &self.name(),
                    Phosphor::SquareHalfBottom(Weight::Regular).into(),
                    self.state.toggles(config, MenuRowEmphasis::Plain),
                )
            }
            DrawPlacement::PanelItem => settings_panel_strip(
                config,
                Phosphor::SquareHalfBottom(Weight::Regular).into(),
                &self.state,
                self.pinned_rows_view(config, clock),
            ),
            DrawPlacement::Handle(_) => {
                IconGlyph::from(Phosphor::SquareHalfBottom(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color)
            }
        }
    }

    fn update(
        &mut self,
        message: ScreenEdgeMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ScreenEdgeMessage> {
        match message {
            ScreenEdgeMessage::EdgeShadow(SwitchRowMessage::Pressed) => {
                self.visibility = self.visibility.toggled();
                self.persisted_stored()
            }
            ScreenEdgeMessage::EdgeShadow(message) => self
                .edge_shadow
                .update(message, config, clock, &self.state)
                .map(ScreenEdgeMessage::EdgeShadow),
            ScreenEdgeMessage::EdgeShadowOpacity(SliderRowMessage::Control(control)) => {
                match self.edge_shadow_opacity.slider.update(control) {
                    SliderAction::Commit(opacity_percent) => self
                        .persist_committed(opacity_percent, ScreenEdgeMessage::EdgeShadowOpacity),
                    SliderAction::None
                    | SliderAction::Opened
                    | SliderAction::Adjust(_)
                    | SliderAction::Right => NodeAction::None,
                }
            }
            ScreenEdgeMessage::EdgeShadowOpacity(message) => self
                .edge_shadow_opacity
                .update(message, config, clock, &self.state)
                .map(ScreenEdgeMessage::EdgeShadowOpacity),
            ScreenEdgeMessage::EdgeShadowReach(SliderRowMessage::Control(control)) => {
                match self.edge_shadow_reach.slider.update(control) {
                    SliderAction::Commit(reach_px) => {
                        self.persist_committed(reach_px, ScreenEdgeMessage::EdgeShadowReach)
                    }
                    SliderAction::None
                    | SliderAction::Opened
                    | SliderAction::Adjust(_)
                    | SliderAction::Right => NodeAction::None,
                }
            }
            ScreenEdgeMessage::EdgeShadowReach(message) => self
                .edge_shadow_reach
                .update(message, config, clock, &self.state)
                .map(ScreenEdgeMessage::EdgeShadowReach),
            ScreenEdgeMessage::Adopted(stored) => {
                self.adopt_stored(stored);
                self.persisted_stored()
            }
            ScreenEdgeMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            ScreenEdgeMessage::State(message) => {
                let changed = self.state.update(message);
                if self.state.opening() == NodeOpening::Closed {
                    self.edge_shadow_opacity.slider.close();
                    self.edge_shadow_reach.slider.close();
                }
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
