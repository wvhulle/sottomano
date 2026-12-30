use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use chrono::{DateTime, Utc};
use corredo::popovers::ControlledValue;
use iced::Element;
use protection_status_proxy::{DatabaseAge, DatabaseBuild, DatabaseReading, UpdaterState};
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
    localized_text::{
        localized_durations::relative_moment_text, localized_time::LocalizedTimeFormat,
    },
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_text},
};
use sottomano_system_readings::{
    Source,
    clamav_protection::{
        lazaret_dbus_signature_database::DatabaseReadingSource,
        lazaret_dbus_updater_state::UpdaterStateSource,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{ClamavProtectionGroup, ProtectionInput, protection_feeds::ProtectionReadings};

fn database_text(database_reading: DatabaseReading) -> &'static str {
    match database_reading {
        DatabaseReading::Built(DatabaseBuild {
            age: DatabaseAge::Fresh,
            ..
        }) => "fresh",
        DatabaseReading::Built(DatabaseBuild {
            age: DatabaseAge::Aging,
            ..
        }) => "aging",
        DatabaseReading::Built(DatabaseBuild {
            age: DatabaseAge::Stale,
            ..
        }) => "stale",
        DatabaseReading::Missing => "missing",
        DatabaseReading::AgeUndetermined => "undetermined",
    }
}

fn database_severity(database_reading: DatabaseReading) -> Severity {
    match database_reading {
        DatabaseReading::Built(DatabaseBuild {
            age: DatabaseAge::Fresh,
            ..
        })
        | DatabaseReading::AgeUndetermined => Severity::Normal,
        DatabaseReading::Built(DatabaseBuild {
            age: DatabaseAge::Aging,
            ..
        }) => Severity::Warning,
        DatabaseReading::Built(DatabaseBuild {
            age: DatabaseAge::Stale,
            ..
        })
        | DatabaseReading::Missing => Severity::Critical,
    }
}

fn updater_text(updater_state: UpdaterState) -> &'static str {
    match updater_state {
        UpdaterState::Healthy => "updating",
        UpdaterState::Failing => "failing",
        UpdaterState::NotSetUp => "not set up",
    }
}

fn updater_severity(updater_state: UpdaterState) -> Severity {
    match updater_state {
        UpdaterState::Healthy => Severity::Normal,
        UpdaterState::Failing | UpdaterState::NotSetUp => Severity::Warning,
    }
}

fn freshness_look(readings: &ProtectionReadings) -> StatusLook {
    match NodeValue::from(&readings.database) {
        NodeValue::Fresh(database_reading) | NodeValue::Stale(database_reading) => StatusLook {
            severity: database_severity(*database_reading).max(
                readings
                    .updater
                    .get()
                    .map_or(Severity::Normal, |updater_state| {
                        updater_severity(*updater_state)
                    }),
            ),
            ..StatusLook::default()
        },
        NodeValue::Missing(cause) => cause.status_look(),
    }
}

fn database_section(database_reading: &DatabaseReading) -> SectionBody {
    let database_entry = LabeledValue::new("Database", database_text(*database_reading))
        .level(database_severity(*database_reading));
    match database_reading {
        DatabaseReading::Built(database_build) => {
            let built_at = DateTime::<Utc>::from(database_build.built_at);
            SectionBody::from(dictionary_table([
                database_entry,
                LabeledValue::new(
                    "Built",
                    ValueCell::Time {
                        at: built_at,
                        format: LocalizedTimeFormat::DateAndTime,
                    },
                ),
                LabeledValue::new("Age", ValueCell::RelativeMoment(built_at)),
            ]))
        }
        DatabaseReading::Missing | DatabaseReading::AgeUndetermined => {
            SectionBody::from(dictionary_table([database_entry]))
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SignatureFreshnessIndicatorSection {
    Database,
    Updater,
}

pub struct SignatureFreshnessIndicator {
    pub state: ChildState,
    pub sections:
        BTreeMap<SignatureFreshnessIndicatorSection, SectionNode<SignatureFreshnessIndicator>>,
}

impl Default for SignatureFreshnessIndicator {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    SignatureFreshnessIndicatorSection::Database,
                    SectionNode::<SignatureFreshnessIndicator>::listed(
                        DatabaseReadingSource::NAME,
                        |_node, input, _config, _clock| {
                            input.readings.database.section(database_section)
                        },
                    ),
                ),
                (
                    SignatureFreshnessIndicatorSection::Updater,
                    SectionNode::<SignatureFreshnessIndicator>::listed(
                        UpdaterStateSource::NAME,
                        |_node, input, _config, _clock| {
                            input.readings.updater.section(|updater_state| {
                                SectionBody::from(dictionary_table([LabeledValue::new(
                                    "Updater",
                                    updater_text(*updater_state),
                                )
                                .level(updater_severity(*updater_state))]))
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for SignatureFreshnessIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        ProtectionIndicatorKey::SignatureFreshness.fmt(formatter)
    }
}

impl Index<SignatureFreshnessIndicatorSection> for SignatureFreshnessIndicator {
    type Output = SectionNode<SignatureFreshnessIndicator>;

    fn index(&self, section: SignatureFreshnessIndicatorSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for SignatureFreshnessIndicator {
    type ChildKey = SignatureFreshnessIndicatorSection;
    type Child = SectionNode<SignatureFreshnessIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ProtectionInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = SignatureFreshnessIndicatorSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ClamavProtectionGroup> for SignatureFreshnessIndicator {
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
        Phosphor::Database(Weight::Regular).into()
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
                .shown_look(freshness_look(input.readings), clock),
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
            .shown_look(freshness_look(input.readings), clock);
        ControlledValue::Uncontrolled(NodeValue::from(&input.readings.database).view(
            config,
            move |database_reading| {
                panel_text(
                    &config.theme.font,
                    match database_reading {
                        DatabaseReading::Built(database_build) => relative_moment_text(
                            DateTime::<Utc>::from(database_build.built_at),
                            clock.utc(),
                            config.calendar.locale,
                        ),
                        DatabaseReading::Missing | DatabaseReading::AgeUndetermined => {
                            database_text(*database_reading).to_owned()
                        }
                    },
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
        match input.readings.database.get() {
            Some(_) => self.state.indicator_mut().observed(
                freshness_look(input.readings).severity,
                config,
                clock,
            ),
            None => NodeAction::None,
        }
    }
}
