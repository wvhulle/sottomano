use std::{env, fs};

use sottomano_bus_contract::browser_page_reports::NewTabPlacement;
use sottomano_system_ids::ProcessId;

use super::{ConfigFile, LoadError, UserConfig, config_toml, default_config_toml};

fn file_containing(test: &str, toml: &str) -> ConfigFile {
    let directory = env::temp_dir().join(format!("sottomano-{test}-{}", ProcessId::current()));
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("sottomano.toml"), toml).unwrap();
    ConfigFile::in_config_home(&directory)
}

const REJECTED_TABLES: &[(&str, &str)] = &[
    ("chrome", "[chrome]\nouter_height_px = 28.0\n"),
    ("panel_bar", "[panel_bar]\nslider_width = \"60px\"\n"),
    ("tooltips", "[tooltips]\nvalue_width = \"620px\"\n"),
    ("layout", "[layout.panel]\nheight = \"24px\"\n"),
    (
        "window_list",
        "[indicator_groups.window_list]\nprogress = true\n",
    ),
    (
        "indicator_groups",
        "[indicator_groups.compute.temperature_sensors]\n",
    ),
    (
        "frame_outline_width",
        "[desktop_panels]\nframe_outline_width = \"1px\"\n",
    ),
    (
        "group_edge_padding",
        "[desktop_panels]\ngroup_edge_padding = \"5px\"\n",
    ),
    (
        "joined_group_gap",
        "[desktop_panels]\njoined_group_gap = \"11px\"\n",
    ),
    (
        "framed_group_gap",
        "[desktop_panels]\nframed_group_gap = \"4px\"\n",
    ),
    (
        "start_distance",
        "[desktop_panels.slot_drag]\nstart_distance = \"6px\"\n",
    ),
    (
        "value_column_width",
        "[hover_cards]\nvalue_column_width = \"620px\"\n",
    ),
    (
        "edge_gap",
        "[notification_toasts.placement]\nedge_gap = \"24px\"\n",
    ),
    (
        "window_right_offset",
        "[notification_toasts.placement]\nwindow_right_offset = \"12px\"\n",
    ),
    (
        "window_top_offset",
        "[notification_toasts.placement]\nwindow_top_offset = \"48px\"\n",
    ),
    ("width", "[notification_toasts.card]\nwidth = \"440px\"\n"),
    (
        "icon_size",
        "[notification_toasts.card]\nicon_size = \"44px\"\n",
    ),
    (
        "app_badge_size",
        "[notification_toasts.card]\napp_badge_size = \"20px\"\n",
    ),
    (
        "image_preview_max_height",
        "[notification_toasts.card]\nimage_preview_max_height = \"180px\"\n",
    ),
    (
        "small_text_size",
        "[theme.font]\nsmall_text_size = \"12px\"\n",
    ),
    ("icon_size", "[theme.font]\nicon_size = \"15.5px\"\n"),
    (
        "indicator_group_layout",
        "[indicator_group_layout]\nexpansion_duration = \"180ms\"\n",
    ),
    ("group_menus", "[group_menus]\nhint_trigger = \"tap\"\n"),
    (
        "group_items",
        "[group_items]\nslider_expansion_duration = \"180ms\"\n",
    ),
    (
        "overlay_surfaces",
        "[overlay_surfaces]\ntyping_idle_delay = \"750ms\"\n",
    ),
    (
        "output_windows",
        "[output_windows]\ncount_badge = \"hidden\"\n",
    ),
    ("count_badge", "[window_list]\ncount_badge = \"hidden\"\n"),
    ("loading", "[hover_cards.loading]\ndebug_delay = \"1s\"\n"),
    (
        "focus_indicator_duration",
        "[desktop_panels.slot_drag]\nfocus_indicator_duration = \"160ms\"\n",
    ),
    ("motion", "[notification_toasts.card]\nmotion = \"160ms\"\n"),
    ("memory_board", "[panel_menus.hardware.memory_board]\n"),
    ("physical_drive", "[panel_menus.storage.physical_drive]\n"),
    ("mtp_device", "[panel_menus.storage.mtp_device]\n"),
    ("media", "[panel_menus.media.media]\n"),
    (
        "systemd_manager",
        "[panel_menus.services.systemd_manager]\n",
    ),
    (
        "slow_job",
        "[panel_menus.services.systemd]\nslow_job = \"10s\"\n",
    ),
    ("session_focus", "[panel_menus.agenda.session_focus]\n"),
    (
        "session_warning",
        "[panel_menus.agenda.focus_session]\nsession_warning = \"45m\"\n",
    ),
    (
        "push_safety_recheck_interval",
        "[panel_menus.agenda.caldav]\npush_safety_recheck_interval = \"15m\"\n",
    ),
];

#[test]
fn keys_from_before_the_rename_are_rejected() {
    for (table_name, toml) in REJECTED_TABLES {
        let file = file_containing("old-keys", toml);
        let error = file.load().unwrap_err();
        fs::remove_dir_all(file.path.parent().unwrap()).unwrap();
        assert!(matches!(error, LoadError::Invalid(_)));
        assert!(error.to_string().contains(table_name));
    }
}

#[test]
fn new_browser_tabs_can_be_placed_in_their_own_window() {
    let user_config: UserConfig =
        toml::from_str("[browser_windows]\nnew_tab_placement = \"own-window\"\n").unwrap();
    assert_eq!(
        user_config.browser_windows.new_tab_placement,
        NewTabPlacement::OwnWindow
    );
    assert_eq!(
        UserConfig::default().browser_windows.new_tab_placement,
        NewTabPlacement::SameWindow
    );
}

#[test]
fn an_unknown_locale_is_rejected_with_its_name() {
    let file = file_containing("locale", "[calendar]\nlocale = \"xx_nowhere\"\n");
    let error = file.load().unwrap_err();
    fs::remove_dir_all(file.path.parent().unwrap()).unwrap();
    assert!(matches!(error, LoadError::UnknownLocale(ref name) if name == "xx_nowhere"));
}

#[test]
fn the_printed_default_config_reads_back_unchanged() {
    let printed = default_config_toml().unwrap();
    let read_back: UserConfig = toml::from_str(&printed).unwrap();
    assert_eq!(config_toml(&read_back).unwrap(), printed);
}

#[test]
fn a_limits_pair_names_its_missing_half() {
    let file = file_containing(
        "limits-pair",
        "[panel_menus.storage.filesystem]\nfree_space = { warning = \"50GB\" }\n",
    );
    let error = file.load().unwrap_err();
    fs::remove_dir_all(file.path.parent().unwrap()).unwrap();
    assert!(error.to_string().contains("critical"));
}

#[test]
fn limits_do_not_accept_a_good_value() {
    let file = file_containing(
        "good-limit",
        "[panel_menus.hardware.memory]\nram_used = { good = \"10%\", warning = \"75%\", critical \
         = \"90%\" }\n",
    );
    let error = file.load().unwrap_err();
    fs::remove_dir_all(file.path.parent().unwrap()).unwrap();
    assert!(error.to_string().contains("good"));
}
