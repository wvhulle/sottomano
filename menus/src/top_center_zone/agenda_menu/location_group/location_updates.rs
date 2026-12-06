use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use situo_client::{UpdateStatus, UpdateTrigger};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::weather::situo_location_fix::Location;
use sottomano_toml_config::{Config, severity::Severity};

use super::LocationRowInput;
use crate::group_indicators::{
    node_tree::{
        IndicatorState, NodeAction, NodePlace, NodeStateMessage, NodeValue, PanelItem, PanelNode,
        Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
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

pub(super) fn update_status_look(update_status: UpdateStatus) -> StatusLook {
    match update_status {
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
    }
}

pub struct LocationUpdates {
    pub state: IndicatorState,
}

impl LocationUpdates {
    pub fn name(&self) -> NodeName {
        NodeName::fixed("Updates")
    }

    pub fn presence(&self, location: &SubscribedSnapshot<Location>) -> Presence {
        match NodeValue::from(location).unlisted_while_missing() {
            NodeValue::Missing(cause) => cause.presence,
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Listed,
        }
    }

    pub fn sections(&self, location: &SubscribedSnapshot<Location>) -> Vec<Section> {
        let Some(fix) = location.get() else {
            return Vec::new();
        };
        location.hover_card_with(UpdatesIndicator { location: fix }.hover_card())
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        location: &SubscribedSnapshot<Location>,
    ) -> Element<'node, NodeStateMessage> {
        let look = match location.get() {
            Some(fix) => update_status_look(fix.update_status),
            None => StatusLook::default(),
        };
        status_glyph(
            Phosphor::ArrowsClockwise(Weight::Regular).into(),
            look,
            config.theme.font.icon_size_px,
        )
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        location: &'node SubscribedSnapshot<Location>,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(location)
            .unlisted_while_missing()
            .view(config, |fix| {
                panel_text(
                    &config.theme.font,
                    update_status_label(fix.update_status).to_owned(),
                )
                .into()
            })
    }
}

impl PanelNode for LocationUpdates {
    type Message = NodeStateMessage;
    type Input<'input> = LocationRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: LocationRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, input.location))
                    .value(self.value_view(config, input.location))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config, input.location))
                .value(self.value_view(config, input.location))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.location),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message).into()
    }
}
