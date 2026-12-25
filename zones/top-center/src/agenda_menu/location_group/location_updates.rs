use std::time::Duration;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use situo_location_proxy::{LocationUpdate, UpdateStatus, UpdateTrigger};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, NodeValue,
    PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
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
use sottomano_system_readings::weather::situo_location_fix::LocationUpdateSource;
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::time::second;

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

impl PanelNode for LocationUpdates {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<LocationUpdateSource>;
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
            location: &'node LatestSourceValue<LocationUpdateSource>,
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

        fn icon_view<'node>(
            config: &Config,
            location: &LatestSourceValue<LocationUpdateSource>,
            state: &IndicatorState,
            clock: Clock,
        ) -> Element<'node, NodeStateMessage> {
            let look = match location.get() {
                Some(fix) => update_status_look(fix.update_status),
                None => StatusLook::default(),
            };
            let look = state.recovery.shown_look(look, clock);
            status_glyph(
                Phosphor::ArrowsClockwise(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, from_parent, &self.state, clock))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(icon_view(config, from_parent, &self.state, clock))
                    .value(value_view(config, from_parent))
                    .view(&self.state, parent_state, config)
            }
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

impl CardedNode for LocationUpdates {
    fn name(&self) -> NodeName {
        NodeName::fixed("Updates")
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let location = from_parent;
        let sections =
            [location.section(|fix| SectionBody::from(&UpdatesIndicator { location: fix }))];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
