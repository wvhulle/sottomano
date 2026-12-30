use diesel::{ExpressionMethods, QueryDsl, QueryResult, RunQueryDsl, SqliteConnection};
use sottomano_system_readings::sqlite_state_store::{
    StoreError, flag_set_when, in_state_store,
    table_schema::{appearance_settings, shell_settings},
    with_state_store,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SingletonFlag {
    NotificationSound,
    WindowMenuBarUse,
    WindowMenuBarInline,
    ToastSpatialLayout,
    WorkspacesInSidebar,
    AutoCollapseWorkspaces,
    WindowsGroupedByLocation,
    FrequentAppsHideOpen,
    CategoryAppsSortedByUsage,
    WindowTitlesCapped,
    WindowDownloadLinesShown,
    SwitchHeatBorders,
    StandbyOnExternalPower,
    EmptyMenuGroupsShown,
    PanelGroupsAutoCollapse,
}

impl SingletonFlag {
    const fn column(self) -> &'static str {
        match self {
            Self::NotificationSound => "notification_sound_audible",
            Self::WindowMenuBarUse => "app_menu_bar_enabled",
            Self::WindowMenuBarInline => "app_menu_bar_inline",
            Self::ToastSpatialLayout => "toasts_beside_sender",
            Self::WorkspacesInSidebar => "workspaces_in_sidebar",
            Self::AutoCollapseWorkspaces => "empty_workspaces_folded",
            Self::WindowsGroupedByLocation => "windows_grouped_by_location",
            Self::FrequentAppsHideOpen => "frequent_apps_hide_open",
            Self::CategoryAppsSortedByUsage => "category_apps_by_usage",
            Self::WindowTitlesCapped => "window_titles_capped",
            Self::WindowDownloadLinesShown => "window_download_lines_shown",
            Self::SwitchHeatBorders => "switch_heat_shown",
            Self::StandbyOnExternalPower => "standby_on_external_power",
            Self::EmptyMenuGroupsShown => "empty_menu_groups_shown",
            Self::PanelGroupsAutoCollapse => "panel_groups_auto_collapse",
        }
    }

    fn read(self, connection: &mut SqliteConnection) -> QueryResult<i32> {
        match self {
            Self::NotificationSound => shell_settings::table
                .select(shell_settings::notification_sound_audible)
                .first(connection),
            Self::WindowMenuBarUse => shell_settings::table
                .select(shell_settings::app_menu_bar_enabled)
                .first(connection),
            Self::WindowMenuBarInline => shell_settings::table
                .select(shell_settings::app_menu_bar_inline)
                .first(connection),
            Self::ToastSpatialLayout => shell_settings::table
                .select(shell_settings::toasts_beside_sender)
                .first(connection),
            Self::WorkspacesInSidebar => shell_settings::table
                .select(shell_settings::workspaces_in_sidebar)
                .first(connection),
            Self::AutoCollapseWorkspaces => shell_settings::table
                .select(shell_settings::empty_workspaces_folded)
                .first(connection),
            Self::WindowsGroupedByLocation => shell_settings::table
                .select(shell_settings::windows_grouped_by_location)
                .first(connection),
            Self::FrequentAppsHideOpen => shell_settings::table
                .select(shell_settings::frequent_apps_hide_open)
                .first(connection),
            Self::CategoryAppsSortedByUsage => shell_settings::table
                .select(shell_settings::category_apps_by_usage)
                .first(connection),
            Self::WindowTitlesCapped => shell_settings::table
                .select(shell_settings::window_titles_capped)
                .first(connection),
            Self::WindowDownloadLinesShown => shell_settings::table
                .select(shell_settings::window_download_lines_shown)
                .first(connection),
            Self::SwitchHeatBorders => appearance_settings::table
                .select(appearance_settings::switch_heat_shown)
                .first(connection),
            Self::StandbyOnExternalPower => shell_settings::table
                .select(shell_settings::standby_on_external_power)
                .first(connection),
            Self::EmptyMenuGroupsShown => appearance_settings::table
                .select(appearance_settings::empty_menu_groups_shown)
                .first(connection),
            Self::PanelGroupsAutoCollapse => appearance_settings::table
                .select(appearance_settings::panel_groups_auto_collapse)
                .first(connection),
        }
    }

    fn write(self, connection: &mut SqliteConnection, stored_value: i32) -> QueryResult<usize> {
        match self {
            Self::NotificationSound => diesel::update(shell_settings::table)
                .set(shell_settings::notification_sound_audible.eq(stored_value))
                .execute(connection),
            Self::WindowMenuBarUse => diesel::update(shell_settings::table)
                .set(shell_settings::app_menu_bar_enabled.eq(stored_value))
                .execute(connection),
            Self::WindowMenuBarInline => diesel::update(shell_settings::table)
                .set(shell_settings::app_menu_bar_inline.eq(stored_value))
                .execute(connection),
            Self::ToastSpatialLayout => diesel::update(shell_settings::table)
                .set(shell_settings::toasts_beside_sender.eq(stored_value))
                .execute(connection),
            Self::WorkspacesInSidebar => diesel::update(shell_settings::table)
                .set(shell_settings::workspaces_in_sidebar.eq(stored_value))
                .execute(connection),
            Self::AutoCollapseWorkspaces => diesel::update(shell_settings::table)
                .set(shell_settings::empty_workspaces_folded.eq(stored_value))
                .execute(connection),
            Self::WindowsGroupedByLocation => diesel::update(shell_settings::table)
                .set(shell_settings::windows_grouped_by_location.eq(stored_value))
                .execute(connection),
            Self::FrequentAppsHideOpen => diesel::update(shell_settings::table)
                .set(shell_settings::frequent_apps_hide_open.eq(stored_value))
                .execute(connection),
            Self::CategoryAppsSortedByUsage => diesel::update(shell_settings::table)
                .set(shell_settings::category_apps_by_usage.eq(stored_value))
                .execute(connection),
            Self::WindowTitlesCapped => diesel::update(shell_settings::table)
                .set(shell_settings::window_titles_capped.eq(stored_value))
                .execute(connection),
            Self::WindowDownloadLinesShown => diesel::update(shell_settings::table)
                .set(shell_settings::window_download_lines_shown.eq(stored_value))
                .execute(connection),
            Self::SwitchHeatBorders => diesel::update(appearance_settings::table)
                .set(appearance_settings::switch_heat_shown.eq(stored_value))
                .execute(connection),
            Self::StandbyOnExternalPower => diesel::update(shell_settings::table)
                .set(shell_settings::standby_on_external_power.eq(stored_value))
                .execute(connection),
            Self::EmptyMenuGroupsShown => diesel::update(appearance_settings::table)
                .set(appearance_settings::empty_menu_groups_shown.eq(stored_value))
                .execute(connection),
            Self::PanelGroupsAutoCollapse => diesel::update(appearance_settings::table)
                .set(appearance_settings::panel_groups_auto_collapse.eq(stored_value))
                .execute(connection),
        }
    }
}

pub trait SingletonFlagState: Copy + PartialEq {
    const STORED_FLAG: SingletonFlag;
    const STORED_AS_SET: Self;
    const STORED_AS_CLEARED: Self;
}

pub async fn load<State: SingletonFlagState + Send + 'static>(fallback: State) -> State {
    with_state_store(
        &format!("{}: load failed", State::STORED_FLAG.column()),
        read_flag,
    )
    .await
    .unwrap_or(fallback)
}

pub async fn save<State: SingletonFlagState + Send + 'static>(
    flag_state: State,
) -> Result<(), StoreError> {
    in_state_store(move |connection| write_flag(connection, flag_state)).await
}

pub fn read_flag<State: SingletonFlagState>(
    connection: &mut SqliteConnection,
) -> Result<State, StoreError> {
    Ok(match State::STORED_FLAG.read(connection)? {
        0 => State::STORED_AS_CLEARED,
        _ => State::STORED_AS_SET,
    })
}

fn write_flag<State: SingletonFlagState>(
    connection: &mut SqliteConnection,
    flag_state: State,
) -> Result<(), StoreError> {
    State::STORED_FLAG.write(connection, flag_set_when(flag_state, State::STORED_AS_SET))?;
    Ok(())
}
