use std::{borrow::Cow, collections::HashMap};

use corredo::popovers::NestedMenuAction;
use sottomano_bottom_start_zone::applications_menu::app_ranking::{
    AppLaunchUsage, FrequentApp, FrequentAppScope, OutputFrequentApps, WorkspaceWindowPresence,
};
use sottomano_compositor_model::{compositor_ids::WindowId, program_launches::ProgramLaunch};
use sottomano_panel_menus::{
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::{ShellReadings, menu_routing::PanelMenusMessage},
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{NodeStateChange, NodeStateMessage, NodeTarget},
    group_menus::group_menu_state::{GroupMenuMessage, GroupMenuTopic},
};
use sottomano_shell_themes::theme_overrides::LayerOverrides;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::IndicatorKey,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupInstance, IndicatorGroupKey},
    indicator_keys::erased_child_key::ErasedChildKey,
    notification_toasts::toast_preferences::ToastArrangement,
};
use sottomano_system_readings::desktop_windows_apps::desktop_entry_app_catalog::{
    AppCategory, AppDescription, LaunchSurface, LaunchableApp, OpenAppWindows,
};
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::{
    fixtures::bundled_app_icons::bundled_app_icon,
    showcase_message::{ShowcaseInteraction, ShowcaseMessage},
    showcased_group::{MenuSeed, SHOWCASE_OUTPUT, ShowcasedGroup, ShowcasedMenus},
};

const FIREFOX_WINDOW: WindowId = WindowId::known(11);
const KITTY_WINDOW: WindowId = WindowId::known(12);
const PINNED_APP_ID: &str = "gimp";

struct CatalogApp {
    app_id: &'static str,
    name: &'static str,
    description: &'static str,
    category: AppCategory,
}

const fn catalog_app(
    app_id: &'static str,
    name: &'static str,
    description: &'static str,
    category: AppCategory,
) -> CatalogApp {
    CatalogApp {
        app_id,
        name,
        description,
        category,
    }
}

const CATALOG: &[CatalogApp] = &[
    catalog_app(
        "android-studio",
        "Android Studio",
        "Android development environment",
        AppCategory::Development,
    ),
    catalog_app("clion", "CLion", "C and C++ IDE", AppCategory::Development),
    catalog_app(
        "dbeaver",
        "DBeaver",
        "Database manager",
        AppCategory::Development,
    ),
    catalog_app("emacs", "Emacs", "Text editor", AppCategory::Development),
    catalog_app(
        "github-desktop",
        "GitHub Desktop",
        "Git client",
        AppCategory::Development,
    ),
    catalog_app(
        "gitg",
        "gitg",
        "Git repository viewer",
        AppCategory::Development,
    ),
    catalog_app(
        "gitkraken",
        "GitKraken",
        "Git client",
        AppCategory::Development,
    ),
    catalog_app("godot", "Godot", "Game engine", AppCategory::Development),
    catalog_app(
        "insomnia",
        "Insomnia",
        "API client",
        AppCategory::Development,
    ),
    catalog_app(
        "intellij-idea",
        "IntelliJ IDEA",
        "Java IDE",
        AppCategory::Development,
    ),
    catalog_app("kdevelop", "KDevelop", "IDE", AppCategory::Development),
    catalog_app("meld", "Meld", "Diff viewer", AppCategory::Development),
    catalog_app("postman", "Postman", "API client", AppCategory::Development),
    catalog_app("pycharm", "PyCharm", "Python IDE", AppCategory::Development),
    catalog_app(
        "qtcreator",
        "Qt Creator",
        "Qt development environment",
        AppCategory::Development,
    ),
    catalog_app(
        "rustrover",
        "RustRover",
        "Rust IDE",
        AppCategory::Development,
    ),
    catalog_app(
        "sublime-text",
        "Sublime Text",
        "Text editor",
        AppCategory::Development,
    ),
    catalog_app(
        "code",
        "Visual Studio Code",
        "Code editor",
        AppCategory::Development,
    ),
    catalog_app(
        "wireshark",
        "Wireshark",
        "Network protocol analyzer",
        AppCategory::Development,
    ),
    catalog_app("zed", "Zed", "Code editor", AppCategory::Development),
    catalog_app("steam", "Steam", "Game library", AppCategory::Game),
    catalog_app("gimp", "GIMP", "Image editor", AppCategory::Graphics),
    catalog_app(
        "org.inkscape.Inkscape",
        "Inkscape",
        "Vector graphics editor",
        AppCategory::Graphics,
    ),
    catalog_app(
        "blender",
        "Blender",
        "3D creation suite",
        AppCategory::Graphics,
    ),
    catalog_app("mpv", "mpv", "Media player", AppCategory::Multimedia),
    catalog_app(
        "spotify",
        "Spotify",
        "Music player",
        AppCategory::Multimedia,
    ),
    catalog_app("vlc", "VLC", "Media player", AppCategory::Multimedia),
    catalog_app("firefox", "Firefox", "Web browser", AppCategory::Network),
    catalog_app(
        "org.telegram.desktop",
        "Telegram",
        "Messaging app",
        AppCategory::Network,
    ),
    catalog_app(
        "thunderbird",
        "Thunderbird",
        "Email client",
        AppCategory::Network,
    ),
    catalog_app(
        "libreoffice-calc",
        "LibreOffice Calc",
        "Spreadsheet editor",
        AppCategory::Office,
    ),
    catalog_app(
        "libreoffice-writer",
        "LibreOffice Writer",
        "Document editor",
        AppCategory::Office,
    ),
    catalog_app("obsidian", "Obsidian", "Note taking", AppCategory::Office),
    catalog_app("kitty", "kitty", "Terminal emulator", AppCategory::System),
    catalog_app(
        "org.gnome.Nautilus",
        "Files",
        "File manager",
        AppCategory::Utility,
    ),
];

