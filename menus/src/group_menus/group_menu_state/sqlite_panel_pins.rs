use std::collections::BTreeSet;

use diesel::{ExpressionMethods, Insertable, Queryable, RunQueryDsl, SqliteConnection};
use sottomano_surfaces::indicator_group_identity::IndicatorGroupInstance;
use sottomano_system_readings::sqlite_state_store::{
    StoreError, in_state_store, table_schema::panel_pins, with_state_store,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinChange {
    Pin,
    Unpin,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum StoredGroupInstance {
    Sole,
    Named(String),
}

impl From<&IndicatorGroupInstance> for StoredGroupInstance {
    fn from(instance: &IndicatorGroupInstance) -> Self {
        match instance {
            IndicatorGroupInstance::Sole => StoredGroupInstance::Sole,
            IndicatorGroupInstance::Durable(durable)
            | IndicatorGroupInstance::Session { durable, .. } => {
                StoredGroupInstance::Named(durable.clone().into_owned())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum StoredGroupMenuPin {
    Group {
        group_family: String,
        group_instance: StoredGroupInstance,
    },
    Item {
        group_family: String,
        group_instance: StoredGroupInstance,
        indicator_name: String,
    },
}

#[derive(Queryable, Insertable)]
#[diesel(table_name = panel_pins)]
pub(super) struct PanelPinRow {
    pub(super) group_family: String,
    pub(super) group_instance: String,
    pub(super) indicator_name: String,
}

impl From<PanelPinRow> for StoredGroupMenuPin {
    fn from(row: PanelPinRow) -> Self {
        let group_instance = match row.group_instance.as_str() {
            "" => StoredGroupInstance::Sole,
            _ => StoredGroupInstance::Named(row.group_instance),
        };
        match row.indicator_name.as_str() {
            "" => StoredGroupMenuPin::Group {
                group_family: row.group_family,
                group_instance,
            },
            _ => StoredGroupMenuPin::Item {
                group_family: row.group_family,
                group_instance,
                indicator_name: row.indicator_name,
            },
        }
    }
}

impl From<&StoredGroupMenuPin> for PanelPinRow {
    fn from(pin: &StoredGroupMenuPin) -> Self {
        match pin {
            StoredGroupMenuPin::Group {
                group_family,
                group_instance,
            } => Self {
                group_family: group_family.clone(),
                group_instance: group_instance.stored_name().to_owned(),
                indicator_name: String::new(),
            },
            StoredGroupMenuPin::Item {
                group_family,
                group_instance,
                indicator_name,
            } => Self {
                group_family: group_family.clone(),
                group_instance: group_instance.stored_name().to_owned(),
                indicator_name: indicator_name.clone(),
            },
        }
    }
}

impl StoredGroupInstance {
    fn stored_name(&self) -> &str {
        match self {
            StoredGroupInstance::Sole => "",
            StoredGroupInstance::Named(instance_name) => instance_name,
        }
    }
}

pub async fn load() -> BTreeSet<StoredGroupMenuPin> {
    with_state_store("group menu pins: load failed", read_pins)
        .await
        .unwrap_or_default()
}

pub async fn save(pin: StoredGroupMenuPin, pin_change: PinChange) -> Result<(), StoreError> {
    in_state_store(move |connection| write_pin(connection, &pin, pin_change)).await
}

fn read_pins(
    connection: &mut SqliteConnection,
) -> Result<BTreeSet<StoredGroupMenuPin>, StoreError> {
    Ok(panel_pins::table
        .load::<PanelPinRow>(connection)?
        .into_iter()
        .map(StoredGroupMenuPin::from)
        .collect())
}

fn write_pin(
    connection: &mut SqliteConnection,
    pin: &StoredGroupMenuPin,
    pin_change: PinChange,
) -> Result<(), StoreError> {
    let row = PanelPinRow::from(pin);
    match pin_change {
        PinChange::Pin => diesel::insert_or_ignore_into(panel_pins::table)
            .values(row)
            .execute(connection)?,
        PinChange::Unpin => diesel::delete(panel_pins::table)
            .filter(panel_pins::group_family.eq(row.group_family))
            .filter(panel_pins::group_instance.eq(row.group_instance))
            .filter(panel_pins::indicator_name.eq(row.indicator_name))
            .execute(connection)?,
    };
    Ok(())
}

impl StoredGroupMenuPin {
    pub(super) fn belongs_to(&self, group: &StoredGroupMenuPin) -> bool {
        match (self, group) {
            (
                StoredGroupMenuPin::Item {
                    group_family,
                    group_instance,
                    ..
                },
                StoredGroupMenuPin::Group {
                    group_family: wanted_family,
                    group_instance: wanted_instance,
                },
            ) => group_family == wanted_family && group_instance == wanted_instance,
            _ => false,
        }
    }
}
