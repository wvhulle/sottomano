use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use chrono::{DateTime, Locale, Utc};
use corredo::popovers::ControlledValue;
use iced::Element;
use protection_status_proxy::{
    DaemonState, ExpiringReduction, OnAccessState, ProtectionReductions, ReductionsReading,
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, NodeAction, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_keys::protection_indicators::ProtectionIndicatorKey,
    localized_text::localized_durations::relative_moment_text,
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_text},
};
use sottomano_system_readings::{
    Source,
    clamav_protection::{
        lazaret_dbus_daemon_state::DaemonStateSource,
        lazaret_dbus_on_access_state::OnAccessStateSource,
        lazaret_dbus_protection_reductions::ReductionsReadingSource,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{ClamavProtectionGroup, ProtectionInput, protection_feeds::ProtectionReadings};

fn daemon_text(daemon_state: DaemonState) -> &'static str {
    match daemon_state {
        DaemonState::Answering => "answering",
        DaemonState::ActiveNotAnswering => "not answering",
        DaemonState::Stopped => "stopped",
        DaemonState::UnitStateUnknown => "unknown",
        DaemonState::NotSetUp => "not set up",
    }
}

fn daemon_severity(daemon_state: DaemonState) -> Severity {
    match daemon_state {
        DaemonState::ActiveNotAnswering | DaemonState::Stopped => Severity::Critical,
        DaemonState::NotSetUp => Severity::Warning,
        DaemonState::Answering | DaemonState::UnitStateUnknown => Severity::Normal,
    }
}

fn on_access_text(on_access_state: OnAccessState) -> &'static str {
    match on_access_state {
        OnAccessState::Monitoring => "monitoring",
        OnAccessState::Stopped => "stopped",
        OnAccessState::UnitStateUnknown => "unknown",
        OnAccessState::NotSetUp => "not set up",
    }
}

fn on_access_severity(on_access_state: OnAccessState) -> Severity {
    match on_access_state {
        OnAccessState::Stopped | OnAccessState::NotSetUp => Severity::Warning,
        OnAccessState::Monitoring | OnAccessState::UnitStateUnknown => Severity::Normal,
    }
}

fn reductions_severity(reductions_reading: &ReductionsReading) -> Severity {
    match reductions_reading {
        ReductionsReading::Read(protection_reductions)
            if protection_reductions.permanent.is_empty()
                && protection_reductions.expiring.is_empty() =>
        {
            Severity::Normal
        }
        ReductionsReading::Read(_) => Severity::Warning,
        ReductionsReading::OverridesUnreadable => Severity::Normal,
    }
}

fn protection_look(readings: &ProtectionReadings) -> StatusLook {
    match NodeValue::from(&readings.daemon) {
        NodeValue::Fresh(daemon_state) | NodeValue::Stale(daemon_state) => StatusLook {
            severity: [
                daemon_severity(*daemon_state),
                readings
                    .on_access
                    .get()
                    .map_or(Severity::Normal, |on_access| on_access_severity(*on_access)),
                readings
                    .reductions
                    .get()
                    .map_or(Severity::Normal, reductions_severity),
            ]
            .into_iter()
            .max()
            .unwrap_or_default(),
            ..StatusLook::default()
        },
        NodeValue::Missing(cause) => cause.status_look(),
    }
}

fn reduced_text(
    protection_reductions: &ProtectionReductions,
    clock: Clock,
    locale: Locale,
) -> String {
    match protection_reductions
        .expiring
        .iter()
        .map(|expiring_reduction| expiring_reduction.restored_at)
        .min()
    {
        Some(restored_at) => format!(
            "reduced, restored {}",
            relative_moment_text(DateTime::<Utc>::from(restored_at), clock.utc(), locale)
        ),
        None => "reduced".to_owned(),
    }
}

fn protection_text(
    daemon_state: DaemonState,
    readings: &ProtectionReadings,
    clock: Clock,
    locale: Locale,
) -> String {
    if daemon_state != DaemonState::Answering {
        return format!("daemon {}", daemon_text(daemon_state));
    }
    if let Some(ReductionsReading::Read(protection_reductions)) = readings.reductions.get()
        && (!protection_reductions.permanent.is_empty()
            || !protection_reductions.expiring.is_empty())
    {
        return reduced_text(protection_reductions, clock, locale);
    }
    match readings.on_access.get() {
        Some(OnAccessState::Monitoring) => "full".to_owned(),
        Some(on_access) => format!("on-access {}", on_access_text(*on_access)),
        None => format!("daemon {}", daemon_text(daemon_state)),
    }
}