const MOST_LAUNCHED_APP_IDS: [&str; 5] = [
    "firefox",
    "kitty",
    "code",
    "obsidian",
    "org.telegram.desktop",
];

const LONG_UTILITY_APP_IDS: [&str; 40] = [
    "nautilus",
    "gedit",
    "gnome-calculator",
    "kcalc",
    "ark",
    "file-roller",
    "gparted",
    "baobab",
    "flameshot",
    "keepassxc",
    "1password",
    "bitwarden",
    "syncthing",
    "filezilla",
    "transmission",
    "qbittorrent",
    "gnome-disks",
    "seahorse",
    "dconf-editor",
    "htop",
    "nvtop",
    "gnome-system-monitor",
    "ksysguard",
    "kate",
    "kwrite",
    "xed",
    "mousepad",
    "evince",
    "okular",
    "org.pwmt.zathura",
    "remmina",
    "virtualbox",
    "gnome-boxes",
    "timeshift",
    "bleachbit",
    "stacer",
    "simplescreenrecorder",
    "obs",
    "nextcloud",
    "dropbox",
];
const SCROLLED_PAST_FIRST_ROWS_PX: f32 = 300.0;

fn long_utility_app(app_id: &str) -> LaunchableApp {
    LaunchableApp {
        app_id: app_id.to_owned(),
        name: app_id.to_owned(),
        description: AppDescription::Undescribed,
        category: AppCategory::Utility,
        launch: ProgramLaunch::new(app_id, []),
        launch_surface: LaunchSurface::Graphical,
    }
}

pub fn scrolled_item_list() -> Vec<ShowcaseMessage> {
    vec![ShowcaseMessage::Interaction(ShowcaseInteraction::Group(
        IndicatorGroupInteraction::GroupMenus(GroupMenuMessage::Menu {
            menu: GroupMenuTopic::Applications,
            action: NestedMenuAction::Scrolled {
                depth: 1,
                scrolled_px: SCROLLED_PAST_FIRST_ROWS_PX,
            },
        }),
    ))]
}

