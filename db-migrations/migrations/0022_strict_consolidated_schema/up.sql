CREATE TABLE shell_settings (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 0),
    notification_sound_audible INTEGER NOT NULL CHECK (notification_sound_audible IN (0, 1)),
    toasts_beside_sender INTEGER NOT NULL CHECK (toasts_beside_sender IN (0, 1)),
    app_menu_bar_enabled INTEGER NOT NULL CHECK (app_menu_bar_enabled IN (0, 1)),
    app_menu_bar_inline INTEGER NOT NULL CHECK (app_menu_bar_inline IN (0, 1)),
    workspaces_in_sidebar INTEGER NOT NULL CHECK (workspaces_in_sidebar IN (0, 1)),
    empty_workspaces_folded INTEGER NOT NULL CHECK (empty_workspaces_folded IN (0, 1)),
    windows_grouped_by_location INTEGER NOT NULL CHECK (windows_grouped_by_location IN (0, 1)),
    window_titles_capped INTEGER NOT NULL CHECK (window_titles_capped IN (0, 1)),
    frequent_apps_hide_open INTEGER NOT NULL CHECK (frequent_apps_hide_open IN (0, 1)),
    category_apps_by_usage INTEGER NOT NULL CHECK (category_apps_by_usage IN (0, 1)),
    standby_on_external_power INTEGER NOT NULL CHECK (standby_on_external_power IN (0, 1)),
    dark_mode_auto_switch INTEGER NOT NULL CHECK (dark_mode_auto_switch IN (0, 1)),
    sunrise_offset_seconds INTEGER NOT NULL,
    sunset_offset_seconds INTEGER NOT NULL,
    quiet_schedule_followed INTEGER NOT NULL CHECK (quiet_schedule_followed IN (0, 1)),
    quiet_start_minute INTEGER NOT NULL CHECK (quiet_start_minute BETWEEN 0 AND 1439),
    quiet_end_minute INTEGER NOT NULL CHECK (quiet_end_minute BETWEEN 0 AND 1439),
    quiet_screen_off_rule TEXT NOT NULL
        CHECK (quiet_screen_off_rule IN ('after_delay', 'follow_idle_timer')),
    quiet_screen_off_seconds INTEGER NOT NULL CHECK (quiet_screen_off_seconds >= 0)
) STRICT;

INSERT INTO shell_settings
SELECT
    0,
    COALESCE((SELECT enabled <> 0 FROM notification_sound), 1),
    COALESCE((SELECT enabled <> 0 FROM toast_spatial_layout), 1),
    COALESCE((SELECT enabled <> 0 FROM global_application_menu), 1),
    COALESCE((SELECT enabled <> 0 FROM window_menu_bar_inline), 1),
    COALESCE((SELECT enabled <> 0 FROM workspaces_in_sidebar), 1),
    COALESCE((SELECT enabled <> 0 FROM auto_collapse_workspaces), 1),
    COALESCE((SELECT enabled <> 0 FROM windows_grouped_by_location), 1),
    COALESCE((SELECT enabled <> 0 FROM window_titles_capped), 1),
    COALESCE((SELECT enabled <> 0 FROM frequent_apps_hide_open), 0),
    COALESCE((SELECT enabled <> 0 FROM category_apps_sorted_by_usage), 0),
    COALESCE((SELECT permitted <> 0 FROM standby_on_external_power), 0),
    COALESCE((SELECT armed <> 0 FROM dark_mode_schedule), 1),
    COALESCE((SELECT CAST(sunrise_offset AS INTEGER) FROM dark_mode_schedule), 0),
    COALESCE((SELECT CAST(sunset_offset AS INTEGER) FROM dark_mode_schedule), 0),
    COALESCE((SELECT follows_schedule <> 0 FROM quiet_hours), 1),
    COALESCE((SELECT MIN(MAX(CAST(start_minutes AS INTEGER), 0), 1439) FROM quiet_hours), 1380),
    COALESCE((SELECT MIN(MAX(CAST(end_minutes AS INTEGER), 0), 1439) FROM quiet_hours), 420),
    CASE
        WHEN EXISTS (SELECT 1 FROM quiet_hours)
            AND NOT EXISTS (SELECT 1 FROM quiet_hours_screen_off)
            THEN 'follow_idle_timer'
        ELSE 'after_delay'
    END,
    CASE
        WHEN EXISTS (SELECT 1 FROM quiet_hours)
            THEN COALESCE(
                (SELECT MAX(CAST(after_seconds AS INTEGER), 0) FROM quiet_hours_screen_off),
                60
            )
        ELSE 60
    END;

