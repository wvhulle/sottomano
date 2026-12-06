use std::path::PathBuf;

use sottomano_system_readings::network_connectivity::tailscale_policy_file::TailscalePolicyFile;

use crate::group_indicators::subscribed_snapshot::SubscribedSnapshot;

pub enum PolicyFileAccess {
    NoApiToken,
    ApiToken {
        token_path: PathBuf,
        policy_file: Box<SubscribedSnapshot<TailscalePolicyFile>>,
    },
}
