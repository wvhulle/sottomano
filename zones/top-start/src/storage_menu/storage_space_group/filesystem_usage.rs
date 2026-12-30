use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use bytesize::ByteSize;
use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::{Gauge, percent_fill},
    indicator_alert::NodeAlert,
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, NodeAction, NodeStateMessage, NodeValue,
        SectionNode, panel_node::PanelNode,
    },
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
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::{NotificationProgress, SeverityToast},
    shell_theme::status_look::StatusLook,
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

use super::mounted_filesystem_group::{FilesystemCard, FilesystemInput};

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
    pub state: ChildState,
    pub sections: BTreeMap<FilesystemSpaceSection, SectionNode<FilesystemSpace>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FilesystemSpaceSection {
    Usage,
}

impl Default for FilesystemSpace {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                FilesystemSpaceSection::Usage,
                SectionNode::<FilesystemSpace>::listed(
                    FilesystemUsageSource::NAME,
                    |_node, input, config, _clock| {
                        input.usage.section(|usage| {
                            filesystem_usage_section(
                                usage,
                                config.panel_menus.storage.filesystem.free_space,
                            )
                        })
                    },
                ),
            )]),
        }
    }
}

impl Display for FilesystemSpace {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(FilesystemUsageSource::NAME)
    }
}

fn free_space_look(usage: &FilesystemUsage, config: &Config) -> StatusLook {
    StatusLook {
        severity: Crossing::Below.severity(
            &usage.free,
            &free_space_limits(
                usage.total,
                config.panel_menus.storage.filesystem.free_space,
            ),
        ),
        ..StatusLook::default()
    }
}

impl Index<FilesystemSpaceSection> for FilesystemSpace {
    type Output = SectionNode<FilesystemSpace>;

    fn index(&self, section: FilesystemSpaceSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for FilesystemSpace {
    type ChildKey = FilesystemSpaceSection;
    type Child = SectionNode<FilesystemSpace>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = FilesystemInput<'parent>;
    type Message = NodeStateMessage;

    fn child_keys(&self) -> impl Iterator<Item = FilesystemSpaceSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<FilesystemCard> for FilesystemSpace {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Folders(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: FilesystemInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, NodeStateMessage> {
        let look = match input.usage.get() {
            Some(usage) => free_space_look(usage, config),
            None => StatusLook::default(),
        };
        let look = self.state.indicator().recovery.shown_look(look, clock);
        self.node_glyph()
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        input: FilesystemInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, NodeStateMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(input.usage).view(config, |usage| {
            Gauge::new(
                percent_fill(usage.used_pct()),
                free_space_look(usage, config),
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        }))
    }

    fn reading_changed(
        &mut self,
        input: FilesystemInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<NodeStateMessage>> {
        let Some(usage) = input.usage.get() else {
            return NodeAction::None;
        };
        self.state.raised(
            filesystem_usage_alert(usage, config.panel_menus.storage.filesystem.free_space),
            self.to_string(),
            config,
            clock,
            input.group_state,
        )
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
