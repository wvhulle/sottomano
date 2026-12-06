use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Section, SectionTitle, dictionary_table, hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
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

use super::{
    ComputeGroup, ComputeGroupNode, ComputeInteraction, ComputeSource,
    core_grid_sections::topology_facts,
};
use crate::group_indicators::{
    group_indicator::{GroupIndicator, IndicatorRefresh},
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::GroupEvent,
    panel_node::{Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    toggle_control::{SwitchPosition, ToggleableSource},
};

const X3D_CACHE_PREFERENCE_GLYPH: Phosphor = Phosphor::Warehouse(Weight::Regular);

pub(crate) fn x3d_cache_preference_indicator(
    preference: &X3dCachePreference,
) -> GroupIndicator<'_> {
    let glyph = match preference {
        X3dCachePreference::Cache => Phosphor::Warehouse(Weight::Regular).into(),
        X3dCachePreference::Frequency => Phosphor::Speedometer(Weight::Regular).into(),
    };
    let label = match preference {
        X3dCachePreference::Cache => "cache first",
        X3dCachePreference::Frequency => "clock first",
    };
    GroupIndicator::glyph_only(X3dCachePreference::NAME, glyph)
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(label.to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(|_| Vec::new()))
}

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

pub struct ChipletRoles<'snapshot> {
    pub topology: &'snapshot CpuTopology,
}

impl ChipletRoles<'_> {
    pub fn sections(&self) -> Vec<Section> {
        vec![
            self.chiplet_section(
                X3dCachePreference::Cache,
                SectionTitle::captioned(
                    CoreRole::StackedCacheCores.title(),
                    "New work goes first to the favoured cores while they have idle capacity; the \
                     choice resets at reboot.",
                ),
            ),
            self.chiplet_section(
                X3dCachePreference::Frequency,
                CoreRole::HighClockCores.title(),
            ),
        ]
    }

    fn chiplet_section(
        &self,
        preference: X3dCachePreference,
        title: impl Into<SectionTitle>,
    ) -> Section {
        let role = favoured_role(preference);
        Section::new(
            title,
            dictionary_table(
                self.topology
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

impl ComputeGroup {
    pub(super) fn x3d_cache_preference_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.x3d_cache_preference
            .sample
            .indicator_rows(
                |held_snapshot| {
                    x3d_cache_preference_indicator(held_snapshot)
                        .on_switch_press(
                            held_snapshot.switch_position(),
                            held_snapshot.press_action_text(),
                            ComputeInteraction::X3dCachePreferencePressed,
                        )
                        .when_shown()
                },
                X3D_CACHE_PREFERENCE_GLYPH.into(),
            )
            .into_iter()
            .map(|preference_row| self.wired_x3d_cache_preference_indicator(preference_row))
            .collect()
    }

    fn wired_x3d_cache_preference_indicator<'view>(
        &'view self,
        preference_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        preference_indicator
            .with_hover_card(Box::new(move |_| self.x3d_cache_preference_card()))
            .refreshed_by(ComputeInteraction::Refresh(
                ComputeSource::X3dCachePreference,
            ))
    }

    fn x3d_cache_preference_card(&self) -> Vec<Section> {
        let mut sections = self.x3d_cache_preference.hover_card();
        sections.extend(self.cpu_clock.sections_described_by(|cpu_clock| {
            ChipletRoles {
                topology: &cpu_clock.topology,
            }
            .sections()
        }));
        sections
    }
}

pub struct X3dCachePreferenceRow<'model> {
    pub group: ComputeGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for X3dCachePreferenceRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
