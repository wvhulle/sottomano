use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_key::NodeName,
};
use sottomano_toml_config::Config;

use super::{AppearanceMessage, LayerAppearanceControls};
use crate::{
    group_indicators::node_tree::{CardedNode, DrawPlacement, GroupState, PanelNode},
    setting_rows::{
        SettingOrigin, pinned_view,
        setting_slider_row::{SettingSliderRow, SliderRowMessage},
    },
};

impl LayerAppearanceControls {
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        group_state: &'node GroupState,
    ) -> Vec<MenuItem<'node, AppearanceMessage>> {
        let place = DrawPlacement::IndicatorRow(layout);
        let inputs = self.row_inputs();
        vec![
            self.opacity
                .state
                .menu_item(
                    self.opacity
                        .view(config, clock, place, inputs.opacity, group_state),
                    group_state,
                )
                .map(AppearanceMessage::Opacity),
            self.corner_radius
                .state
                .menu_item(
                    self.corner_radius.view(
                        config,
                        clock,
                        place,
                        inputs.corner_radius,
                        group_state,
                    ),
                    group_state,
                )
                .map(AppearanceMessage::CornerRadius),
            self.blur
                .state
                .menu_item(
                    self.blur
                        .view(config, clock, place, inputs.blur, group_state),
                    group_state,
                )
                .map(AppearanceMessage::Blur),
            self.shadow
                .state
                .menu_item(
                    self.shadow
                        .view(config, clock, place, inputs.shadow, group_state),
                    group_state,
                )
                .map(AppearanceMessage::Shadow),
            self.shadow_softness
                .state
                .menu_item(
                    self.shadow_softness.view(
                        config,
                        clock,
                        place,
                        inputs.shadow_softness,
                        group_state,
                    ),
                    group_state,
                )
                .map(AppearanceMessage::ShadowSoftness),
            self.shadow_opacity
                .state
                .menu_item(
                    self.shadow_opacity.view(
                        config,
                        clock,
                        place,
                        inputs.shadow_opacity,
                        group_state,
                    ),
                    group_state,
                )
                .map(AppearanceMessage::ShadowOpacity),
            self.outline
                .state
                .menu_item(
                    self.outline
                        .view(config, clock, place, inputs.outline, group_state),
                    group_state,
                )
                .map(AppearanceMessage::Outline),
            self.outline_opacity
                .state
                .menu_item(
                    self.outline_opacity.view(
                        config,
                        clock,
                        place,
                        inputs.outline_opacity,
                        group_state,
                    ),
                    group_state,
                )
                .map(AppearanceMessage::OutlineOpacity),
        ]
    }

    pub fn pinned_views<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        group_state: &'node GroupState,
    ) -> Vec<Element<'node, AppearanceMessage>> {
        let place = DrawPlacement::PanelItem;
        let inputs = self.row_inputs();
        let slider_view =
            |slider_row: &'node SettingSliderRow,
             origin: SettingOrigin<f32>,
             lift: fn(SliderRowMessage) -> AppearanceMessage| {
                pinned_view(slider_row.state.effective_pin(group_state), || {
                    slider_row
                        .view(config, clock, place, origin, group_state)
                        .map(lift)
                })
            };
        slider_view(&self.opacity, inputs.opacity, AppearanceMessage::Opacity)
            .into_iter()
            .chain(slider_view(
                &self.corner_radius,
                inputs.corner_radius,
                AppearanceMessage::CornerRadius,
            ))
            .chain(pinned_view(
                self.blur.state.effective_pin(group_state),
                || {
                    self.blur
                        .view(config, clock, place, inputs.blur, group_state)
                        .map(AppearanceMessage::Blur)
                },
            ))
            .chain(pinned_view(
                self.shadow.state.effective_pin(group_state),
                || {
                    self.shadow
                        .view(config, clock, place, inputs.shadow, group_state)
                        .map(AppearanceMessage::Shadow)
                },
            ))
            .chain(slider_view(
                &self.shadow_softness,
                inputs.shadow_softness,
                AppearanceMessage::ShadowSoftness,
            ))
            .chain(slider_view(
                &self.shadow_opacity,
                inputs.shadow_opacity,
                AppearanceMessage::ShadowOpacity,
            ))
            .chain(pinned_view(
                self.outline.state.effective_pin(group_state),
                || {
                    self.outline
                        .view(config, clock, place, inputs.outline, group_state)
                        .map(AppearanceMessage::Outline)
                },
            ))
            .chain(slider_view(
                &self.outline_opacity,
                inputs.outline_opacity,
                AppearanceMessage::OutlineOpacity,
            ))
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        group_state: &GroupState,
    ) -> Option<HoverCard> {
        let inputs = self.row_inputs();
        let slider_card = |slider_row: &SettingSliderRow, origin: SettingOrigin<f32>| {
            (slider_row.name() == *row)
                .then(|| slider_row.hover_card(config, clock, origin, group_state))
        };
        if let Some(card) = slider_card(&self.opacity, inputs.opacity)
            .or_else(|| slider_card(&self.corner_radius, inputs.corner_radius))
            .or_else(|| slider_card(&self.shadow_softness, inputs.shadow_softness))
            .or_else(|| slider_card(&self.shadow_opacity, inputs.shadow_opacity))
            .or_else(|| slider_card(&self.outline_opacity, inputs.outline_opacity))
        {
            return Some(card);
        }
        match row {
            name if *name == self.blur.name() => {
                Some(
                    self.blur
                        .hover_card(config, clock, inputs.blur, group_state),
                )
            }
            name if *name == self.shadow.name() => {
                Some(
                    self.shadow
                        .hover_card(config, clock, inputs.shadow, group_state),
                )
            }
            name if *name == self.outline.name() => {
                Some(
                    self.outline
                        .hover_card(config, clock, inputs.outline, group_state),
                )
            }
            _ => None,
        }
    }
}
