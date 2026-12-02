PRAGMA user_version = 21;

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

CREATE TABLE panel_pins (
    group_family TEXT NOT NULL CHECK (group_family <> ''),
    group_instance TEXT NOT NULL,
    indicator_name TEXT NOT NULL,
    PRIMARY KEY (group_family, group_instance, indicator_name)
) STRICT;

CREATE TABLE idle_action_delays (
    idle_action TEXT PRIMARY KEY NOT NULL
        CHECK (idle_action IN ('lock_user', 'screen_off', 'sleep', 'hibernate', 'power_down')),
    delay_seconds INTEGER NOT NULL CHECK (delay_seconds >= 0)
) STRICT;

CREATE TABLE app_launches (
    workspace_name TEXT NOT NULL,
    app_id TEXT NOT NULL,
    launched_at TEXT NOT NULL,
    PRIMARY KEY (workspace_name, app_id, launched_at)
) STRICT;

CREATE TABLE window_focus_spans (
    started_at TEXT PRIMARY KEY NOT NULL,
    ended_at TEXT NOT NULL,
    window_id INTEGER NOT NULL,
    app_id TEXT NOT NULL,
    project_root BLOB NOT NULL
) STRICT;

CREATE TABLE presence_spans (
    started_at TEXT PRIMARY KEY NOT NULL,
    ended_at TEXT NOT NULL,
    presence_state TEXT NOT NULL
        CHECK (presence_state IN ('active', 'idle', 'asleep', 'screen_off'))
) STRICT;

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

CREATE TABLE battery_charge_bins (
    battery_serial TEXT NOT NULL,
    charge_bin INTEGER NOT NULL CHECK (charge_bin >= 0),
    mean_watts REAL NOT NULL,
    watts_variance REAL NOT NULL,
    PRIMARY KEY (battery_serial, charge_bin)
) STRICT;

CREATE TABLE daily_metered_traffic (
    day TEXT PRIMARY KEY NOT NULL,
    received_bytes INTEGER NOT NULL CHECK (received_bytes >= 0),
    sent_bytes INTEGER NOT NULL CHECK (sent_bytes >= 0)
) STRICT;

CREATE TABLE rate_limit_backoffs (
    api_source TEXT PRIMARY KEY NOT NULL,
    retry_at_unix_seconds INTEGER NOT NULL,
    failed_attempts INTEGER NOT NULL CHECK (failed_attempts >= 0),
    http_status INTEGER NOT NULL CHECK (http_status >= 0),
    status_message TEXT NOT NULL
) STRICT;

CREATE TABLE desktop_driving_controllers (
    controller_key TEXT PRIMARY KEY NOT NULL
) STRICT;

INSERT INTO shell_settings (
    id, notification_sound_audible, toasts_beside_sender, app_menu_bar_enabled,
    app_menu_bar_inline, workspaces_in_sidebar, empty_workspaces_folded,
    windows_grouped_by_location, window_titles_capped, frequent_apps_hide_open,
    category_apps_by_usage, standby_on_external_power, dark_mode_auto_switch,
    sunrise_offset_seconds, sunset_offset_seconds, quiet_schedule_followed, quiet_start_minute,
    quiet_end_minute, quiet_screen_off_rule, quiet_screen_off_seconds
)
VALUES (0, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 1, 0, 0, 1, 1380, 420, 'after_delay', 60);

INSERT INTO appearance_settings (
    id, switch_heat_shown, window_corner_radius_px, window_gaps_px, shell_blur_depth,
    panel_groups_disconnected, panel_groups_auto_collapse, panel_float_offset_px, menu_layout,
    menu_reveal_trigger, menu_open_limit, submenu_connector, edge_shadow_shown,
    edge_shadow_opacity, edge_shadow_reach_px
)
VALUES (
    0, 1, 0.0, 16.0, 'windows_behind', 0, 1, 0.0, 'cascading', 'press', 'several', 'hidden', 1, 1.0,
    70.0
);

INSERT INTO idle_action_delays (idle_action, delay_seconds)
VALUES ('lock_user', 300), ('screen_off', 0), ('sleep', 900);

INSERT INTO panel_pins (group_family, group_instance, indicator_name)
VALUES ('notification', '', ''), ('tray', '', '');