fn reductions_section(reductions_reading: &ReductionsReading) -> SectionBody {
    match reductions_reading {
        ReductionsReading::Read(protection_reductions)
            if protection_reductions.permanent.is_empty()
                && protection_reductions.expiring.is_empty() =>
        {
            SectionBody::from(dictionary_table([LabeledValue::new(
                "Reduced settings",
                "none",
            )]))
        }
        ReductionsReading::Read(protection_reductions) => SectionBody::from(dictionary_table(
            protection_reductions
                .permanent
                .iter()
                .map(|setting| {
                    LabeledValue::new(format!("{setting} reduced"), "until changed back")
                        .level(Severity::Warning)
                })
                .chain(protection_reductions.expiring.iter().map(
                    |ExpiringReduction {
                         setting,
                         restored_at,
                     }| {
                        LabeledValue::new(
                            format!("{setting} restored"),
                            ValueCell::RelativeMoment(DateTime::<Utc>::from(*restored_at)),
                        )
                        .level(Severity::Warning)
                    },
                )),
        )),
        ReductionsReading::OverridesUnreadable => {
            SectionBody::from(dictionary_table([LabeledValue::new(
                "Reduced settings",
                "unreadable",
            )]))
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProtectionStateIndicatorSection {
    Daemon,
    OnAccess,
    Reductions,
}

pub struct ProtectionStateIndicator {
    pub state: ChildState,
    pub sections: BTreeMap<ProtectionStateIndicatorSection, SectionNode<ProtectionStateIndicator>>,
}

impl Default for ProtectionStateIndicator {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    ProtectionStateIndicatorSection::Daemon,
                    SectionNode::<ProtectionStateIndicator>::listed(
                        DaemonStateSource::NAME,
                        |_node, input, _config, _clock| {
                            input.readings.daemon.section(|daemon_state| {
                                SectionBody::from(dictionary_table([LabeledValue::new(
                                    "Scanner daemon",
                                    daemon_text(*daemon_state),
                                )
                                .level(daemon_severity(*daemon_state))]))
                            })
                        },
                    ),
                ),
                (
                    ProtectionStateIndicatorSection::OnAccess,
                    SectionNode::<ProtectionStateIndicator>::listed(
                        OnAccessStateSource::NAME,
                        |_node, input, _config, _clock| {
                            input.readings.on_access.section(|on_access_state| {
                                SectionBody::from(dictionary_table([LabeledValue::new(
                                    "On-access scanning",
                                    on_access_text(*on_access_state),
                                )
                                .level(on_access_severity(*on_access_state))]))
                            })
                        },
                    ),
                ),
                (
                    ProtectionStateIndicatorSection::Reductions,
                    SectionNode::<ProtectionStateIndicator>::listed(
                        ReductionsReadingSource::NAME,
                        |_node, input, _config, _clock| {
                            input.readings.reductions.section(reductions_section)
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for ProtectionStateIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        ProtectionIndicatorKey::ProtectionState.fmt(formatter)
    }
}

impl Index<ProtectionStateIndicatorSection> for ProtectionStateIndicator {
    type Output = SectionNode<ProtectionStateIndicator>;

    fn index(&self, section: ProtectionStateIndicatorSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ProtectionStateIndicator {
    type ChildKey = ProtectionStateIndicatorSection;
    type Child = SectionNode<ProtectionStateIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ProtectionInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = ProtectionStateIndicatorSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ClamavProtectionGroup> for ProtectionStateIndicator {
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
        Phosphor::ShieldCheck(Weight::Regular).into()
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
                .shown_look(protection_look(input.readings), clock),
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
            .shown_look(protection_look(input.readings), clock);
        ControlledValue::Uncontrolled(NodeValue::from(&input.readings.daemon).view(
            config,
            move |daemon_state| {
                panel_text(
                    &config.theme.font,
                    protection_text(*daemon_state, input.readings, clock, config.calendar.locale),
                )
                .style(look.text_style())
                .into()
            },
        ))
    }

    fn reading_changed(
        &mut self,
        input: ProtectionInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<Infallible>> {
        match input.readings.daemon.get() {
            Some(_) => self.state.indicator_mut().observed(
                protection_look(input.readings).severity,
                config,
                clock,
            ),
            None => NodeAction::None,
        }
    }
}
