use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildEvent, ChildState, GestureResponse, IndicatorNode, Liveness, NodeAction, NodeGestures,
        NodeValue, PowerGlyph, PressNode, PressOffer, PressStates, SectionNode,
        panel_node::PanelNode,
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
        hover_card_body::{Caption, Section, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::{
        amd_x3d_cache_preference::{X3dCachePreference, X3dCachePreferenceSource},
        cpu_topology::{CoreRole, CpuTopology},
    },
};
use sottomano_toml_config::Config;

use super::{ComputeGroup, ComputeIndicatorMessage, ComputeInput, core_grid_sections::cpu_ranges};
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
    pub state: ChildState,
    pub preference: ToggleControl<X3dCachePreferenceSource>,
    pub sections: BTreeMap<X3dCacheModeSection, SectionNode<X3dCacheMode>>,
    pub press_states: PressStates<X3dCacheMode, X3dCachePreference>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum X3dCacheModeSection {
    Preference,
    ChipletRoles,
}

fn preference_press(preference: X3dCachePreference) -> PressNode<X3dCacheMode, X3dCachePreference> {
    PressNode {
        gesture: MouseGesture::LeftClick,
        does: X3dCachePreferenceSource::press_action_text(&preference),
        respond: |_node, preference, _input, _config| GestureResponse::Switches {
            position: X3dCachePreferenceSource::switch_position(&preference),
            message: ComputeIndicatorMessage::CachePreferencePressed,
        },
    }
}

impl Default for X3dCacheMode {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            preference: ToggleControl::default(),
            sections: BTreeMap::from([
                (
                    X3dCacheModeSection::Preference,
                    SectionNode::<X3dCacheMode>::listed(
                        X3dCachePreferenceSource::NAME,
                        X3dCacheMode::preference_section,
                    ),
                ),
                (
                    X3dCacheModeSection::ChipletRoles,
                    SectionNode::<X3dCacheMode>::listed("Chiplet roles", drawn_roles_section),
                ),
            ]),
            press_states: PressStates {
                current: |node, _input| match node.preference.sample.get() {
                    Some(preference) => PressOffer::Offered(*preference),
                    None => PressOffer::Unoffered,
                },
                presses: BTreeMap::from(
                    [X3dCachePreference::Cache, X3dCachePreference::Frequency]
                        .map(|preference| (preference, vec![preference_press(preference)])),
                ),
            },
        }
    }
}

impl Display for X3dCacheMode {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(X3dCachePreferenceSource::NAME)
    }
}

impl X3dCacheMode {
    fn preference_section(
        &self,
        _input: ComputeInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> Section {
        Section::from(&self.preference)
    }
}

fn drawn_roles_section(
    _node: &X3dCacheMode,
    input: ComputeInput<'_>,
    _config: &Config,
    _clock: Clock,
) -> Section {
    input
        .readings
        .cpu_clock
        .section(|cpu_clock| chiplet_roles_section(&ChipletRoles::from(cpu_clock)))
}

impl Index<X3dCacheModeSection> for X3dCacheMode {
    type Output = SectionNode<X3dCacheMode>;

    fn index(&self, section: X3dCacheModeSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for X3dCacheMode {
    type ChildKey = X3dCacheModeSection;
    type Child = SectionNode<X3dCacheMode>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ComputeInput<'parent>;
    type Message = ComputeIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = X3dCacheModeSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ComputeGroup> for X3dCacheMode {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: ComputeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ComputeIndicatorMessage> {
        IconGlyph::from(match self.preference.sample.get() {
            Some(X3dCachePreference::Frequency) => Phosphor::Speedometer(Weight::Regular),
            Some(X3dCachePreference::Cache) | None => X3D_CACHE_PREFERENCE_GLYPH,
        })
        .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        _input: ComputeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ComputeIndicatorMessage> {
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
                control: PowerGlyph::Switch(X3dCachePreferenceSource::switch_position(preference))
                    .view(config),
            }
        })
    }

    fn update(
        &mut self,
        message: ComputeIndicatorMessage,
        _input: ComputeInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ComputeIndicatorMessage>> {
        match message {
            ComputeIndicatorMessage::CachePreference(toggle_message) => {
                self.preference.update(toggle_message, clock)
            }
            ComputeIndicatorMessage::CachePreferencePressed => {
                self.preference.press(&X3dCachePreferenceSource)
            }
            _ => return NodeAction::None,
        }
        .map(|toggled| ChildEvent::Node(ComputeIndicatorMessage::CachePreference(toggled)))
        .into()
    }

    fn subscription(
        &self,
        _input: ComputeInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<ComputeIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => {
                source_subscription(X3dCachePreferenceSource).map(|delivery| {
                    ComputeIndicatorMessage::CachePreference(ToggleMessage::Sample(delivery))
                })
            }
        }
    }

    fn gestures<'node>(
        &'node self,
        input: ComputeInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, ComputeIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
