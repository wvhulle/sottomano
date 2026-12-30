use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    time::Duration,
};

use corredo::popovers::ControlledValue;
use iced::Element;
use situo_location_proxy::{LocationUpdate, UpdateStatus, UpdateTrigger};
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
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{Source, weather::situo_location_fix::LocationUpdateSource};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::time::second;

use super::LocationGroup;

pub struct UpdatesIndicator<'view> {
    pub location: &'view LocationUpdate,
}

impl From<&UpdatesIndicator<'_>> for SectionBody {
    fn from(updates_indicator: &UpdatesIndicator<'_>) -> Self {
        let status_rows = [LabeledValue::new(
            "Last lookup",
            update_status_label(updates_indicator.location.update_status),
        )];
        let schedule_rows = [
            LabeledValue::new(
                "Fallback interval",
                ValueCell::duration(Duration::from_secs_f64(
                    updates_indicator
                        .location
                        .update_schedule
                        .fallback_interval
                        .get::<second>(),
                )),
            ),
            LabeledValue::new(
                "Cell check interval",
                ValueCell::duration(Duration::from_secs_f64(
                    updates_indicator
                        .location
                        .update_schedule
                        .cell_check_interval
                        .get::<second>(),
                )),
            ),
        ];
        let trigger_rows = ALL_UPDATE_TRIGGERS.map(|update_trigger| {
            let watch_state = if updates_indicator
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
        SectionBody {
            caption: Caption::Captioned(
                "When situo looks up again; the fallback interval applies when nothing else \
                 triggers."
                    .into(),
            ),
            content: SectionContent::Table(dictionary_table(
                status_rows
                    .into_iter()
                    .chain(schedule_rows)
                    .chain(trigger_rows),
            )),
        }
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

fn update_status_look(update_status: UpdateStatus) -> StatusLook {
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
    pub state: ChildState,
    pub sections: BTreeMap<LocationUpdatesSection, SectionNode<LocationUpdates>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LocationUpdatesSection {
    Updates,
}

impl Default for LocationUpdates {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                LocationUpdatesSection::Updates,
                SectionNode::<LocationUpdates>::listed(
                    LocationUpdateSource::NAME,
                    |_node, input, _config, _clock| {
                        input.section(|fix| SectionBody::from(&UpdatesIndicator { location: fix }))
                    },
                ),
            )]),
        }
    }
}

impl Display for LocationUpdates {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Updates")
    }
}

impl Index<LocationUpdatesSection> for LocationUpdates {
    type Output = SectionNode<LocationUpdates>;

    fn index(&self, section: LocationUpdatesSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for LocationUpdates {
    type ChildKey = LocationUpdatesSection;
    type Child = SectionNode<LocationUpdates>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent LatestSourceValue<LocationUpdateSource>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = LocationUpdatesSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<LocationGroup> for LocationUpdates {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &LatestSourceValue<LocationUpdateSource>, _clock: Clock) -> Presence {
        NodeValue::from(input)
            .unlisted_while_missing()
            .presence(|_| Presence::Listed)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::ArrowsClockwise(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: &'node LatestSourceValue<LocationUpdateSource>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Infallible> {
        let look = match input.get() {
            Some(fix) => update_status_look(fix.update_status),
            None => StatusLook::default(),
        };
        status_glyph(
            self.node_glyph(),
            self.state.indicator().recovery.shown_look(look, clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: &'node LatestSourceValue<LocationUpdateSource>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, Infallible> {
        ControlledValue::Uncontrolled(NodeValue::from(input).unlisted_while_missing().view(
            config,
            |fix| {
                panel_text(
                    &config.theme.font,
                    update_status_label(fix.update_status).to_owned(),
                )
                .into()
            },
        ))
    }

    fn reading_changed(
        &mut self,
        input: &LatestSourceValue<LocationUpdateSource>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<Infallible>> {
        match input.get() {
            Some(fix) => self.state.indicator_mut().observed(
                update_status_look(fix.update_status).severity,
                config,
                clock,
            ),
            None => NodeAction::None,
        }
    }
}
