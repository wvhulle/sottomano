use corredo::theming::{FrameStyle, OutlineStyle, OutlineTracing, ShadowCasting, ShadowStyle};
use diesel::{
    ExpressionMethods, Insertable, OptionalExtension, QueryDsl, Queryable, RunQueryDsl,
    SqliteConnection,
};
use sottomano_db_migrations::table_schema::layer_styles;
use sottomano_surfaces::{
    desktop_panels::region_reporter::BackdropBlur,
    shell_theme::shell_layer_appearance::{LayerAppearance, ShellLayer},
};
use sottomano_system_readings::sqlite_state_store::{
    StoreError, flag_set_when, in_state_store, with_state_store,
};

#[derive(Debug, Clone, Copy)]
pub enum LayerStyleChange {
    Opacity(f32),
    CornerRadius(f32),
    Blur(BackdropBlur),
    Shadow(ShadowCasting),
    ShadowSoftness(f32),
    ShadowOpacity(f32),
    Outline(OutlineTracing),
    OutlineOpacity(f32),
}

#[derive(Queryable, Insertable)]
#[diesel(table_name = layer_styles)]
struct StoredLayerStyle {
    layer_name: String,
    opacity: f64,
    corner_radius_px: f64,
    backdrop_blurred: i64,
    shadow_cast: i64,
    shadow_softness_px: f64,
    shadow_opacity: f64,
    outline_drawn: i64,
    outline_opacity: f64,
}

impl StoredLayerStyle {
    fn new(layer: ShellLayer, appearance: LayerAppearance) -> Self {
        Self {
            layer_name: layer_storage_key(layer).to_owned(),
            opacity: f64::from(appearance.frame.opacity),
            corner_radius_px: f64::from(appearance.frame.corner_radius_px),
            backdrop_blurred: flag_set_when(appearance.backdrop_blur, BackdropBlur::Blurred),
            shadow_cast: flag_set_when(appearance.frame.shadow.casting, ShadowCasting::Cast),
            shadow_softness_px: f64::from(appearance.frame.shadow.softness_px),
            shadow_opacity: f64::from(appearance.frame.shadow.opacity),
            outline_drawn: flag_set_when(appearance.frame.outline.tracing, OutlineTracing::Drawn),
            outline_opacity: f64::from(appearance.frame.outline.opacity),
        }
    }

    fn appearance(&self, defaults: LayerAppearance) -> LayerAppearance {
        LayerAppearance {
            frame: FrameStyle {
                opacity: self.opacity as f32,
                corner_radius_px: self.corner_radius_px as f32,
                shadow: ShadowStyle {
                    casting: match self.shadow_cast {
                        0 => ShadowCasting::Omitted,
                        _ => ShadowCasting::Cast,
                    },
                    softness_px: self.shadow_softness_px as f32,
                    opacity: self.shadow_opacity as f32,
                },
                outline: OutlineStyle {
                    tracing: match self.outline_drawn {
                        0 => OutlineTracing::Omitted,
                        _ => OutlineTracing::Drawn,
                    },
                    opacity: self.outline_opacity as f32,
                },
                ..defaults.frame
            },
            backdrop_blur: match self.backdrop_blurred {
                0 => BackdropBlur::Clear,
                _ => BackdropBlur::Blurred,
            },
        }
    }
}

fn layer_storage_key(layer: ShellLayer) -> &'static str {
    match layer {
        ShellLayer::Panels => "panels",
        ShellLayer::Sidebar => "sidebar",
        ShellLayer::Overlays => "overlays",
        ShellLayer::Tooltips => "tooltips",
        ShellLayer::Menus => "menus",
    }
}

pub async fn save(layer: ShellLayer, change: LayerStyleChange) -> Result<(), StoreError> {
    in_state_store(move |connection| write_change(connection, layer, change)).await
}

pub async fn save_appearance(
    layer: ShellLayer,
    appearance: LayerAppearance,
) -> Result<(), StoreError> {
    in_state_store(move |connection| write_appearance(connection, layer, appearance)).await
}

pub async fn load(layer: ShellLayer) -> LayerAppearance {
    let defaults = layer.default_appearance();
    with_state_store("layer appearance: load failed", move |connection| {
        read_layer_appearance(connection, layer, defaults)
    })
    .await
    .unwrap_or(defaults)
}

