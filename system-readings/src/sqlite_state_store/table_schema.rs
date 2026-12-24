diesel::table! {
    app_launches (workspace_name, app_id, launched_at) {
        workspace_name -> Text,
        app_id -> Text,
        launched_at -> Text,
    }
}

diesel::table! {
    appearance_settings (id) {
        id -> Integer,
        switch_heat_shown -> Integer,
        window_corner_radius_px -> Float,
        window_gaps_px -> Float,
        shell_blur_depth -> Text,
        panel_groups_auto_collapse -> Integer,
        menu_layout -> Text,
        menu_reveal_trigger -> Text,
        menu_open_limit -> Text,
        submenu_connector -> Text,
        empty_menu_groups_shown -> Integer,
    }
}

diesel::table! {
    battery_charge_bins (battery_serial, charge_bin) {
        battery_serial -> Text,
        charge_bin -> Integer,
        mean_watts -> Double,
        watts_variance -> Double,
    }
}

diesel::table! {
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

diesel::table! {
    daily_metered_traffic (day) {
        day -> Text,
        received_bytes -> BigInt,
        sent_bytes -> BigInt,
    }
}

diesel::table! {
    desktop_driving_controllers (controller_key) {
        controller_key -> Text,
    }
}

diesel::table! {
    edge_layers (edge) {
        edge -> Text,
        resting_form -> Text,
        window_overlap -> Text,
    }
}

diesel::table! {
    idle_action_delays (idle_action) {
        idle_action -> Text,
        delay_seconds -> Integer,
    }
}

diesel::table! {
    layer_overrides (layer_name) {
        layer_name -> Text,
        opacity -> Nullable<Float>,
        corner_radius_px -> Nullable<Float>,
        backdrop_blur -> Nullable<Text>,
        shadow_casting -> Nullable<Text>,
        shadow_softness_px -> Nullable<Float>,
        shadow_opacity -> Nullable<Float>,
        outline_tracing -> Nullable<Text>,
        outline_opacity -> Nullable<Float>,
    }
}

diesel::table! {
    alert_watches (group_family, group_instance, indicator_name) {
        group_family -> Text,
        group_instance -> Text,
        indicator_name -> Text,
        watching -> Text,
    }
}

diesel::table! {
    panel_pins (group_family, group_instance, indicator_name) {
        group_family -> Text,
        group_instance -> Text,
        indicator_name -> Text,
    }
}

diesel::table! {
    presence_spans (started_at) {
        started_at -> Text,
        ended_at -> Text,
        presence_state -> Text,
    }
}

diesel::table! {
    rate_limit_waits (api_source) {
        api_source -> Text,
        retry_at_unix_seconds -> BigInt,
        http_status -> Integer,
        status_message -> Text,
    }
}

diesel::table! {
    shell_settings (id) {
        id -> Integer,
        notification_sound_audible -> Integer,
        toasts_beside_sender -> Integer,
        app_menu_bar_enabled -> Integer,
        app_menu_bar_inline -> Integer,
        workspaces_in_sidebar -> Integer,
        empty_workspaces_folded -> Integer,
        windows_grouped_by_location -> Integer,
        window_titles_capped -> Integer,
        frequent_apps_hide_open -> Integer,
        category_apps_by_usage -> Integer,
        standby_on_external_power -> Integer,
        dark_mode_auto_switch -> Integer,
        sunrise_offset_seconds -> Integer,
        sunset_offset_seconds -> Integer,
        quiet_schedule_followed -> Integer,
        quiet_start_minute -> Integer,
        quiet_end_minute -> Integer,
        quiet_screen_off_rule -> Text,
        quiet_screen_off_seconds -> Integer,
    }
}

diesel::table! {
    window_focus_spans (started_at) {
        started_at -> Text,
        ended_at -> Text,
        window_id -> BigInt,
        app_id -> Text,
        project_root -> Binary,
    }
}

diesel::table! {
    theme_selection (id) {
        id -> Integer,
        shell_theme -> Text,
        group_framing -> Nullable<Text>,
        float_offset_px -> Nullable<Float>,
        edge_shadow_visibility -> Nullable<Text>,
        edge_shadow_opacity -> Nullable<Float>,
        edge_shadow_reach_px -> Nullable<Float>,
    }
}
