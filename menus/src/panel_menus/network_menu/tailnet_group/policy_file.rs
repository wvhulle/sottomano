use iced::alignment::Horizontal;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::{
    SnapshotSource,
    network_connectivity::tailscale_policy_file::{
        ACCESS_CONTROLS_URL, PolicyRule, PolicySshAction, PolicySshRule, TailscalePolicyFile,
    },
};
use sottomano_toml_config::Config;

use super::{
    TailnetGroup, TailnetInteraction, TailnetMessage, policy_file_access::PolicyFileAccess,
};
use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        panel_node::{ErasedNode, Held, Indicator, PanelNode, Presence, Refresh, SharedSource},
    },
    panel_menus::network_menu::tailnet_group::Tailscale,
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

pub(super) fn tailscale_policy_file_sections(
    tailscale_policy_file: &TailscalePolicyFile,
) -> Vec<Section> {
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

pub struct PolicyFile<'model> {
    pub tailnet_group: &'model TailnetGroup,
}

impl<'model> PanelNode<'model> for PolicyFile<'model> {
    type Message = TailnetMessage;
    type Interaction = TailnetInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed("Policy file")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Scroll(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let tailnet_group = self.tailnet_group;
        tailnet_group
            .policy_file_access
            .sections()
            .into_iter()
            .map(ErasedNode::from)
            .chain([SharedSource::listed(TailscalePolicyFile::NAME, move || {
                tailnet_group.policy_file_access.card_sources()
            })])
            .collect()
    }
}

impl<'model> Indicator<'model> for PolicyFile<'model> {
    type Reading = Tailscale;

    fn reading(&self) -> Held<'model, Tailscale> {
        Held::from(&self.tailnet_group.tailscale).unlisted_while_absent()
    }

    fn listed(&self, tailscale: &'model Tailscale) -> Presence {
        match (tailscale, &self.tailnet_group.policy_file_access) {
            (Tailscale::Running(_), PolicyFileAccess::ApiToken { .. }) => Presence::Listed,
            _ => Presence::Unlisted,
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<TailnetMessage, TailnetInteraction> {
        Refresh::Interaction(TailnetInteraction::Refresh)
    }
}
