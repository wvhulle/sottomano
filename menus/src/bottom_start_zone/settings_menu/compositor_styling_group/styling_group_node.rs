use corredo::{
    popovers::{MenuItem, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Task};
use sottomano_compositor_model::{
    compositor_backend::CompositorFeatureSupport,
    compositor_styling_model::{ShellBlurDepth, StylingControl},
};
use sottomano_compositors::compositor_connection::CompositorKind;
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    CommittedSlider, CompositorStylingGroup, CompositorStylingMessage, sqlite_compositor_styling,
};
use crate::{
    bottom_start_zone::settings_menu::{
        setting_slider_row::SliderRowMessage,
        setting_switch_row::{SwitchRowInput, SwitchRowMessage},
        settings_group_header::{pinned_view, settings_group_header, settings_panel_strip},
    },
    group_indicators::{
        node_tree::{CardedNode, NodeAction, NodeOpening, NodePlace, NodeStateMessage, PanelNode},
        slider_control::Action as SliderAction,
        toggle_control::SwitchPosition,
    },
};

impl From<ShellBlurDepth> for SwitchPosition {
    fn from(blur_depth: ShellBlurDepth) -> Self {
        match blur_depth {
            ShellBlurDepth::WallpaperOnly => SwitchPosition::On,
            ShellBlurDepth::WindowsBehind => SwitchPosition::Off,
        }
    }
}

fn compositor_face(compositor: Option<CompositorKind>) -> IconGlyph {
    match compositor.map(CompositorKind::name) {
        Some("niri") => SimpleIcon::niri.into(),
        Some("sway") => SimpleIcon::Sway.into(),
        Some("Hyprland") => SimpleIcon::Hyprland.into(),
        _ => Phosphor::AppWindow(Weight::Regular).into(),
    }
}

impl CompositorStylingGroup {
    fn styling_card(&self, fallback: Vec<Section>) -> Vec<Section> {
        let Some(unwritable) = self.rules_file.unwritable() else {
            return fallback;
        };
        vec![Section::new(
            "The compositor rules are not written",
            dictionary_table([LabeledValue::new(
                ValueCell::Path(unwritable.path.to_path_buf()),
                unwritable.kind.to_string(),
            )
            .level(Severity::Critical)]),
        )]
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, CompositorStylingMessage>> {
        let place = NodePlace::MenuRow(layout);
        let mut rows = Vec::new();
        if self.control_support(StylingControl::WindowCornerRadius)
            == CompositorFeatureSupport::Available
        {
            rows.push(
                self.corner_radius.state.menu_item(
                    self.corner_radius
                        .view(config, clock, place)
                        .map(CompositorStylingMessage::CornerRadius),
                ),
            );
        }
        if self.control_support(StylingControl::WindowGaps) == CompositorFeatureSupport::Available {
            rows.push(
                self.gaps.state.menu_item(
                    self.gaps
                        .view(config, clock, place)
                        .map(CompositorStylingMessage::Gaps),
                ),
            );
        }
        if self.control_support(StylingControl::ShellBlurDepth)
            == CompositorFeatureSupport::Available
        {
            rows.push(
                self.xray.state.menu_item(
                    self.xray
                        .view(
                            config,
                            clock,
                            SwitchRowInput {
                                setting: self.blur_depth,
                                place,
                            },
                        )
                        .map(CompositorStylingMessage::Xray),
                ),
            );
        }
        if self.control_support(StylingControl::SwitchHeatBorders)
            == CompositorFeatureSupport::Available
        {
            rows.push(
                self.switch_heat_row.state.menu_item(
                    self.switch_heat_row
                        .view(
                            config,
                            clock,
                            SwitchRowInput {
                                setting: self.switch_heat.heat_visibility,
                                place,
                            },
                        )
                        .map(CompositorStylingMessage::SwitchHeat),
                ),
            );
        }
        rows
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<CompositorStylingMessage> {
        NodeAction::Batch(vec![
            self.corner_radius
                .update(SliderRowMessage::State(message.clone()), config, clock)
                .map(CompositorStylingMessage::CornerRadius),
            self.gaps
                .update(SliderRowMessage::State(message.clone()), config, clock)
                .map(CompositorStylingMessage::Gaps),
            self.xray
                .update(SwitchRowMessage::State(message.clone()), config, clock)
                .map(CompositorStylingMessage::Xray),
            self.switch_heat_row
                .update(SwitchRowMessage::State(message.clone()), config, clock)
                .map(CompositorStylingMessage::SwitchHeat),
        ])
    }
}

impl CompositorStylingGroup {
    fn pinned_rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
    ) -> Vec<Element<'node, CompositorStylingMessage>> {
        let place = NodePlace::PanelItem;
        pinned_view(self.corner_radius.state.effective_pin(), || {
            self.corner_radius
                .view(config, clock, place)
                .map(CompositorStylingMessage::CornerRadius)
        })
        .into_iter()
        .chain(pinned_view(self.gaps.state.effective_pin(), || {
            self.gaps
                .view(config, clock, place)
                .map(CompositorStylingMessage::Gaps)
        }))
        .chain(pinned_view(self.xray.state.effective_pin(), || {
            self.xray
                .view(
                    config,
                    clock,
                    SwitchRowInput {
                        setting: self.blur_depth,
                        place,
                    },
                )
                .map(CompositorStylingMessage::Xray)
        }))
        .chain(pinned_view(
            self.switch_heat_row.state.effective_pin(),
            || {
                self.switch_heat_row
                    .view(
                        config,
                        clock,
                        SwitchRowInput {
                            setting: self.switch_heat.heat_visibility,
                            place,
                        },
                    )
                    .map(CompositorStylingMessage::SwitchHeat)
            },
        ))
        .collect()
    }
}

