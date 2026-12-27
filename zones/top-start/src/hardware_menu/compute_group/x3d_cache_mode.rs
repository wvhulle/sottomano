use std::borrow::Cow;

use corredo::{
    popovers::{ControlledValue, MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, Liveness,
        NodeAction, NodeGesture, NodeGestures, NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
    toggle_control::{ToggleControl, ToggleMessage, ToggleableSource},
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_key::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::{
        amd_x3d_cache_preference::{X3dCachePreference, X3dCachePreferenceSource},
        cpu_clock_frequency::CpuClockSource,
        cpu_topology::{CoreRole, CpuTopology},
    },
};
use sottomano_toml_config::Config;

use super::core_grid_sections::cpu_ranges;
use crate::hardware_menu::compute_group::CpuClock;

const X3D_CACHE_PREFERENCE_GLYPH: Phosphor = Phosphor::Warehouse(Weight::Regular);

const fn favoured_role(preference: X3dCachePreference) -> CoreRole {
    match preference {
        X3dCachePreference::Cache => CoreRole::StackedCacheCores,
        X3dCachePreference::Frequency => CoreRole::HighClockCores,
    }
}

const fn suited_work(preference: X3dCachePreference) -> &'static str {
    match preference {
        X3dCachePreference::Cache => {
            "games and simulations whose working data exceeds the smaller L3"
        }
        X3dCachePreference::Frequency => {
            "lightly threaded work that fits in cache: the desktop, editors, single-threaded tools"
        }
    }
}

pub struct ChipletRoles {
    pub topology: CpuTopology,
}

impl From<&CpuClock> for ChipletRoles {
    fn from(cpu_clock: &CpuClock) -> Self {
        ChipletRoles {
            topology: cpu_clock.topology.clone(),
        }
    }
}

fn chiplet_roles_section(roles: &ChipletRoles) -> SectionBody {
    SectionBody {
        caption: Caption::Captioned(
            "New work goes first to the favoured cores while they have idle capacity; the choice \
             resets at reboot."
                .into(),
        ),
        content: SectionContent::Table(dictionary_table(
            [X3dCachePreference::Cache, X3dCachePreference::Frequency]
                .into_iter()
                .filter_map(|preference| {
                    let role = favoured_role(preference);
                    roles
                        .topology
                        .core_groups
                        .iter()
                        .find(|group| group.role == role)
                        .map(|group| {
                            LabeledValue::new(
                                role.title(),
                                format!(
                                    "{}, suits {}",
                                    cpu_ranges(group.logical_cpus()),
                                    suited_work(preference)
                                ),
                            )
                        })
                }),
        )),
    }
}

pub struct X3dCacheMode {
    pub preference: ToggleControl<X3dCachePreferenceSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum X3dCacheModeMessage {
    Toggle(ToggleMessage<X3dCachePreferenceSource>),
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for X3dCacheModeMessage {
    fn from(message: NodeStateMessage) -> Self {
        X3dCacheModeMessage::State(message)
    }
}

impl X3dCacheMode {
    fn icon_view<'node>(&self, config: &Config) -> Element<'node, X3dCacheModeMessage> {
        IconGlyph::from(match self.preference.sample.get() {
            Some(X3dCachePreference::Frequency) => Phosphor::Speedometer(Weight::Regular),
            Some(X3dCachePreference::Cache) | None => X3D_CACHE_PREFERENCE_GLYPH,
        })
        .view(config.theme.font.icon_size_px, text_color)
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        input: &'node LatestSourceValue<CpuClockSource>,
    ) -> ControlledValue<'node, X3dCacheModeMessage> {
        NodeValue::from(&self.preference.sample).controlled_view(config, |preference| {
            ControlledValue::Controlled {
                reading: panel_text(
                    &config.theme.font,
                    match preference {
                        X3dCachePreference::Cache => "cache first",
                        X3dCachePreference::Frequency => "clock first",
                    },
                )
                .into(),
                control: self.gestures(config, input).power_glyph().view(config),
            }
        })
    }
}

impl PanelNode for X3dCacheMode {
    type Message = X3dCacheModeMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<CpuClockSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, X3dCacheModeMessage> {
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .controlled_value(self.value_view(config, from_parent))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config))
                .value(
                    self.value_view(config, from_parent)
                        .joined(config.theme.spacing.item_gap),
                )
                .pressed_by(self.gestures(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self
                .value_view(config, from_parent)
                .joined(config.theme.spacing.item_gap),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, X3dCacheModeMessage> {
        let Some(preference) = self.preference.sample.get() else {
            return NodeGestures::default();
        };
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(X3dCachePreferenceSource::press_action_text(preference)),
                response: GestureResponse::Switches {
                    position: X3dCachePreferenceSource::switch_position(preference),
                    message: X3dCacheModeMessage::Pressed,
                },
            }],
        }
    }

    fn update(
        &mut self,
        message: X3dCacheModeMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<X3dCacheModeMessage> {
        match message {
            X3dCacheModeMessage::Toggle(toggle_message) => self
                .preference
                .update(toggle_message, clock)
                .map(X3dCacheModeMessage::Toggle)
                .into(),
            X3dCacheModeMessage::Pressed => self
                .preference
                .press(&X3dCachePreferenceSource)
                .map(X3dCacheModeMessage::Toggle)
                .into(),
            X3dCacheModeMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<X3dCacheModeMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(X3dCachePreferenceSource)
                .map(|delivery| X3dCacheModeMessage::Toggle(ToggleMessage::Sample(delivery))),
        }
    }
}

impl CardedNode for X3dCacheMode {
    fn name(&self) -> NodeName {
        NodeName::fixed(X3dCachePreferenceSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let cpu_clock = from_parent;
        let sections: Vec<Section> = {
            vec![
                Section::from(&self.preference),
                cpu_clock.titled_section("Chiplet roles", |cpu_clock_value| {
                    chiplet_roles_section(&ChipletRoles::from(cpu_clock_value))
                }),
            ]
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
