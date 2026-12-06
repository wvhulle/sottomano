use situo_client::{UpdateStatus, UpdateTrigger};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::weather::situo_location_fix::Location;
use sottomano_toml_config::{Config, severity::Severity};

use super::{LocationGroup, LocationInteraction, LocationMessage};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode, Refresh},
};

pub struct UpdatesIndicator<'view> {
    pub location: &'view Location,
}

impl UpdatesIndicator<'_> {
    pub fn hover_card(&self) -> Vec<Section> {
        let status_rows = [LabeledValue::new(
            "Last lookup",
            update_status_label(self.location.update_status),
        )];
        let schedule_rows = [
            LabeledValue::new(
                "Fallback interval",
                ValueCell::duration(self.location.fallback_interval()),
            ),
            LabeledValue::new(
                "Cell check interval",
                ValueCell::duration(self.location.cell_check_interval()),
            ),
        ];
        let trigger_rows = ALL_UPDATE_TRIGGERS.map(|update_trigger| {
            let watch_state = if self
                .location
                .update_schedule
                .triggers
                .contains(&update_trigger)
            {
                "watched"
            } else {
                "not watched"
            };
            LabeledValue::new(update_trigger_label(update_trigger), watch_state)
        });
        vec![
            Section::new("Status", dictionary_table(status_rows)),
            Section::new(
                SectionTitle::captioned(
                    "Schedule",
                    "When situo looks up again; the fallback interval applies when nothing else \
                     triggers.",
                ),
                dictionary_table(schedule_rows.into_iter().chain(trigger_rows)),
            ),
        ]
    }
}

const fn update_status_label(update_status: UpdateStatus) -> &'static str {
    match update_status {
        UpdateStatus::Locating => "Locating",
        UpdateStatus::Idle => "Done",
        UpdateStatus::BeaconDbUnreachable => "BeaconDB unreachable",
        UpdateStatus::BeaconDbRefused => "Refused by BeaconDB",
        UpdateStatus::BeaconDbAnswerInvalid => "Unusable answer",
        UpdateStatus::DaemonMalfunction => "Daemon fault",
    }
}

const fn update_trigger_label(update_trigger: UpdateTrigger) -> &'static str {
    match update_trigger {
        UpdateTrigger::ServingCellChange => "Serving cell change",
        UpdateTrigger::WifiNeighbourhoodChange => "Wi-Fi neighbourhood change",
        UpdateTrigger::NetworkReconnect => "Network reconnect",
        UpdateTrigger::ModemHotplug => "Modem added or removed",
    }
}

const ALL_UPDATE_TRIGGERS: [UpdateTrigger; 4] = [
    UpdateTrigger::ServingCellChange,
    UpdateTrigger::WifiNeighbourhoodChange,
    UpdateTrigger::NetworkReconnect,
    UpdateTrigger::ModemHotplug,
];

pub struct LocationUpdates<'model> {
    pub location_group: &'model LocationGroup,
}

impl<'model> PanelNode<'model> for LocationUpdates<'model> {
    type Message = LocationMessage;
    type Interaction = LocationInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Updates")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ArrowsClockwise(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let Some(location) = self.location_group.location.get() else {
            return Vec::new();
        };
        self.location_group
            .location
            .hover_card_with(UpdatesIndicator { location }.hover_card())
    }
}

impl<'model> Indicator<'model> for LocationUpdates<'model> {
    type Reading = Location;

    fn reading(&self) -> Held<'model, Location> {
        Held::from(&self.location_group.location).unlisted_while_absent()
    }

    fn readout(
        &self,
        location: &'model Location,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(update_status_label(location.update_status).to_owned()),
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        location: &'model Location,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            "Updates",
            match location.update_status {
                UpdateStatus::Locating => StatusLook {
                    activity: Activity::Pending,
                    ..StatusLook::default()
                },
                UpdateStatus::Idle => StatusLook::default(),
                UpdateStatus::BeaconDbUnreachable
                | UpdateStatus::BeaconDbRefused
                | UpdateStatus::BeaconDbAnswerInvalid
                | UpdateStatus::DaemonMalfunction => StatusLook {
                    severity: Severity::Critical,
                    ..StatusLook::default()
                },
            },
        )
    }

    fn refresh(&self, _config: &Config) -> Refresh<LocationMessage, LocationInteraction> {
        Refresh::Interaction(LocationInteraction::LookUpAgain)
    }
}
