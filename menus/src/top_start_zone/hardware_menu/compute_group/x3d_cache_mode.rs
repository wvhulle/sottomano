use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::{Alignment, Element, Subscription, widget::row};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_commands::cpu_memory_compute::amd_x3d_mode_writes::write_x3d_cache_preference;
use sottomano_system_readings::{
    DerivedSource, SnapshotSource,
    cpu_memory_compute::{
        amd_x3d_cache_preference::X3dCachePreference,
        cpu_topology::{CoreRole, CpuTopology},
    },
    system_protocol_clients::sysfs_attribute_reads::FileReadError,
};
use sottomano_toml_config::Config;

use super::{ComputeReadings, core_grid_sections::cpu_ranges};
use crate::{
    group_indicators::{
        node_tree::{
            CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, Liveness,
            NodeAction, NodeGesture, NodeGestures, NodeStateMessage, NodeValue, PanelItem,
            PanelNode,
        },
        toggle_control::{SwitchPosition, ToggleControl, ToggleMessage, ToggleableSource},
    },
    top_start_zone::hardware_menu::compute_group::CpuClock,
};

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

impl DerivedSource for ChipletRoles {
    type Base = CpuClock;

    const NAME: &'static str = "Chiplet roles";

    fn derive(cpu_clock: &CpuClock) -> Self {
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

impl ToggleableSource for X3dCachePreference {
    fn toggled_value(&self) -> Self {
        self.other()
    }

    fn apply_toggle(&self) -> impl Future<Output = Result<(), FileReadError>> + Send + 'static {
        let wanted_preference = self.other();
        async move { write_x3d_cache_preference(wanted_preference) }
    }

    fn switch_position(&self) -> SwitchPosition {
        match self {
            X3dCachePreference::Cache => SwitchPosition::On,
            X3dCachePreference::Frequency => SwitchPosition::Off,
        }
    }

    fn press_action_text(&self) -> &'static str {
        match self {
            X3dCachePreference::Cache => "favour the high-clock cores instead",
            X3dCachePreference::Frequency => "favour the stacked-cache cores instead",
        }
    }
}

pub struct X3dCacheMode {
    pub preference: ToggleControl<X3dCachePreference>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum X3dCacheModeMessage {
    Toggle(ToggleMessage<X3dCachePreference>),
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
        input: &'node ComputeReadings,
    ) -> Element<'node, X3dCacheModeMessage> {
        NodeValue::from(&self.preference.sample).view(config, |preference| {
            row![
                panel_text(
                    &config.theme.font,
                    match preference {
                        X3dCachePreference::Cache => "cache first",
                        X3dCachePreference::Frequency => "clock first",
                    },
                ),
                self.gestures(config, input).power_glyph().view(config),
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into()
        })
    }
}

impl PanelNode for X3dCacheMode {
    type Message = X3dCacheModeMessage;
    type FromParent<'parent> = &'parent ComputeReadings;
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
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(self.value_view(config, from_parent))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, from_parent))
                .pressed_by(self.gestures(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent),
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
                does: Cow::Borrowed(preference.press_action_text()),
                response: GestureResponse::Switches {
                    position: preference.switch_position(),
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
                .press()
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
            Liveness::Open | Liveness::Shown => snapshot_subscription::<X3dCachePreference>(())
                .map(|delivery| X3dCacheModeMessage::Toggle(ToggleMessage::Sample(delivery))),
        }
    }
}

impl CardedNode for X3dCacheMode {
    fn name(&self) -> NodeName {
        NodeName::fixed(X3dCachePreference::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let readings = from_parent;
        let sections: Vec<Section> = {
            vec![
                Section::from(&self.preference),
                readings.cpu_clock.derived_section(chiplet_roles_section),
            ]
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
