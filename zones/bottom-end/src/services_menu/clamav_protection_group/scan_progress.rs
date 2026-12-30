use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::Element;
use protection_status_proxy::{ManualScan, ManualScanPhase, ScheduledScan, ThreatCount};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeValue, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::protection_indicators::ProtectionIndicatorKey,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    Source,
    clamav_protection::{
        lazaret_dbus_manual_scan::ManualScanSource,
        lazaret_dbus_scheduled_scan::ScheduledScanSource,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{ClamavProtectionGroup, ProtectionInput, protection_feeds::ProtectionReadings};

fn threat_severity(threats: ThreatCount) -> Severity {
    match u64::from(threats) {
        0 => Severity::Normal,
        _ => Severity::Critical,
    }
}

fn scan_look(readings: &ProtectionReadings) -> StatusLook {
    match NodeValue::from(&readings.manual_scan) {
        NodeValue::Fresh(manual_scan) | NodeValue::Stale(manual_scan) => match manual_scan.phase {
            ManualScanPhase::Idle => match readings.scheduled_scan.get() {
                Some(ScheduledScan::Running) => StatusLook::default(),
                Some(ScheduledScan::Inactive) | None => StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
            },
            ManualScanPhase::Preparing | ManualScanPhase::FindingFiles => StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
            ManualScanPhase::Scanning => StatusLook {
                severity: match u64::from(manual_scan.threats) {
                    0 => Severity::Normal,
                    _ => Severity::Critical,
                },
                ..StatusLook::default()
            },
        },
        NodeValue::Missing(cause) => cause.status_look(),
    }
}

fn scan_text(manual_scan: &ManualScan, readings: &ProtectionReadings) -> String {
    match manual_scan.phase {
        ManualScanPhase::Idle => match readings.scheduled_scan.get() {
            Some(ScheduledScan::Running) => "scheduled scan".to_owned(),
            Some(ScheduledScan::Inactive) | None => "idle".to_owned(),
        },
        ManualScanPhase::Preparing => "preparing".to_owned(),
        ManualScanPhase::FindingFiles => {
            format!("finding files: {}", u64::from(manual_scan.planned_files))
        }
        ManualScanPhase::Scanning => format!(
            "{}/{}",
            u64::from(manual_scan.inspected_files),
            u64::from(manual_scan.planned_files)
        ),
    }
}

fn manual_scan_section(manual_scan: &ManualScan) -> SectionBody {
    SectionBody::from(dictionary_table(match manual_scan.phase {
        ManualScanPhase::Idle => vec![LabeledValue::new("Manual scan", "none running")],
        ManualScanPhase::Preparing => vec![LabeledValue::new("Manual scan", "preparing")],
        ManualScanPhase::FindingFiles => vec![
            LabeledValue::new("Manual scan", "finding files"),
            LabeledValue::new(
                "Found files",
                Quantity::count(u64::from(manual_scan.planned_files)),
            ),
        ],
        ManualScanPhase::Scanning => vec![
            LabeledValue::new("Manual scan", "scanning"),
            LabeledValue::new(
                "Inspected files",
                Quantity::count(u64::from(manual_scan.inspected_files)),
            ),
            LabeledValue::new(
                "Planned files",
                Quantity::count(u64::from(manual_scan.planned_files)),
            ),
            LabeledValue::new("Threats", Quantity::count(u64::from(manual_scan.threats)))
                .level(threat_severity(manual_scan.threats)),
        ],
    }))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScanProgressIndicatorSection {
    ManualScan,
    ScheduledScan,
}

pub struct ScanProgressIndicator {
    pub state: ChildState,
    pub sections: BTreeMap<ScanProgressIndicatorSection, SectionNode<ScanProgressIndicator>>,
}

impl Default for ScanProgressIndicator {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    ScanProgressIndicatorSection::ManualScan,
                    SectionNode::<ScanProgressIndicator>::listed(
                        ManualScanSource::NAME,
                        |_node, input, _config, _clock| {
                            input.readings.manual_scan.section(manual_scan_section)
                        },
                    ),
                ),
                (
                    ScanProgressIndicatorSection::ScheduledScan,
                    SectionNode::<ScanProgressIndicator>::listed(
                        ScheduledScanSource::NAME,
                        |_node, input, _config, _clock| {
                            input.readings.scheduled_scan.section(|scheduled_scan| {
                                SectionBody::from(dictionary_table([LabeledValue::new(
                                    "Scheduled scan",
                                    match scheduled_scan {
                                        ScheduledScan::Running => "running",
                                        ScheduledScan::Inactive => "inactive",
                                    },
                                )]))
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for ScanProgressIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        ProtectionIndicatorKey::ScanProgress.fmt(formatter)
    }
}

impl Index<ScanProgressIndicatorSection> for ScanProgressIndicator {
    type Output = SectionNode<ScanProgressIndicator>;

    fn index(&self, section: ScanProgressIndicatorSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ScanProgressIndicator {
    type ChildKey = ScanProgressIndicatorSection;
    type Child = SectionNode<ScanProgressIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ProtectionInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = ScanProgressIndicatorSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ClamavProtectionGroup> for ScanProgressIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: ProtectionInput<'_>, _clock: Clock) -> Presence {
        input.readings.presence()
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::FileMagnifyingGlass(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: ProtectionInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, Infallible> {
        status_glyph(
            self.node_glyph(),
            scan_look(input.readings),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: ProtectionInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, Infallible> {
        ControlledValue::Uncontrolled(NodeValue::from(&input.readings.manual_scan).view(
            config,
            |manual_scan| {
                panel_text(&config.theme.font, scan_text(manual_scan, input.readings))
                    .style(scan_look(input.readings).text_style())
                    .into()
            },
        ))
    }
}
