use diesel::{
    AsChangeset, ExpressionMethods, QueryDsl, Queryable, RunQueryDsl, Selectable, SelectableHelper,
    SqliteConnection,
};
use sottomano_compositor_model::compositor_styling_model::{
    AppWindowLayout, CompositorStyling, ShellBlurDepth,
};
use sottomano_db_migrations::table_schema::appearance_settings;
use sottomano_system_readings::sqlite_state_store::{StoreError, in_state_store, with_state_store};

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
    window_corner_radius_px: f64,
    window_gaps_px: f64,
}

#[derive(AsChangeset)]
#[diesel(table_name = appearance_settings)]
struct WindowLayoutChange {
    window_corner_radius_px: f64,
    window_gaps_px: f64,
}

impl From<StylingColumns> for CompositorStyling {
    fn from(columns: StylingColumns) -> Self {
        Self {
            blur_depth: match columns.shell_blur_depth.as_str() {
                WALLPAPER_ONLY => ShellBlurDepth::WallpaperOnly,
                _ => ShellBlurDepth::WindowsBehind,
            },
            layout: AppWindowLayout {
                window_corner_radius_px: columns.window_corner_radius_px as f32,
                gaps_px: columns.window_gaps_px as f32,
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
            window_corner_radius_px: f64::from(layout.window_corner_radius_px),
            window_gaps_px: f64::from(layout.gaps_px),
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

#[cfg(test)]
mod tests {
    use sottomano_compositor_model::compositor_styling_model::{
        AppWindowLayout, CompositorStyling, ShellBlurDepth,
    };
    use sottomano_system_readings::sqlite_state_store::migrated_in_memory_store;

    use super::{read_styling, write_blur_depth, write_layout};

    fn styled() -> CompositorStyling {
        CompositorStyling {
            blur_depth: ShellBlurDepth::WallpaperOnly,
            layout: AppWindowLayout {
                window_corner_radius_px: 7.0,
                gaps_px: 5.0,
            },
        }
    }

    #[test]
    fn an_empty_store_reads_the_defaults() {
        let mut connection = migrated_in_memory_store();
        assert_eq!(
            read_styling(&mut connection).unwrap(),
            CompositorStyling::default()
        );
    }

    #[test]
    fn a_stored_styling_reads_back() {
        let mut connection = migrated_in_memory_store();
        write_layout(&mut connection, styled().layout).unwrap();
        write_blur_depth(&mut connection, styled().blur_depth).unwrap();
        assert_eq!(read_styling(&mut connection).unwrap(), styled());
    }

    #[test]
    fn a_lone_blur_depth_keeps_the_default_layout() {
        let mut connection = migrated_in_memory_store();
        write_blur_depth(&mut connection, ShellBlurDepth::WallpaperOnly).unwrap();
        let stored = read_styling(&mut connection).unwrap();
        assert_eq!(stored.blur_depth, ShellBlurDepth::WallpaperOnly);
        assert_eq!(stored.layout, AppWindowLayout::default());
    }
}
