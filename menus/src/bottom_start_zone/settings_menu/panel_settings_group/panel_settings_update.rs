use corredo::{popovers::MenuRowEmphasis, theming::text_color};
use iced::{Element, Task};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    window_list::{window_preferences::WindowPreferenceMessage, workspace_window_rows::WindowList},
};
use sottomano_toml_config::Config;

use super::{PanelLayout, PanelSettingsGroup, PanelSettingsMessage, sqlite_panel_layout};
use crate::{
    bottom_start_zone::settings_menu::{
        setting_slider_row::SliderRowMessage,
        setting_switch_row::{SwitchRowInput, SwitchRowMessage},
        settings_group_header::{pinned_view, settings_group_header, settings_panel_strip},
    },
    group_indicators::{
        node_tree::{
            NodeAction, NodeOpening, NodePlace, NodeStateMessage, PanelNode, PlacedReading,
        },
        slider_control::{Action as SliderAction, ControlMessage},
    },
    panel_menus::menu_update::ShellRequest,
};

impl PanelSettingsGroup {
    fn saved_layout(&self) -> NodeAction<PanelSettingsMessage> {
        NodeAction::Run(logged_failure_task(
            "panel layout: save".to_owned(),
            sqlite_panel_layout::save(self.panel_layout()),
        ))
    }

    fn reflowed(task: Task<PanelSettingsMessage>) -> NodeAction<PanelSettingsMessage> {
        NodeAction::Batch(vec![
            NodeAction::Run(task),
            NodeAction::Shell(ShellRequest::ReservePanelSpace),
        ])
    }

    fn update_float_offset(&mut self, control: ControlMessage) -> NodeAction<PanelSettingsMessage> {
        let layout_before = self.panel_layout();
        let persisting = match self.float_offset.slider.update(control) {
            SliderAction::Commit(value) => Task::future(sqlite_panel_layout::save(PanelLayout {
                float_offset_px: value,
                ..self.panel_layout()
            }))
            .map(move |store_outcome| {
                PanelSettingsMessage::FloatOffset(SliderRowMessage::Control(
                    ControlMessage::persisted(value, store_outcome),
                ))
            }),
            SliderAction::None
            | SliderAction::Opened
            | SliderAction::Adjust(_)
            | SliderAction::Right => Task::none(),
        };
        if self.panel_layout() == layout_before {
            NodeAction::Run(persisting)
        } else {
            Self::reflowed(persisting)
        }
    }
}

impl PanelSettingsGroup {
    fn pinned_rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        window_list: &'node WindowList,
    ) -> Vec<Element<'node, PanelSettingsMessage>> {
        let place = NodePlace::PanelItem;
        self.layer
            .pinned_views(config, clock)
            .into_iter()
            .map(|row| row.map(PanelSettingsMessage::Appearance))
            .chain(pinned_view(self.float_offset.state.effective_pin(), || {
                self.float_offset
                    .view(config, clock, place)
                    .map(PanelSettingsMessage::FloatOffset)
            }))
            .chain(pinned_view(
                self.disconnected_groups.state.effective_pin(),
                || {
                    self.disconnected_groups
                        .view(
                            config,
                            clock,
                            SwitchRowInput {
                                setting: self.group_framing,
                                place,
                            },
                        )
                        .map(PanelSettingsMessage::DisconnectedGroups)
                },
            ))
            .chain(pinned_view(
                self.stay_expanded.state.effective_pin(),
                || {
                    self.stay_expanded
                        .view(
                            config,
                            clock,
                            SwitchRowInput {
                                setting: self.group_collapsing,
                                place,
                            },
                        )
                        .map(PanelSettingsMessage::StayExpanded)
                },
            ))
            .chain(pinned_view(
                self.window_row_layout.state.effective_pin(),
                || {
                    self.window_row_layout
                        .view(
                            config,
                            clock,
                            SwitchRowInput {
                                setting: window_list.row_layout,
                                place,
                            },
                        )
                        .map(PanelSettingsMessage::WindowRowLayout)
                },
            ))
            .chain(pinned_view(
                self.window_title_length.state.effective_pin(),
                || {
                    self.window_title_length
                        .view(
                            config,
                            clock,
                            SwitchRowInput {
                                setting: window_list.title_length,
                                place,
                            },
                        )
                        .map(PanelSettingsMessage::WindowTitleLength)
                },
            ))
            .collect()
    }
}

