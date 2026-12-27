use std::borrow::Cow;

use corredo::popovers::{ControlledValue, MenuRow, MenuRowContent};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeGestures,
        NodeStateMessage, PanelItem, PanelNode,
    },
    process_usage_cells::approximate_memory_text,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_key::NodeName,
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_commands::{
    incus_instances::change_instance_state, sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    container_run_state::{ContainerRunState, RunChange},
    container_runtime_facts::ContainerMemoryUse,
    incus_instances::{
        DaemonInstance, DaemonInstanceListing, DaemonInstanceListingsSource, DaemonInstancesSource,
        InstanceDaemon, InstanceImageDescription, InstanceKind,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::virtualization_menu::row_power::{
    PowerHints, RowPower, power_change_task, power_switched,
};

fn kind_text(kind: InstanceKind) -> &'static str {
    match kind {
        InstanceKind::Container => "container",
        InstanceKind::VirtualMachine => "virtual machine",
    }
}

fn instance_glyph(kind: InstanceKind) -> IconGlyph {
    match kind {
        InstanceKind::Container => Phosphor::Package(Weight::Regular).into(),
        InstanceKind::VirtualMachine => Phosphor::DesktopTower(Weight::Regular).into(),
    }
}

fn daemon_instance_name(
    instance_daemon: InstanceDaemon,
    project_name: &str,
    instance_name: &str,
) -> String {
    let in_project = match project_name {
        "default" => instance_name.to_owned(),
        _ => format!("{instance_name} in {project_name}"),
    };
    match instance_daemon {
        InstanceDaemon::Incus => in_project,
        InstanceDaemon::Lxd => format!("{in_project} on LXD"),
    }
}

#[derive(Debug, Clone)]
pub enum IncusRecord {
    Detailed {
        instance_daemon: InstanceDaemon,
        instance: DaemonInstance,
        details: LatestSourceValue<DaemonInstancesSource>,
    },
    Listed {
        instance_daemon: InstanceDaemon,
        listing: DaemonInstanceListing,
        listings: LatestSourceValue<DaemonInstanceListingsSource>,
    },
    Unreadable {
        instance_daemon: InstanceDaemon,
        listings: LatestSourceValue<DaemonInstanceListingsSource>,
        failure_label: &'static str,
        failure_text: String,
    },
}

impl IncusRecord {
    fn listing(&self) -> Option<&DaemonInstanceListing> {
        match self {
            IncusRecord::Detailed { instance, .. } => Some(&instance.listing),
            IncusRecord::Listed { listing, .. } => Some(listing),
            IncusRecord::Unreadable { .. } => None,
        }
    }

    #[must_use]
    pub fn name(&self) -> String {
        match self {
            IncusRecord::Detailed {
                instance_daemon,
                instance: DaemonInstance { listing, .. },
                ..
            }
            | IncusRecord::Listed {
                instance_daemon,
                listing,
                ..
            } => daemon_instance_name(
                *instance_daemon,
                &listing.project_name,
                &listing.instance_name,
            ),
            IncusRecord::Unreadable {
                instance_daemon, ..
            } => instance_daemon.product_name().to_owned(),
        }
    }

    fn glyph(&self) -> IconGlyph {
        match self.listing() {
            Some(listing) => instance_glyph(listing.kind),
            None => Phosphor::Package(Weight::Regular).into(),
        }
    }

    fn look(&self) -> StatusLook {
        match self.listing() {
            Some(listing) => listing.run_state.into(),
            None => StatusLook {
                severity: Severity::Critical,
                activity: Activity::Off,
            },
        }
    }

    fn power(&self) -> RowPower<RunChange> {
        match self.listing().map(|listing| listing.run_state) {
            Some(ContainerRunState::Running) => RowPower::SwitchedOn(RunChange::Stop),
            Some(ContainerRunState::Stopped) => RowPower::SwitchedOff(RunChange::Start),
            None => RowPower::Unpowered,
        }
    }

    fn label(&self) -> Option<String> {
        match self {
            IncusRecord::Detailed { instance, .. }
                if instance.listing.run_state == ContainerRunState::Running =>
            {
                instance
                    .global_addresses
                    .first()
                    .cloned()
                    .or(match instance.memory_in_use {
                        ContainerMemoryUse::Measured(memory_in_use) => {
                            Some(approximate_memory_text(memory_in_use))
                        }
                        ContainerMemoryUse::Unaccounted => None,
                    })
            }
            IncusRecord::Detailed { instance, .. } => {
                Some(instance.listing.status_text.to_lowercase())
            }
            IncusRecord::Listed { listing, .. } => Some(listing.status_text.to_lowercase()),
            IncusRecord::Unreadable { failure_label, .. } => Some((*failure_label).to_owned()),
        }
    }

    pub(super) fn sections(&self) -> Vec<Section> {
        match self {
            IncusRecord::Detailed {
                instance_daemon,
                instance,
                details,
            } => {
                let mut detail_entries = vec![
                    LabeledValue::new("Kind", kind_text(instance.listing.kind)),
                    LabeledValue::new("Status", instance.listing.status_text.clone()),
                    LabeledValue::new("Daemon", instance_daemon.product_name()),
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
                if let InstanceImageDescription::Described(image_description) =
                    &instance.image_description
                {
                    detail_entries.push(LabeledValue::new("Image", image_description.clone()));
                }
                vec![details.titled_section("Instance", |_| {
                    SectionBody::from(dictionary_table(detail_entries))
                })]
            }
            IncusRecord::Listed {
                instance_daemon,
                listing,
                listings,
            } => vec![listings.titled_section("Instance", |_| {
                SectionBody::from(dictionary_table([
                    LabeledValue::new("Kind", kind_text(listing.kind)),
                    LabeledValue::new("Status", listing.status_text.clone()),
                    LabeledValue::new("Daemon", instance_daemon.product_name()),
                    LabeledValue::new("Project", listing.project_name.clone()),
                ]))
            })],
            IncusRecord::Unreadable {
                instance_daemon,
                failure_text,
                listings,
                ..
            } => vec![listings.titled_section("Error", |_| {
                SectionBody::from(dictionary_table([
                    LabeledValue::new("Problem", failure_text.clone()),
                    LabeledValue::new(
                        "Socket",
                        instance_daemon.socket_path().display().to_string(),
                    ),
                ]))
            })],
        }
    }
}

pub struct IncusInstanceRow {
    pub record: IncusRecord,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum IncusInstanceMessage {
    Pressed,
    PowerRefused(GuestPowerError),
    State(NodeStateMessage),
}

const INSTANCE_POWER_HINTS: PowerHints = PowerHints {
    stopping: "stop the instance",
    starting: "start the instance",
};

impl From<NodeStateMessage> for IncusInstanceMessage {
    fn from(message: NodeStateMessage) -> Self {
        IncusInstanceMessage::State(message)
    }
}

impl IncusInstanceRow {
    #[must_use]
    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, IncusInstanceMessage> {
        status_glyph(
            self.record.glyph(),
            self.record.look(),
            config.theme.font.icon_size_px,
        )
    }

    #[must_use]
    pub fn value_view<'node>(
        &self,
        config: &Config,
    ) -> ControlledValue<'node, IncusInstanceMessage> {
        let power_glyph = self.gestures(config, ()).power_glyph();
        match self.record.label() {
            Some(label) => power_switched(
                config,
                panel_text(&config.theme.font, label).into(),
                power_glyph,
            ),
            None => ControlledValue::Uncontrolled(power_glyph.view(config)),
        }
    }
}

impl PanelNode for IncusInstanceRow {
    type Message = IncusInstanceMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, IncusInstanceMessage> {
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => self
                .gestures(config, ())
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(glyph_looks(
                            self.record.glyph(),
                            self.record.look(),
                            config.theme.font.icon_size_px,
                        ))
                        .controlled_value(self.value_view(config))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config))
                .value(
                    self.value_view(config)
                        .joined(config.theme.spacing.item_gap),
                )
                .pressed_by(self.gestures(config, ()))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self
                .value_view(config)
                .joined(config.theme.spacing.item_gap),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, IncusInstanceMessage> {
        self.record
            .power()
            .gestures(INSTANCE_POWER_HINTS, IncusInstanceMessage::Pressed)
    }

    fn update(
        &mut self,
        message: IncusInstanceMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<IncusInstanceMessage> {
        match message {
            IncusInstanceMessage::Pressed => {
                let (RowPower::SwitchedOn(run_change) | RowPower::SwitchedOff(run_change)) =
                    self.record.power()
                else {
                    return NodeAction::None;
                };
                let (IncusRecord::Detailed {
                    instance_daemon,
                    instance: DaemonInstance { listing, .. },
                    ..
                }
                | IncusRecord::Listed {
                    instance_daemon,
                    listing,
                    ..
                }) = &self.record
                else {
                    return NodeAction::None;
                };
                let instance_daemon = *instance_daemon;
                let project_name = listing.project_name.clone();
                let instance_name = listing.instance_name.clone();
                NodeAction::Run(power_change_task(
                    async move {
                        change_instance_state(
                            instance_daemon,
                            &project_name,
                            &instance_name,
                            run_change,
                        )
                        .await
                    },
                    IncusInstanceMessage::PowerRefused,
                ))
            }
            IncusInstanceMessage::PowerRefused(refusal) => {
                tracing::warn!(error = %refusal, "incus instance state change refused");
                NodeAction::None
            }
            IncusInstanceMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for IncusInstanceRow {
    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.record.name()))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(self.record.sections())
    }
}
