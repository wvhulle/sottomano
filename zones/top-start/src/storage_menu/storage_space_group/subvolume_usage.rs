use std::path::{Path, PathBuf};

use bytesize::ByteSize;
use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::percent_fill,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, MissingCause, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::{LatestSourceValue, combined_section},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_figures},
};
use sottomano_system_readings::{
    Source,
    disk_storage::{
        bcachefs_subvolume_usage::{
            BcachefsSubvolume, BcachefsSubvolumeUsage, BcachefsSubvolumeUsageSource, SubvolumeMount,
        },
        mounted_filesystem_usage::{FilesystemUsageSource, MountAccess},
    },
};
use sottomano_toml_config::Config;
use uom::si::f64::Ratio;

use super::SUBVOLUME_USAGE_GLYPH;

struct SubvolumeUsageIndicator<'view> {
    pub subvolume: &'view BcachefsSubvolume,
    pub pool_total: ByteSize,
}

impl SubvolumeUsageIndicator<'_> {
    fn pool_share(&self) -> Ratio {
        if self.pool_total == ByteSize::default() {
            return percent_fill(0);
        }
        let whole_percent =
            self.subvolume.used.as_u64() as f64 * 100.0 / self.pool_total.as_u64() as f64;
        percent_fill(whole_percent.round().min(100.0) as i64)
    }
}

impl From<&SubvolumeUsageIndicator<'_>> for SectionBody {
    fn from(subvolume_usage_indicator: &SubvolumeUsageIndicator<'_>) -> Self {
        let mounted_at = subvolume_usage_indicator
            .subvolume
            .mounts
            .iter()
            .map(mount_description)
            .collect::<Vec<_>>()
            .join("  ");
        let snapshot_entries = (subvolume_usage_indicator.subvolume.snapshot_count > 0)
            .then(|| {
                [
                    LabeledValue::new(
                        "Snapshots",
                        subvolume_usage_indicator
                            .subvolume
                            .snapshot_count
                            .to_string(),
                    ),
                    LabeledValue::new(
                        "Only in snapshots",
                        Quantity::size(subvolume_usage_indicator.subvolume.only_in_snapshots),
                    ),
                ]
            })
            .into_iter()
            .flatten();
        SectionBody::from(dictionary_table(
            [
                LabeledValue::new(
                    "Subvolume",
                    subvolume_usage_indicator
                        .subvolume
                        .path
                        .display()
                        .to_string(),
                ),
                LabeledValue::new("Mounted at", mounted_at),
                LabeledValue::new(
                    "Used",
                    Quantity::size(subvolume_usage_indicator.subvolume.used),
                ),
                LabeledValue::new(
                    "Share of filesystem",
                    Quantity::share(subvolume_usage_indicator.pool_share()),
                ),
            ]
            .into_iter()
            .chain(snapshot_entries),
        ))
    }
}

fn mount_description(mount: &SubvolumeMount) -> String {
    match mount.access {
        MountAccess::ReadWrite => mount.mount_point.display().to_string(),
        MountAccess::ReadOnly => format!("{} (read-only)", mount.mount_point.display()),
    }
}

pub fn subvolume_usage_section(usage: &BcachefsSubvolumeUsage) -> SectionBody {
    if usage.subvolumes.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no subvolumes".into()),
        };
    }
    SectionBody::from(dictionary_table(usage.subvolumes.iter().map(|subvolume| {
        LabeledValue::new(
            subvolume.path.display().to_string(),
            Quantity::size(subvolume.used),
        )
    })))
}

pub fn subvolume_row_name(path: &Path) -> NodeName {
    NodeName::Named(path.display().to_string().into())
}

pub struct SubvolumeSpace {
    pub path: PathBuf,
    pub state: IndicatorState,
}

#[derive(Clone, Copy)]
pub struct SubvolumeFromParent<'parent> {
    pub subvolume_usage: &'parent LatestSourceValue<BcachefsSubvolumeUsageSource>,
    pub usage: &'parent LatestSourceValue<FilesystemUsageSource>,
}

impl SubvolumeSpace {
    fn subvolume<'node>(
        &self,
        subvolume_usage: &'node BcachefsSubvolumeUsage,
    ) -> Option<&'node BcachefsSubvolume> {
        subvolume_usage
            .subvolumes
            .iter()
            .find(|subvolume| subvolume.path == self.path)
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        subvolume_usage: &'node LatestSourceValue<BcachefsSubvolumeUsageSource>,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(subvolume_usage).view(config, |subvolumes| {
            match self.subvolume(subvolumes) {
                Some(subvolume) => panel_figures(
                    &config.theme.font,
                    Quantity::size(subvolume.used).localized_text(config.calendar.locale),
                )
                .into(),
                None => Space::new().into(),
            }
        })
    }
}

impl PanelNode for SubvolumeSpace {
    type Message = NodeStateMessage;
    type FromParent<'parent> = SubvolumeFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::FolderSimple(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.value_view(config, from_parent.subvolume_usage))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(self.value_view(config, from_parent.subvolume_usage))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent.subvolume_usage),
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

impl CardedNode for SubvolumeSpace {
    fn name(&self) -> NodeName {
        subvolume_row_name(&self.path)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = [combined_section(
            BcachefsSubvolumeUsageSource::NAME,
            from_parent.subvolume_usage,
            from_parent.usage,
            |subvolumes, usage| {
                let Some(subvolume) = self.subvolume(subvolumes) else {
                    return SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph(
                            "the subvolume is no longer listed".into(),
                        ),
                    };
                };
                SectionBody::from(&SubvolumeUsageIndicator {
                    subvolume,
                    pool_total: usage.total,
                })
            },
        )];
        self.gestures(config, from_parent).hover_card(sections)
    }
}

pub struct SubvolumeUsageFailure {
    pub state: IndicatorState,
}

impl PanelNode for SubvolumeUsageFailure {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<BcachefsSubvolumeUsageSource>;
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
            subvolume_usage: &'node LatestSourceValue<BcachefsSubvolumeUsageSource>,
        ) -> Element<'node, NodeStateMessage> {
            match subvolume_usage.failure() {
                Some(_read_failure) => NodeValue::<()>::Missing(MissingCause::Failed)
                    .view(config, |()| Space::new().into()),
                None => Space::new().into(),
            }
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(SUBVOLUME_USAGE_GLYPH).view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, from_parent))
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

impl CardedNode for SubvolumeUsageFailure {
    fn name(&self) -> NodeName {
        NodeName::fixed(BcachefsSubvolumeUsageSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = from_parent.section(subvolume_usage_section);
        self.gestures(config, from_parent).hover_card([sections])
    }
}
