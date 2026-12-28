use std::collections::HashSet;

use diesel::{ExpressionMethods, QueryDsl, RunQueryDsl, SqliteConnection};
use sottomano_surfaces::menu_handles::menu_pins::GroupMenuPin;
use sottomano_system_readings::sqlite_state_store::{
    StoreError, in_state_store, table_schema::panel_pins, with_state_store,
};

use crate::group_indicators::node_tree::PinState;

pub async fn load() -> HashSet<GroupMenuPin> {
    with_state_store("group menu pins: load failed", read_pins)
        .await
        .unwrap_or_default()
}

pub async fn save(node: GroupMenuPin, pin: PinState) -> Result<(), StoreError> {
    in_state_store(move |connection| write_pin(connection, &node, pin)).await
}

fn read_pins(connection: &mut SqliteConnection) -> Result<HashSet<GroupMenuPin>, StoreError> {
    let node_paths: Vec<String> = panel_pins::table
        .select(panel_pins::node_path)
        .load(connection)?;
    Ok(node_paths
        .iter()
        .filter_map(|node_path| {
            serde_json::from_str(node_path)
                .inspect_err(|error| {
                    tracing::warn!(node_path, error = %error, "stored pin addresses no node");
                })
                .ok()
        })
        .collect())
}

fn write_pin(
    connection: &mut SqliteConnection,
    node: &GroupMenuPin,
    pin: PinState,
) -> Result<(), StoreError> {
    let node_path = serde_json::to_string(&node.remembered())?;
    match pin {
        PinState::Pinned => diesel::insert_or_ignore_into(panel_pins::table)
            .values(panel_pins::node_path.eq(node_path))
            .execute(connection)?,
        PinState::Unpinned => diesel::delete(panel_pins::table)
            .filter(panel_pins::node_path.eq(node_path))
            .execute(connection)?,
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use sottomano_surfaces::{
        indicator_keys::{
            filesystem_indicators::FilesystemIndicatorKey, player_indicators::PlayerIndicatorKey,
        },
        menu_handles::menu_group_keys::{
            AgendaGroupKey, MediaGroupKey, PlayerKey, SessionGroupKey,
        },
        node_paths::{
            IndicatorPath, group_paths::GroupPath, media_paths::MediaIndicatorPath,
            storage_paths::StorageIndicatorPath,
        },
    };
    use sottomano_system_readings::sqlite_state_store::migrated_in_memory_store;

    use super::*;

    fn player_row(bus: &str) -> GroupMenuPin {
        GroupMenuPin::Item(IndicatorPath::Media(MediaIndicatorPath::Player(
            PlayerKey {
                bus: bus.to_owned(),
                player_name: "Mozilla Firefox".to_owned(),
            },
            PlayerIndicatorKey::Lyrics,
        )))
    }

    #[test]
    fn a_fresh_store_pins_notifications_and_the_tray() {
        let pins = read_pins(&mut migrated_in_memory_store()).unwrap();
        assert_eq!(
            pins,
            HashSet::from([
                GroupMenuPin::Group(GroupPath::Agenda(AgendaGroupKey::Notification)),
                GroupMenuPin::Group(GroupPath::Session(SessionGroupKey::Tray)),
            ])
        );
    }

    #[test]
    fn a_pinned_row_is_read_back_by_its_path_until_it_is_unpinned() {
        let mut connection = migrated_in_memory_store();
        let root_usage =
            GroupMenuPin::Item(IndicatorPath::Storage(StorageIndicatorPath::Filesystem(
                PathBuf::from("/"),
                FilesystemIndicatorKey::InodeUsage,
            )));
        write_pin(&mut connection, &root_usage, PinState::Pinned).unwrap();
        assert!(read_pins(&mut connection).unwrap().contains(&root_usage));
        write_pin(&mut connection, &root_usage, PinState::Unpinned).unwrap();
        assert!(!read_pins(&mut connection).unwrap().contains(&root_usage));
    }

    #[test]
    fn a_pinned_player_is_found_again_on_another_bus() {
        let mut connection = migrated_in_memory_store();
        write_pin(
            &mut connection,
            &player_row("org.mpris.MediaPlayer2.firefox.instance_1_23"),
            PinState::Pinned,
        )
        .unwrap();
        let restarted = player_row("org.mpris.MediaPlayer2.firefox.instance_1_57");
        assert!(
            read_pins(&mut connection)
                .unwrap()
                .contains(&restarted.remembered())
        );
        assert_ne!(
            restarted.remembered(),
            GroupMenuPin::Group(GroupPath::Media(MediaGroupKey::Audio))
        );
    }
}