CREATE TABLE appearance_settings (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 0),
    switch_heat_shown INTEGER NOT NULL CHECK (switch_heat_shown IN (0, 1)),
    window_corner_radius_px REAL NOT NULL CHECK (window_corner_radius_px >= 0),
    window_gaps_px REAL NOT NULL CHECK (window_gaps_px >= 0),
    shell_blur_depth TEXT NOT NULL CHECK (shell_blur_depth IN ('windows_behind', 'wallpaper_only')),
    panel_groups_disconnected INTEGER NOT NULL CHECK (panel_groups_disconnected IN (0, 1)),
    panel_groups_auto_collapse INTEGER NOT NULL CHECK (panel_groups_auto_collapse IN (0, 1)),
    panel_float_offset_px REAL NOT NULL CHECK (panel_float_offset_px >= 0),
    menu_layout TEXT NOT NULL CHECK (menu_layout IN ('cascading', 'accordion')),
    menu_reveal_trigger TEXT NOT NULL CHECK (menu_reveal_trigger IN ('hover', 'press')),
    menu_open_limit TEXT NOT NULL CHECK (menu_open_limit IN ('one', 'several')),
    submenu_connector TEXT NOT NULL CHECK (submenu_connector IN ('hidden', 'shown')),
    edge_shadow_shown INTEGER NOT NULL CHECK (edge_shadow_shown IN (0, 1)),
    edge_shadow_opacity REAL NOT NULL CHECK (edge_shadow_opacity BETWEEN 0 AND 1),
    edge_shadow_reach_px REAL NOT NULL CHECK (edge_shadow_reach_px >= 0)
) STRICT;

INSERT INTO appearance_settings
SELECT
    0,
    COALESCE((SELECT shown <> 0 FROM switch_heat_borders), 1),
    COALESCE((SELECT CAST(corner_radius_px AS REAL) FROM app_window_layout), 0.0),
    COALESCE((SELECT CAST(gaps_px AS REAL) FROM app_window_layout), 16.0),
    COALESCE((SELECT depth FROM shell_blur_depth), 'windows_behind'),
    COALESCE((SELECT disconnected_groups <> 0 FROM panel_layout), 0),
    COALESCE((SELECT auto_collapse_groups <> 0 FROM panel_layout), 1),
    COALESCE((SELECT MAX(CAST(float_offset_px AS REAL), 0.0) FROM panel_layout), 0.0),
    COALESCE((SELECT layout FROM group_menu_opening_choices), 'cascading'),
    COALESCE((SELECT cascading_reveal_trigger FROM group_menu_opening_choices), 'press'),
    COALESCE((SELECT accordion_open_limit FROM group_menu_opening_choices), 'several'),
    COALESCE((SELECT submenu_connector FROM group_menu_opening_choices), 'hidden'),
    COALESCE((SELECT shown <> 0 FROM screen_edge_shadow), 1),
    COALESCE((SELECT MIN(MAX(CAST(opacity AS REAL), 0.0), 1.0) FROM screen_edge_shadow), 1.0),
    COALESCE((SELECT MAX(CAST(reach_px AS REAL), 0.0) FROM screen_edge_shadow), 70.0);

CREATE TABLE layer_styles (
    layer_name TEXT PRIMARY KEY NOT NULL
        CHECK (layer_name IN ('panels', 'sidebar', 'overlays', 'tooltips', 'menus')),
    opacity REAL NOT NULL CHECK (opacity BETWEEN 0 AND 1),
    corner_radius_px REAL NOT NULL CHECK (corner_radius_px >= 0),
    backdrop_blurred INTEGER NOT NULL CHECK (backdrop_blurred IN (0, 1)),
    shadow_cast INTEGER NOT NULL CHECK (shadow_cast IN (0, 1)),
    shadow_softness_px REAL NOT NULL CHECK (shadow_softness_px >= 0),
    shadow_opacity REAL NOT NULL CHECK (shadow_opacity BETWEEN 0 AND 1),
    outline_drawn INTEGER NOT NULL CHECK (outline_drawn IN (0, 1)),
    outline_opacity REAL NOT NULL CHECK (outline_opacity BETWEEN 0 AND 1)
) STRICT;

INSERT INTO layer_styles
SELECT
    layer,
    MIN(MAX(CAST(opacity AS REAL), 0.0), 1.0),
    MAX(CAST(corner_radius_px AS REAL), 0.0),
    blurred <> 0,
    drop_shadow <> 0,
    MAX(CAST(shadow_softness_px AS REAL), 0.0),
    MIN(MAX(CAST(shadow_opacity AS REAL), 0.0), 1.0),
    outline <> 0,
    MIN(MAX(CAST(outline_opacity AS REAL), 0.0), 1.0)