impl PanelNode for PanelSettingsGroup {
    type Message = PanelSettingsMessage;
    type Input<'input> = PlacedReading<'input, WindowList>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: PlacedReading<'node, WindowList>,
    ) -> Element<'node, PanelSettingsMessage> {
        match input.place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => settings_group_header(
                config,
                layout,
                &self.name(),
                Phosphor::Rows(Weight::Regular).into(),
                self.state.toggles(config, MenuRowEmphasis::Plain),
            ),
            NodePlace::PanelItem => settings_panel_strip(
                config,
                Phosphor::Rows(Weight::Regular).into(),
                &self.state,
                self.pinned_rows_view(config, clock, input.reading),
            ),
            NodePlace::Handle(_) => IconGlyph::from(Phosphor::Rows(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        }
    }

    fn update(
        &mut self,
        message: PanelSettingsMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PanelSettingsMessage> {
        match message {
            PanelSettingsMessage::DisconnectedGroups(SwitchRowMessage::Pressed) => {
                self.group_framing = self.group_framing.toggled();
                self.saved_layout()
            }
            PanelSettingsMessage::StayExpanded(SwitchRowMessage::Pressed) => {
                self.group_collapsing = self.group_collapsing.toggled();
                self.saved_layout()
            }
            PanelSettingsMessage::WindowRowLayout(SwitchRowMessage::Pressed) => NodeAction::Shell(
                ShellRequest::WindowPreference(WindowPreferenceMessage::ToggleRowLayout),
            ),
            PanelSettingsMessage::WindowTitleLength(SwitchRowMessage::Pressed) => {
                NodeAction::Shell(ShellRequest::WindowPreference(
                    WindowPreferenceMessage::ToggleTitleLength,
                ))
            }
            PanelSettingsMessage::DisconnectedGroups(message) => self
                .disconnected_groups
                .update(message, config, clock)
                .map(PanelSettingsMessage::DisconnectedGroups),
            PanelSettingsMessage::StayExpanded(message) => self
                .stay_expanded
                .update(message, config, clock)
                .map(PanelSettingsMessage::StayExpanded),
            PanelSettingsMessage::WindowRowLayout(message) => self
                .window_row_layout
                .update(message, config, clock)
                .map(PanelSettingsMessage::WindowRowLayout),
            PanelSettingsMessage::WindowTitleLength(message) => self
                .window_title_length
                .update(message, config, clock)
                .map(PanelSettingsMessage::WindowTitleLength),
            PanelSettingsMessage::FloatOffset(SliderRowMessage::Control(control)) => {
                self.update_float_offset(control)
            }
            PanelSettingsMessage::FloatOffset(message) => self
                .float_offset
                .update(message, config, clock)
                .map(PanelSettingsMessage::FloatOffset),
            PanelSettingsMessage::Appearance(appearance) => self
                .layer
                .update(appearance, config, clock)
                .map(PanelSettingsMessage::Appearance),
            PanelSettingsMessage::LayoutAdopted(panel_layout) => {
                self.adopt_layout(panel_layout);
                Self::reflowed(logged_failure_task(
                    "panel layout: save".to_owned(),
                    sqlite_panel_layout::save(panel_layout),
                ))
            }
            PanelSettingsMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            PanelSettingsMessage::State(message) => {
                let changed = self.state.update(message);
                if self.state.opening() == NodeOpening::Closed {
                    self.float_offset.slider.close();
                    self.layer.close();
                }
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.forward_to_rows(&inherit, config, clock)])
            }
        }
    }
}
