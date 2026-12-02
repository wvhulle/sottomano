use std::collections::BTreeSet;

use diesel::{ExpressionMethods, Insertable, Queryable, RunQueryDsl, SqliteConnection};
use sottomano_db_migrations::table_schema::panel_pins;
use sottomano_surfaces::indicator_group_identity::IndicatorGroupInstance;
use sottomano_system_readings::sqlite_state_store::{StoreError, in_state_store, with_state_store};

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
struct PanelPinRow {
    group_family: String,
    group_instance: String,
    indicator_name: String,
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use sottomano_surfaces::indicator_group_identity::{
        IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupInstance,
    };

    #[test]
    fn namesake_session_instances_differ_but_store_the_same_name() {
        let player_on_bus = |session: &'static str| IndicatorGroupIdentity {
            family: IndicatorGroupFamily::Media,
            instance: IndicatorGroupInstance::Session {
                durable: "Firefox".into(),
                session: session.into(),
            },
        };
        assert_ne!(player_on_bus(":1.40"), player_on_bus(":1.41"));
        assert_eq!(
            StoredGroupInstance::from(&player_on_bus(":1.40").instance),
            StoredGroupInstance::from(&player_on_bus(":1.41").instance)
        );
    }

    use diesel::SqliteConnection;
    use sottomano_system_readings::sqlite_state_store::migrated_in_memory_store;

    use super::{PinChange, StoredGroupInstance, StoredGroupMenuPin, read_pins, write_pin};

    fn gpu_group() -> StoredGroupMenuPin {
        StoredGroupMenuPin::Group {
            group_family: "gpu".to_owned(),
            group_instance: StoredGroupInstance::Sole,
        }
    }

    fn gpu_load_indicator() -> StoredGroupMenuPin {
        StoredGroupMenuPin::Item {
            group_family: "gpu".to_owned(),
            group_instance: StoredGroupInstance::Sole,
            indicator_name: "gpu_load".to_owned(),
        }
    }

    fn pins_added_since(
        connection: &mut SqliteConnection,
        migrated_pins: &BTreeSet<StoredGroupMenuPin>,
    ) -> Vec<StoredGroupMenuPin> {
        read_pins(connection)
            .unwrap()
            .difference(migrated_pins)
            .cloned()
            .collect()
    }

    #[test]
    fn a_pin_survives_a_round_trip() {
        let mut connection = migrated_in_memory_store();
        let migrated_pins = read_pins(&mut connection).unwrap();
        write_pin(&mut connection, &gpu_group(), PinChange::Pin).unwrap();
        write_pin(&mut connection, &gpu_group(), PinChange::Pin).unwrap();
        assert_eq!(
            pins_added_since(&mut connection, &migrated_pins),
            [gpu_group()]
        );
    }

    #[test]
    fn unpinning_removes_the_stored_pin() {
        let mut connection = migrated_in_memory_store();
        let migrated_pins = read_pins(&mut connection).unwrap();
        write_pin(&mut connection, &gpu_group(), PinChange::Pin).unwrap();
        write_pin(&mut connection, &gpu_group(), PinChange::Unpin).unwrap();
        assert!(pins_added_since(&mut connection, &migrated_pins).is_empty());
    }

    #[test]
    fn item_and_group_pins_of_one_group_coexist() {
        let mut connection = migrated_in_memory_store();
        let migrated_pins = read_pins(&mut connection).unwrap();
        write_pin(&mut connection, &gpu_load_indicator(), PinChange::Pin).unwrap();
        write_pin(&mut connection, &gpu_group(), PinChange::Pin).unwrap();
        write_pin(&mut connection, &gpu_group(), PinChange::Unpin).unwrap();
        assert_eq!(
            pins_added_since(&mut connection, &migrated_pins),
            [gpu_load_indicator()]
        );
    }

    fn firefox_player_group() -> StoredGroupMenuPin {
        StoredGroupMenuPin::Group {
            group_family: "media".to_owned(),
            group_instance: StoredGroupInstance::Named("Firefox".to_owned()),
        }
    }

    #[test]
    fn sole_and_named_instance_pins_round_trip_apart() {
        let mut connection = migrated_in_memory_store();
        let migrated_pins = read_pins(&mut connection).unwrap();
        write_pin(&mut connection, &gpu_group(), PinChange::Pin).unwrap();
        write_pin(&mut connection, &firefox_player_group(), PinChange::Pin).unwrap();
        assert_eq!(
            pins_added_since(&mut connection, &migrated_pins),
            [gpu_group(), firefox_player_group()]
        );
    }
}
