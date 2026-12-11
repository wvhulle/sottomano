use std::collections::HashMap;

use serde::Deserialize;
use serde_json::{Map, Value};

use super::websocket_session::HomeAssistantFailure;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EntityState {
    pub state: String,
    pub attributes: Map<String, Value>,
}

impl EntityState {
    #[must_use]
    pub fn friendly_name(&self, entity_id: &str) -> String {
        match self.attributes.get("friendly_name").and_then(Value::as_str) {
            Some(friendly_name) => friendly_name.to_owned(),
            None => entity_id.to_owned(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EntityStates {
    pub entities: HashMap<String, EntityState>,
}

#[derive(Debug, Deserialize)]
struct CompressedState {
    #[serde(rename = "s")]
    state: String,
    #[serde(rename = "a", default)]
    attributes: Map<String, Value>,
}

#[derive(Debug, Default, Deserialize)]
struct StateAdditions {
    #[serde(rename = "s")]
    state: Option<String>,
    #[serde(rename = "a", default)]
    attributes: Map<String, Value>,
}

#[derive(Debug, Default, Deserialize)]
struct StateRemovals {
    #[serde(rename = "a", default)]
    attribute_names: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct CompressedChange {
    #[serde(rename = "+", default)]
    additions: StateAdditions,
    #[serde(rename = "-", default)]
    removals: StateRemovals,
}

#[derive(Debug, Deserialize)]
struct CompressedStateDiff {
    #[serde(rename = "a", default)]
    added: HashMap<String, CompressedState>,
    #[serde(rename = "c", default)]
    changed: HashMap<String, CompressedChange>,
    #[serde(rename = "r", default)]
    removed: Vec<String>,
}

impl EntityStates {
    pub fn apply_event(&mut self, event: Value) -> Result<(), HomeAssistantFailure> {
        let state_diff: CompressedStateDiff = serde_json::from_value(event)?;
        for (entity_id, added_state) in state_diff.added {
            self.entities.insert(
                entity_id,
                EntityState {
                    state: added_state.state,
                    attributes: added_state.attributes,
                },
            );
        }
        for (entity_id, change) in state_diff.changed {
            let Some(entity_state) = self.entities.get_mut(&entity_id) else {
                continue;
            };
            if let Some(changed_state) = change.additions.state {
                entity_state.state = changed_state;
            }
            entity_state.attributes.extend(change.additions.attributes);
            for attribute_name in change.removals.attribute_names {
                entity_state.attributes.remove(&attribute_name);
            }
        }
        for entity_id in state_diff.removed {
            self.entities.remove(&entity_id);
        }
        Ok(())
    }
}
