use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    path::PathBuf,
};

use bytesize::ByteSize;
use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::percent_fill,
    node_tree::{
        IndexedIndicator, IndicatorNode, IndicatorState, MissingCause, NodeStateMessage, NodeValue,
        Presence, PressStates, SectionNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent, dictionary_table},
        latest_source_value::combined_section,
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::themed_text::panel_figures,
};
use sottomano_system_readings::{
    Source,
    disk_storage::{
        bcachefs_subvolume_usage::{
            BcachefsSubvolume, BcachefsSubvolumeUsage, BcachefsSubvolumeUsageSource, SubvolumeMount,
        },
        mounted_filesystem_usage::MountAccess,
    },
};
use sottomano_toml_config::Config;
use uom::si::f64::Ratio;

use super::{
    SUBVOLUME_USAGE_GLYPH,
    mounted_filesystem_group::{FilesystemCard, FilesystemInput},
};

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

pub struct SubvolumeSpace {
    pub path: PathBuf,
}

impl SubvolumeSpace {
    fn subvolume<'usage>(
        &self,
        subvolume_usage: &'usage BcachefsSubvolumeUsage,
    ) -> Option<&'usage BcachefsSubvolume> {
        subvolume_usage
            .subvolumes
            .iter()
            .find(|subvolume| subvolume.path == self.path)
    }

    fn usage_section(
        &self,
        input: FilesystemInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> Section {
        combined_section(
            BcachefsSubvolumeUsageSource::NAME,
            input.subvolume_usage,
            input.usage,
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
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SubvolumeSpaceSection {
    Usage,
}

pub fn subvolume_space_indicator(
    path: PathBuf,
) -> IndexedIndicator<SubvolumeSpace, SubvolumeSpaceSection, (), FilesystemCard> {
    IndexedIndicator {
        node: SubvolumeSpace { path },
        sections: BTreeMap::from([(
            SubvolumeSpaceSection::Usage,
            SectionNode::<SubvolumeSpace, FilesystemCard>::listed(
                BcachefsSubvolumeUsageSource::NAME,
                SubvolumeSpace::usage_section,
            ),
        )]),
        press_states: PressStates::default(),
    }
}

impl Display for SubvolumeSpace {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.path.display().fmt(formatter)
    }
}

impl IndicatorNode<FilesystemCard> for SubvolumeSpace {
    fn icon<'node>(
        &'node self,
        _input: FilesystemInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(SUBVOLUME_USAGE_GLYPH).view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: FilesystemInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, NodeStateMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(input.subvolume_usage).view(
            config,
            |subvolumes| {
                match self.subvolume(subvolumes) {
                    Some(subvolume) => panel_figures(
                        &config.theme.font,
                        Quantity::size(subvolume.used).localized_text(config.calendar.locale),
                    )
                    .into(),
                    None => Space::new().into(),
                }
            },
        ))
    }
}

pub struct SubvolumeUsageFailure;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SubvolumeUsageFailureSection {
    Failure,
}

pub fn subvolume_failure_indicator()
-> IndexedIndicator<SubvolumeUsageFailure, SubvolumeUsageFailureSection, (), FilesystemCard> {
    IndexedIndicator {
        node: SubvolumeUsageFailure,
        sections: BTreeMap::from([(
            SubvolumeUsageFailureSection::Failure,
            SectionNode::<SubvolumeUsageFailure, FilesystemCard>::listed(
                BcachefsSubvolumeUsageSource::NAME,
                |_node, input, _config, _clock| {
                    input.subvolume_usage.section(subvolume_usage_section)
                },
            ),
        )]),
        press_states: PressStates::default(),
    }
}

impl Display for SubvolumeUsageFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(BcachefsSubvolumeUsageSource::NAME)
    }
}

impl IndicatorNode<FilesystemCard> for SubvolumeUsageFailure {
    fn presence(&self, input: FilesystemInput<'_>) -> Presence {
        match input.subvolume_usage.failure() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: FilesystemInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(SUBVOLUME_USAGE_GLYPH).view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        _input: FilesystemInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, NodeStateMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::<()>::Missing(MissingCause::Failed).view(config, |()| Space::new().into()),
        )
    }
}
