use chrono::{DateTime, Utc};
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Section, SectionTitle, dictionary_table, hover_card_source_delivery::HoverCard,
        },
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::login_session_presence::focus_time_ledger::{
    Accounting, LAST_DAY, LAST_HOUR,
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, SeverityLimits},
};

use super::SessionFocusGroup;
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        agenda_menu::session_focus_group::SessionFocusGroupNode, menu_routing::PanelMenusMessage,
    },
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

impl<'view> ContextSwitchRate<'view> {
    pub fn indicator(self, clock: Clock) -> GroupIndicator<'view> {
        GroupIndicator::glyph_only(
            "Context switches",
            Phosphor::Shuffle(Weight::Regular).into(),
        )
        .with_alert(IndicatorAlert::crossing(
            "Context switches",
            Crossing::Above,
            &self.per_hour(clock.utc()),
            &self.switch_limits(),
            |rate| format!("{rate} switches per hour"),
        ))
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(format!("{}/h", self.per_hour(clock.utc()))),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |card_clock| self.hover_card(card_clock)))
    }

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

pub struct ContextSwitchRow<'model> {
    pub group: SessionFocusGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for ContextSwitchRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
