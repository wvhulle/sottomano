use bytesize::ByteSize;
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::{Gauge, percent_fill},
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode, ToastingState,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::{NotificationProgress, SeverityToast},
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    disk_storage::mounted_filesystem_usage::{FilesystemUsage, FilesystemUsageSource},
};
use sottomano_toml_config::{
    Config,
    configured_quantities::ConfiguredByteSize,
    severity::{Crossing, Severity, SeverityLimits},
};

const FREE_WARN_SHARE: f64 = 0.2;
const FREE_CRITICAL_SHARE: f64 = 0.05;

fn free_space_limits(
    total: ByteSize,
    configured: SeverityLimits<ConfiguredByteSize>,
) -> SeverityLimits<ByteSize> {
    let capped_by_capacity = |absolute_threshold: ConfiguredByteSize, capacity_share: f64| {
        ByteSize::from(absolute_threshold)
            .min(ByteSize::b((total.as_u64() as f64 * capacity_share) as u64))
    };
    SeverityLimits {
        warning: capped_by_capacity(configured.warning, FREE_WARN_SHARE),
        critical: capped_by_capacity(configured.critical, FREE_CRITICAL_SHARE),
    }
}

pub fn filesystem_usage_alert<Message>(
    usage: &FilesystemUsage,
    free_space: SeverityLimits<ConfiguredByteSize>,
) -> NodeAlert<Message> {
    NodeAlert::crossing(
        Crossing::Below,
        &usage.free,
        &free_space_limits(usage.total, free_space),
        |free| format!("{free} free"),
        SeverityToast::new(Severity::Critical, "Disk almost full").with_progress(
            NotificationProgress::Measured(percent_fill(usage.used_pct())),
        ),
    )
}

fn filesystem_usage_section(
    usage: &FilesystemUsage,
    free_space: SeverityLimits<ConfiguredByteSize>,
) -> SectionBody {
    SectionBody::from(dictionary_table([
        LabeledValue::new("Used", Quantity::share(percent_fill(usage.used_pct()))),
        LabeledValue::new("Free", Quantity::size(usage.free)).level(
            Crossing::Below.severity(&usage.free, &free_space_limits(usage.total, free_space)),
        ),
        LabeledValue::new("Total", Quantity::size(usage.total)),
    ]))
}

pub struct FilesystemSpace {
    pub state: ToastingState,
}

impl FilesystemSpace {
    pub fn value_view<'node, Message: 'node>(
        config: &'node Config,
        usage: &'node LatestSourceValue<FilesystemUsageSource>,
    ) -> Element<'node, Message> {
        NodeValue::from(usage).view(config, |usage| {
            Gauge::new(
                percent_fill(usage.used_pct()),
                StatusLook {
                    severity: Crossing::Below.severity(
                        &usage.free,
                        &free_space_limits(
                            usage.total,
                            config.panel_menus.storage.filesystem.free_space,
                        ),
                    ),
                    ..StatusLook::default()
                },
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        })
    }
}

impl PanelNode for FilesystemSpace {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<FilesystemUsageSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(
            config: &Config,
            usage: &LatestSourceValue<FilesystemUsageSource>,
            state: &IndicatorState,
            clock: Clock,
        ) -> Element<'node, NodeStateMessage> {
            let look = match usage.get() {
                Some(usage) => StatusLook {
                    severity: Crossing::Below.severity(
                        &usage.free,
                        &free_space_limits(
                            usage.total,
                            config.panel_menus.storage.filesystem.free_space,
                        ),
                    ),
                    ..StatusLook::default()
                },
                None => StatusLook::default(),
            };
            let look = state.recovery.shown_look(look, clock);

            IconGlyph::from(Phosphor::Folders(Weight::Regular))
                .view(config.theme.font.icon_size_px, look.glyph_color())
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| {
                        icon_view(config, from_parent, &self.state.indicator, clock)
                    })
                    .value(Self::value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(icon_view(config, from_parent, &self.state.indicator, clock))
                    .value(Self::value_view(config, from_parent))
                    .view(&self.state.indicator, parent_state, config)
            }
            DrawPlacement::Handle(_) => Self::value_view(config, from_parent),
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

impl CardedNode for FilesystemSpace {
    fn name(&self) -> NodeName {
        NodeName::fixed(FilesystemUsageSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let usage = from_parent;
        let sections = {
            usage.section(|usage| {
                filesystem_usage_section(usage, config.panel_menus.storage.filesystem.free_space)
            })
        };
        self.gestures(config, from_parent).hover_card([sections])
    }
}

#[cfg(test)]
mod free_space_limit_tests {
    use bytesize::ByteSize;
    use sottomano_toml_config::severity::SeverityLimits;

    use super::free_space_limits;

    #[test]
    fn configured_limits_apply_until_the_disk_is_too_small_for_them() {
        let configured = SeverityLimits {
            warning: ByteSize::gb(50),
            critical: ByteSize::gb(10),
        };
        assert_eq!(
            free_space_limits(ByteSize::tb(1), configured.converted()),
            configured
        );
        assert_eq!(
            free_space_limits(ByteSize::gb(100), configured.converted()),
            SeverityLimits {
                warning: ByteSize::gb(20),
                critical: ByteSize::gb(5),
            }
        );
    }
}