fn launchable_app(app: &CatalogApp) -> LaunchableApp {
    LaunchableApp {
        app_id: app.app_id.to_owned(),
        name: app.name.to_owned(),
        description: AppDescription::Described(app.description.to_owned()),
        category: app.category,
        launch: ProgramLaunch::new(app.app_id, []),
        launch_surface: LaunchSurface::Graphical,
    }
}

fn open_windows() -> HashMap<String, OpenAppWindows> {
    HashMap::from([
        (
            "firefox".to_owned(),
            OpenAppWindows {
                latest_focused_window: FIREFOX_WINDOW,
                window_count: 2,
            },
        ),
        (
            "kitty".to_owned(),
            OpenAppWindows {
                latest_focused_window: KITTY_WINDOW,
                window_count: 1,
            },
        ),
    ])
}

fn frequent_apps(open_windows: &HashMap<String, OpenAppWindows>) -> Vec<FrequentApp> {
    MOST_LAUNCHED_APP_IDS
        .iter()
        .filter_map(|app_id| CATALOG.iter().find(|app| app.app_id == *app_id))
        .map(|app| FrequentApp {
            app: launchable_app(app),
            window_presence: if open_windows.contains_key(app.app_id) {
                WorkspaceWindowPresence::Open
            } else {
                WorkspaceWindowPresence::Absent
            },
        })
        .collect()
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    let open_windows = open_windows();
    let pinned_launcher = IndicatorKey {
        group: IndicatorGroupKey {
            family: IndicatorGroupFamily::AppLaunchers,
            instance: IndicatorGroupInstance::Durable(Cow::Borrowed(
                AppCategory::Graphics.stored_name(),
            )),
        },
        child: ErasedChildKey::erasing(PINNED_APP_ID.to_owned()),
    };
    let mut menus = ShowcasedMenus::seeded(
        MenuSeed {
            topic: GroupMenuTopic::Applications,
            position: Position::Bottom,
            families: vec![IndicatorGroupFamily::AppLaunchers],
            messages: Vec::new(),
        },
        config,
        clock,
    );
    let catalog: Vec<LaunchableApp> = CATALOG
        .iter()
        .map(launchable_app)
        .chain(LONG_UTILITY_APP_IDS.map(long_utility_app))
        .collect();
    let applications = &mut menus.menus.bottom_start.applications;
    applications.adopt_catalog(&catalog);
    applications.usage = AppLaunchUsage {
        frequent_by_output: HashMap::from([(
            SHOWCASE_OUTPUT.to_owned(),
            OutputFrequentApps {
                scope: FrequentAppScope::ThisWorkspace,
                apps: frequent_apps(&open_windows),
            },
        )]),
        most_used_app_ids: MOST_LAUNCHED_APP_IDS.map(str::to_owned).to_vec(),
        open_windows,
    };
    let _unsaved_pin = menus.menus.update(
        PanelMenusMessage::Shared(NodeStateMessage::Addressed(
            NodeTarget::Row(pinned_launcher),
            NodeStateChange::TogglePin,
        )),
        ShellReadings {
            desktop_entries: &menus.desktop_entries,
            icon_catalog: &menus.icon_catalog,
            outputs: &menus.outputs,
            window_placement: &menus.window_placement,
            notification_status: ShowcasedMenus::notification_status(),
            menu_overrides: LayerOverrides::default(),
            workspace_switcher: &menus.workspace_switcher,
            window_list: &menus.window_list,
            toast_arrangement: ToastArrangement::BesideSender,
            menu_output: SHOWCASE_OUTPUT,
        },
        config,
        clock,
    );
    menus.icon_catalog = CATALOG
        .iter()
        .map(|app| app.app_id)
        .chain(LONG_UTILITY_APP_IDS)
        .map(bundled_app_icon)
        .collect();
    ShowcasedGroup::Menus(Box::new(menus))
}
