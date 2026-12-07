use std::path::PathBuf;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{
        localized_quantities::{DisplayUnit, Quantity},
        localized_time::LocalizedTimeFormat,
    },
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource,
    ai_usage_spend::{
        copilot_usage::{CopilotMetered, QuotaReset, USER_ENDPOINT},
        subscription_plan::SubscriptionPlan,
        usage_quota::Quota,
    },
    system_protocol_clients::dbus_desktop_buses::{OnBus, SystemBus},
};
use sottomano_toml_config::{Config, secrets::StoredSecret, severity::Severity};

use crate::{
    bottom_end_zone::services_menu::{snapshot_presence, spend_to_level::level_from_used},
    group_indicators::{
        gauge::Gauge,
        indicator_alert::NodeAlert,
        node_tree::{
            BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
            NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
};

fn metered_severity(metered: &CopilotMetered, clock: Clock) -> Severity {
    Quota::worst_severity(&metered.quotas(clock.utc()))
        .unwrap_or_else(|| level_from_used(metered.used_share))
}

pub fn copilot_metered_hover_card(metered: &CopilotMetered) -> Vec<Section> {
    let mut subscription_rows = Vec::new();
    if let SubscriptionPlan::Named(plan) = &metered.plan {
        subscription_rows.push(LabeledValue::new("Plan", plan.as_str()));
    }
    subscription_rows.push(LabeledValue::new("Source", USER_ENDPOINT));
    let mut reset_rows = Vec::new();
    if let QuotaReset::At(at) = metered.reset {
        reset_rows.push(LabeledValue::new(
            "Resets",
            ValueCell::Time {
                at,
                format: LocalizedTimeFormat::Date,
            },
        ));
    }
    vec![
        Section::new("Subscription", dictionary_table(subscription_rows)),
        Section::new(
            metered.quota.clone(),
            dictionary_table(
                [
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
                ]
                .into_iter()
                .chain(reset_rows),
            ),
        ),
    ]
}

pub struct CopilotMeteredQuota {
    pub metered: SubscribedSnapshot<CopilotMetered>,
    pub gh_auth_token: StoredSecret,
    pub state: IndicatorState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum CopilotMeteredMessage {
    Metered(SnapshotFetch<CopilotMetered>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CopilotMeteredMessage {
    fn from(message: NodeStateMessage) -> Self {
        CopilotMeteredMessage::State(message)
    }
}

impl CopilotMeteredQuota {
    pub fn presence(&self) -> Presence {
        snapshot_presence(&self.metered, |_metered| Presence::Listed)
    }

    fn status_look(&self, clock: Clock) -> StatusLook {
        StatusLook {
            severity: self
                .metered
                .get()
                .map_or(Severity::Normal, |metered| metered_severity(metered, clock)),
            ..StatusLook::default()
        }
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        look: StatusLook,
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
            look: StatusLook,
        ) -> Element<'node, CopilotMeteredMessage> {
            status_glyph(
                Phosphor::Gauge(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = self.status_look(clock);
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
                .view(&self.state, parent_state, config),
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
                let alert = NodeAlert::from(metered_severity(metered, clock))
                    .with_quota_windows(metered.quotas(clock.utc()));
                self.state
                    .raised(alert, &self.name(), config, clock, parent_state)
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
                .keyed_snapshot_subscription::<CopilotMetered, PathBuf>(
                    gh_auth_token.clone(),
                    |bus, inputs| OnBus { bus, inputs },
                )
                .map(|(_gh_auth_token, delivery)| CopilotMeteredMessage::Metered(delivery)),
        }
    }
}

impl CardedNode for CopilotMeteredQuota {
    fn name(&self) -> NodeName {
        NodeName::fixed(CopilotMetered::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            self.metered
                .sections_described_by(copilot_metered_hover_card)
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
