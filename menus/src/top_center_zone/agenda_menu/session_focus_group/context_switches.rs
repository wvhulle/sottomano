use chrono::{DateTime, Utc};
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_readings::login_session_presence::focus_time_ledger::{
    Accounting, LAST_DAY, LAST_HOUR,
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, SeverityLimits},
};

use super::SessionFocusReadings;
use crate::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, PanelItem,
        PanelNode, PlacedReading,
    },
};

pub(super) const CONTEXT_SWITCHES_NAME: &str = "Context switches";

pub struct ContextSwitchRate<'view> {
    pub accounting: Accounting<'view>,
}

impl ContextSwitchRate<'_> {
    fn per_hour(&self, now: DateTime<Utc>) -> usize {
        self.accounting
            .switches_within(LAST_HOUR.ending_at(now), now)
    }

    fn switch_limits(&self) -> SeverityLimits<usize> {
        let config = self.accounting.config;
        SeverityLimits {
            warning: usize::try_from(config.switches_per_hour_warning)
                .expect("usize holds a u32 on supported targets"),
            critical: usize::try_from(config.switches_per_hour_critical)
                .expect("usize holds a u32 on supported targets"),
        }
    }

    pub fn sections(&self, now: DateTime<Utc>) -> [Section; 1] {
        let last_day = LAST_DAY.ending_at(now);
        let switches_last_day = self.accounting.switches_within(last_day, now);
        let active_last_day = self.accounting.screen_spent(last_day, now);
        let average_span = (switches_last_day > 0).then(|| {
            active_last_day
                / i32::try_from(switches_last_day)
                    .expect("a day holds fewer than i32::MAX focus switches")
        });
        let samples = Section::new(
            SectionTitle::captioned(
                "Window switches".to_owned(),
                "A switch is focusing another window, or the same window in another app or \
                 project; refocusing the same one doesn't count."
                    .to_owned(),
            ),
            dictionary_table(
                [
                    Some(
                        LabeledValue::new(
                            "Switches in the last hour",
                            Quantity::count(self.per_hour(now)),
                        )
                        .level(
                            Crossing::Above.severity(&self.per_hour(now), &self.switch_limits()),
                        ),
                    ),
                    Some(LabeledValue::new(
                        "Switches in the last 24 hours",
                        Quantity::count(switches_last_day),
                    )),
                    average_span.map(|span| {
                        LabeledValue::new("Average time per window", ValueCell::duration(span))
                    }),
                    Some(LabeledValue::new(
                        "Active time in the last hour",
                        ValueCell::duration(
                            self.accounting.screen_spent(LAST_HOUR.ending_at(now), now),
                        ),
                    )),
                ]
                .into_iter()
                .flatten(),
            ),
        );
        [samples]
    }
}

impl SessionFocusReadings {
    pub(super) fn context_switch_rate<'view>(
        &'view self,
        config: &'view Config,
    ) -> ContextSwitchRate<'view> {
        ContextSwitchRate {
            accounting: self
                .tracker
                .ledger
                .accounted(&config.panel_menus.agenda.session_focus),
        }
    }
}

pub struct ContextSwitches {
    pub state: IndicatorState,
}

impl ContextSwitches {
    pub fn alert(
        &self,
        readings: &SessionFocusReadings,
        config: &Config,
        clock: Clock,
    ) -> NodeAlert<NodeStateMessage> {
        let rate = readings.context_switch_rate(config);
        NodeAlert::crossing(
            Crossing::Above,
            &rate.per_hour(clock.utc()),
            &rate.switch_limits(),
            |rate| format!("{rate} switches per hour"),
        )
    }
}

impl PanelNode for ContextSwitches {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, SessionFocusReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: PlacedReading<'node, SessionFocusReadings>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &Config,
            readings: &SessionFocusReadings,
            clock: Clock,
        ) -> Element<'node, NodeStateMessage> {
            panel_text(
                &config.theme.font,
                format!(
                    "{}/h",
                    readings.context_switch_rate(config).per_hour(clock.utc())
                ),
            )
            .into()
        }

        fn icon_view<'node>(
            config: &Config,
            readings: &SessionFocusReadings,
            clock: Clock,
        ) -> Element<'node, NodeStateMessage> {
            let rate = readings.context_switch_rate(config);
            status_glyph(
                Phosphor::Shuffle(Weight::Regular).into(),
                StatusLook {
                    severity: Crossing::Above
                        .severity(&rate.per_hour(clock.utc()), &rate.switch_limits()),
                    ..StatusLook::default()
                },
                config.theme.font.icon_size_px,
            )
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, input.reading, clock))
                    .value(value_view(config, input.reading, clock))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, input.reading, clock))
                .value(value_view(config, input.reading, clock))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading, clock),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl HoverCarded for ContextSwitches {
    type CardInput<'input> = PlacedReading<'input, SessionFocusReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(CONTEXT_SWITCHES_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = {
            readings
                .context_switch_rate(config)
                .sections(clock.utc())
                .into_iter()
                .collect()
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
