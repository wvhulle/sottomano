use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Alignment, Element, widget::row};
use protection_status_proxy::{ManualScan, ManualScanPhase, ScheduledScan, ThreatCount};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, NodeValue,
    PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::clamav_protection::{
    lazaret_dbus_manual_scan::ManualScanSource, lazaret_dbus_scheduled_scan::ScheduledScanSource,
};
use sottomano_toml_config::{Config, severity::Severity};

pub const SCAN_PROGRESS_NAME: &str = "Scan";

#[derive(Clone, Copy)]
pub struct ScanReadings<'parent> {
    pub manual_scan: &'parent LatestSourceValue<ManualScanSource>,
    pub scheduled_scan: &'parent LatestSourceValue<ScheduledScanSource>,
}

pub struct ScanProgressIndicator {
    pub state: IndicatorState,
}

fn threat_severity(threats: ThreatCount) -> Severity {
    match u64::from(threats) {
        0 => Severity::Good,
        _ => Severity::Critical,
    }
}

fn scan_look(readings: ScanReadings) -> StatusLook {
    match NodeValue::from(readings.manual_scan) {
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
        NodeValue::Valueless => StatusLook::default(),
    }
}

fn scan_text(manual_scan: &ManualScan, readings: ScanReadings) -> String {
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

impl PanelNode for ScanProgressIndicator {
    type Message = NodeStateMessage;
    type FromParent<'parent> = ScanReadings<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: ScanReadings<'node>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(readings.manual_scan).view(config, |manual_scan| {
                panel_text(&config.theme.font, scan_text(manual_scan, readings))
                    .style(scan_look(readings).text_style())
                    .into()
            })
        }

        let look = scan_look(from_parent);
        let icon_view = move || {
            status_glyph(
                Phosphor::FileMagnifyingGlass(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view())
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![icon_view(), value_view(config, from_parent)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
            )
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for ScanProgressIndicator {
    fn name(&self) -> NodeName {
        NodeName::fixed(SCAN_PROGRESS_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([
            from_parent.manual_scan.section(manual_scan_section),
            from_parent.scheduled_scan.section(|scheduled_scan| {
                SectionBody::from(dictionary_table([LabeledValue::new(
                    "Scheduled scan",
                    match scheduled_scan {
                        ScheduledScan::Running => "running",
                        ScheduledScan::Inactive => "inactive",
                    },
                )]))
            }),
        ])
    }
}
