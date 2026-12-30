use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::{localized_quantities::Quantity, localized_time::LocalizedTimeFormat},
    shell_theme::{
        engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        copilot_usage::{CopilotFree, CopilotFreeSource, QuotaReset, USER_ENDPOINT},
        subscription_plan::SubscriptionPlan,
    },
};
use sottomano_toml_config::{Config, secrets::StoredSecret, severity::Severity};

use super::{CopilotIndicatorMessage, CopilotUsageGroup, CopilotUsageInput};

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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CopilotFreeSection {
    Quota,
}

pub struct CopilotFreeQuota {
    pub state: ChildState,
    pub free: LatestSourceValue<CopilotFreeSource>,
    pub sections: BTreeMap<CopilotFreeSection, SectionNode<CopilotFreeQuota>>,
}

impl From<&StoredSecret> for CopilotFreeQuota {
    fn from(stored_secret: &StoredSecret) -> Self {
        Self {
            state: ChildState::default(),
            free: LatestSourceValue::keyed_by_secret(stored_secret),
            sections: BTreeMap::from([(
                CopilotFreeSection::Quota,
                SectionNode::<CopilotFreeQuota>::listed(
                    CopilotFreeSource::NAME,
                    |node, _input, _config, _clock| node.free.section(copilot_free_section),
                ),
            )]),
        }
    }
}

impl CopilotFreeQuota {
    fn status_look(&self) -> StatusLook {
        StatusLook {
            severity: self.free.get().map_or(Severity::Normal, free_severity),
            ..StatusLook::default()
        }
    }
}

impl Display for CopilotFreeQuota {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(CopilotFreeSource::NAME)
    }
}

impl Index<CopilotFreeSection> for CopilotFreeQuota {
    type Output = SectionNode<CopilotFreeQuota>;

    fn index(&self, section: CopilotFreeSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CopilotFreeQuota {
    type ChildKey = CopilotFreeSection;
    type Child = SectionNode<CopilotFreeQuota>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = CopilotUsageInput<'parent>;
    type Message = CopilotIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = CopilotFreeSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<CopilotUsageGroup> for CopilotFreeQuota {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: CopilotUsageInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(&self.free).presence(|_free| Presence::Listed)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::ChatCircleDots(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: CopilotUsageInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, CopilotIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            self.state
                .indicator()
                .recovery
                .shown_look(self.status_look(), clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        _input: CopilotUsageInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, CopilotIndicatorMessage> {
        let look = self
            .state
            .indicator()
            .recovery
            .shown_look(self.status_look(), clock);
        ControlledValue::Uncontrolled(NodeValue::from(&self.free).view(config, |free| {
            panel_figures(&config.theme.font, format!("{} chats", free.chat))
                .style(look.text_style())
                .into()
        }))
    }

    fn update(
        &mut self,
        message: CopilotIndicatorMessage,
        _input: CopilotUsageInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<CopilotIndicatorMessage>> {
        let CopilotIndicatorMessage::FreeQuota(delivery) = message else {
            return NodeAction::None;
        };
        self.free.receive(delivery, clock);
        let Some(reading) = self.free.get() else {
            return NodeAction::None;
        };
        self.state
            .indicator_mut()
            .observed(free_severity(reading), config, clock)
    }

    fn subscription(
        &self,
        input: CopilotUsageInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<CopilotIndicatorMessage> {
        let StoredSecret::Present(gh_auth_token) = input.gh_auth_token else {
            return Subscription::none();
        };
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => input
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(CopilotFreeSource {
                        system_bus,
                        key_file: gh_auth_token.clone(),
                    })
                })
                .map(CopilotIndicatorMessage::FreeQuota),
        }
    }
}
