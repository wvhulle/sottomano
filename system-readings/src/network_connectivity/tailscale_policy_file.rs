use std::{path::PathBuf, time::Duration};

use futures::{Stream, StreamExt};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    PolledSource, Source,
    network_connectivity::internet_connectivity_gate,
    secret_file_reads::{AuthenticatedFetchError, read_secret},
    system_protocol_clients::{
        dbus_desktop_buses::{OnBus, SystemBus},
        http_json_client::HttpJsonClient,
    },
};

const TAILSCALE_POLICY_FILE_POLLING: Duration = Duration::from_mins(5);

const POLICY_FILE_URL: &str = "https://api.tailscale.com/api/v2/tailnet/-/acl";
pub const ACCESS_CONTROLS_URL: &str = "https://login.tailscale.com/admin/acls";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyRule {
    pub sources: Vec<String>,
    pub destinations: Vec<String>,
    pub permissions: Vec<String>,
    pub routed_via: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicySshRule {
    pub sources: Vec<String>,
    pub destinations: Vec<String>,
    pub login_users: Vec<String>,
    pub action: PolicySshAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PolicySshAction {
    Accept,
    Check,
    #[serde(other)]
    Unrecognized,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailscalePolicyFile {
    pub grant_rules: Vec<PolicyRule>,
    pub acl_rules: Vec<PolicyRule>,
    pub ssh_rules: Vec<PolicySshRule>,
    pub exit_node_auto_approvers: Vec<String>,
}

#[derive(Deserialize)]
struct PolicyFileJson {
    #[serde(default)]
    acls: Vec<AclRuleJson>,
    #[serde(default)]
    grants: Vec<GrantRuleJson>,
    #[serde(default)]
    ssh: Vec<SshRuleJson>,
    #[serde(rename = "autoApprovers", default)]
    auto_approvers: AutoApproversJson,
}

#[derive(Deserialize, Default)]
struct AutoApproversJson {
    #[serde(rename = "exitNode", default)]
    exit_node: Vec<String>,
}

#[derive(Deserialize)]
struct SshRuleJson {
    #[serde(default)]
    src: Vec<String>,
    #[serde(default)]
    dst: Vec<String>,
    #[serde(default)]
    users: Vec<String>,
    action: PolicySshAction,
}

#[derive(Deserialize, Default)]
#[serde(untagged)]
enum AclProtocolJson {
    Named(String),
    Numbered(u64),
    #[default]
    Unspecified,
}

impl From<AclProtocolJson> for Vec<String> {
    fn from(protocol: AclProtocolJson) -> Self {
        match protocol {
            AclProtocolJson::Named(protocol_name) => vec![protocol_name],
            AclProtocolJson::Numbered(protocol_number) => vec![protocol_number.to_string()],
            AclProtocolJson::Unspecified => Vec::new(),
        }
    }
}

#[derive(Deserialize)]
struct AclRuleJson {
    #[serde(default, alias = "users")]
    src: Vec<String>,
    #[serde(default, alias = "ports")]
    dst: Vec<String>,
    #[serde(default)]
    proto: AclProtocolJson,
}

#[derive(Deserialize)]
struct GrantRuleJson {
    #[serde(default)]
    src: Vec<String>,
    #[serde(default)]
    dst: Vec<String>,
    #[serde(default)]
    ip: Vec<String>,
    #[serde(default)]
    app: serde_json::Map<String, Value>,
    #[serde(default)]
    via: Vec<String>,
}

impl From<AclRuleJson> for PolicyRule {
    fn from(acl_rule: AclRuleJson) -> Self {
        Self {
            sources: acl_rule.src,
            destinations: acl_rule.dst,
            permissions: acl_rule.proto.into(),
            routed_via: Vec::new(),
        }
    }
}

impl From<SshRuleJson> for PolicySshRule {
    fn from(ssh_rule: SshRuleJson) -> Self {
        Self {
            sources: ssh_rule.src,
            destinations: ssh_rule.dst,
            login_users: ssh_rule.users,
            action: ssh_rule.action,
        }
    }
}

impl From<GrantRuleJson> for PolicyRule {
    fn from(grant_rule: GrantRuleJson) -> Self {
        Self {
            sources: grant_rule.src,
            destinations: grant_rule.dst,
            permissions: grant_rule
                .ip
                .into_iter()
                .chain(grant_rule.app.into_iter().map(|(capability, _)| capability))
                .collect(),
            routed_via: grant_rule.via,
        }
    }
}

impl From<PolicyFileJson> for TailscalePolicyFile {
    fn from(policy_file: PolicyFileJson) -> Self {
        Self {
            grant_rules: policy_file
                .grants
                .into_iter()
                .map(PolicyRule::from)
                .collect(),
            acl_rules: policy_file.acls.into_iter().map(PolicyRule::from).collect(),
            ssh_rules: policy_file
                .ssh
                .into_iter()
                .map(PolicySshRule::from)
                .collect(),
            exit_node_auto_approvers: policy_file.auto_approvers.exit_node,
        }
    }
}

impl Source for TailscalePolicyFile {
    type SourceError = AuthenticatedFetchError;
    type SourceInputs = OnBus<SystemBus, PathBuf>;

    const NAME: &'static str = "Tailscale policy file";

    fn gate(
        inputs: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        internet_connectivity_gate::online_gate(inputs.bus.clone())
            .map(|access| access.map_err(Self::SourceError::from))
    }
}

impl PolledSource for TailscalePolicyFile {
    const POLL_PERIOD: Duration = TAILSCALE_POLICY_FILE_POLLING;

    type PollState = HttpJsonClient;

    async fn poll(
        inputs: &Self::SourceInputs,
        http_client: &mut HttpJsonClient,
    ) -> Result<Self, Self::SourceError> {
        Self::poll(http_client, inputs.inputs.clone()).await
    }
}

impl TailscalePolicyFile {
    async fn poll(
        http_client: &HttpJsonClient,
        token_path: PathBuf,
    ) -> Result<Self, AuthenticatedFetchError> {
        let token = read_secret(&token_path)?;
        let authorization = format!("Bearer {token}");
        let policy_file: PolicyFileJson = http_client
            .get_json(
                POLICY_FILE_URL,
                &[
                    ("Authorization", &authorization),
                    ("Accept", "application/json"),
                ],
            )
            .await?;
        Ok(policy_file.into())
    }
}
