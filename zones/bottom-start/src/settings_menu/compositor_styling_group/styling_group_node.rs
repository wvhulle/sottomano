use corredo::{
    popovers::{MenuItem, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_compositor_model::{
    compositor_backend::CompositorFeatureSupport,
    compositor_styling_model::{CompositorStylingFacts, StylingControl},
};
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            CardedNode, DrawPlacement, NodeAction, NodeOpening, NodeStateMessage, PanelNode,
        },
        slider_control::Action as SliderAction,
    },
    setting_rows::{
        pinned_view,
        setting_slider_row::SliderRowMessage,
        setting_switch_row::{SwitchRowFromParent, SwitchRowMessage},
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table, shown_hover_card::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_system_commands::compositor_rule_files::UnwritableRules;
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    CommittedSlider, CompositorStylingGroup, CompositorStylingMessage, sqlite_compositor_styling,
};
use crate::settings_menu::settings_group_header::{settings_group_header, settings_panel_strip};

fn compositor_face(facts: CompositorStylingFacts) -> IconGlyph {
    match facts.display_name {
        "niri" => SimpleIcon::niri.into(),
        "sway" => SimpleIcon::Sway.into(),
        "Hyprland" => SimpleIcon::Hyprland.into(),
        _ => Phosphor::AppWindow(Weight::Regular).into(),
    }
}

