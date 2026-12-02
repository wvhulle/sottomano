use diesel::table;

table! {
    shell_settings (id) {
        id -> BigInt,
        notification_sound_audible -> BigInt,
        toasts_beside_sender -> BigInt,
        app_menu_bar_enabled -> BigInt,
        app_menu_bar_inline -> BigInt,
        workspaces_in_sidebar -> BigInt,
        empty_workspaces_folded -> BigInt,
        windows_grouped_by_location -> BigInt,
        window_titles_capped -> BigInt,
        frequent_apps_hide_open -> BigInt,
        category_apps_by_usage -> BigInt,
        standby_on_external_power -> BigInt,
        dark_mode_auto_switch -> BigInt,
        sunrise_offset_seconds -> BigInt,
        sunset_offset_seconds -> BigInt,
        quiet_schedule_followed -> BigInt,
        quiet_start_minute -> BigInt,
        quiet_end_minute -> BigInt,
        quiet_screen_off_rule -> Text,
        quiet_screen_off_seconds -> BigInt,
    }
}

table! {
    appearance_settings (id) {
        id -> BigInt,
        switch_heat_shown -> BigInt,
        window_corner_radius_px -> Double,
        window_gaps_px -> Double,
        shell_blur_depth -> Text,
        panel_groups_disconnected -> BigInt,
        panel_groups_auto_collapse -> BigInt,
        panel_float_offset_px -> Double,
        menu_layout -> Text,
        menu_reveal_trigger -> Text,
        menu_open_limit -> Text,
        submenu_connector -> Text,
        edge_shadow_shown -> BigInt,
        edge_shadow_opacity -> Double,
        edge_shadow_reach_px -> Double,
    }
}

table! {
    layer_styles (layer_name) {
        layer_name -> Text,
        opacity -> Double,
        corner_radius_px -> Double,
        backdrop_blurred -> BigInt,
        shadow_cast -> BigInt,
        shadow_softness_px -> Double,
        shadow_opacity -> Double,
        outline_drawn -> BigInt,
        outline_opacity -> Double,
    }
}

table! {
    panel_pins (group_family, group_instance, indicator_name) {
        group_family -> Text,
        group_instance -> Text,
        indicator_name -> Text,
    }
}

table! {
    idle_action_delays (idle_action) {
        idle_action -> Text,
        delay_seconds -> BigInt,
    }
}

table! {
    app_launches (workspace_name, app_id, launched_at) {
        workspace_name -> Text,
        app_id -> Text,
        launched_at -> Text,
    }
}

table! {
    window_focus_spans (started_at) {
        started_at -> Text,
        ended_at -> Text,
        window_id -> BigInt,
        app_id -> Text,
        project_root -> Binary,
    }
}

table! {
    presence_spans (started_at) {
        started_at -> Text,
        ended_at -> Text,
        presence_state -> Text,
    }
}

table! {
    battery_power_models (battery_serial, power_profile) {
        battery_serial -> Text,
        power_profile -> Text,
        base_watts -> Double,
        brightness_watts -> Double,
        load_watts -> Double,
        covariance_base_base -> Double,
        covariance_base_brightness -> Double,
        covariance_base_load -> Double,
        covariance_brightness_brightness -> Double,
        covariance_brightness_load -> Double,
        covariance_load_load -> Double,
    }
}

table! {
    battery_charge_bins (battery_serial, charge_bin) {
        battery_serial -> Text,
        charge_bin -> BigInt,
        mean_watts -> Double,
        watts_variance -> Double,
    }
}

table! {
    daily_metered_traffic (day) {
        day -> Text,
        received_bytes -> BigInt,
        sent_bytes -> BigInt,
    }
}

table! {
    rate_limit_backoffs (api_source) {
        api_source -> Text,
        retry_at_unix_seconds -> BigInt,
        failed_attempts -> BigInt,
        http_status -> BigInt,
        status_message -> Text,
    }
}

table! {
    desktop_driving_controllers (controller_key) {
        controller_key -> Text,
    }
}
