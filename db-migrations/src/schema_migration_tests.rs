use std::{env, fs, process, thread};

use diesel::{
    Connection, QueryDsl, QueryableByName, RunQueryDsl, SqliteConnection,
    connection::SimpleConnection, sql_query, sql_types::Text,
};

use crate::{MigrationError, apply_pending_migrations, table_schema};

const NUMBERED_STATEMENTS: [&str; 20] = [
    include_str!("../migrations/0001_baseline_tables/up.sql"),
    include_str!("../migrations/0002_guest_pins_to_virtualization_menu/up.sql"),
    include_str!("../migrations/0003_default_idle_timeouts/up.sql"),
    include_str!("../migrations/0004_focus_facet_values_as_bytes/up.sql"),
    include_str!("../migrations/0005_submenu_connector_choice/up.sql"),
    include_str!("../migrations/0006_leftover_focus_facet_text_to_bytes/up.sql"),
    include_str!("../migrations/0007_window_titles_capped/up.sql"),
    include_str!("../migrations/0008_window_menu_bar_inline/up.sql"),
    include_str!("../migrations/0009_idle_timeouts_relative/up.sql"),
    include_str!("../migrations/0010_idle_chain_group/up.sql"),
    include_str!("../migrations/0011_power_indicator_renames/up.sql"),
    include_str!("../migrations/0012_split_sole_and_instance_pins/up.sql"),
    include_str!("../migrations/0013_default_panel_pins/up.sql"),
    include_str!("../migrations/0014_clock_pin_moves_to_config/up.sql"),
    include_str!("../migrations/0015_steam_games_become_groups/up.sql"),
    include_str!("../migrations/0016_settings_menu_topic/up.sql"),
    include_str!("../migrations/0017_vpn_groups_merged/up.sql"),
    include_str!("../migrations/0018_screen_edge_shadow/up.sql"),
    include_str!("../migrations/0019_storage_menu_topic/up.sql"),
    include_str!("../migrations/0020_standby_on_external_power/up.sql"),
];

#[derive(QueryableByName)]
struct SelectedText {
    #[diesel(sql_type = Text)]
    selected: String,
}

fn empty_connection() -> SqliteConnection {
    SqliteConnection::establish(":memory:").unwrap()
}

fn numbered_store(version: usize) -> SqliteConnection {
    let mut connection = empty_connection();
    NUMBERED_STATEMENTS
        .iter()
        .take(version)
        .for_each(|statements| connection.batch_execute(statements).unwrap());
    connection
        .batch_execute(&format!("PRAGMA user_version = {version}"))
        .unwrap();
    connection
}

fn selected_texts(connection: &mut SqliteConnection, query: &str) -> Vec<String> {
    sql_query(query)
        .load::<SelectedText>(connection)
        .unwrap()
        .into_iter()
        .map(|row| row.selected)
        .collect()
}

#[test]
fn a_store_from_a_newer_numbered_schema_is_refused() {
    let mut connection = empty_connection();
    connection
        .batch_execute("PRAGMA user_version = 58")
        .unwrap();
    assert!(matches!(
        apply_pending_migrations(&mut connection),
        Err(MigrationError::NewerSchema { found: 58, .. })
    ));
}

#[test]
fn a_store_from_a_newer_diesel_schema_is_refused() {
    let mut connection = empty_connection();
    apply_pending_migrations(&mut connection).unwrap();
    connection
        .batch_execute("INSERT INTO __diesel_schema_migrations (version) VALUES ('0099')")
        .unwrap();
    assert!(matches!(
        apply_pending_migrations(&mut connection),
        Err(MigrationError::NewerSchema { found: 99, .. })
    ));
}

