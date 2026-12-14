use sottomano_panel_nodes::group_indicators::node_tree::NodeValue;
use sottomano_surfaces::hover_cards::latest_source_value::LatestSourceValue;
use sottomano_system_readings::Source;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryFreshness {
    Current,
    Stale,
}

impl<SourceValue: Source> From<&LatestSourceValue<SourceValue>> for DiscoveryFreshness {
    fn from(discovery: &LatestSourceValue<SourceValue>) -> Self {
        match discovery {
            LatestSourceValue::Stale { .. } => DiscoveryFreshness::Stale,
            LatestSourceValue::Current { .. }
            | LatestSourceValue::Awaiting
            | LatestSourceValue::InputsMissing
            | LatestSourceValue::Absent(_)
            | LatestSourceValue::Failed(_) => DiscoveryFreshness::Current,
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