fn write_change(
    connection: &mut SqliteConnection,
    layer: ShellLayer,
    change: LayerStyleChange,
) -> Result<(), StoreError> {
    connection.immediate_transaction(|connection| {
        diesel::insert_or_ignore_into(layer_styles::table)
            .values(StoredLayerStyle::new(layer, layer.default_appearance()))
            .execute(connection)?;
        let layer_row = diesel::update(layer_styles::table)
            .filter(layer_styles::layer_name.eq(layer_storage_key(layer)));
        match change {
            LayerStyleChange::Opacity(opacity) => layer_row
                .set(layer_styles::opacity.eq(f64::from(opacity)))
                .execute(connection)?,
            LayerStyleChange::CornerRadius(radius_px) => layer_row
                .set(layer_styles::corner_radius_px.eq(f64::from(radius_px)))
                .execute(connection)?,
            LayerStyleChange::Blur(backdrop_blur) => layer_row
                .set(
                    layer_styles::backdrop_blurred
                        .eq(flag_set_when(backdrop_blur, BackdropBlur::Blurred)),
                )
                .execute(connection)?,
            LayerStyleChange::Shadow(casting) => layer_row
                .set(layer_styles::shadow_cast.eq(flag_set_when(casting, ShadowCasting::Cast)))
                .execute(connection)?,
            LayerStyleChange::ShadowSoftness(softness_px) => layer_row
                .set(layer_styles::shadow_softness_px.eq(f64::from(softness_px)))
                .execute(connection)?,
            LayerStyleChange::ShadowOpacity(opacity) => layer_row
                .set(layer_styles::shadow_opacity.eq(f64::from(opacity)))
                .execute(connection)?,
            LayerStyleChange::Outline(tracing) => layer_row
                .set(layer_styles::outline_drawn.eq(flag_set_when(tracing, OutlineTracing::Drawn)))
                .execute(connection)?,
            LayerStyleChange::OutlineOpacity(opacity) => layer_row
                .set(layer_styles::outline_opacity.eq(f64::from(opacity)))
                .execute(connection)?,
        };
        Ok(())
    })
}

fn write_appearance(
    connection: &mut SqliteConnection,
    layer: ShellLayer,
    appearance: LayerAppearance,
) -> Result<(), StoreError> {
    diesel::replace_into(layer_styles::table)
        .values(StoredLayerStyle::new(layer, appearance))
        .execute(connection)?;
    Ok(())
}

fn read_layer_appearance(
    connection: &mut SqliteConnection,
    layer: ShellLayer,
    defaults: LayerAppearance,
) -> Result<LayerAppearance, StoreError> {
    Ok(layer_styles::table
        .find(layer_storage_key(layer))
        .first::<StoredLayerStyle>(connection)
        .optional()?
        .map_or(defaults, |stored| stored.appearance(defaults)))
}

#[cfg(test)]
mod tests {
    use corredo::theming::{FrameStyle, OutlineTracing, ShadowCasting};
    use sottomano_surfaces::{
        desktop_panels::region_reporter::BackdropBlur,
        shell_theme::shell_layer_appearance::{LayerAppearance, LookComparison, ShellLayer},
    };
    use sottomano_system_readings::sqlite_state_store::migrated_in_memory_store;

    use super::{LayerStyleChange, read_layer_appearance, write_appearance, write_change};

    #[test]
    fn every_setting_round_trips_within_its_own_layer() {
        let mut connection = migrated_in_memory_store();
        [
            LayerStyleChange::Opacity(0.4),
            LayerStyleChange::CornerRadius(9.0),
            LayerStyleChange::Blur(BackdropBlur::Blurred),
            LayerStyleChange::Shadow(ShadowCasting::Omitted),
            LayerStyleChange::ShadowSoftness(33.0),
            LayerStyleChange::ShadowOpacity(0.5),
            LayerStyleChange::Outline(OutlineTracing::Omitted),
            LayerStyleChange::OutlineOpacity(0.75),
        ]
        .into_iter()
        .for_each(|change| {
            write_change(&mut connection, ShellLayer::Sidebar, change).unwrap();
        });

        let defaults = LayerAppearance::default();
        let sidebar =
            read_layer_appearance(&mut connection, ShellLayer::Sidebar, defaults).unwrap();
        assert!((sidebar.frame.opacity - 0.4).abs() < f32::EPSILON);
        assert!((sidebar.frame.corner_radius_px - 9.0).abs() < f32::EPSILON);
        assert_eq!(sidebar.backdrop_blur, BackdropBlur::Blurred);
        assert_eq!(sidebar.frame.shadow.casting, ShadowCasting::Omitted);
        assert!((sidebar.frame.shadow.softness_px - 33.0).abs() < f32::EPSILON);
        assert!((sidebar.frame.shadow.opacity - 0.5).abs() < f32::EPSILON);
        assert_eq!(sidebar.frame.outline.tracing, OutlineTracing::Omitted);
        assert!((sidebar.frame.outline.opacity - 0.75).abs() < f32::EPSILON);

        let panels = read_layer_appearance(&mut connection, ShellLayer::Panels, defaults).unwrap();
        assert_eq!(panels, defaults);
    }

    #[test]
    fn a_whole_appearance_round_trips_in_one_write() {
        let mut connection = migrated_in_memory_store();
        let sidebar = ShellLayer::Sidebar.default_appearance();
        let written = LayerAppearance {
            frame: FrameStyle {
                opacity: 0.25,
                ..sidebar.frame
            },
            backdrop_blur: BackdropBlur::Clear,
        };
        write_appearance(&mut connection, ShellLayer::Sidebar, written).unwrap();
        let read = read_layer_appearance(
            &mut connection,
            ShellLayer::Sidebar,
            ShellLayer::Sidebar.default_appearance(),
        )
        .unwrap();
        assert_eq!(read.look_comparison(&written), LookComparison::Matching);
    }
}