impl PanelNode for CompositorStylingGroup {
    type Message = CompositorStylingMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, CompositorStylingMessage> {
        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => settings_group_header(
                config,
                layout,
                &self.name(),
                compositor_face(self.rules_file.compositor()),
                self.state.toggles(config, MenuRowEmphasis::Plain),
            ),
            NodePlace::PanelItem => settings_panel_strip(
                config,
                compositor_face(self.rules_file.compositor()),
                &self.state,
                self.pinned_rows_view(config, clock),
            ),
            NodePlace::Handle(_) => compositor_face(self.rules_file.compositor())
                .view(config.theme.font.icon_size_px, text_color),
        }
    }

    fn update(
        &mut self,
        message: CompositorStylingMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<CompositorStylingMessage> {
        match message {
            CompositorStylingMessage::CornerRadius(SliderRowMessage::Control(control)) => {
                let SliderAction::Commit(value) = self.corner_radius.slider.update(control) else {
                    return NodeAction::None;
                };
                NodeAction::Run(self.persist_committed_slider(CommittedSlider::CornerRadius(value)))
            }
            CompositorStylingMessage::Gaps(SliderRowMessage::Control(control)) => {
                let SliderAction::Commit(value) = self.gaps.slider.update(control) else {
                    return NodeAction::None;
                };
                NodeAction::Run(self.persist_committed_slider(CommittedSlider::Gaps(value)))
            }
            CompositorStylingMessage::Xray(SwitchRowMessage::Pressed) => {
                self.blur_depth = self.blur_depth.toggled();
                NodeAction::Run(Task::batch([
                    logged_failure_task(
                        "shell blur depth: save".to_owned(),
                        sqlite_compositor_styling::save_blur_depth(self.blur_depth),
                    ),
                    self.save_rules(),
                ]))
            }
            CompositorStylingMessage::SwitchHeat(SwitchRowMessage::Pressed) => {
                NodeAction::Run(self.switch_heat.flip())
            }
            CompositorStylingMessage::CornerRadius(message) => self
                .corner_radius
                .update(message, config, clock)
                .map(CompositorStylingMessage::CornerRadius),
            CompositorStylingMessage::Gaps(message) => self
                .gaps
                .update(message, config, clock)
                .map(CompositorStylingMessage::Gaps),
            CompositorStylingMessage::Xray(message) => self
                .xray
                .update(message, config, clock)
                .map(CompositorStylingMessage::Xray),
            CompositorStylingMessage::SwitchHeat(message) => self
                .switch_heat_row
                .update(message, config, clock)
                .map(CompositorStylingMessage::SwitchHeat),
            CompositorStylingMessage::SwitchHeatLoaded(heat_visibility) => {
                self.switch_heat.adopt_loaded(heat_visibility);
                NodeAction::None
            }
            CompositorStylingMessage::StylingLoaded(styling) => {
                NodeAction::Run(self.adopt_loaded_styling(styling))
            }
            CompositorStylingMessage::RulesWritten(written) => {
                NodeAction::Run(self.finish_rules_write(written))
            }
            CompositorStylingMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            CompositorStylingMessage::State(message) => {
                let changed = self.state.update(message);
                if self.state.opening() == NodeOpening::Closed {
                    self.corner_radius.slider.close();
                    self.gaps.slider.close();
                }
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.forward_to_rows(&inherit, config, clock)])
            }
        }
    }
}

impl CompositorStylingGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::CompositorStyling.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, _clock: Clock, row: &NodeName) -> Option<HoverCard> {
        match row {
            name if *name == self.corner_radius.name() => Some(
                self.corner_radius
                    .gestures(config, NodePlace::PanelItem)
                    .hover_card(self.styling_card(self.corner_radius.slider.readout_hover_card())),
            ),
            name if *name == self.gaps.name() => Some(
                self.gaps
                    .gestures(config, NodePlace::PanelItem)
                    .hover_card(self.styling_card(self.gaps.slider.readout_hover_card())),
            ),
            name if *name == self.xray.name() => Some(
                self.xray
                    .gestures(
                        config,
                        SwitchRowInput {
                            setting: self.blur_depth,
                            place: NodePlace::PanelItem,
                        },
                    )
                    .hover_card(self.styling_card(Vec::new())),
            ),
            name if *name == self.switch_heat_row.name() => Some(
                self.switch_heat_row
                    .gestures(
                        config,
                        SwitchRowInput {
                            setting: self.switch_heat.heat_visibility,
                            place: NodePlace::PanelItem,
                        },
                    )
                    .hover_card(self.styling_card(Vec::new())),
            ),
            _ => None,
        }
    }
}