#[test]
fn the_baseline_accepts_a_store_created_before_migrations_existed() {
    let mut connection = empty_connection();
    connection
        .batch_execute(
            "CREATE TABLE pinned_widget_groups (
                menu_topic TEXT NOT NULL,
                group_family TEXT NOT NULL,
                group_instance TEXT NOT NULL,
                PRIMARY KEY (menu_topic, group_family, group_instance)
            );
            INSERT INTO pinned_widget_groups VALUES ('services', 'virtual_machines', '')",
        )
        .unwrap();
    apply_pending_migrations(&mut connection).unwrap();
    assert_eq!(
        selected_texts(
            &mut connection,
            "SELECT group_family AS selected FROM panel_pins WHERE group_family = \
             'virtual_machines'"
        ),
        ["virtual_machines"]
    );
}

#[test]
fn focus_facets_of_every_stored_form_become_span_columns() {
    [3, 5, 20].into_iter().for_each(|version| {
        let mut connection = numbered_store(version);
        connection
            .batch_execute(
                "INSERT INTO window_focus_spans (started_at, window_id, ended_at) VALUES
                    ('2026-11-13T09:00:00Z', 7, '2026-11-13T09:05:00Z'),
                    ('2026-11-13T10:00:00Z', 8, '2026-11-13T10:05:00Z');
                 INSERT INTO window_focus_span_facets (span_started_at, facet, value) VALUES
                    ('2026-11-13T09:00:00Z', 'app', 'kitty'),
                    ('2026-11-13T09:00:00Z', 'project', '/code/sottomano');",
            )
            .unwrap();
        apply_pending_migrations(&mut connection).unwrap();
        assert_eq!(
            selected_texts(
                &mut connection,
                "SELECT window_id || ' ' || app_id || ' ' || CAST(project_root AS TEXT) AS \
                 selected FROM window_focus_spans ORDER BY started_at"
            ),
            ["7 kitty /code/sottomano", "8  "]
        );
    });
}

#[test]
fn absolute_idle_timeouts_become_delays_from_the_previous_stage() {
    let mut connection = numbered_store(8);
    connection
        .batch_execute(
            "DELETE FROM idle_action_timeouts;
             INSERT INTO idle_action_timeouts (idle_action, after_seconds) VALUES
                ('lock_user', 600), ('screen_off', 300), ('sleep', 1800), ('power_down', 7200);",
        )
        .unwrap();
    apply_pending_migrations(&mut connection).unwrap();
    assert_eq!(
        selected_texts(
            &mut connection,
            "SELECT idle_action || ' ' || delay_seconds AS selected FROM idle_action_delays ORDER \
             BY idle_action"
        ),
        [
            "lock_user 600",
            "power_down 5400",
            "screen_off 0",
            "sleep 1200"
        ]
    );
}

#[test]
fn pins_of_the_five_idle_groups_become_one_pin_of_the_idle_chain() {
    let mut connection = numbered_store(9);
    connection
        .batch_execute(
            "INSERT INTO pinned_widget_groups (menu_topic, group_family, group_instance) VALUES
                ('session', 'idle_timeouts', 'lock'), ('session', 'idle_timeouts', 'sleep'),
                ('session', 'media', 'lock');
             INSERT INTO pinned_group_items (menu_topic, group_family, group_instance, item_key)
                VALUES ('session', 'idle_timeouts', 'sleep', 'After screen off');",
        )
        .unwrap();
    apply_pending_migrations(&mut connection).unwrap();
    assert_eq!(
        selected_texts(
            &mut connection,
            "SELECT group_family || ':' || group_instance || ':' || indicator_name AS selected \
             FROM panel_pins WHERE group_instance <> '' OR indicator_name <> '' ORDER BY 1"
        ),
        ["idle_timeouts:chain:", "media:lock:"]
    );
}

