use chrono::{DateTime, Utc};
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            shown_hover_card::HoverCard,
        },
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    ShellSource,
    login_session_presence::focus_time_ledger::{Accounting, LAST_DAY, LAST_HOUR},
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, SeverityLimits},
};

use super::SessionFocusState;

pub(super) const CONTEXT_SWITCHES_NAME: &str = "Context switches";

pub struct ContextSwitchRate<'view> {
    pub accounting: Accounting<'view>,
}

impl ShellSource for ContextSwitchRate<'_> {}

impl ContextSwitchRate<'_> {
    fn per_hour(&self, now: DateTime<Utc>) -> usize {
        self.accounting
            .switches_within(LAST_HOUR.ending_at(now), now)
    }

    fn switch_limits(&self) -> SeverityLimits<usize> {
        let config = self.accounting.config;
        SeverityLimits {
            warning: usize::try_from(config.switches_per_hour.warning)
                .expect("usize holds a u32 on supported targets"),
            critical: usize::try_from(config.switches_per_hour.critical)
                .expect("usize holds a u32 on supported targets"),
        }
    }

    pub fn sections(&self, config: &Config, clock: Clock) -> [Section; 1] {
        [Section::shell(
            "Window switches",
            self,
            config,
            clock,
            |switch_rate, _config, clock| switch_rate.switches_body(clock.utc()),
        )]
    }

    fn switches_body(&self, now: DateTime<Utc>) -> SectionBody {
        let last_day = LAST_DAY.ending_at(now);
        let switches_last_day = self.accounting.switches_within(last_day, now);
        let active_last_day = self.accounting.screen_spent(last_day, now);
        let average_span = (switches_last_day > 0).then(|| {
            active_last_day
                / i32::try_from(switches_last_day)
                    .expect("a day holds fewer than i32::MAX focus switches")
        });

        SectionBody {
            caption: Caption::Captioned(
                "A switch is focusing another window, or the same window in another app or \
                 project; refocusing the same one doesn't count."
                    .to_owned(),
            ),
            content: SectionContent::Table(dictionary_table(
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
            )),
        }
    }
}

impl SessionFocusState {
    pub(super) fn context_switch_rate<'view>(
        &'view self,
        config: &'view Config,
    ) -> ContextSwitchRate<'view> {
        ContextSwitchRate {
            accounting: self
                .tracker
                .ledger
                .accounted(&config.panel_menus.agenda.focus_session),
        }
    }
}

pub struct ContextSwitches {
    pub state: IndicatorState,
}

impl ContextSwitches {
    pub fn alert(
        focus_state: &SessionFocusState,
        config: &Config,
        clock: Clock,
    ) -> NodeAlert<NodeStateMessage> {
        let rate = focus_state.context_switch_rate(config);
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
    type FromParent<'parent> = &'parent SessionFocusState;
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
            config: &Config,
            focus_state: &SessionFocusState,
            clock: Clock,
        ) -> Element<'node, NodeStateMessage> {
            panel_figures(
                &config.theme.font,
                format!(
                    "{}/h",
                    focus_state
                        .context_switch_rate(config)
                        .per_hour(clock.utc())
                ),
            )
            .into()
        }

        fn icon_view<'node>(
            state: &IndicatorState,
            config: &Config,
            focus_state: &SessionFocusState,
            clock: Clock,
        ) -> Element<'node, NodeStateMessage> {
            let rate = focus_state.context_switch_rate(config);
            status_glyph(
                Phosphor::Shuffle(Weight::Regular).into(),
                state.recovery.shown_look(
                    StatusLook {
                        severity: Crossing::Above
                            .severity(&rate.per_hour(clock.utc()), &rate.switch_limits()),
                        ..StatusLook::default()
                    },
                    clock,
                ),
                config.theme.font.icon_size_px,
            )
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(&self.state, config, from_parent, clock))
                    .value(value_view(config, from_parent, clock))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(icon_view(&self.state, config, from_parent, clock))
                    .value(value_view(config, from_parent, clock))
                    .view(&self.state, parent_state, config)
            }
            DrawPlacement::Handle(_) => value_view(config, from_parent, clock),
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

impl CardedNode for ContextSwitches {
    fn name(&self) -> NodeName {
        NodeName::fixed(CONTEXT_SWITCHES_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let focus_state = from_parent;
        let sections: Vec<Section> = {
            focus_state
                .context_switch_rate(config)
                .sections(config, clock)
                .into_iter()
                .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
