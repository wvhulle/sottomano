use std::collections::BTreeSet;

use diesel::{
    ExpressionMethods, Insertable, QueryDsl, Queryable, RunQueryDsl, Selectable, SelectableHelper,
    SqliteConnection,
    deserialize::{self, FromSql, FromSqlRow},
    expression::AsExpression,
    serialize::{self, IsNull, Output, ToSql},
    sql_types::Text,
    sqlite::{Sqlite, SqliteValue},
};
use sottomano_surfaces::{
    hover_cards::IndicatorKey,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupInstance},
    menu_handles::menu_pins::GroupMenuPin,
};
use sottomano_system_readings::sqlite_state_store::{
    StoreError, in_state_store, table_schema::panel_pins, with_state_store,
};

use crate::group_indicators::node_tree::PinState;

const ABSENT_IN_COLUMN: &str = "";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, AsExpression, FromSqlRow)]
#[diesel(sql_type = Text)]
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

impl ToSql<Text, Sqlite> for StoredGroupInstance {
    fn to_sql<'bytes>(&'bytes self, out: &mut Output<'bytes, '_, Sqlite>) -> serialize::Result {
        match self {
            StoredGroupInstance::Sole => out.set_value(ABSENT_IN_COLUMN),
            StoredGroupInstance::Named(instance_name) => out.set_value(instance_name.as_str()),
        }
        Ok(IsNull::No)
    }
}

impl FromSql<Text, Sqlite> for StoredGroupInstance {
    fn from_sql(value: SqliteValue<'_, '_, '_>) -> deserialize::Result<Self> {
        let stored = <String as FromSql<Text, Sqlite>>::from_sql(value)?;
        Ok(match stored.as_str() {
            ABSENT_IN_COLUMN => StoredGroupInstance::Sole,
            _ => StoredGroupInstance::Named(stored),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, AsExpression, FromSqlRow)]
#[diesel(sql_type = Text)]
pub enum StoredIndicatorName {
    WholeGroup,
    Indicator(String),
}

impl ToSql<Text, Sqlite> for StoredIndicatorName {
    fn to_sql<'bytes>(&'bytes self, out: &mut Output<'bytes, '_, Sqlite>) -> serialize::Result {
        match self {
            StoredIndicatorName::WholeGroup => out.set_value(ABSENT_IN_COLUMN),
            StoredIndicatorName::Indicator(indicator_name) => {
                out.set_value(indicator_name.as_str());
            }
        }
        Ok(IsNull::No)
    }
}

impl FromSql<Text, Sqlite> for StoredIndicatorName {
    fn from_sql(value: SqliteValue<'_, '_, '_>) -> deserialize::Result<Self> {
        let stored = <String as FromSql<Text, Sqlite>>::from_sql(value)?;
        Ok(match stored.as_str() {
            ABSENT_IN_COLUMN => StoredIndicatorName::WholeGroup,
            _ => StoredIndicatorName::Indicator(stored),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Queryable, Selectable, Insertable)]
#[diesel(table_name = panel_pins, check_for_backend(Sqlite))]
pub struct StoredNodeKey {
    pub group_family: IndicatorGroupFamily,
    pub group_instance: StoredGroupInstance,
    pub indicator_name: StoredIndicatorName,
}

impl From<&GroupMenuPin> for StoredNodeKey {
    fn from(pin: &GroupMenuPin) -> Self {
        match pin {
            GroupMenuPin::Group(group) => Self {
                group_family: group.family,
                group_instance: StoredGroupInstance::from(&group.instance),
                indicator_name: StoredIndicatorName::WholeGroup,
            },
            GroupMenuPin::Item(IndicatorKey { group, name }) => Self {
                group_family: group.family,
                group_instance: StoredGroupInstance::from(&group.instance),
                indicator_name: StoredIndicatorName::Indicator(name.clone().into_owned()),
            },
        }
    }
}

pub async fn load() -> BTreeSet<StoredNodeKey> {
    with_state_store("group menu pins: load failed", read_pins)
        .await
        .unwrap_or_default()
}

pub async fn save(target: StoredNodeKey, pin: PinState) -> Result<(), StoreError> {
    in_state_store(move |connection| write_pin(connection, &target, pin)).await
}

fn read_pins(connection: &mut SqliteConnection) -> Result<BTreeSet<StoredNodeKey>, StoreError> {
    Ok(panel_pins::table
        .select(StoredNodeKey::as_select())
        .load(connection)?
        .into_iter()
        .collect())
}

fn write_pin(
    connection: &mut SqliteConnection,
    target: &StoredNodeKey,
    pin: PinState,
) -> Result<(), StoreError> {
    match pin {
        PinState::Pinned => diesel::insert_or_ignore_into(panel_pins::table)
            .values(target)
            .execute(connection)?,
        PinState::Unpinned => diesel::delete(panel_pins::table)
            .filter(panel_pins::group_family.eq(target.group_family))
            .filter(panel_pins::group_instance.eq(&target.group_instance))
            .filter(panel_pins::indicator_name.eq(&target.indicator_name))
            .execute(connection)?,
    };
    Ok(())
}
