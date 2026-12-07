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
        setting_switch_row::SwitchRowFromParent,
        settings_group_header::pinned_view,
    },
    group_indicators::node_tree::{CardedNode, DrawPlacement, GroupState, PanelNode},
};

impl LayerAppearanceControls {
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        group_state: &'node GroupState,
    ) -> Vec<MenuItem<'node, AppearanceMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        vec![
            self.opacity
                .state
                .menu_item(
                    self.opacity.view(config, clock, place, (), group_state),
                    group_state,
                )
                .map(AppearanceMessage::Opacity),
            self.corner_radius
                .state
                .menu_item(
                    self.corner_radius
                        .view(config, clock, place, (), group_state),
                    group_state,
                )
                .map(AppearanceMessage::CornerRadius),
            self.blur
                .state
                .menu_item(
                    self.blur.view(
                        config,
                        clock,
                        place,
                        SwitchRowFromParent {
                            setting: self.backdrop_blur,
                        },
                        group_state,
                    ),
                    group_state,
                )
                .map(AppearanceMessage::Blur),
            self.shadow
                .state
                .menu_item(
                    self.shadow.view(
                        config,
                        clock,
                        place,
                        SwitchRowFromParent {
                            setting: self.shadow_casting,
                        },
                        group_state,
                    ),
                    group_state,
                )
                .map(AppearanceMessage::Shadow),
            self.shadow_softness
                .state
                .menu_item(
                    self.shadow_softness
                        .view(config, clock, place, (), group_state),
                    group_state,
                )
                .map(AppearanceMessage::ShadowSoftness),
            self.shadow_opacity
                .state
                .menu_item(
                    self.shadow_opacity
                        .view(config, clock, place, (), group_state),
                    group_state,
                )
                .map(AppearanceMessage::ShadowOpacity),
            self.outline
                .state
                .menu_item(
                    self.outline.view(
                        config,
                        clock,
                        place,
                        SwitchRowFromParent {
                            setting: self.outline_tracing,
                        },
                        group_state,
                    ),
                    group_state,
                )
                .map(AppearanceMessage::Outline),
            self.outline_opacity
                .state
                .menu_item(
                    self.outline_opacity
                        .view(config, clock, place, (), group_state),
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
        let slider_view =
            |slider_row: &'node SettingSliderRow,
             lift: fn(SliderRowMessage) -> AppearanceMessage| {
                pinned_view(slider_row.state.effective_pin(group_state), || {
                    slider_row
                        .view(config, clock, place, (), group_state)
                        .map(lift)
                })
            };
        slider_view(&self.opacity, AppearanceMessage::Opacity)
            .into_iter()
            .chain(slider_view(
                &self.corner_radius,
                AppearanceMessage::CornerRadius,
            ))
            .chain(pinned_view(
                self.blur.state.effective_pin(group_state),
                || {
                    self.blur
                        .view(
                            config,
                            clock,
                            place,
                            SwitchRowFromParent {
                                setting: self.backdrop_blur,
                            },
                            group_state,
                        )
                        .map(AppearanceMessage::Blur)
                },
            ))
            .chain(pinned_view(
                self.shadow.state.effective_pin(group_state),
                || {
                    self.shadow
                        .view(
                            config,
                            clock,
                            place,
                            SwitchRowFromParent {
                                setting: self.shadow_casting,
                            },
                            group_state,
                        )
                        .map(AppearanceMessage::Shadow)
                },
            ))
            .chain(slider_view(
                &self.shadow_softness,
                AppearanceMessage::ShadowSoftness,
            ))
            .chain(slider_view(
                &self.shadow_opacity,
                AppearanceMessage::ShadowOpacity,
            ))
            .chain(pinned_view(
                self.outline.state.effective_pin(group_state),
                || {
                    self.outline
                        .view(
                            config,
                            clock,
                            place,
                            SwitchRowFromParent {
                                setting: self.outline_tracing,
                            },
                            group_state,
                        )
                        .map(AppearanceMessage::Outline)
                },
            ))
            .chain(slider_view(
                &self.outline_opacity,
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
        if let Some(slider_card) = [
            &self.opacity,
            &self.corner_radius,
            &self.shadow_softness,
            &self.shadow_opacity,
            &self.outline_opacity,
        ]
        .into_iter()
        .find(|slider_row| slider_row.name() == *row)
        .map(|slider_row| slider_row.hover_card(config, clock, (), group_state))
        {
            return Some(slider_card);
        }
        match row {
            name if *name == self.blur.name() => Some(self.blur.hover_card(
                config,
                clock,
                SwitchRowFromParent {
                    setting: self.backdrop_blur,
                },
                group_state,
            )),
            name if *name == self.shadow.name() => Some(self.shadow.hover_card(
                config,
                clock,
                SwitchRowFromParent {
                    setting: self.shadow_casting,
                },
                group_state,
            )),
            name if *name == self.outline.name() => Some(self.outline.hover_card(
                config,
                clock,
                SwitchRowFromParent {
                    setting: self.outline_tracing,
                },
                group_state,
            )),
            _ => None,
        }
    }
}
