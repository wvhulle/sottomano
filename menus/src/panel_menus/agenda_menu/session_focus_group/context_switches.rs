use chrono::{DateTime, Utc};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::login_session_presence::focus_time_ledger::{
    Accounting, LAST_DAY, LAST_HOUR,
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, SeverityLimits},
};

use super::{SessionFocusGroup, SessionFocusMessage};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode},
};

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

impl ContextSwitchRate<'_> {
    pub fn hover_card(&self, clock: Clock) -> Vec<Section> {
        self.sections(clock.utc()).into_iter().collect::<Vec<_>>()
    }
}

impl SessionFocusGroup {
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

pub struct ContextSwitches<'model> {
    pub session_focus: &'model SessionFocusGroup,
}

impl<'model> PanelNode<'model> for ContextSwitches<'model> {
    type Message = SessionFocusMessage;
    type Interaction = SessionFocusMessage;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Context switches")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Shuffle(Weight::Regular).into())
    }

    fn children(&self, config: &'model Config, clock: Clock) -> Vec<Section> {
        self.session_focus
            .context_switch_rate(config)
            .hover_card(clock)
    }
}

impl<'model> Indicator<'model> for ContextSwitches<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        config: &'model Config,
        clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(format!(
                "{}/h",
                self.session_focus
                    .context_switch_rate(config)
                    .per_hour(clock.utc())
            )),
            ..IndicatorReadout::default()
        }
    }

    fn alert(&self, _reading: &'model (), config: &'model Config, clock: Clock) -> IndicatorAlert {
        let rate = self.session_focus.context_switch_rate(config);
        IndicatorAlert::crossing(
            "Context switches",
            Crossing::Above,
            &rate.per_hour(clock.utc()),
            &rate.switch_limits(),
            |rate| format!("{rate} switches per hour"),
        )
    }
}