FROM layer_appearance
WHERE layer IN ('panels', 'sidebar', 'overlays', 'tooltips', 'menus');

CREATE TABLE panel_pins (
    group_family TEXT NOT NULL CHECK (group_family <> ''),
    group_instance TEXT NOT NULL,
    indicator_name TEXT NOT NULL,
    PRIMARY KEY (group_family, group_instance, indicator_name)
) STRICT;

INSERT OR IGNORE INTO panel_pins
SELECT group_family, '', '' FROM pinned_sole_groups
UNION ALL
SELECT group_family, group_instance, '' FROM pinned_instance_groups
UNION ALL
SELECT group_family, '', item_key FROM pinned_sole_group_items
UNION ALL
SELECT group_family, group_instance, item_key FROM pinned_instance_group_items;

CREATE TABLE idle_action_delays (
    idle_action TEXT PRIMARY KEY NOT NULL
        CHECK (idle_action IN ('lock_user', 'screen_off', 'sleep', 'hibernate', 'power_down')),
    delay_seconds INTEGER NOT NULL CHECK (delay_seconds >= 0)
) STRICT;

INSERT INTO idle_action_delays
SELECT idle_action, MAX(CAST(after_seconds AS INTEGER), 0)
FROM idle_action_offsets
WHERE idle_action IN ('lock_user', 'screen_off', 'sleep', 'hibernate', 'power_down');

CREATE TABLE app_launches (
    workspace_name TEXT NOT NULL,
    app_id TEXT NOT NULL,
    launched_at TEXT NOT NULL,
    PRIMARY KEY (workspace_name, app_id, launched_at)
) STRICT;

INSERT INTO app_launches
SELECT workspace, app_id, launched_at FROM launch_events;

CREATE TABLE consolidated_focus_spans (
    started_at TEXT PRIMARY KEY NOT NULL,
    ended_at TEXT NOT NULL,
    window_id INTEGER NOT NULL,
    app_id TEXT NOT NULL,
    project_root BLOB NOT NULL
) STRICT;

INSERT INTO consolidated_focus_spans
SELECT
    span.started_at,
    span.ended_at,
    CAST(span.window_id AS INTEGER),
    COALESCE(
        (
            SELECT CAST(facet.value AS TEXT)
            FROM window_focus_span_facets AS facet
            WHERE facet.span_started_at = span.started_at AND facet.facet = 'app'
        ),
        ''
    ),
    COALESCE(
        (
            SELECT CAST(facet.value AS BLOB)
            FROM window_focus_span_facets AS facet
            WHERE facet.span_started_at = span.started_at AND facet.facet = 'project'
        ),
        x''
    )
FROM window_focus_spans AS span
WHERE span.started_at IS NOT NULL;

CREATE TABLE strict_presence_spans (
    started_at TEXT PRIMARY KEY NOT NULL,
    ended_at TEXT NOT NULL,
    presence_state TEXT NOT NULL
        CHECK (presence_state IN ('active', 'idle', 'asleep', 'screen_off'))
) STRICT;

INSERT INTO strict_presence_spans
SELECT started_at, ended_at, state
FROM presence_spans
WHERE started_at IS NOT NULL AND state IN ('active', 'idle', 'asleep', 'screen_off');

CREATE TABLE battery_power_models (
    battery_serial TEXT NOT NULL,
    power_profile TEXT NOT NULL
        CHECK (power_profile IN ('power-saver', 'balanced', 'performance')),
    base_watts REAL NOT NULL,
    brightness_watts REAL NOT NULL,
    load_watts REAL NOT NULL,
    covariance_base_base REAL NOT NULL,
    covariance_base_brightness REAL NOT NULL,
    covariance_base_load REAL NOT NULL,
    covariance_brightness_brightness REAL NOT NULL,
    covariance_brightness_load REAL NOT NULL,
    covariance_load_load REAL NOT NULL,
    PRIMARY KEY (battery_serial, power_profile)
) STRICT;

