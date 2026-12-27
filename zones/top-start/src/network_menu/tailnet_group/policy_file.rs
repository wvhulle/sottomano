use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    path::PathBuf,
};

use corredo::theming::text_color;
use iced::{Element, Subscription, alignment::Horizontal};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndexedIndicator, IndicatorNode, IndicatorState, Liveness, NodeAction,
    Presence, PressStates, SectionNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
};
use sottomano_system_readings::{
    Source,
    network_connectivity::tailscale_policy_file::{
        ACCESS_CONTROLS_URL, PolicyRule, PolicySshAction, PolicySshRule, TailscalePolicyFile,
        TailscalePolicyFileSource,
    },
};
use sottomano_toml_config::Config;

use super::{TailnetGroup, TailnetIndicatorMessage, TailnetInput, running_presence};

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

fn policy_rule_section(rules: &[PolicyRule]) -> SectionBody {
    if rules.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("none in the policy file".into()),
        };
    }
    SectionBody::from(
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
}

fn policy_ssh_section(ssh_rules: &[PolicySshRule]) -> SectionBody {
    if ssh_rules.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("none in the policy file".into()),
        };
    }
    SectionBody::from(headed_table(
        [
            ColumnHeading::titled("Destination").align_x(Horizontal::Left),
            ColumnHeading::titled("Users").align_x(Horizontal::Left),
            ColumnHeading::titled("Action").align_x(Horizontal::Left),
        ],
        ssh_rules.iter().map(policy_ssh_rule_table_row),
    ))
}

fn tailscale_policy_file_section(tailscale_policy_file: &TailscalePolicyFile) -> SectionBody {
    let exit_node_approvers_entry = (!tailscale_policy_file.exit_node_auto_approvers.is_empty())
        .then(|| {
            LabeledValue::new(
                "Exit nodes auto-approved for",
                tailscale_policy_file.exit_node_auto_approvers.join(", "),
            )
        });
    SectionBody::from(dictionary_table(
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
    ))
}

pub struct PolicyFile {
    pub token_path: PathBuf,
    pub policy_file: LatestSourceValue<TailscalePolicyFileSource>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PolicyFileSection {
    Administration,
    Grants,
    Acls,
    SshRules,
}

pub fn policy_file_indicator(
    token_path: PathBuf,
) -> IndexedIndicator<PolicyFile, PolicyFileSection, (), TailnetGroup> {
    IndexedIndicator {
        node: PolicyFile {
            token_path,
            policy_file: LatestSourceValue::default(),
        },
        sections: BTreeMap::from([
            (
                PolicyFileSection::Administration,
                SectionNode::<PolicyFile, TailnetGroup>::listed(
                    TailscalePolicyFileSource::NAME,
                    |node, _input, _config, _clock| {
                        node.policy_file.section(tailscale_policy_file_section)
                    },
                ),
            ),
            (
                PolicyFileSection::Grants,
                SectionNode::<PolicyFile, TailnetGroup>::listed(
                    "Grants",
                    |node, _input, _config, _clock| {
                        node.policy_file
                            .section(|policy| policy_rule_section(&policy.grant_rules))
                    },
                ),
            ),
            (
                PolicyFileSection::Acls,
                SectionNode::<PolicyFile, TailnetGroup>::listed(
                    "ACLs",
                    |node, _input, _config, _clock| {
                        node.policy_file
                            .section(|policy| policy_rule_section(&policy.acl_rules))
                    },
                ),
            ),
            (
                PolicyFileSection::SshRules,
                SectionNode::<PolicyFile, TailnetGroup>::listed(
                    "SSH rules",
                    |node, _input, _config, _clock| {
                        node.policy_file
                            .section(|policy| policy_ssh_section(&policy.ssh_rules))
                    },
                ),
            ),
        ]),
        press_states: PressStates::default(),
    }
}

impl Display for PolicyFile {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Policy file")
    }
}

impl IndicatorNode<TailnetGroup> for PolicyFile {
    fn presence(&self, input: TailnetInput<'_>) -> Presence {
        running_presence(input.tailscale)
    }

    fn icon<'node>(
        &'node self,
        _input: TailnetInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, TailnetIndicatorMessage> {
        IconGlyph::from(Phosphor::Scroll(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn update(
        &mut self,
        message: TailnetIndicatorMessage,
        _input: TailnetInput<'_>,
        _state: &mut ChildState,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<TailnetIndicatorMessage>> {
        if let TailnetIndicatorMessage::PolicyFile(delivery) = message {
            self.policy_file.receive(delivery, clock);
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        input: TailnetInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<TailnetIndicatorMessage> {
        match liveness {
            Liveness::Open => input
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(TailscalePolicyFileSource {
                        system_bus,
                        key_file: self.token_path.clone(),
                    })
                })
                .map(TailnetIndicatorMessage::PolicyFile),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}
