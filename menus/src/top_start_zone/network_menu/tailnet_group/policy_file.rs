use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, alignment::Horizontal, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{
            Section, dictionary_table, headed_table, hover_card_source_delivery::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotFetch,
    network_connectivity::tailscale_policy_file::{
        ACCESS_CONTROLS_URL, PolicyRule, PolicySshAction, PolicySshRule, TailscalePolicyFile,
    },
    system_protocol_clients::dbus_desktop_buses::{OnBus, SystemBus},
};
use sottomano_toml_config::Config;

use super::{TailnetReadings, policy_file_access::PolicyFileAccess, running_presence};
use crate::group_indicators::node_tree::{
    BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
    NodeStateMessage, PanelItem, PanelNode, Presence,
};

fn policy_rule_table_row(policy_rule: &PolicyRule) -> TableRecord<3> {
    TableRecord::with_cells(
        policy_rule.sources.join(", "),
        [
            policy_rule.destinations.join(", ").into(),
            policy_rule.permissions.join(", ").into(),
            policy_rule.routed_via.join(", ").into(),
        ],
    )
}

fn policy_ssh_rule_table_row(policy_ssh_rule: &PolicySshRule) -> TableRecord<3> {
    TableRecord::with_cells(
        policy_ssh_rule.sources.join(", "),
        [
            policy_ssh_rule.destinations.join(", ").into(),
            policy_ssh_rule.login_users.join(", ").into(),
            match policy_ssh_rule.action {
                PolicySshAction::Accept => "accept",
                PolicySshAction::Check => "check",
                PolicySshAction::Unrecognized => "unrecognized",
            }
            .into(),
        ],
    )
}

fn policy_rule_section(title: &'static str, rules: &[PolicyRule]) -> Option<Section> {
    (!rules.is_empty()).then(|| {
        Section::new(
            title,
            headed_table(
                [
                    ColumnHeading::titled("Destination").align_x(Horizontal::Left),
                    ColumnHeading::titled("Permits").align_x(Horizontal::Left),
                    ColumnHeading::titled("Via").align_x(Horizontal::Left),
                ],
                rules.iter().map(policy_rule_table_row),
            )
            .without_blank_columns(ValueCell::is_blank),
        )
    })
}

fn policy_ssh_section(ssh_rules: &[PolicySshRule]) -> Option<Section> {
    (!ssh_rules.is_empty()).then(|| {
        Section::new(
            "SSH",
            headed_table(
                [
                    ColumnHeading::titled("Destination").align_x(Horizontal::Left),
                    ColumnHeading::titled("Users").align_x(Horizontal::Left),
                    ColumnHeading::titled("Action").align_x(Horizontal::Left),
                ],
                ssh_rules.iter().map(policy_ssh_rule_table_row),
            ),
        )
    })
}

fn tailscale_policy_file_sections(tailscale_policy_file: &TailscalePolicyFile) -> Vec<Section> {
    let exit_node_approvers_entry = (!tailscale_policy_file.exit_node_auto_approvers.is_empty())
        .then(|| {
            LabeledValue::new(
                "Exit nodes auto-approved for",
                tailscale_policy_file.exit_node_auto_approvers.join(", "),
            )
        });
    let summary_section = Section::new(
        "Administration",
        dictionary_table(
            exit_node_approvers_entry
                .into_iter()
                .chain([LabeledValue::new(
                    "Edit",
                    ValueCell::BrandedLink {
                        label: "Access controls".to_owned(),
                        url: ACCESS_CONTROLS_URL.to_owned(),
                        glyph: SimpleIcon::Tailscale.into(),
                    },
                )]),
        ),
    );
    [
        policy_rule_section("Grants", &tailscale_policy_file.grant_rules),
        policy_rule_section("ACLs", &tailscale_policy_file.acl_rules),
        policy_ssh_section(&tailscale_policy_file.ssh_rules),
        Some(summary_section),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub struct PolicyFile {
    pub access: PolicyFileAccess,
    pub state: IndicatorState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum PolicyFileMessage {
    Fetched(SnapshotFetch<TailscalePolicyFile>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for PolicyFileMessage {
    fn from(message: NodeStateMessage) -> Self {
        PolicyFileMessage::State(message)
    }
}

impl PolicyFile {
    pub const NAME: &str = "Policy file";

    pub fn presence(&self, readings: &TailnetReadings) -> Presence {
        match &self.access {
            PolicyFileAccess::ApiToken { .. } => running_presence(&readings.tailscale),
            PolicyFileAccess::NoApiToken => Presence::Unlisted,
        }
    }
}

impl PanelNode for PolicyFile {
    type Message = PolicyFileMessage;
    type FromParent<'parent> = &'parent TailnetReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, PolicyFileMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, PolicyFileMessage> {
            IconGlyph::from(Phosphor::Scroll(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(icon_view(config)).view(&self.state, parent_state, config)
            }
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: PolicyFileMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<PolicyFileMessage> {
        match message {
            PolicyFileMessage::Fetched(delivery) => {
                if let PolicyFileAccess::ApiToken { policy_file, .. } = &mut self.access {
                    policy_file.receive(delivery, clock);
                }
                NodeAction::None
            }
            PolicyFileMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<PolicyFileMessage> {
        match (self.state.liveness(parent_state), &self.access) {
            (Liveness::Open, PolicyFileAccess::ApiToken { token_path, .. }) => self
                .system_bus
                .keyed_snapshot_subscription::<TailscalePolicyFile, _>(
                    token_path.clone(),
                    |bus, inputs| OnBus { bus, inputs },
                )
                .map(|(_, delivery)| PolicyFileMessage::Fetched(delivery)),
            (Liveness::Shown | Liveness::Closed, _)
            | (Liveness::Open, PolicyFileAccess::NoApiToken) => Subscription::none(),
        }
    }
}

impl CardedNode for PolicyFile {
    fn name(&self) -> NodeName {
        NodeName::fixed(Self::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            match &self.access {
                PolicyFileAccess::NoApiToken => Vec::new(),
                PolicyFileAccess::ApiToken { policy_file, .. } => {
                    policy_file.sections_described_by(tailscale_policy_file_sections)
                }
            }
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
