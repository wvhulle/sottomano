use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use protection_status_proxy::LatestDetection;
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode,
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
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source, clamav_protection::lazaret_dbus_unresolved_detections::UnresolvedDetections,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::protection_reading_row::UnixMoment;

#[derive(Clone, Copy)]
pub struct DetectionReadings<'parent> {
    pub unresolved: &'parent LatestSourceValue<UnresolvedDetections>,
    pub latest_detection: &'parent LatestSourceValue<LatestDetection>,
}

pub struct UnresolvedDetectionCount {
    pub state: IndicatorState,
}

fn detections_look(unresolved: &LatestSourceValue<UnresolvedDetections>) -> StatusLook {
    match NodeValue::from(unresolved) {
        NodeValue::Fresh(detections) | NodeValue::Stale(detections) => StatusLook {
            severity: match detections.detection_count {
                0 => Severity::Good,
                _ => Severity::Critical,
            },
            ..StatusLook::default()
        },
        NodeValue::Missing(cause) => cause.status_look(),
        NodeValue::Valueless => StatusLook::default(),
    }
}

fn latest_detection_section(latest_detection: &LatestDetection) -> SectionBody {
    match latest_detection {
        LatestDetection::NoDetection => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("nothing detected".into()),
        },
        LatestDetection::Detected {
            signature_name,
            file_path,
            last_seen_unix_seconds,
        } => SectionBody::from(dictionary_table([
            LabeledValue::new("Signature", signature_name.as_str()).level(Severity::Critical),
            LabeledValue::new("File", ValueCell::Path(file_path.clone())),
            LabeledValue::new("Last seen", UnixMoment::from(*last_seen_unix_seconds)),
        ])),
        LatestDetection::Unrecognised => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("unrecognised detection".into()),
        },
    }
}

impl UnresolvedDetectionCount {
    #[must_use]
    pub fn badge(unresolved: &LatestSourceValue<UnresolvedDetections>) -> ReadoutBadge {
        match unresolved
            .get()
            .map_or(0, |detections| detections.detection_count)
        {
            0 => ReadoutBadge::Unbadged,
            detection_count => ReadoutBadge::Counted(
                usize::try_from(detection_count).expect("a detection count fits usize"),
            ),
        }
    }
}

impl PanelNode for UnresolvedDetectionCount {
    type Message = NodeStateMessage;
    type FromParent<'parent> = DetectionReadings<'parent>;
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
            unresolved: &'node LatestSourceValue<UnresolvedDetections>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(unresolved).view(config, |detections| {
                panel_figures(&config.theme.font, detections.detection_count.to_string())
                    .style(detections_look(unresolved).text_style())
                    .into()
            })
        }

        let look = detections_look(from_parent.unresolved);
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
                    .value(value_view(config, from_parent.unresolved))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(badged(
                config,
                icon_view(),
                UnresolvedDetectionCount::badge(from_parent.unresolved),
                look,
            ))
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent.unresolved),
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
        NodeName::fixed(UnresolvedDetections::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([
            from_parent.unresolved.section(|detections| {
                SectionBody::from(dictionary_table([LabeledValue::new(
                    "Unresolved",
                    Quantity::count(detections.detection_count),
                )
                .level(match detections.detection_count {
                    0 => Severity::Good,
                    _ => Severity::Critical,
                })]))
            }),
            from_parent
                .latest_detection
                .section(latest_detection_section),
        ])
    }
}
