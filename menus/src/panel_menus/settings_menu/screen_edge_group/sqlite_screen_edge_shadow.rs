use diesel::{
    AsChangeset, QueryDsl, Queryable, RunQueryDsl, Selectable, SelectableHelper, SqliteConnection,
};
use sottomano_compositor_model::compositor_styling_model::{EdgeShadowShape, EdgeShadowVisibility};
use sottomano_system_readings::sqlite_state_store::{
    StoreError, flag_set_when, in_state_store, table_schema::appearance_settings, with_state_store,
};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StoredScreenEdgeShadow {
    pub visibility: EdgeShadowVisibility,
    pub shape: EdgeShadowShape,
}

#[derive(Queryable, Selectable, AsChangeset)]
#[diesel(table_name = appearance_settings)]
struct EdgeShadowColumns {
    #[diesel(column_name = edge_shadow_shown)]
    shown: i32,
    #[diesel(column_name = edge_shadow_opacity)]
    opacity: f32,
    #[diesel(column_name = edge_shadow_reach_px)]
    reach_px: f32,
}

impl From<EdgeShadowColumns> for StoredScreenEdgeShadow {
    fn from(columns: EdgeShadowColumns) -> Self {
        Self {
            visibility: match columns.shown {
                0 => EdgeShadowVisibility::Hidden,
                _ => EdgeShadowVisibility::Shown,
            },
            shape: EdgeShadowShape {
                opacity: columns.opacity,
                reach_px: columns.reach_px,
            },
        }
    }
}

impl From<StoredScreenEdgeShadow> for EdgeShadowColumns {
    fn from(stored: StoredScreenEdgeShadow) -> Self {
        Self {
            shown: flag_set_when(stored.visibility, EdgeShadowVisibility::Shown),
            opacity: stored.shape.opacity,
            reach_px: stored.shape.reach_px,
        }
    }
}

pub(super) async fn load() -> StoredScreenEdgeShadow {
    with_state_store("screen edge shadow: load failed", read_screen_edge_shadow)
        .await
        .unwrap_or_default()
}

pub(super) async fn save(stored: StoredScreenEdgeShadow) -> Result<(), StoreError> {
    in_state_store(move |connection| write_screen_edge_shadow(connection, stored)).await
}

fn read_screen_edge_shadow(
    connection: &mut SqliteConnection,
) -> Result<StoredScreenEdgeShadow, StoreError> {
    Ok(appearance_settings::table
        .select(EdgeShadowColumns::as_select())
        .first(connection)?
        .into())
}

fn write_screen_edge_shadow(
    connection: &mut SqliteConnection,
    stored: StoredScreenEdgeShadow,
) -> Result<(), StoreError> {
    diesel::update(appearance_settings::table)
        .set(EdgeShadowColumns::from(stored))
        .execute(connection)?;
    Ok(())
}
