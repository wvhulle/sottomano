use sottomano_panel_nodes::group_indicators::{
    node_tree::NodeValue, snapshot_absence::Staleness, subscribed_snapshot::SubscribedSnapshot,
};
use sottomano_system_readings::SnapshotSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryFreshness {
    Current,
    Stale,
}

impl<Source: SnapshotSource> From<&SubscribedSnapshot<Source>> for DiscoveryFreshness {
    fn from(discovery: &SubscribedSnapshot<Source>) -> Self {
        match discovery {
            SubscribedSnapshot::Available {
                staleness: Staleness::StaleAfterFailure(_),
                ..
            } => DiscoveryFreshness::Stale,
            SubscribedSnapshot::Available {
                staleness: Staleness::Current,
                ..
            }
            | SubscribedSnapshot::Unavailable { .. } => DiscoveryFreshness::Current,
        }
    }
}

impl DiscoveryFreshness {
    pub fn value<Value>(self, value: &Value) -> NodeValue<'_, Value> {
        match self {
            DiscoveryFreshness::Current => NodeValue::Fresh(value),
            DiscoveryFreshness::Stale => NodeValue::Stale(value),
        }
    }
}