#[test]
fn every_kind_of_pin_moves_and_a_pin_under_two_menus_merges() {
    let mut connection = numbered_store(20);
    connection
        .batch_execute(
            "INSERT INTO pinned_sole_groups VALUES ('hardware', 'gpu'), ('display', 'gpu');
             INSERT INTO pinned_instance_groups VALUES ('media', 'media', 'Firefox');
             INSERT INTO pinned_sole_group_items VALUES ('hardware', 'gpu', 'Load');
             INSERT INTO pinned_instance_group_items VALUES
                ('media', 'media', 'Firefox', 'Track');",
        )
        .unwrap();
    apply_pending_migrations(&mut connection).unwrap();
    assert_eq!(
        selected_texts(
            &mut connection,
            "SELECT group_family || ':' || group_instance || ':' || indicator_name AS selected \
             FROM panel_pins ORDER BY 1"
        ),
        [
            "gpu::",
            "gpu::Load",
            "media:Firefox:",
            "media:Firefox:Track",
            "notification::",
            "tray::"
        ]
    );
}

#[test]
fn notifications_and_tray_start_pinned_and_stay_unpinned_once_removed() {
    let mut connection = empty_connection();
    let pinned_families = "SELECT group_family AS selected FROM panel_pins ORDER BY 1";
    apply_pending_migrations(&mut connection).unwrap();
    assert_eq!(
        selected_texts(&mut connection, pinned_families),
        ["notification", "tray"]
    );
    connection
        .batch_execute("DELETE FROM panel_pins WHERE group_family = 'tray'")
        .unwrap();
    apply_pending_migrations(&mut connection).unwrap();
    assert_eq!(
        selected_texts(&mut connection, pinned_families),
        ["notification"]
    );
}

#[test]
fn stored_choices_win_over_the_seeded_defaults() {
    let mut connection = numbered_store(20);
    connection
        .batch_execute(
            "INSERT INTO notification_sound VALUES (0, 0);
             INSERT INTO frequent_apps_hide_open VALUES (0, 2);
             INSERT INTO standby_on_external_power VALUES (0, 1);
             INSERT INTO switch_heat_borders VALUES (0, 0);
             INSERT INTO dark_mode_schedule VALUES (0, 0, -600, 1200);
             INSERT INTO quiet_hours VALUES (0, 0, 1335, 480);
             INSERT INTO app_window_layout VALUES (0, 8.0, 4.0);
             INSERT INTO shell_blur_depth VALUES (0, 'wallpaper_only');
             INSERT INTO panel_layout VALUES (0, 1, 0, 7.0);
             INSERT INTO group_menu_opening_choices VALUES
                (0, 'accordion', 'hover', 'one', 'shown');
             INSERT INTO screen_edge_shadow VALUES (0, 0, 0.5, 111.0);",
        )
        .unwrap();
    apply_pending_migrations(&mut connection).unwrap();
    assert_eq!(
        selected_texts(
            &mut connection,
            "SELECT concat_ws(' ', notification_sound_audible, frequent_apps_hide_open, \
             standby_on_external_power, dark_mode_auto_switch, sunrise_offset_seconds, \
             sunset_offset_seconds, quiet_schedule_followed, quiet_start_minute, \
             quiet_end_minute, quiet_screen_off_rule) AS selected FROM shell_settings"
        ),
        ["0 1 1 0 -600 1200 0 1335 480 follow_idle_timer"]
    );
    assert_eq!(
        selected_texts(
            &mut connection,
            "SELECT concat_ws(' ', switch_heat_shown, window_corner_radius_px, window_gaps_px, \
             shell_blur_depth, panel_groups_disconnected, panel_groups_auto_collapse, \
             panel_float_offset_px, menu_layout, menu_reveal_trigger, menu_open_limit, \
             submenu_connector, edge_shadow_shown, edge_shadow_opacity, edge_shadow_reach_px) AS \
             selected FROM appearance_settings"
        ),
        ["0 8.0 4.0 wallpaper_only 1 0 7.0 accordion hover one shown 0 0.5 111.0"]
    );
}

