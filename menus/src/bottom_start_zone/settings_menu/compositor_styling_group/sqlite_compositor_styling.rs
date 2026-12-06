use diesel::{
    AsChangeset, ExpressionMethods, QueryDsl, Queryable, RunQueryDsl, Selectable, SelectableHelper,
    SqliteConnection,
};
use sottomano_compositor_model::compositor_styling_model::{
    AppWindowLayout, CompositorStyling, ShellBlurDepth,
};
use sottomano_system_readings::sqlite_state_store::{
    StoreError, in_state_store, table_schema::appearance_settings, with_state_store,
};

const WINDOWS_BEHIND: &str = "windows_behind";
const WALLPAPER_ONLY: &str = "wallpaper_only";

fn stored_depth(blur_depth: ShellBlurDepth) -> &'static str {
    match blur_depth {
        ShellBlurDepth::WindowsBehind => WINDOWS_BEHIND,
        ShellBlurDepth::WallpaperOnly => WALLPAPER_ONLY,
    }
}

#[derive(Queryable, Selectable)]
#[diesel(table_name = appearance_settings)]
struct StylingColumns {
    shell_blur_depth: String,
    window_corner_radius_px: f32,
    window_gaps_px: f32,
}

#[derive(AsChangeset)]
#[diesel(table_name = appearance_settings)]
struct WindowLayoutChange {
    window_corner_radius_px: f32,
    window_gaps_px: f32,
}

impl From<StylingColumns> for CompositorStyling {
    fn from(columns: StylingColumns) -> Self {
        Self {
            blur_depth: match columns.shell_blur_depth.as_str() {
                WALLPAPER_ONLY => ShellBlurDepth::WallpaperOnly,
                _ => ShellBlurDepth::WindowsBehind,
            },
            layout: AppWindowLayout {
                window_corner_radius_px: columns.window_corner_radius_px,
                gaps_px: columns.window_gaps_px,
            },
        }
    }
}

fn read_styling(connection: &mut SqliteConnection) -> Result<CompositorStyling, StoreError> {
    Ok(appearance_settings::table
        .select(StylingColumns::as_select())
        .first(connection)?
        .into())
}

fn write_layout(
    connection: &mut SqliteConnection,
    layout: AppWindowLayout,
) -> Result<(), StoreError> {
    diesel::update(appearance_settings::table)
        .set(WindowLayoutChange {
            window_corner_radius_px: layout.window_corner_radius_px,
            window_gaps_px: layout.gaps_px,
        })
        .execute(connection)?;
    Ok(())
}

fn write_blur_depth(
    connection: &mut SqliteConnection,
    blur_depth: ShellBlurDepth,
) -> Result<(), StoreError> {
    diesel::update(appearance_settings::table)
        .set(appearance_settings::shell_blur_depth.eq(stored_depth(blur_depth)))
        .execute(connection)?;
    Ok(())
}

pub async fn load() -> CompositorStyling {
    with_state_store("compositor styling: load failed", read_styling)
        .await
        .unwrap_or_default()
}

pub async fn save_layout(layout: AppWindowLayout) -> Result<(), StoreError> {
    in_state_store(move |connection| write_layout(connection, layout)).await
}

pub async fn save_blur_depth(blur_depth: ShellBlurDepth) -> Result<(), StoreError> {
    in_state_store(move |connection| write_blur_depth(connection, blur_depth)).await
}
