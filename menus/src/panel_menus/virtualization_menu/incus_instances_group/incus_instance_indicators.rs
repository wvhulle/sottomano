use std::borrow::Cow;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    container_run_state::{ContainerRunState, RunChange},
    container_runtime_facts::ContainerMemoryUse,
    incus_instances::{
        DaemonInstance, DaemonInstanceListing, InstanceDaemon, InstanceImageDescription,
        InstanceKind,
    },
    podman_container_engine::libpod_running_containers::EngineReadError,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::IncusInstancesInteraction;
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode, Press},
        process_usage_cells::approximate_memory_text,
        toggle_control::SwitchPosition,
    },
    panel_menus::{
        menu_routing::PanelMenusMessage,
        virtualization_menu::engine_containers::engine_failure_label,
    },
};

const START_HINT: &str = "start the instance";
const STOP_HINT: &str = "stop the instance";

fn kind_text(kind: InstanceKind) -> &'static str {
    match kind {
        InstanceKind::Container => "container",
        InstanceKind::VirtualMachine => "virtual machine",
    }
}

fn instance_icon(kind: InstanceKind) -> IconGlyph {
    match kind {
        InstanceKind::Container => Phosphor::Package(Weight::Regular).into(),
        InstanceKind::VirtualMachine => Phosphor::DesktopTower(Weight::Regular).into(),
    }
}

fn daemon_instance_name(
    instance_daemon: InstanceDaemon,
    project_name: &str,
    instance_name: &str,
) -> Cow<'static, str> {
    let in_project = match project_name {
        "default" => instance_name.to_owned(),
        _ => format!("{instance_name} in {project_name}"),
    };
    match instance_daemon {
        InstanceDaemon::Incus => in_project.into(),
        InstanceDaemon::Lxd => format!("{in_project} on LXD").into(),
    }
}

pub(super) struct IncusInstanceIndicator<'view> {
    pub(super) instance_daemon: InstanceDaemon,
    pub(super) instance: &'view DaemonInstance,
}

impl IncusInstanceIndicator<'_> {
    pub(super) fn hover_card(&self) -> Vec<Section> {
        let instance = self.instance;
        let mut detail_entries = vec![
            LabeledValue::new("Kind", kind_text(instance.listing.kind)),
            LabeledValue::new("Status", instance.listing.status_text.clone()),
            LabeledValue::new("Daemon", self.instance_daemon.product_name()),
            LabeledValue::new("Project", instance.listing.project_name.clone()),
        ];
        if let ContainerMemoryUse::Measured(memory_in_use) = instance.memory_in_use {
            detail_entries.push(LabeledValue::new(
                "Memory use",
                approximate_memory_text(memory_in_use),
            ));
        }
        detail_entries.extend(
            instance
                .global_addresses
                .iter()
                .map(|global_address| LabeledValue::new("Address", global_address.clone())),
        );
        if let InstanceImageDescription::Described(image_description) = &instance.image_description
        {
            detail_entries.push(LabeledValue::new("Image", image_description.clone()));
        }
        vec![Section::new("Instance", dictionary_table(detail_entries))]
    }
}

pub(super) struct IncusInstanceListingIndicator<'view> {
    pub(super) instance_daemon: InstanceDaemon,
    pub(super) listing: &'view DaemonInstanceListing,
}

impl IncusInstanceListingIndicator<'_> {
    pub(super) fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Instance",
            dictionary_table([
                LabeledValue::new("Kind", kind_text(self.listing.kind)),
                LabeledValue::new("Status", self.listing.status_text.clone()),
                LabeledValue::new("Daemon", self.instance_daemon.product_name()),
                LabeledValue::new("Project", self.listing.project_name.clone()),
            ]),
        )]
    }
}

pub(super) struct UnreadableDaemonIndicator<'view> {
    pub(super) instance_daemon: InstanceDaemon,
    pub(super) read_failure: &'view EngineReadError,
}

impl UnreadableDaemonIndicator<'_> {
    pub(super) fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Error",
            dictionary_table([
                LabeledValue::new("Problem", self.read_failure.to_string()),
                LabeledValue::new(
                    "Socket",
                    self.instance_daemon.socket_path().display().to_string(),
                ),
            ]),
        )]
    }
}

impl<'model> PanelNode<'model> for IncusInstanceIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(daemon_instance_name(
            self.instance_daemon,
            &self.instance.listing.project_name,
            &self.instance.listing.instance_name,
        ))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = instance_icon(self.instance.listing.kind);
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let status_look: StatusLook = self.instance.listing.run_state.into();
        status_look
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for IncusInstanceIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let label =
            if self.instance.listing.run_state == ContainerRunState::Stopped {
                Some(self.instance.listing.status_text.to_lowercase())
            } else {
                self.instance.global_addresses.first().cloned().or(
                    match self.instance.memory_in_use {
                        ContainerMemoryUse::Measured(memory_in_use) => {
                            Some(approximate_memory_text(memory_in_use))
                        }
                        ContainerMemoryUse::Unaccounted => None,
                    },
                )
            };
        IndicatorReadout {
            label: label.map_or(ReadoutLabel::Unlabeled, ReadoutLabel::Labeled),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}

impl<'model> PanelNode<'model> for IncusInstanceListingIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(daemon_instance_name(
            self.instance_daemon,
            &self.listing.project_name,
            &self.listing.instance_name,
        ))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = instance_icon(self.listing.kind);
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let status_look: StatusLook = self.listing.run_state.into();
        status_look
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for IncusInstanceListingIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(self.listing.status_text.to_lowercase()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}

impl<'model> PanelNode<'model> for UnreadableDaemonIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from(self.instance_daemon.product_name()))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Package(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        StatusLook {
            severity: Severity::Critical,
            activity: Activity::Off,
        }
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for UnreadableDaemonIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(engine_failure_label(self.read_failure).to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}

pub(super) fn instance_power_press<'model>(
    instance_daemon: InstanceDaemon,
    listing: &DaemonInstanceListing,
) -> Press<'model, IncusInstancesInteraction> {
    let interaction = |run_change| IncusInstancesInteraction::ChangeState {
        instance_daemon,
        project_name: listing.project_name.clone(),
        instance_name: listing.instance_name.clone(),
        run_change,
    };
    match listing.run_state {
        ContainerRunState::Running => Press::Switches {
            position: SwitchPosition::On,
            does: STOP_HINT,
            interaction: interaction(RunChange::Stop),
        },
        ContainerRunState::Stopped => Press::Switches {
            position: SwitchPosition::Off,
            does: START_HINT,
            interaction: interaction(RunChange::Start),
        },
    }
}
