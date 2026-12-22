use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;

use super::{
    AreaPlacement, EntityIcon, HomeArea, HomeEntity, LabelledHome,
    entity_controls::EntityControl,
    entity_state_diffs::EntityStates,
    session_commands::SessionCommand,
    websocket_session::{HomeAssistantFailure, HomeAssistantSession},
};

#[derive(Debug, Deserialize)]
struct NamingAttributes {
    friendly_name: Option<String>,
    #[serde(default)]
    icon: EntityIcon,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LabelRecord {
    pub label_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AreaRecord {
    pub area_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceRecord {
    pub id: String,
    pub area_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EntityRecord {
    pub entity_id: String,
    pub area_id: Option<String>,
    pub device_id: Option<String>,
    #[serde(default)]
    pub labels: Vec<String>,
    pub disabled_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LabelledRegistry {
    pub entity_placements: BTreeMap<String, AreaPlacement>,
}

impl LabelledRegistry {
    pub async fn fetched(
        session: &mut HomeAssistantSession,
        label: &str,
    ) -> Result<Self, HomeAssistantFailure> {
        let labels: Vec<LabelRecord> = session
            .command_reply(SessionCommand::LabelRegistryList)
            .await?;
        let areas: Vec<AreaRecord> = session
            .command_reply(SessionCommand::AreaRegistryList)
            .await?;
        let devices: Vec<DeviceRecord> = session
            .command_reply(SessionCommand::DeviceRegistryList)
            .await?;
        let entities: Vec<EntityRecord> = session
            .command_reply(SessionCommand::EntityRegistryList)
            .await?;
        Self::matching(label, &labels, &areas, &devices, entities)
    }

    pub fn matching(
        label: &str,
        labels: &[LabelRecord],
        areas: &[AreaRecord],
        devices: &[DeviceRecord],
        entities: Vec<EntityRecord>,
    ) -> Result<Self, HomeAssistantFailure> {
        let Some(matched_label) = labels
            .iter()
            .find(|record| record.label_id == label || record.name.eq_ignore_ascii_case(label))
        else {
            return Err(HomeAssistantFailure::LabelUnknown(label.to_owned()));
        };
        let area_names: HashMap<&str, &str> = areas
            .iter()
            .map(|area| (area.area_id.as_str(), area.name.as_str()))
            .collect();
        let device_areas: HashMap<&str, &str> = devices
            .iter()
            .filter_map(|device| Some((device.id.as_str(), device.area_id.as_deref()?)))
            .collect();
        let entity_placements = entities
            .into_iter()
            .filter(|entity| {
                entity.disabled_by.is_none() && entity.labels.contains(&matched_label.label_id)
            })
            .map(|entity| {
                let area_id = match &entity.area_id {
                    Some(entity_area) => Some(entity_area.as_str()),
                    None => entity
                        .device_id
                        .as_deref()
                        .and_then(|device_id| device_areas.get(device_id).copied()),
                };
                let placement =
                    match area_id.and_then(|area_id| Some((area_id, *area_names.get(area_id)?))) {
                        Some((area_id, area_name)) => AreaPlacement::Named {
                            area_name: area_name.to_owned(),
                            area_id: area_id.to_owned(),
                        },
                        None => AreaPlacement::Unplaced,
                    };
                (entity.entity_id, placement)
            })
            .collect();
        Ok(Self { entity_placements })
    }

    #[must_use]
    pub fn labelled_entity_ids(&self) -> Vec<&str> {
        self.entity_placements.keys().map(String::as_str).collect()
    }

    pub fn labelled_home(
        &self,
        states: &EntityStates,
    ) -> Result<LabelledHome, HomeAssistantFailure> {
        let mut areas: BTreeMap<&AreaPlacement, Vec<HomeEntity>> = BTreeMap::new();
        self.entity_placements
            .iter()
            .try_for_each(|(entity_id, placement)| {
                let Some(entity_state) = states.entities.get(entity_id) else {
                    return Ok(());
                };
                let naming = NamingAttributes::deserialize(&entity_state.attributes)?;
                areas.entry(placement).or_default().push(HomeEntity {
                    entity_id: entity_id.clone(),
                    friendly_name: naming.friendly_name.unwrap_or_else(|| entity_id.clone()),
                    state_text: entity_state.state.clone(),
                    icon: naming.icon,
                    control: EntityControl::decoded(
                        entity_id,
                        &entity_state.state,
                        &entity_state.attributes,
                    )?,
                });
                Ok::<(), HomeAssistantFailure>(())
            })?;
        Ok(LabelledHome {
            areas: areas
                .into_iter()
                .map(|(placement, mut entities)| {
                    entities.sort_by(|left, right| left.friendly_name.cmp(&right.friendly_name));
                    HomeArea {
                        placement: placement.clone(),
                        entities,
                    }
                })
                .collect(),
        })
    }
}
