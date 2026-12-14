use std::sync::Arc;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::polled_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_quantities::Quantity, localized_time::LocalizedTimeFormat},
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        copilot_usage::{CopilotFree, QuotaReset, USER_ENDPOINT},
        subscription_plan::SubscriptionPlan,
    },
    system_protocol_clients::dbus_desktop_buses::{OnBus, SystemBus},
};
use sottomano_toml_config::{Config, secrets::StoredSecret, severity::Severity};

use crate::services_menu::snapshot_presence;

pub fn copilot_free_section(free: &CopilotFree) -> SectionBody {
    let plan_row = match &free.plan {
        SubscriptionPlan::Named(plan) => Some(LabeledValue::new("Plan", plan.as_str())),
        SubscriptionPlan::Unnamed => None,
    };
    let reset_row = match free.reset {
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
        caption: Caption::Captioned(format!("From {USER_ENDPOINT}")),
        content: SectionContent::Table(dictionary_table(
            plan_row
                .into_iter()
                .chain([
                    LabeledValue::new("Chat left", Quantity::count(free.chat)),
                    LabeledValue::new("Completions left", Quantity::count(free.completions)),
                ])
                .chain(reset_row),
        )),
    }
}

fn free_severity(free: &CopilotFree) -> Severity {
    if free.chat <= 5 {
        Severity::Critical
    } else if free.chat <= 20 {
        Severity::Warning
    } else {
        Severity::Normal
    }
}

pub struct CopilotFreeQuota {
    pub free: LatestSourceValue<CopilotFree>,
    pub gh_auth_token: StoredSecret,
    pub state: IndicatorState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum CopilotFreeMessage {
    Free(Result<Arc<CopilotFree>, <CopilotFree as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CopilotFreeMessage {
    fn from(message: NodeStateMessage) -> Self {
        CopilotFreeMessage::State(message)
    }
}

impl CopilotFreeQuota {
    pub fn presence(&self) -> Presence {
        snapshot_presence(&self.free, |_free| Presence::Listed)
    }

    fn status_look(&self) -> StatusLook {
        StatusLook {
            severity: self.free.get().map_or(Severity::Normal, free_severity),
            ..StatusLook::default()
        }
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        look: StatusLook,
    ) -> Element<'node, CopilotFreeMessage> {
        NodeValue::from(&self.free).view(config, |free| {
            panel_figures(&config.theme.font, format!("{} chats", free.chat))
                .style(look.text_style())
                .into()
        })
    }
}

impl PanelNode for CopilotFreeQuota {
    type Message = CopilotFreeMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CopilotFreeMessage> {
        fn icon_view<'node>(
            config: &Config,
            look: StatusLook,
        ) -> Element<'node, CopilotFreeMessage> {
            status_glyph(
                Phosphor::ChatCircleDots(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = self.status_look();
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
        message: CopilotFreeMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CopilotFreeMessage> {
        match message {
            CopilotFreeMessage::Free(delivery) => {
                self.free.receive_polled(delivery, clock);
                let Some(free) = self.free.get() else {
                    return NodeAction::None;
                };
                self.state.raised(
                    &NodeAlert::from(free_severity(free)),
                    &self.name(),
                    config,
                    clock,
                    parent_state,
                )
            }
            CopilotFreeMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<CopilotFreeMessage> {
        let StoredSecret::Present(gh_auth_token) = &self.gh_auth_token else {
            return Subscription::none();
        };
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|bus| {
                    let subscription_key = gh_auth_token.clone();
                    let inputs = subscription_key.clone();
                    polled_subscription::<CopilotFree>(OnBus { bus, inputs }).with(subscription_key)
                })
                .map(|(_gh_auth_token, delivery)| CopilotFreeMessage::Free(delivery)),
        }
    }
}

impl CardedNode for CopilotFreeQuota {
    fn name(&self) -> NodeName {
        NodeName::fixed(CopilotFree::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card([self.free.section(copilot_free_section)])
    }
}
