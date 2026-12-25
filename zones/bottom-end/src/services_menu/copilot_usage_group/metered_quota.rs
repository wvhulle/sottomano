use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    indicator_alert::NodeAlert,
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GroupState, Liveness, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode, Presence, ToastingState,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{
        localized_quantities::{DisplayUnit, Quantity},
        localized_time::LocalizedTimeFormat,
    },
    shell_theme::{
        alert_recovery::ShownLook, engaged_looks::status_glyph, menu_row_metrics::menu_metrics,
        status_look::StatusLook,
    },
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        copilot_usage::{CopilotMetered, CopilotMeteredSource, QuotaReset, USER_ENDPOINT},
        subscription_plan::SubscriptionPlan,
        usage_quota::Quota,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::{
    Config,
    percentage::Percentage,
    secrets::StoredSecret,
    severity::{Severity, SeverityLimits},
};

use crate::services_menu::spend_to_level::level_from_used;

fn metered_severity(
    metered: &CopilotMetered,
    budget_used: SeverityLimits<Percentage>,
    clock: Clock,
) -> Severity {
    Quota::worst_severity(&metered.quotas(clock.utc()))
        .unwrap_or_else(|| level_from_used(metered.used_share, budget_used))
}

pub fn copilot_metered_section(metered: &CopilotMetered) -> SectionBody {
    let plan_row = match &metered.plan {
        SubscriptionPlan::Named(plan) => Some(LabeledValue::new("Plan", plan.as_str())),
        SubscriptionPlan::Unnamed => None,
    };
    let reset_row = match metered.reset {
        QuotaReset::At(at) => Some(LabeledValue::new(
            "Resets",
            ValueCell::Time {
                at,
                format: LocalizedTimeFormat::Date,
            },
        )),
        QuotaReset::Unannounced => None,
    };
    SectionBody {
        caption: Caption::Captioned(format!("{}, from {USER_ENDPOINT}", metered.quota)),
        content: SectionContent::Table(dictionary_table(
            plan_row
                .into_iter()
                .chain([
                    LabeledValue::new(
                        "Used",
                        Quantity::measured(metered.used, DisplayUnit::Unitless, 2),
                    ),
                    LabeledValue::new(
                        "Used Share",
                        Quantity::share(metered.used_share).decimals(2),
                    ),
                    LabeledValue::new(
                        "Remaining",
                        Quantity::measured(metered.remaining, DisplayUnit::Unitless, 2),
                    ),
                    LabeledValue::new("Limit", Quantity::count(metered.limit)),
                ])
                .chain(reset_row),
        )),
    }
}

pub struct CopilotMeteredQuota {
    pub metered: LatestSourceValue<CopilotMeteredSource>,
    pub gh_auth_token: StoredSecret,
    pub state: ToastingState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum CopilotMeteredMessage {
    Metered(Result<CopilotMetered, <CopilotMeteredSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CopilotMeteredMessage {
    fn from(message: NodeStateMessage) -> Self {
        CopilotMeteredMessage::State(message)
    }
}

impl CopilotMeteredQuota {
    pub fn presence(&self) -> Presence {
        NodeValue::from(&self.metered).presence(|_metered| Presence::Listed)
    }

    fn status_look(&self, config: &Config, clock: Clock) -> StatusLook {
        StatusLook {
            severity: self.metered.get().map_or(Severity::Normal, |metered| {
                metered_severity(metered, config.panel_menus.services.budget_used, clock)
            }),
            ..StatusLook::default()
        }
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        look: ShownLook,
    ) -> Element<'node, CopilotMeteredMessage> {
        NodeValue::from(&self.metered).view(config, |metered| {
            Gauge::new(
                metered.used_share,
                look,
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        })
    }
}

impl PanelNode for CopilotMeteredQuota {
    type Message = CopilotMeteredMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CopilotMeteredMessage> {
        fn icon_view<'node>(
            config: &Config,
            look: ShownLook,
        ) -> Element<'node, CopilotMeteredMessage> {
            status_glyph(
                Phosphor::Gauge(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = self
            .state
            .indicator
            .recovery
            .shown_look(self.status_look(config, clock), clock);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, look))
                    .value(self.value_view(config, look))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, look))
                .value(self.value_view(config, look))
                .view(&self.state.indicator, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, look),
        }
    }

    fn update(
        &mut self,
        message: CopilotMeteredMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CopilotMeteredMessage> {
        match message {
            CopilotMeteredMessage::Metered(delivery) => {
                self.metered.receive(delivery, clock);
                let Some(metered) = self.metered.get() else {
                    return NodeAction::None;
                };
                let alert = NodeAlert::quota_pace(
                    metered_severity(metered, config.panel_menus.services.budget_used, clock),
                    metered.quotas(clock.utc()),
                );
                self.state
                    .raised(&alert, &self.name(), config, clock, parent_state)
            }
            CopilotMeteredMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<CopilotMeteredMessage> {
        let StoredSecret::Present(gh_auth_token) = &self.gh_auth_token else {
            return Subscription::none();
        };
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|bus| {
                    source_subscription(CopilotMeteredSource {
                        system_bus: bus,
                        key_file: gh_auth_token.clone(),
                    })
                })
                .map(CopilotMeteredMessage::Metered),
        }
    }
}

impl CardedNode for CopilotMeteredQuota {
    fn name(&self) -> NodeName {
        NodeName::fixed(CopilotMeteredSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card([self.metered.section(copilot_metered_section)])
    }
}
