use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    value_controls::{TogglePosition, radio_mark},
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
    NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
};
use sottomano_shell_themes::{
    shell_themes::ShellTheme,
    theme_overrides::{ChangedSetting, ShellOverrides},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::{Section, dictionary_table, shown_hover_card::HoverCard},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;
use sottomano_toml_config::Config;

const LOOK_RESOLUTION_NOTE: &str = "Colours come from the config file and follow dark or light \
                                    mode. The theme sets the look for the current mode. Changes \
                                    made in the other settings groups apply on top until a theme \
                                    is picked.";

pub struct ShellThemeIndicator {
    pub theme: ShellTheme,
    pub state: IndicatorState,
}

#[derive(Clone, Copy)]
pub struct ShellThemeFromParent {
    pub selected: ShellTheme,
    pub scheme: ColorMode,
    pub overrides: ShellOverrides,
}

impl ShellThemeFromParent {
    fn changed_settings(self) -> Vec<ChangedSetting> {
        self.overrides
            .changed_settings(self.selected.appearance(self.scheme))
    }
}

#[derive(Debug, Clone)]
pub enum ShellThemeMessage {
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ShellThemeMessage {
    fn from(message: NodeStateMessage) -> Self {
        ShellThemeMessage::State(message)
    }
}

fn discarded_settings_text(changed_count: usize) -> String {
    match changed_count {
        1 => "discard your 1 changed setting".to_owned(),
        _ => format!("discard your {changed_count} changed settings"),
    }
}

impl ShellThemeIndicator {
    fn look(&self, selected: ShellTheme) -> StatusLook {
        if self.theme == selected {
            StatusLook::default()
        } else {
            StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            }
        }
    }

    fn label(&self, from_parent: ShellThemeFromParent) -> String {
        let changed_count = from_parent.changed_settings().len();
        if self.theme == from_parent.selected && changed_count > 0 {
            format!("{}, {changed_count} changed", self.theme.name())
        } else {
            self.theme.name().to_owned()
        }
    }
}

impl PanelNode for ShellThemeIndicator {
    type Message = ShellThemeMessage;
    type FromParent<'parent> = ShellThemeFromParent;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ShellThemeMessage> {
        let look = self.look(from_parent.selected);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.label(from_parent))
                        .icon(glyph_looks(
                            self.theme.icon().into(),
                            StatusLook::default(),
                            config.theme.font.icon_size_px,
                        ))
                        .value(
                            radio_mark(
                                if self.theme == from_parent.selected {
                                    TogglePosition::On
                                } else {
                                    TogglePosition::Off
                                },
                                config.theme.line_widths.outlines_and_dividers,
                            )
                            .size(config.theme.font.icon_size_px),
                        )
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(status_glyph(
                self.theme.icon().into(),
                look,
                config.theme.font.icon_size_px,
            ))
            .pressed_by(self.gestures(config, from_parent))
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => status_glyph(
                self.theme.icon().into(),
                look,
                config.theme.font.icon_size_px,
            ),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, ShellThemeMessage> {
        let changed_count = from_parent.changed_settings().len();
        let press = |does: String| NodeGesture {
            gesture: MouseGesture::LeftClick,
            does: Cow::Owned(does),
            response: GestureResponse::Sends(ShellThemeMessage::Pressed),
        };
        let gestures = if self.theme != from_parent.selected && changed_count == 0 {
            vec![press(format!("switch to the {} theme", self.theme.name()))]
        } else if self.theme != from_parent.selected {
            vec![press(format!(
                "switch to the {} theme and {}",
                self.theme.name(),
                discarded_settings_text(changed_count)
            ))]
        } else if changed_count > 0 {
            vec![press(discarded_settings_text(changed_count))]
        } else {
            Vec::new()
        };
        NodeGestures { gestures }
    }

    fn update(
        &mut self,
        message: ShellThemeMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ShellThemeMessage> {
        match message {
            ShellThemeMessage::Pressed => NodeAction::None,
            ShellThemeMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for ShellThemeIndicator {
    fn name(&self) -> NodeName {
        NodeName::fixed(self.theme.name())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let changed_settings = from_parent.changed_settings();
        let changed_section = (self.theme == from_parent.selected && !changed_settings.is_empty())
            .then(|| {
                Section::shell_table(
                    "Changed settings",
                    dictionary_table(changed_settings.into_iter().map(|changed| {
                        LabeledValue::new(
                            changed.setting,
                            format!("{} (theme {})", changed.yours, changed.theme),
                        )
                    })),
                )
            });
        let sections = [Section::note("Description", self.theme.description())]
            .into_iter()
            .chain(changed_section)
            .chain([Section::note(
                "How the look is decided",
                LOOK_RESOLUTION_NOTE,
            )]);
        self.gestures(config, from_parent).hover_card(sections)
    }
}
