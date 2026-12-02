use diesel::{
    Connection, QueryableByName, RunQueryDsl, SqliteConnection, connection::SimpleConnection,
    sql_query, sql_types::Text,
};

use crate::apply_pending_migrations;

#[derive(QueryableByName)]
struct ColumnPath {
    #[diesel(sql_type = Text)]
    column_path: String,
}

fn migrated_connection() -> SqliteConnection {
    let mut connection = SqliteConnection::establish(":memory:").unwrap();
    apply_pending_migrations(&mut connection).unwrap();
    connection
}

#[test]
fn no_column_is_nullable() {
    let nullable_columns: Vec<String> = sql_query(
        "SELECT tables.name || '.' || columns.name AS column_path
         FROM sqlite_master AS tables, pragma_table_info(tables.name) AS columns
         WHERE tables.type = 'table' AND columns.\"notnull\" = 0
             AND tables.name NOT LIKE '\\_\\_diesel%' ESCAPE '\\'",
    )
    .load::<ColumnPath>(&mut migrated_connection())
    .unwrap()
    .into_iter()
    .map(|column| column.column_path)
    .collect();
    assert!(nullable_columns.is_empty(), "{nullable_columns:?}");
}

#[test]
fn every_table_is_strict() {
    let loose_tables: Vec<String> = sql_query(
        "SELECT name AS column_path FROM pragma_table_list
         WHERE schema = 'main' AND type = 'table' AND strict = 0
             AND name NOT LIKE 'sqlite%' AND name NOT LIKE '\\_\\_diesel%' ESCAPE '\\'",
    )
    .load::<ColumnPath>(&mut migrated_connection())
    .unwrap()
    .into_iter()
    .map(|table| table.column_path)
    .collect();
    assert!(loose_tables.is_empty(), "{loose_tables:?}");
}

#[test]
fn invalid_values_are_refused() {
    [
        "UPDATE shell_settings SET notification_sound_audible = 2",
        "UPDATE shell_settings SET notification_sound_audible = NULL",
        "UPDATE shell_settings SET quiet_start_minute = 1440",
        "UPDATE shell_settings SET quiet_screen_off_rule = 'never'",
        "UPDATE shell_settings SET quiet_screen_off_seconds = -1",
        "UPDATE shell_settings SET sunrise_offset_seconds = 'early'",
        "INSERT INTO shell_settings SELECT * FROM shell_settings",
        "UPDATE appearance_settings SET window_gaps_px = -1.0",
        "UPDATE appearance_settings SET shell_blur_depth = 'deep'",
        "UPDATE appearance_settings SET menu_layout = 'fan'",
        "UPDATE appearance_settings SET panel_groups_disconnected = NULL",
        "UPDATE appearance_settings SET edge_shadow_opacity = 1.5",
        "INSERT INTO layer_styles VALUES ('ceiling', 1.0, 8.0, 0, 0, 20.0, 0.3, 1, 1.0)",
        "INSERT INTO layer_styles VALUES ('panels', 1.5, 8.0, 0, 0, 20.0, 0.3, 1, 1.0)",
        "INSERT INTO panel_pins VALUES ('', '', '')",
        "INSERT INTO idle_action_delays VALUES ('dance', 5)",
        "INSERT INTO idle_action_delays VALUES ('hibernate', -5)",
        "INSERT INTO window_focus_spans VALUES ('a', 'b', 1, 'kitty', 'text')",
        "INSERT INTO window_focus_spans VALUES (NULL, 'b', 1, 'kitty', x'')",
        "INSERT INTO presence_spans VALUES ('a', 'b', 'levitating')",
        "INSERT INTO battery_power_models VALUES ('B', 'turbo', 1, 1, 1, 1, 1, 1, 1, 1, 1)",
        "INSERT INTO battery_charge_bins VALUES ('B', -1, 1.0, 1.0)",
        "INSERT INTO daily_metered_traffic VALUES ('2026-11-13', -1, 0)",
        "INSERT INTO rate_limit_backoffs VALUES ('claude', 1, -1, 429, '')",
        "INSERT INTO rate_limit_backoffs VALUES ('claude', 1, 1, 429, NULL)",
        "INSERT INTO desktop_driving_controllers VALUES (NULL)",
    ]
    .into_iter()
    .for_each(|statement| {
        assert!(
            migrated_connection().batch_execute(statement).is_err(),
            "accepted: {statement}"
        );
    });
}