#[test]
fn row_sets_survive_and_invalid_rows_are_repaired_or_dropped() {
    let mut connection = numbered_store(20);
    connection
        .batch_execute(
            "INSERT INTO layer_appearance VALUES
                ('panels', 1.5, -2.0, 3, 0, 20.0, 0.3, 1, 1.0),
                ('ceiling', 1.0, 8.0, 0, 0, 20.0, 0.3, 1, 1.0);
             INSERT INTO launch_events VALUES ('web', 'firefox', '2026-11-13T09:00:00+00:00');
             INSERT INTO presence_spans VALUES ('a', 'b', 'idle'), ('c', 'd', 'levitating');
             INSERT INTO battery_draw_model VALUES
                ('B1', 'balanced', 1.5, 2.5, 3.5), ('B2', 'balanced', 1.0, 1.0, 1.0);
             INSERT INTO battery_draw_covariance VALUES
                ('B1', 'balanced', 0, 0, 11.0), ('B1', 'balanced', 0, 1, 12.0),
                ('B1', 'balanced', 0, 2, 13.0), ('B1', 'balanced', 1, 1, 22.0),
                ('B1', 'balanced', 1, 2, 23.0), ('B1', 'balanced', 2, 2, 33.0),
                ('B2', 'balanced', 0, 0, 11.0);
             INSERT INTO battery_charge_curve VALUES ('B1', 3, 28.5, 0.7), ('B1', -1, 1.0, 1.0);
             INSERT INTO metered_volume VALUES ('2026-11-13', 100, -5);
             INSERT INTO rate_limit_backoff VALUES
                ('claude', 17, 3, 429, 'slow down'), ('other', 17, -1, 429, NULL);
             INSERT INTO compositor_driving_controllers VALUES ('AA:BB');",
        )
        .unwrap();
    apply_pending_migrations(&mut connection).unwrap();
    assert_eq!(
        selected_texts(
            &mut connection,
            "SELECT concat_ws(' ', layer_name, opacity, corner_radius_px, backdrop_blurred) AS \
             selected FROM layer_styles
             UNION ALL SELECT concat_ws(' ', workspace_name, app_id) FROM app_launches
             UNION ALL SELECT concat_ws(' ', started_at, presence_state) FROM presence_spans
             UNION ALL SELECT concat_ws(' ', battery_serial, base_watts, covariance_base_base, \
             covariance_base_brightness, covariance_base_load, covariance_brightness_brightness, \
             covariance_brightness_load, covariance_load_load) FROM battery_power_models
             UNION ALL SELECT concat_ws(' ', charge_bin, mean_watts) FROM battery_charge_bins
             UNION ALL SELECT concat_ws(' ', received_bytes, sent_bytes) FROM daily_metered_traffic
             UNION ALL SELECT concat_ws(' ', api_source, failed_attempts, status_message) FROM \
             rate_limit_backoffs
             UNION ALL SELECT controller_key FROM desktop_driving_controllers"
        ),
        [
            "panels 1.0 0.0 1",
            "web firefox",
            "a idle",
            "B1 1.5 11.0 12.0 13.0 22.0 23.0 33.0",
            "3 28.5",
            "100 0",
            "claude 3 slow down",
            "other 0 ",
            "AA:BB"
        ]
    );
}

#[test]
fn connections_migrating_one_file_at_once_all_succeed() {
    let store_file = env::temp_dir().join(format!("sottomano-migration-{}.db", process::id()));
    let store_path = store_file.to_str().unwrap().to_owned();
    let migrating_threads: Vec<_> = (0..4)
        .map(|_| {
            let store_path = store_path.clone();
            thread::spawn(move || {
                let mut connection = SqliteConnection::establish(&store_path).unwrap();
                connection
                    .batch_execute("PRAGMA busy_timeout = 5000")
                    .unwrap();
                apply_pending_migrations(&mut connection).unwrap();
            })
        })
        .collect();
    migrating_threads
        .into_iter()
        .for_each(|migrating_thread| migrating_thread.join().unwrap());
    let mut connection = SqliteConnection::establish(&store_path).unwrap();
    assert_eq!(
        table_schema::shell_settings::table
            .count()
            .get_result::<i64>(&mut connection)
            .unwrap(),
        1
    );
    drop(connection);
    fs::remove_file(store_file).unwrap();
}
