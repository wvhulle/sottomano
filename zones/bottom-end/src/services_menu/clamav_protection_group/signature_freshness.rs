use chrono::{DateTime, Utc};
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Alignment, Element, widget::row};
use protection_status_proxy::{DatabaseAge, DatabaseBuild, DatabaseReading, UpdaterState};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, NodeValue,
    PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{
        localized_durations::relative_moment_text, localized_time::LocalizedTimeFormat,
    },
    shell_theme::{
        alert_recovery::ShownLook, engaged_looks::status_glyph, menu_row_metrics::menu_metrics,
        status_look::StatusLook, themed_text::panel_text,
    },
};
use sottomano_system_readings::clamav_protection::{
    lazaret_dbus_signature_database::DatabaseReadingSource,
    lazaret_dbus_updater_state::UpdaterStateSource,
};
use sottomano_toml_config::{Config, severity::Severity};

pub const SIGNATURE_FRESHNESS_NAME: &str = "Signature freshness";

#[derive(Clone, Copy)]
pub struct FreshnessReadings<'parent> {
    pub database: &'parent LatestSourceValue<DatabaseReadingSource>,
    pub updater: &'parent LatestSourceValue<UpdaterStateSource>,
}

pub struct SignatureFreshnessIndicator {
    pub state: IndicatorState,
}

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

pub(super) fn freshness_look(readings: FreshnessReadings) -> StatusLook {
    match NodeValue::from(readings.database) {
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

impl PanelNode for SignatureFreshnessIndicator {
    type Message = NodeStateMessage;
    type FromParent<'parent> = FreshnessReadings<'parent>;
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
            clock: Clock,
            readings: FreshnessReadings<'node>,
            look: ShownLook,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(readings.database).view(config, move |database_reading| {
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
            })
        }

        let look = self
            .state
            .recovery
            .shown_look(freshness_look(from_parent), clock);
        let icon_view = move || {
            status_glyph(
                Phosphor::Database(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view())
                    .value(value_view(config, clock, from_parent, look))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![icon_view(), value_view(config, clock, from_parent, look)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
            )
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, clock, from_parent, look),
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

impl CardedNode for SignatureFreshnessIndicator {
    fn name(&self) -> NodeName {
        NodeName::fixed(SIGNATURE_FRESHNESS_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([
            from_parent.database.section(database_section),
            from_parent.updater.section(|updater_state| {
                SectionBody::from(dictionary_table([LabeledValue::new(
                    "Updater",
                    updater_text(*updater_state),
                )
                .level(updater_severity(*updater_state))]))
            }),
        ])
    }
}
