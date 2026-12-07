use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
};
use sottomano_toml_config::Config;

use super::{AppearanceMessage, LayerAppearanceControls};
use crate::{
    bottom_start_zone::settings_menu::{
        setting_slider_row::{SettingSliderRow, SliderRowMessage},
        setting_switch_row::SwitchRowInput,
        settings_group_header::pinned_view,
    },
    group_indicators::node_tree::{CardedNode, NodePlace, PanelNode},
};

impl LayerAppearanceControls {
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, AppearanceMessage>> {
        let place = NodePlace::MenuRow(layout);
        vec![
            self.opacity
                .state
                .menu_item(self.opacity.view(config, clock, place))
                .map(AppearanceMessage::Opacity),
            self.corner_radius
                .state
                .menu_item(self.corner_radius.view(config, clock, place))
                .map(AppearanceMessage::CornerRadius),
            self.blur
                .state
                .menu_item(self.blur.view(
                    config,
                    clock,
                    SwitchRowInput {
                        setting: self.backdrop_blur,
                        place,
                    },
                ))
                .map(AppearanceMessage::Blur),
            self.shadow
                .state
                .menu_item(self.shadow.view(
                    config,
                    clock,
                    SwitchRowInput {
                        setting: self.shadow_casting,
                        place,
                    },
                ))
                .map(AppearanceMessage::Shadow),
            self.shadow_softness
                .state
                .menu_item(self.shadow_softness.view(config, clock, place))
                .map(AppearanceMessage::ShadowSoftness),
            self.shadow_opacity
                .state
                .menu_item(self.shadow_opacity.view(config, clock, place))
                .map(AppearanceMessage::ShadowOpacity),
            self.outline
                .state
                .menu_item(self.outline.view(
                    config,
                    clock,
                    SwitchRowInput {
                        setting: self.outline_tracing,
                        place,
                    },
                ))
                .map(AppearanceMessage::Outline),
            self.outline_opacity
                .state
                .menu_item(self.outline_opacity.view(config, clock, place))
                .map(AppearanceMessage::OutlineOpacity),
        ]
    }

    pub fn pinned_views<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
    ) -> Vec<Element<'node, AppearanceMessage>> {
        let place = NodePlace::PanelItem;
        let slider_view =
            |slider_row: &'node SettingSliderRow,
             lift: fn(SliderRowMessage) -> AppearanceMessage| {
                pinned_view(slider_row.state.effective_pin(), || {
                    slider_row.view(config, clock, place).map(lift)
                })
            };
        slider_view(&self.opacity, AppearanceMessage::Opacity)
            .into_iter()
            .chain(slider_view(
                &self.corner_radius,
                AppearanceMessage::CornerRadius,
            ))
            .chain(pinned_view(self.blur.state.effective_pin(), || {
                self.blur
                    .view(
                        config,
                        clock,
                        SwitchRowInput {
                            setting: self.backdrop_blur,
                            place,
                        },
                    )
                    .map(AppearanceMessage::Blur)
            }))
            .chain(pinned_view(self.shadow.state.effective_pin(), || {
                self.shadow
                    .view(
                        config,
                        clock,
                        SwitchRowInput {
                            setting: self.shadow_casting,
                            place,
                        },
                    )
                    .map(AppearanceMessage::Shadow)
            }))
            .chain(slider_view(
                &self.shadow_softness,
                AppearanceMessage::ShadowSoftness,
            ))
            .chain(slider_view(
                &self.shadow_opacity,
                AppearanceMessage::ShadowOpacity,
            ))
            .chain(pinned_view(self.outline.state.effective_pin(), || {
                self.outline
                    .view(
                        config,
                        clock,
                        SwitchRowInput {
                            setting: self.outline_tracing,
                            place,
                        },
                    )
                    .map(AppearanceMessage::Outline)
            }))
            .chain(slider_view(
                &self.outline_opacity,
                AppearanceMessage::OutlineOpacity,
            ))
            .collect()
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config) -> Option<HoverCard> {
        if let Some(slider_card) = [
            &self.opacity,
            &self.corner_radius,
            &self.shadow_softness,
            &self.shadow_opacity,
            &self.outline_opacity,
        ]
        .into_iter()
        .find(|slider_row| slider_row.name() == *row)
        .map(|slider_row| {
            slider_row
                .gestures(config, NodePlace::PanelItem)
                .hover_card(slider_row.slider.readout_hover_card())
        }) {
            return Some(slider_card);
        }
        match row {
            name if *name == self.blur.name() => Some(
                self.blur
                    .gestures(
                        config,
                        SwitchRowInput {
                            setting: self.backdrop_blur,
                            place: NodePlace::PanelItem,
                        },
                    )
                    .hover_card(Vec::new()),
            ),
            name if *name == self.shadow.name() => Some(
                self.shadow
                    .gestures(
                        config,
                        SwitchRowInput {
                            setting: self.shadow_casting,
                            place: NodePlace::PanelItem,
                        },
                    )
                    .hover_card(Vec::new()),
            ),
            name if *name == self.outline.name() => Some(
                self.outline
                    .gestures(
                        config,
                        SwitchRowInput {
                            setting: self.outline_tracing,
                            place: NodePlace::PanelItem,
                        },
                    )
                    .hover_card(Vec::new()),
            ),
            _ => None,
        }
    }
}
