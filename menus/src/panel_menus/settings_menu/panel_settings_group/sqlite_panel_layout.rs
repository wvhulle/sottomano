use diesel::{
    AsChangeset, QueryDsl, Queryable, RunQueryDsl, Selectable, SelectableHelper, SqliteConnection,
};
use sottomano_db_migrations::table_schema::appearance_settings;
use sottomano_system_readings::sqlite_state_store::{
    StoreError, flag_set_when, in_state_store, with_state_store,
};

use super::{GroupCollapsing, PanelGroupFraming, PanelLayout};

#[derive(Queryable, Selectable, AsChangeset)]
#[diesel(table_name = appearance_settings)]
struct PanelLayoutColumns {
    #[diesel(column_name = panel_groups_disconnected)]
    groups_disconnected: i64,
    #[diesel(column_name = panel_groups_auto_collapse)]
    groups_auto_collapse: i64,
    #[diesel(column_name = panel_float_offset_px)]
    float_offset_px: f64,
}

impl From<PanelLayoutColumns> for PanelLayout {
    fn from(columns: PanelLayoutColumns) -> Self {
        Self {
            group_framing: match columns.groups_disconnected {
                0 => PanelGroupFraming::Joined,
                _ => PanelGroupFraming::Disconnected,
            },
            group_collapsing: match columns.groups_auto_collapse {
                0 => GroupCollapsing::StayExpanded,
                _ => GroupCollapsing::OnFocusLoss,
            },
            float_offset_px: columns.float_offset_px as f32,
        }
    }
}

impl From<PanelLayout> for PanelLayoutColumns {
    fn from(panel_layout: PanelLayout) -> Self {
        Self {
            groups_disconnected: flag_set_when(
                panel_layout.group_framing,
                PanelGroupFraming::Disconnected,
            ),
            groups_auto_collapse: flag_set_when(
                panel_layout.group_collapsing,
                GroupCollapsing::OnFocusLoss,
            ),
            float_offset_px: f64::from(panel_layout.float_offset_px),
        }
    }
}

pub(super) async fn load() -> PanelLayout {
    with_state_store("panel layout: load failed", read_layout)
        .await
        .unwrap_or_default()
}

pub(super) async fn save(panel_layout: PanelLayout) -> Result<(), StoreError> {
    in_state_store(move |connection| write_layout(connection, panel_layout)).await
}

pub(super) fn read_layout(connection: &mut SqliteConnection) -> Result<PanelLayout, StoreError> {
    Ok(appearance_settings::table
        .select(PanelLayoutColumns::as_select())
        .first(connection)?
        .into())
}

pub(super) fn write_layout(
    connection: &mut SqliteConnection,
    panel_layout: PanelLayout,
) -> Result<(), StoreError> {
    diesel::update(appearance_settings::table)
        .set(PanelLayoutColumns::from(panel_layout))
        .execute(connection)?;
    Ok(())
}
