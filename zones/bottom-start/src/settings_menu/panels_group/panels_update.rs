use corredo::theming::text_color;
use iced::{Element, Task};
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{DrawPlacement, NodeAction, NodeOpening, NodeStateMessage, PanelNode},
        slider_control::{Action as SliderAction, ControlMessage},
    },
    menu_update::ShellRequest,
    setting_rows::{
        pinned_view, setting_slider_row::SliderRowMessage, setting_switch_row::SwitchRowMessage,
    },
};
use sottomano_shell_themes::{theme_overrides::ThemeSetting, theme_store};
use sottomano_surfaces::{
    background_runtime::{
        background_work::logged_failure_task, clock::Clock, sqlite_singleton_flag,
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
};
use sottomano_toml_config::Config;

use super::{PanelsGroup, PanelsMessage};
use crate::settings_menu::settings_group_header::{settings_group_header, settings_panel_strip};

impl PanelsGroup {
    fn saved_framing_overrides(&self) -> Task<PanelsMessage> {
        logged_failure_task(
            "panel framing overrides: save".to_owned(),
            theme_store::save_panel_framing_overrides(self.framing_overrides),
        )
    }

    fn reflowed(task: Task<PanelsMessage>) -> NodeAction<PanelsMessage> {
        NodeAction::Batch(vec![
            NodeAction::Run(task),
            NodeAction::Shell(ShellRequest::ReservePanelSpace),
        ])
    }

    fn update_float_offset(&mut self, control: ControlMessage) -> NodeAction<PanelsMessage> {
        let framing_before = self.framing();
        let persisting = match self.float_offset.slider.update(control) {
            SliderAction::Commit(value) => {
                self.framing_overrides.float_offset_px = ThemeSetting::Overridden(value);
                Task::future(theme_store::save_panel_framing_overrides(
                    self.framing_overrides,
                ))
                .map(move |store_outcome| {
                    PanelsMessage::FloatOffset(SliderRowMessage::Control(
                        ControlMessage::persisted(value, store_outcome),
                    ))
                })
            }
            SliderAction::None
            | SliderAction::Opened
            | SliderAction::Adjust(_)
            | SliderAction::Right => Task::none(),
        };
        if self.framing() == framing_before {
            NodeAction::Run(persisting)
        } else {
            Self::reflowed(persisting)
        }
    }
}

impl PanelsGroup {
    fn pinned_rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
    ) -> Vec<Element<'node, PanelsMessage>> {
        let place = DrawPlacement::PanelItem;
        self.layer
            .pinned_views(config, clock, &self.state)
            .into_iter()
            .map(|row| row.map(PanelsMessage::Appearance))
            .chain(pinned_view(
                self.float_offset.state.effective_pin(&self.state),
                || {
                    self.float_offset
                        .view(
                            config,
                            clock,
                            place,
                            self.float_offset_origin(),
                            &self.state,
                        )
                        .map(PanelsMessage::FloatOffset)
                },
            ))
            .chain(pinned_view(
                self.disconnected_groups.state.effective_pin(&self.state),
                || {
                    self.disconnected_groups
                        .view(
                            config,
                            clock,
                            place,
                            self.disconnected_groups_input(),
                            &self.state,
                        )
                        .map(PanelsMessage::DisconnectedGroups)
                },
            ))
            .chain(pinned_view(
                self.stay_expanded.state.effective_pin(&self.state),
                || {
                    self.stay_expanded
                        .view(
                            config,
                            clock,
                            place,
                            self.stay_expanded_input(),
                            &self.state,
                        )
                        .map(PanelsMessage::StayExpanded)
                },
            ))
            .collect()
    }
}

impl PanelNode for PanelsGroup {
    type Message = PanelsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, PanelsMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => {
                settings_group_header(
                    config,
                    layout,
                    &self.name(),
                    Phosphor::Rows(Weight::Regular).into(),
                    self.state.toggles(config, []),
                )
            }
            DrawPlacement::PanelItem => settings_panel_strip(
                config,
                Phosphor::Rows(Weight::Regular).into(),
                &self.state,
                self.pinned_rows_view(config, clock),
            ),
            DrawPlacement::Handle(_) => IconGlyph::from(Phosphor::Rows(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        }
    }

    fn update(
        &mut self,
        message: PanelsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<PanelsMessage> {
        match message {
            PanelsMessage::DisconnectedGroups(SwitchRowMessage::Pressed) => {
                self.framing_overrides.group_framing =
                    ThemeSetting::Overridden(self.group_framing().toggled());
                NodeAction::Run(self.saved_framing_overrides())
            }
            PanelsMessage::DisconnectedGroups(SwitchRowMessage::ResetToTheme) => {
                self.framing_overrides.group_framing = ThemeSetting::FromTheme;
                NodeAction::Run(self.saved_framing_overrides())
            }
            PanelsMessage::StayExpanded(SwitchRowMessage::Pressed) => {
                self.group_collapsing = self.group_collapsing.toggled();
                NodeAction::Run(logged_failure_task(
                    "panel group collapsing: save".to_owned(),
                    sqlite_singleton_flag::save(self.group_collapsing),
                ))
            }
            PanelsMessage::FloatOffset(SliderRowMessage::ResetToTheme) => {
                self.framing_overrides.float_offset_px = ThemeSetting::FromTheme;
                self.resample_float_offset();
                Self::reflowed(self.saved_framing_overrides())
            }
            PanelsMessage::CollapsingLoaded(group_collapsing) => {
                self.group_collapsing = group_collapsing;
                NodeAction::None
            }
            PanelsMessage::ThemeFramingChanged {
                theme_framing,
                theme_contrast,
            } => {
                self.theme_framing = theme_framing;
                self.theme_contrast = theme_contrast;
                self.resample_float_offset();
                NodeAction::Shell(ShellRequest::ReservePanelSpace)
            }
            PanelsMessage::FramingOverridesAdopted(framing_overrides) => {
                self.framing_overrides = framing_overrides;
                self.resample_float_offset();
                NodeAction::Shell(ShellRequest::ReservePanelSpace)
            }
            PanelsMessage::DisconnectedGroups(message) => self
                .disconnected_groups
                .update(message, config, clock, &self.state)
                .map(PanelsMessage::DisconnectedGroups),
            PanelsMessage::StayExpanded(message) => self
                .stay_expanded
                .update(message, config, clock, &self.state)
                .map(PanelsMessage::StayExpanded),
            PanelsMessage::FloatOffset(SliderRowMessage::Control(control)) => {
                self.update_float_offset(control)
            }
            PanelsMessage::FloatOffset(message) => self
                .float_offset
                .update(message, config, clock, &self.state)
                .map(PanelsMessage::FloatOffset),
            PanelsMessage::Appearance(appearance) => self
                .layer
                .update(appearance, config, clock, &self.state)
                .map(PanelsMessage::Appearance),
            PanelsMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            PanelsMessage::State(message) => {
                let changed = self.state.update(message);
                if self.state.opening() == NodeOpening::Closed {
                    self.float_offset.slider.close();
                    self.layer.close();
                }
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
