use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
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

use super::{ComputeGroup, ComputeInteraction, ComputeMessage, core_grid_sections::topology_facts};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode, Press, Refresh},
    toggle_control::{SwitchPosition, ToggleControl, ToggleableSource},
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

pub struct X3dCacheMode<'model> {
    pub compute: &'model ComputeGroup,
}

impl<'model> PanelNode<'model> for X3dCacheMode<'model> {
    type Message = ComputeMessage;
    type Interaction = ComputeInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(X3dCachePreference::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(match self.compute.x3d_cache_preference.sample.get() {
            Some(X3dCachePreference::Frequency) => Phosphor::Speedometer(Weight::Regular).into(),
            Some(X3dCachePreference::Cache) | None => X3D_CACHE_PREFERENCE_GLYPH.into(),
        })
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let compute = self.compute;
        compute
            .x3d_cache_preference
            .hover_card()
            .into_iter()
            .chain(compute.cpu_clock.sections_described_by(|cpu_clock| {
                ChipletRoles {
                    topology: &cpu_clock.topology,
                }
                .sections()
            }))
            .collect()
    }
}

impl<'model> Indicator<'model> for X3dCacheMode<'model> {
    type Reading = X3dCachePreference;

    fn reading(&self) -> Held<'model, X3dCachePreference> {
        Held::from(&self.compute.x3d_cache_preference.sample)
    }

    fn readout(
        &self,
        preference: &'model X3dCachePreference,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(
                match preference {
                    X3dCachePreference::Cache => "cache first",
                    X3dCachePreference::Frequency => "clock first",
                }
                .to_owned(),
            ),
            ..IndicatorReadout::default()
        }
    }

    fn pressed(
        &self,
        preference: &'model X3dCachePreference,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, ComputeInteraction> {
        match gesture {
            MouseGesture::LeftClick => Press::Switches {
                position: preference.switch_position(),
                does: preference.press_action_text(),
                interaction: ComputeInteraction::X3dCachePreferencePressed,
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<ComputeMessage, ComputeInteraction> {
        Refresh::Fetch(
            ToggleControl::<X3dCachePreference>::refresh(())
                .map(ComputeMessage::X3dCachePreference),
        )
    }
}
