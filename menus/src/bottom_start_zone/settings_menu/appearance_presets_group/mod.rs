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
    hover_cards::hover_card_body::{
        Caption, Section, SectionBadge, SectionBody, SectionContent,
        hover_card_source_delivery::HoverCard,
    },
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
            CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
            NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
        },
    },
    panel_menus::menu_update::ShellRequest,
};

pub struct AppearancePresetRow {
    pub preset: AppearancePreset,
    pub state: IndicatorState,
}

#[derive(Clone, Copy)]
pub struct AppearancePresetFromParent {
    pub current: ShellAppearance,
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
    type FromParent<'parent> = AppearancePresetFromParent;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, AppearancePresetMessage> {
        let look = self.look(from_parent.current);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(glyph_looks(
                            self.preset.icon().into(),
                            look,
                            config.theme.font.icon_size_px,
                        ))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(status_glyph(
                self.preset.icon().into(),
                look,
                config.theme.font.icon_size_px,
            ))
            .pressed_by(self.gestures(config, from_parent))
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => status_glyph(
                self.preset.icon().into(),
                look,
                config.theme.font.icon_size_px,
            ),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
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
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<AppearancePresetMessage> {
        match message {
            AppearancePresetMessage::Pressed => NodeAction::None,
            AppearancePresetMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for AppearancePresetRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(self.preset.name())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            vec![Section {
                title: "Description",
                badge: SectionBadge::ShellBuilt,
                body: SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph(self.preset.description().into()),
                },
            }]
        };
        self.gestures(config, from_parent).hover_card(sections)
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
pub struct AppearancePresetsFromParent {
    pub current: ShellAppearance,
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
                        DrawPlacement::MenuRow(layout),
                        AppearancePresetFromParent { current },
                        &self.state,
                    )
                    .map(move |message| AppearancePresetsMessage::Preset(preset, message)),
                    &self.state,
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
    ) -> Option<HoverCard> {
        match self.presets.iter().find(|preset| preset.name() == *row) {
            Some(preset) => Some(preset.hover_card(
                config,
                clock,
                AppearancePresetFromParent { current },
                &self.state,
            )),
            None => None,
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
                        &self.state,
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
                pinned_view(row.state.effective_pin(&self.state), || {
                    row.view(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        AppearancePresetFromParent { current },
                        &self.state,
                    )
                    .map(move |message| AppearancePresetsMessage::Preset(preset, message))
                })
            })
            .collect()
    }
}

impl PanelNode for AppearancePresetsGroup {
    type Message = AppearancePresetsMessage;
    type FromParent<'parent> = AppearancePresetsFromParent;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, AppearancePresetsMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => {
                settings_group_header(
                    config,
                    layout,
                    &self.name(),
                    Phosphor::Palette(Weight::Regular).into(),
                    self.state.toggles(config, MenuRowEmphasis::Plain),
                )
            }
            DrawPlacement::PanelItem => settings_panel_strip(
                config,
                Phosphor::Palette(Weight::Regular).into(),
                &self.state,
                self.pinned_rows_view(config, clock, from_parent.current),
            ),
            DrawPlacement::Handle(_) => IconGlyph::from(Phosphor::Palette(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        }
    }

    fn update(
        &mut self,
        message: AppearancePresetsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<AppearancePresetsMessage> {
        match message {
            AppearancePresetsMessage::Preset(preset, AppearancePresetMessage::Pressed) => {
                NodeAction::Shell(ShellRequest::ApplyAppearancePreset(preset))
            }
            AppearancePresetsMessage::Preset(preset, message) => {
                let Some(row) = self.presets.iter_mut().find(|row| row.preset == preset) else {
                    return NodeAction::None;
                };
                row.update(message, config, clock, &self.state)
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
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
