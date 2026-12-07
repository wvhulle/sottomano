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
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_commands::cpu_memory_compute::amd_x3d_mode_writes::write_x3d_cache_preference;
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::{
        amd_x3d_cache_preference::X3dCachePreference,
        cpu_topology::{CoreRole, CpuTopology},
    },
    system_protocol_clients::sysfs_attribute_reads::FileReadError,
};
use sottomano_toml_config::Config;

use super::{ComputeReadings, core_grid_sections::topology_facts};
use crate::group_indicators::{
    node_tree::{
        GestureResponse, HoverCarded, IndicatorState, Liveness, NodeAction, NodeCard, NodeGesture,
        NodeGestures, NodePlace, NodeStateMessage, NodeValue, PanelItem, PanelNode, PlacedReading,
    },
    toggle_control::{SwitchPosition, ToggleControl, ToggleMessage, ToggleableSource},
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

fn chiplet_section(
    topology: &CpuTopology,
    preference: X3dCachePreference,
    title: impl Into<SectionTitle>,
) -> Section {
    let role = favoured_role(preference);
    Section::new(
        title,
        dictionary_table(
            topology
                .core_groups
                .iter()
                .find(|group| group.role == role)
                .map(topology_facts)
                .into_iter()
                .flatten()
                .chain([LabeledValue::new("Suits", suited_work(preference))]),
        ),
    )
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
        input: PlacedReading<'node, ComputeReadings>,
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
    type Input<'input> = PlacedReading<'input, ComputeReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, ComputeReadings>,
    ) -> Element<'node, X3dCacheModeMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, input)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(self.value_view(config, input))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, input))
                .pressed_by(self.gestures(config, input))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _input: PlacedReading<'node, ComputeReadings>,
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
            X3dCacheModeMessage::State(message) => self.state.update(message),
        }
    }

    fn subscription(&self, _config: &Config) -> Subscription<X3dCacheModeMessage> {
        match self.state.liveness() {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Pinned | Liveness::Watched => {
                snapshot_subscription::<X3dCachePreference>(())
                    .map(|delivery| X3dCacheModeMessage::Toggle(ToggleMessage::Sample(delivery)))
            }
        }
    }
}

impl HoverCarded for X3dCacheMode {
    type CardInput<'input> = PlacedReading<'input, ComputeReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(X3dCachePreference::NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = {
            let chiplet_roles = readings.cpu_clock.sections_described_by(|cpu_clock| {
                vec![
                    chiplet_section(
                        &cpu_clock.topology,
                        X3dCachePreference::Cache,
                        SectionTitle::captioned(
                            CoreRole::StackedCacheCores.title(),
                            "New work goes first to the favoured cores while they have idle \
                             capacity; the choice resets at reboot.",
                        ),
                    ),
                    chiplet_section(
                        &cpu_clock.topology,
                        X3dCachePreference::Frequency,
                        CoreRole::HighClockCores.title(),
                    ),
                ]
            });
            self.preference
                .hover_card()
                .into_iter()
                .chain(chiplet_roles)
                .collect()
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