impl CompositorStylingGroup {
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, CompositorStylingMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        let mut rows = Vec::new();
        if self.control_support(StylingControl::WindowCornerRadius)
            == CompositorFeatureSupport::Available
        {
            rows.push(
                self.corner_radius.state.menu_item(
                    self.corner_radius
                        .view(config, clock, place, (), &self.state)
                        .map(CompositorStylingMessage::CornerRadius),
                    &self.state,
                ),
            );
        }
        if self.control_support(StylingControl::WindowGaps) == CompositorFeatureSupport::Available {
            rows.push(
                self.gaps.state.menu_item(
                    self.gaps
                        .view(config, clock, place, (), &self.state)
                        .map(CompositorStylingMessage::Gaps),
                    &self.state,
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
                            place,
                            SwitchRowFromParent {
                                setting: self.blur_depth,
                            },
                            &self.state,
                        )
                        .map(CompositorStylingMessage::Xray),
                    &self.state,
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
                            place,
                            SwitchRowFromParent {
                                setting: self.switch_heat.heat_visibility,
                            },
                            &self.state,
                        )
                        .map(CompositorStylingMessage::SwitchHeat),
                    &self.state,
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
                .update(
                    SliderRowMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(CompositorStylingMessage::CornerRadius),
            self.gaps
                .update(
                    SliderRowMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(CompositorStylingMessage::Gaps),
            self.xray
                .update(
                    SwitchRowMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(CompositorStylingMessage::Xray),
            self.switch_heat_row
                .update(
                    SwitchRowMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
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
        let place = DrawPlacement::PanelItem;
        pinned_view(self.corner_radius.state.effective_pin(&self.state), || {
            self.corner_radius
                .view(config, clock, place, (), &self.state)
                .map(CompositorStylingMessage::CornerRadius)
        })
        .into_iter()
        .chain(pinned_view(
            self.gaps.state.effective_pin(&self.state),
            || {
                self.gaps
                    .view(config, clock, place, (), &self.state)
                    .map(CompositorStylingMessage::Gaps)
            },
        ))
        .chain(pinned_view(
            self.xray.state.effective_pin(&self.state),
            || {
                self.xray
                    .view(
                        config,
                        clock,
                        place,
                        SwitchRowFromParent {
                            setting: self.blur_depth,
                        },
                        &self.state,
                    )
                    .map(CompositorStylingMessage::Xray)
            },
        ))
        .chain(pinned_view(
            self.switch_heat_row.state.effective_pin(&self.state),
            || {
                self.switch_heat_row
                    .view(
                        config,
                        clock,
                        place,
                        SwitchRowFromParent {
                            setting: self.switch_heat.heat_visibility,
                        },
                        &self.state,
                    )
                    .map(CompositorStylingMessage::SwitchHeat)
            },
        ))
        .collect()
    }
}

impl PanelNode for CompositorStylingGroup {
    type Message = CompositorStylingMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CompositorStylingMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => {
                settings_group_header(
                    config,
                    layout,
                    &self.name(),
                    compositor_face(self.rules_file.facts),
                    self.state.toggles(config, MenuRowEmphasis::Plain),
                )
            }
            DrawPlacement::PanelItem => settings_panel_strip(
                config,
                compositor_face(self.rules_file.facts),
                &self.state,
                self.pinned_rows_view(config, clock),
            ),
            DrawPlacement::Handle(_) => compositor_face(self.rules_file.facts)
                .view(config.theme.font.icon_size_px, text_color),
        }
    }

    fn update(
        &mut self,
        message: CompositorStylingMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CompositorStylingMessage> {
        match message {
            CompositorStylingMessage::CornerRadius(SliderRowMessage::Control(control)) => {
                let SliderAction::Commit(value) = self.corner_radius.slider.update(control) else {
                    return NodeAction::None;
                };
                self.persist_committed_slider(CommittedSlider::CornerRadius(value))
            }
            CompositorStylingMessage::Gaps(SliderRowMessage::Control(control)) => {
                let SliderAction::Commit(value) = self.gaps.slider.update(control) else {
                    return NodeAction::None;
                };
                self.persist_committed_slider(CommittedSlider::Gaps(value))
            }
            CompositorStylingMessage::Xray(SwitchRowMessage::Pressed) => {
                self.blur_depth = self.blur_depth.toggled();
                NodeAction::Batch(vec![
                    NodeAction::Run(logged_failure_task(
                        "shell blur depth: save".to_owned(),
                        sqlite_compositor_styling::save_blur_depth(self.blur_depth),
                    )),
                    self.save_rules(),
                ])
            }
            CompositorStylingMessage::SwitchHeat(SwitchRowMessage::Pressed) => {
                NodeAction::Run(self.switch_heat.flip())
            }
            CompositorStylingMessage::CornerRadius(message) => self
                .corner_radius
                .update(message, config, clock, &self.state)
                .map(CompositorStylingMessage::CornerRadius),
            CompositorStylingMessage::Gaps(message) => self
                .gaps
                .update(message, config, clock, &self.state)
                .map(CompositorStylingMessage::Gaps),
            CompositorStylingMessage::Xray(message) => self
                .xray
                .update(message, config, clock, &self.state)
                .map(CompositorStylingMessage::Xray),
            CompositorStylingMessage::SwitchHeat(message) => self
                .switch_heat_row
                .update(message, config, clock, &self.state)
                .map(CompositorStylingMessage::SwitchHeat),
            CompositorStylingMessage::SwitchHeatLoaded(heat_visibility) => {
                self.switch_heat.adopt_loaded(heat_visibility);
                NodeAction::None
            }
            CompositorStylingMessage::WindowTaggingProbed(window_tagging) => {
                self.window_tagging = window_tagging;
                NodeAction::None
            }
            CompositorStylingMessage::ModifierBindSupportProbed(modifier_bind_support) => {
                self.adopt_modifier_bind_support(modifier_bind_support)
            }
            CompositorStylingMessage::StylingLoaded(styling) => self.adopt_loaded_styling(styling),
            CompositorStylingMessage::RulesRendered(rendered) => {
                self.adopt_rendered_rules(rendered)
            }
            CompositorStylingMessage::RulesWritten(written) => self.finish_rules_write(written),
            CompositorStylingMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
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
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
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
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let row_card = match row {
            name if *name == self.corner_radius.name() => {
                self.corner_radius
                    .hover_card(config, clock, (), &self.state)
            }
            name if *name == self.gaps.name() => {
                self.gaps.hover_card(config, clock, (), &self.state)
            }
            name if *name == self.xray.name() => self.xray.hover_card(
                config,
                clock,
                SwitchRowFromParent {
                    setting: self.blur_depth,
                },
                &self.state,
            ),
            name if *name == self.switch_heat_row.name() => self.switch_heat_row.hover_card(
                config,
                clock,
                SwitchRowFromParent {
                    setting: self.switch_heat.heat_visibility,
                },
                &self.state,
            ),
            _ => return None,
        };
        let Some(unwritable) = self.rules_file.unwritable() else {
            return Some(row_card);
        };
        Some(HoverCard {
            sections: vec![Section::shell(
                "The compositor rules are not written",
                &unwritable,
                config,
                clock,
                unwritable_rules_body,
            )],
            ..row_card
        })
    }
}

fn unwritable_rules_body(
    unwritable: &UnwritableRules<'_>,
    _config: &Config,
    _clock: Clock,
) -> SectionBody {
    SectionBody::from(dictionary_table([LabeledValue::new(
        ValueCell::Path(unwritable.path.to_path_buf()),
        unwritable.kind.to_string(),
    )
    .level(Severity::Critical)]))
}
