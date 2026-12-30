use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use iced::{Element, alignment::Horizontal};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{ChildState, IndicatorNode, SectionNode, panel_node::PanelNode},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::ValueCell,
    },
    indicator_keys::message_bus_indicators::MessageBusKey,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_readings::systemd_units_journal::journal_bus_daemon_warnings::BusDaemonWarning;
use sottomano_toml_config::Config;

use super::{BusReconnectMessage, MessageBusReadings, MessageBusesGroup};

impl MessageBusReadings {
    fn all_warnings(&self) -> impl Iterator<Item = &BusDaemonWarning> {
        [&self.session_daemon_warnings, &self.system_daemon_warnings]
            .into_iter()
            .filter_map(LatestSourceValue::get)
            .flat_map(|warnings| warnings.iter())
    }

    fn warnings_look(&self) -> StatusLook {
        StatusLook {
            severity: self
                .all_warnings()
                .map(|warning| warning.severity)
                .max()
                .unwrap_or_default(),
            ..StatusLook::default()
        }
    }

    fn warnings_badge(&self) -> ReadoutBadge {
        match self.all_warnings().count() {
            0 => ReadoutBadge::Unbadged,
            total => ReadoutBadge::Counted(total),
        }
    }
}

fn warnings_section(warnings: &[BusDaemonWarning]) -> SectionBody {
    if warnings.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no warnings in the last hour".into()),
        };
    }
    SectionBody {
        caption: Caption::Uncaptioned,
        content: SectionContent::Table(headed_table(
            [ColumnHeading::titled("Message").align_x(Horizontal::Left)],
            warnings.iter().rev().map(|warning| {
                TableRecord::new(
                    ValueCell::Time {
                        at: warning.at.into(),
                        format: LocalizedTimeFormat::TimeOfDay,
                    },
                    warning.message.clone(),
                )
                .level(warning.severity)
            }),
        )),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BusDaemonWarningsSection {
    SessionDaemon,
    SystemDaemon,
}

pub struct BusDaemonWarnings {
    pub state: ChildState,
    pub sections: BTreeMap<BusDaemonWarningsSection, SectionNode<BusDaemonWarnings>>,
}

impl Default for BusDaemonWarnings {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    BusDaemonWarningsSection::SessionDaemon,
                    SectionNode::<BusDaemonWarnings>::listed(
                        "Session bus daemon",
                        |_node, input, _config, _clock| {
                            input
                                .session_daemon_warnings
                                .titled_section("Session bus daemon", |warnings| {
                                    warnings_section(warnings)
                                })
                        },
                    ),
                ),
                (
                    BusDaemonWarningsSection::SystemDaemon,
                    SectionNode::<BusDaemonWarnings>::listed(
                        "System bus daemon",
                        |_node, input, _config, _clock| {
                            input
                                .system_daemon_warnings
                                .titled_section("System bus daemon", |warnings| {
                                    warnings_section(warnings)
                                })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for BusDaemonWarnings {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        MessageBusKey::DaemonWarnings.fmt(formatter)
    }
}

impl Index<BusDaemonWarningsSection> for BusDaemonWarnings {
    type Output = SectionNode<BusDaemonWarnings>;

    fn index(&self, section: BusDaemonWarningsSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for BusDaemonWarnings {
    type ChildKey = BusDaemonWarningsSection;
    type Child = SectionNode<BusDaemonWarnings>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent MessageBusReadings;
    type Message = BusReconnectMessage;

    fn child_keys(&self) -> impl Iterator<Item = BusDaemonWarningsSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<MessageBusesGroup> for BusDaemonWarnings {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::WarningCircle(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: &'node MessageBusReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, BusReconnectMessage> {
        status_glyph(
            self.node_glyph(),
            input.warnings_look(),
            config.theme.font.icon_size_px,
        )
    }

    fn pinned_view<'node>(
        &'node self,
        input: &'node MessageBusReadings,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, BusReconnectMessage> {
        badged(
            config,
            self.icon(input, config, clock),
            input.warnings_badge(),
            input.warnings_look(),
        )
    }
}
