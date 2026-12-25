use std::path::PathBuf;

use chrono::{DateTime, Utc};
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use protection_status_proxy::OpenDetection;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        CardedNode, DrawPlacement, GroupState, NodeAction, NodeStateMessage, NodeValue, PanelItem,
        PanelNode, ToastingState,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    notification_toasts::{
        ongoing_toast::{SeverityToast, ToastBody},
        toast_body::definition_list,
    },
    shell_theme::{
        alert_recovery::ShownLook, engaged_looks::status_glyph, menu_row_metrics::menu_metrics,
        status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    clamav_protection::lazaret_dbus_open_detections::{OpenDetections, OpenDetectionsSource},
};
use sottomano_toml_config::{Config, severity::Severity};

pub struct UnresolvedDetectionCount {
    pub state: ToastingState,
}

fn detections_severity(open_detections: &OpenDetections) -> Severity {
    match open_detections.detections.len() {
        0 => Severity::Normal,
        _ => Severity::Critical,
    }
}

pub(super) fn detections_look(
    open_detections: &LatestSourceValue<OpenDetectionsSource>,
) -> StatusLook {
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

pub(super) fn detections_alert(open_detections: &OpenDetections) -> NodeAlert<NodeStateMessage> {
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

impl PanelNode for UnresolvedDetectionCount {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<OpenDetectionsSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            open_detections: &'node LatestSourceValue<OpenDetectionsSource>,
            look: ShownLook,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(open_detections).view(config, move |detections| {
                panel_figures(&config.theme.font, detections.detections.len().to_string())
                    .style(look.text_style())
                    .into()
            })
        }

        let look = self
            .state
            .indicator
            .recovery
            .shown_look(detections_look(from_parent), clock);
        let icon_view = move || {
            status_glyph(
                Phosphor::Virus(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view())
                    .value(value_view(config, from_parent, look))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(badged(
                config,
                icon_view(),
                UnresolvedDetectionCount::badge(from_parent),
                look,
            ))
            .view(&self.state.indicator, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent, look),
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

impl CardedNode for UnresolvedDetectionCount {
    fn name(&self) -> NodeName {
        NodeName::fixed(OpenDetectionsSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([
            from_parent.section(|detections| {
                SectionBody::from(dictionary_table([LabeledValue::new(
                    "Unresolved",
                    Quantity::count(detections.detections.len()),
                )
                .level(detections_severity(detections))]))
            }),
            from_parent.titled_section("Latest detection", latest_detection_section),
        ])
    }
}
