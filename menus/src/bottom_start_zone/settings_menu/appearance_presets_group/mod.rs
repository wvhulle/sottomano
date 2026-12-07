use std::borrow::Cow;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{Section, SectionWidget},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        shell_layer_appearance::LookComparison,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_toml_config::Config;

use crate::{
    bottom_start_zone::settings_menu::{
        appearance_presets::{AppearancePreset, ShellAppearance},
        settings_group_header::{pinned_view, settings_group_header, settings_panel_strip},
    },
    group_indicators::{
        indicator_controls::IndicatorPinning,
        node_tree::{
            GestureResponse, GroupState, HoverCarded, IndicatorState, NodeAction, NodeCard,
            NodeGesture, NodeGestures, NodePlace, NodeStateMessage, PanelItem, PanelNode,
        },
    },
    panel_menus::menu_update::ShellRequest,
};

pub struct AppearancePresetRow {
    pub preset: AppearancePreset,
    pub state: IndicatorState,
}

#[derive(Clone, Copy)]
pub struct AppearancePresetInput {
    pub current: ShellAppearance,
    pub place: NodePlace,
}

#[derive(Debug, Clone)]
pub enum AppearancePresetMessage {
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for AppearancePresetMessage {
    fn from(message: NodeStateMessage) -> Self {
        AppearancePresetMessage::State(message)
    }
}

impl AppearancePresetRow {
    fn look(&self, current: ShellAppearance) -> StatusLook {
        match self.preset.applied_to(current).look_comparison(&current) {
            LookComparison::Matching => StatusLook::default(),
            LookComparison::Differing => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }
}

impl PanelNode for AppearancePresetRow {
    type Message = AppearancePresetMessage;
    type Input<'input> = AppearancePresetInput;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: AppearancePresetInput,
    ) -> Element<'node, AppearancePresetMessage> {
        let look = self.look(input.current);
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, input)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(glyph_looks(
                            self.preset.icon().into(),
                            look,
                            config.theme.font.icon_size_px,
                        ))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(status_glyph(
                self.preset.icon().into(),
                look,
                config.theme.font.icon_size_px,
            ))
            .pressed_by(self.gestures(config, input))
            .view(&self.state, config),
            NodePlace::Handle(_) => status_glyph(
                self.preset.icon().into(),
                look,
                config.theme.font.icon_size_px,
            ),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _input: AppearancePresetInput,
    ) -> NodeGestures<'node, AppearancePresetMessage> {
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(self.preset.press_does()),
                response: GestureResponse::Sends(AppearancePresetMessage::Pressed),
            }],
        }
    }

    fn update(
        &mut self,
        message: AppearancePresetMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<AppearancePresetMessage> {
        match message {
            AppearancePresetMessage::Pressed => NodeAction::None,
            AppearancePresetMessage::State(message) => self.state.update(message),
        }
    }
}

impl HoverCarded for AppearancePresetRow {
    type CardInput<'input> = AppearancePresetInput;

    fn name(&self) -> NodeName {
        NodeName::fixed(self.preset.name())
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let sections = {
            vec![Section::new(
                "Description",
                SectionWidget::paragraph(self.preset.description()),
            )]
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}

#[derive(Debug, Clone)]
pub enum AppearancePresetsMessage {
    Preset(AppearancePreset, AppearancePresetMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for AppearancePresetsMessage {
    fn from(message: NodeStateMessage) -> Self {
        AppearancePresetsMessage::State(message)
    }
}

#[derive(Clone, Copy)]
pub struct AppearancePresetsInput {
    pub current: ShellAppearance,
    pub place: NodePlace,
}

pub struct AppearancePresetsGroup {
    pub presets: Vec<AppearancePresetRow>,
    pub state: GroupState,
}

impl Default for AppearancePresetsGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::AppearancePresets,
        ));
        Self {
            presets: AppearancePreset::ALL
                .into_iter()
                .map(|preset| AppearancePresetRow {
                    preset,
                    state: IndicatorState {
                        pinning: IndicatorPinning::Unpinnable,
                        ..IndicatorState::from(state.row_key(NodeName::fixed(preset.name())))
                    },
                })
                .collect(),
            state,
        }
    }
}

impl AppearancePresetsGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::AppearancePresets.title())
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        current: ShellAppearance,
    ) -> Vec<MenuItem<'node, AppearancePresetsMessage>> {
        self.presets
            .iter()
            .map(|row| {
                let preset = row.preset;
                row.state.menu_item(
                    row.view(
                        config,
                        clock,
                        AppearancePresetInput {
                            current,
                            place: NodePlace::MenuRow(layout),
                        },
                    )
                    .map(move |message| AppearancePresetsMessage::Preset(preset, message)),
                )
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        current: ShellAppearance,
        clock: Clock,
    ) -> NodeCard {
        match self.presets.iter().find(|preset| preset.name() == *row) {
            Some(preset) => preset.card(
                config,
                clock,
                AppearancePresetInput {
                    current,
                    place: NodePlace::PanelItem,
                },
            ),
            None => NodeCard::default(),
        }
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AppearancePresetsMessage> {
        NodeAction::Batch(
            self.presets
                .iter_mut()
                .map(|row| {
                    let preset = row.preset;
                    row.update(
                        AppearancePresetMessage::State(message.clone()),
                        config,
                        clock,
                    )
                    .map(move |message| AppearancePresetsMessage::Preset(preset, message))
                })
                .collect(),
        )
    }
}

impl AppearancePresetsGroup {
    fn pinned_rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        current: ShellAppearance,
    ) -> Vec<Element<'node, AppearancePresetsMessage>> {
        self.presets
            .iter()
            .flat_map(|row| {
                let preset = row.preset;
                pinned_view(row.state.effective_pin(), || {
                    row.view(
                        config,
                        clock,
                        AppearancePresetInput {
                            current,
                            place: NodePlace::PanelItem,
                        },
                    )
                    .map(move |message| AppearancePresetsMessage::Preset(preset, message))
                })
            })
            .collect()
    }
}

impl PanelNode for AppearancePresetsGroup {
    type Message = AppearancePresetsMessage;
    type Input<'input> = AppearancePresetsInput;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: AppearancePresetsInput,
    ) -> Element<'node, AppearancePresetsMessage> {
        match input.place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => settings_group_header(
                config,
                layout,
                &self.name(),
                Phosphor::Palette(Weight::Regular).into(),
                self.state.toggles(config, MenuRowEmphasis::Plain),
            ),
            NodePlace::PanelItem => settings_panel_strip(
                config,
                Phosphor::Palette(Weight::Regular).into(),
                &self.state,
                self.pinned_rows_view(config, clock, input.current),
            ),
            NodePlace::Handle(_) => IconGlyph::from(Phosphor::Palette(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        }
    }

    fn update(
        &mut self,
        message: AppearancePresetsMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AppearancePresetsMessage> {
        match message {
            AppearancePresetsMessage::Preset(preset, AppearancePresetMessage::Pressed) => {
                NodeAction::Shell(ShellRequest::ApplyAppearancePreset(preset))
            }
            AppearancePresetsMessage::Preset(preset, message) => {
                let Some(row) = self.presets.iter_mut().find(|row| row.preset == preset) else {
                    return NodeAction::None;
                };
                row.update(message, config, clock)
                    .map(move |message| AppearancePresetsMessage::Preset(preset, message))
            }
            AppearancePresetsMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            AppearancePresetsMessage::State(message) => {
                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.forward_to_rows(&inherit, config, clock)])
            }
        }
    }
}
