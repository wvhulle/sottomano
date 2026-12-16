use corredo::{popovers::MenuRowEmphasis, theming::text_color};
use iced::{Element, Task};
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{DrawPlacement, NodeAction, NodeOpening, NodeStateMessage, PanelNode},
        slider_control::{Action as SliderAction, ControlMessage},
    },
    menu_update::ShellRequest,
    panel_layout::PanelLayout,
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
    },
};
use sottomano_toml_config::Config;

use super::{PanelSettingsGroup, PanelSettingsMessage, sqlite_panel_layout};
use crate::settings_menu::settings_group_header::{settings_group_header, settings_panel_strip};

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
    ) -> Vec<Element<'node, PanelSettingsMessage>> {
        let place = DrawPlacement::PanelItem;
        self.layer
            .pinned_views(config, clock, &self.state)
            .into_iter()
            .map(|row| row.map(PanelSettingsMessage::Appearance))
            .chain(pinned_view(
                self.float_offset.state.effective_pin(&self.state),
                || {
                    self.float_offset
                        .view(config, clock, place, (), &self.state)
                        .map(PanelSettingsMessage::FloatOffset)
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
                            SwitchRowFromParent {
                                setting: self.group_framing,
                            },
                            &self.state,
                        )
                        .map(PanelSettingsMessage::DisconnectedGroups)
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
                            SwitchRowFromParent {
                                setting: self.group_collapsing,
                            },
                            &self.state,
                        )
                        .map(PanelSettingsMessage::StayExpanded)
                },
            ))
            .collect()
    }
}

impl PanelNode for PanelSettingsGroup {
    type Message = PanelSettingsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, PanelSettingsMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => {
                settings_group_header(
                    config,
                    layout,
                    &self.name(),
                    Phosphor::Rows(Weight::Regular).into(),
                    self.state.toggles(config, MenuRowEmphasis::Plain),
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
        message: PanelSettingsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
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
            PanelSettingsMessage::DisconnectedGroups(message) => self
                .disconnected_groups
                .update(message, config, clock, &self.state)
                .map(PanelSettingsMessage::DisconnectedGroups),
            PanelSettingsMessage::StayExpanded(message) => self
                .stay_expanded
                .update(message, config, clock, &self.state)
                .map(PanelSettingsMessage::StayExpanded),
            PanelSettingsMessage::FloatOffset(SliderRowMessage::Control(control)) => {
                self.update_float_offset(control)
            }
            PanelSettingsMessage::FloatOffset(message) => self
                .float_offset
                .update(message, config, clock, &self.state)
                .map(PanelSettingsMessage::FloatOffset),
            PanelSettingsMessage::Appearance(appearance) => self
                .layer
                .update(appearance, config, clock, &self.state)
                .map(PanelSettingsMessage::Appearance),
            PanelSettingsMessage::LayoutAdopted(panel_layout) => {
                self.adopt_layout(panel_layout);
                Self::reflowed(logged_failure_task(
                    "panel layout: save".to_owned(),
                    sqlite_panel_layout::save(panel_layout),
                ))
            }
            PanelSettingsMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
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
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
