use std::path::PathBuf;

use sottomano_surfaces::hover_cards::latest_source_value::LatestSourceValue;
use sottomano_system_readings::network_connectivity::tailscale_policy_file::TailscalePolicyFileSource;

pub enum PolicyFileAccess {
    NoApiToken,
    ApiToken {
        token_path: PathBuf,
        policy_file: Box<LatestSourceValue<TailscalePolicyFileSource>>,
    },
}