INSERT INTO battery_power_models
SELECT
    model.battery,
    model.profile,
    model.base_w,
    model.k_bright,
    model.k_load,
    MAX(CASE WHEN entry.row_index = 0 AND entry.column_index = 0 THEN entry.covariance END),
    MAX(CASE WHEN entry.row_index = 0 AND entry.column_index = 1 THEN entry.covariance END),
    MAX(CASE WHEN entry.row_index = 0 AND entry.column_index = 2 THEN entry.covariance END),
    MAX(CASE WHEN entry.row_index = 1 AND entry.column_index = 1 THEN entry.covariance END),
    MAX(CASE WHEN entry.row_index = 1 AND entry.column_index = 2 THEN entry.covariance END),
    MAX(CASE WHEN entry.row_index = 2 AND entry.column_index = 2 THEN entry.covariance END)
FROM battery_draw_model AS model
INNER JOIN battery_draw_covariance AS entry
    ON entry.battery = model.battery AND entry.profile = model.profile
WHERE
    model.profile IN ('power-saver', 'balanced', 'performance')
    AND entry.row_index >= 0
GROUP BY model.battery, model.profile
HAVING COUNT(*) = 6;

CREATE TABLE battery_charge_bins (
    battery_serial TEXT NOT NULL,
    charge_bin INTEGER NOT NULL CHECK (charge_bin >= 0),
    mean_watts REAL NOT NULL,
    watts_variance REAL NOT NULL,
    PRIMARY KEY (battery_serial, charge_bin)
) STRICT;

INSERT INTO battery_charge_bins
SELECT battery, bin, mean_w, variance FROM battery_charge_curve WHERE bin >= 0;

CREATE TABLE daily_metered_traffic (
    day TEXT PRIMARY KEY NOT NULL,
    received_bytes INTEGER NOT NULL CHECK (received_bytes >= 0),
    sent_bytes INTEGER NOT NULL CHECK (sent_bytes >= 0)
) STRICT;

INSERT INTO daily_metered_traffic
SELECT day, MAX(CAST(received_bytes AS INTEGER), 0), MAX(CAST(sent_bytes AS INTEGER), 0)
FROM metered_volume
WHERE day IS NOT NULL;

CREATE TABLE rate_limit_backoffs (
    api_source TEXT PRIMARY KEY NOT NULL,
    retry_at_unix_seconds INTEGER NOT NULL,
    failed_attempts INTEGER NOT NULL CHECK (failed_attempts >= 0),
    http_status INTEGER NOT NULL CHECK (http_status >= 0),
    status_message TEXT NOT NULL
) STRICT;

INSERT INTO rate_limit_backoffs
SELECT
    source,
    CAST(retry_after_unix AS INTEGER),
    MAX(CAST(attempts AS INTEGER), 0),
    MAX(CAST(status AS INTEGER), 0),
    COALESCE(CAST(message AS TEXT), '')
FROM rate_limit_backoff
WHERE source IS NOT NULL;

CREATE TABLE desktop_driving_controllers (
    controller_key TEXT PRIMARY KEY NOT NULL
) STRICT;

INSERT INTO desktop_driving_controllers
SELECT controller_key FROM compositor_driving_controllers;

DROP TABLE notification_sound;
DROP TABLE toast_spatial_layout;
DROP TABLE global_application_menu;
DROP TABLE window_menu_bar_inline;
DROP TABLE workspaces_in_sidebar;
DROP TABLE auto_collapse_workspaces;
DROP TABLE windows_grouped_by_location;
DROP TABLE window_titles_capped;
DROP TABLE frequent_apps_hide_open;
DROP TABLE category_apps_sorted_by_usage;
DROP TABLE standby_on_external_power;
DROP TABLE dark_mode_schedule;
DROP TABLE quiet_hours;
DROP TABLE quiet_hours_screen_off;
DROP TABLE switch_heat_borders;
DROP TABLE app_window_layout;
DROP TABLE shell_blur_depth;
DROP TABLE panel_layout;
DROP TABLE group_menu_opening_choices;
DROP TABLE screen_edge_shadow;
DROP TABLE layer_appearance;
DROP TABLE pinned_sole_groups;
DROP TABLE pinned_instance_groups;
DROP TABLE pinned_sole_group_items;
DROP TABLE pinned_instance_group_items;
DROP TABLE idle_action_offsets;
DROP TABLE launch_events;
DROP TABLE window_focus_span_facets;
DROP TABLE window_focus_spans;
DROP TABLE presence_spans;
DROP TABLE battery_draw_covariance;
DROP TABLE battery_draw_model;
DROP TABLE battery_charge_curve;
DROP TABLE metered_volume;
DROP TABLE rate_limit_backoff;
DROP TABLE compositor_driving_controllers;
DROP TABLE working_days;

ALTER TABLE consolidated_focus_spans RENAME TO window_focus_spans;
ALTER TABLE strict_presence_spans RENAME TO presence_spans;
