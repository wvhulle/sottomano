use sottomano_compositor_model::compositor_styling_model::{EdgeShadowShape, EdgeShadowVisibility};
use sottomano_system_readings::sqlite_state_store::{
    StoreError, flag_set_when, in_state_store, real, singleton_row, with_state_store,
};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StoredScreenEdgeShadow {
    pub visibility: EdgeShadowVisibility,
    pub shape: EdgeShadowShape,
}

fn stored_number(number: f64) -> f32 {
    number as f32
}

pub(super) async fn load() -> StoredScreenEdgeShadow {
    with_state_store("screen edge shadow: load failed", read_screen_edge_shadow)
        .await
        .unwrap_or_default()
}

pub(super) async fn save(stored: StoredScreenEdgeShadow) -> Result<(), StoreError> {
    in_state_store(async |connection| write_screen_edge_shadow(connection, stored).await).await
}

async fn read_screen_edge_shadow(
    connection: &turso::Connection,
) -> Result<StoredScreenEdgeShadow, StoreError> {
    let stored = singleton_row(
        connection,
        "SELECT shown, opacity, reach_px FROM screen_edge_shadow WHERE id = 0",
        |columns, row| {
            Ok(StoredScreenEdgeShadow {
                visibility: match columns.integer(row, "shown")? {
                    0 => EdgeShadowVisibility::Hidden,
                    _ => EdgeShadowVisibility::Shown,
                },
                shape: EdgeShadowShape {
                    opacity: stored_number(columns.real(row, "opacity")?),
                    reach_px: stored_number(columns.real(row, "reach_px")?),
                },
            })
        },
    )
    .await?;
    Ok(stored.unwrap_or_default())
}

async fn write_screen_edge_shadow(
    connection: &turso::Connection,
    stored: StoredScreenEdgeShadow,
) -> Result<(), StoreError> {
    connection
        .execute(
            "INSERT INTO screen_edge_shadow (id, shown, opacity, reach_px) VALUES (0, ?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET shown = ?1, opacity = ?2, reach_px = ?3",
            (
                flag_set_when(stored.visibility, EdgeShadowVisibility::Shown),
                real(stored.shape.opacity),
                real(stored.shape.reach_px),
            ),
        )
        .await?;
    Ok(())
}
