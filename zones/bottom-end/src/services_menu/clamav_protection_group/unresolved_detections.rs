use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    path::PathBuf,
};

use chrono::{DateTime, Utc};
use corredo::popovers::ControlledValue;
use iced::Element;
use protection_status_proxy::OpenDetection;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, NodeAction, NodeValue, Presence, SectionNode,
        panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_keys::protection_indicators::ProtectionIndicatorKey,
    localized_text::localized_quantities::Quantity,
    notification_toasts::{
        ongoing_toast::{SeverityToast, ToastBody},
        toast_body::definition_list,
    },
    shell_theme::{
        engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    clamav_protection::lazaret_dbus_open_detections::{OpenDetections, OpenDetectionsSource},
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{ClamavProtectionGroup, ProtectionInput};

fn detections_severity(open_detections: &OpenDetections) -> Severity {
    match open_detections.detections.len() {
        0 => Severity::Normal,
        _ => Severity::Critical,
    }
}

fn detections_look(open_detections: &LatestSourceValue<OpenDetectionsSource>) -> StatusLook {
    match NodeValue::from(open_detections) {
        NodeValue::Fresh(detections) | NodeValue::Stale(detections) => StatusLook {
            severity: detections_severity(detections),
            ..StatusLook::default()
        },
        NodeValue::Missing(cause) => cause.status_look(),
    }
}

fn latest_detection(open_detections: &OpenDetections) -> Option<&OpenDetection> {
    open_detections
        .detections
        .iter()
        .max_by_key(|open_detection| open_detection.last_seen)
}

fn detections_alert(open_detections: &OpenDetections) -> NodeAlert<ChildEvent<Infallible>> {
    let toast_body = match latest_detection(open_detections) {
        Some(latest_detection) => ToastBody::from(definition_list([
            ("Signature", latest_detection.signature.to_string()),
            (
                "File",
                PathBuf::from(latest_detection.file.clone())
                    .display()
                    .to_string(),
            ),
        ])),
        None => ToastBody::Bodiless,
    };
    NodeAlert::new(
        detections_severity(open_detections),
        SeverityToast::new(Severity::Critical, "Malware detected").with_body(toast_body),
    )
}

fn latest_detection_section(open_detections: &OpenDetections) -> SectionBody {
    let Some(latest_detection) = latest_detection(open_detections) else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("nothing detected".into()),
        };
    };
    SectionBody::from(dictionary_table([
        LabeledValue::new("Signature", latest_detection.signature.to_string())
            .level(Severity::Critical),
        LabeledValue::new(
            "File",
            ValueCell::Path(PathBuf::from(latest_detection.file.clone())),
        ),
        LabeledValue::new(
            "Last seen",
            ValueCell::RelativeMoment(DateTime::<Utc>::from(latest_detection.last_seen)),
        ),
    ]))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UnresolvedDetectionCountSection {
    Unresolved,
    LatestDetection,
}

pub struct UnresolvedDetectionCount {
    pub state: ChildState,
    pub sections: BTreeMap<UnresolvedDetectionCountSection, SectionNode<UnresolvedDetectionCount>>,
}

impl Default for UnresolvedDetectionCount {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    UnresolvedDetectionCountSection::Unresolved,
                    SectionNode::<UnresolvedDetectionCount>::listed(
                        OpenDetectionsSource::NAME,
                        |_node, input, _config, _clock| {
                            input.readings.detections.section(|detections| {
                                SectionBody::from(dictionary_table([LabeledValue::new(
                                    "Unresolved",
                                    Quantity::count(detections.detections.len()),
                                )
                                .level(detections_severity(detections))]))
                            })
                        },
                    ),
                ),
                (
                    UnresolvedDetectionCountSection::LatestDetection,
                    SectionNode::<UnresolvedDetectionCount>::listed(
                        "Latest detection",
                        |_node, input, _config, _clock| {
                            input
                                .readings
                                .detections
                                .titled_section("Latest detection", latest_detection_section)
                        },
                    ),
                ),
            ]),
        }
    }
}

impl UnresolvedDetectionCount {
    #[must_use]
    pub fn badge(open_detections: &LatestSourceValue<OpenDetectionsSource>) -> ReadoutBadge {
        match open_detections
            .get()
            .map_or(0, |detections| detections.detections.len())
        {
            0 => ReadoutBadge::Unbadged,
            detection_count => ReadoutBadge::Counted(detection_count),
        }
    }
}

impl Display for UnresolvedDetectionCount {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        ProtectionIndicatorKey::UnresolvedDetections.fmt(formatter)
    }
}

impl Index<UnresolvedDetectionCountSection> for UnresolvedDetectionCount {
    type Output = SectionNode<UnresolvedDetectionCount>;

    fn index(&self, section: UnresolvedDetectionCountSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for UnresolvedDetectionCount {
    type ChildKey = UnresolvedDetectionCountSection;
    type Child = SectionNode<UnresolvedDetectionCount>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ProtectionInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = UnresolvedDetectionCountSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ClamavProtectionGroup> for UnresolvedDetectionCount {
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
        Phosphor::Virus(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: ProtectionInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Infallible> {
        status_glyph(
            self.node_glyph(),
            self.state
                .indicator()
                .recovery
                .shown_look(detections_look(&input.readings.detections), clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: ProtectionInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, Infallible> {
        let look = self
            .state
            .indicator()
            .recovery
            .shown_look(detections_look(&input.readings.detections), clock);
        ControlledValue::Uncontrolled(NodeValue::from(&input.readings.detections).view(
            config,
            move |detections| {
                panel_figures(&config.theme.font, detections.detections.len().to_string())
                    .style(look.text_style())
                    .into()
            },
        ))
    }

    fn pinned_view<'node>(
        &'node self,
        input: ProtectionInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Infallible> {
        badged(
            config,
            self.icon(input, config, clock),
            UnresolvedDetectionCount::badge(&input.readings.detections),
            self.state
                .indicator()
                .recovery
                .shown_look(detections_look(&input.readings.detections), clock),
        )
    }

    fn reading_changed(
        &mut self,
        input: ProtectionInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<Infallible>> {
        match input.readings.detections.get() {
            Some(open_detections) => self.state.raised(
                detections_alert(open_detections),
                self.to_string(),
                config,
                clock,
                input.group_state,
            ),
            None => NodeAction::None,
        }
    }
}
