use corredo::theming::{FrameStyle, OutlineTracing, ShadowCasting};
use diesel::{
    ExpressionMethods, Insertable, OptionalExtension, QueryDsl, Queryable, RunQueryDsl,
    SqliteConnection,
};
use sottomano_surfaces::{
    desktop_panels::region_reporter::BackdropBlur,
    shell_theme::shell_layer_appearance::{LayerAppearance, ShellLayer},
};
use sottomano_system_readings::sqlite_state_store::{
    StoreError, flag_set_when, in_state_store, table_schema::layer_styles, with_state_store,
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
    opacity: f32,
    corner_radius_px: f32,
    backdrop_blurred: i32,
    shadow_cast: i32,
    shadow_softness_px: f32,
    shadow_opacity: f32,
    outline_drawn: i32,
    outline_opacity: f32,
}

impl StoredLayerStyle {
    fn new(layer: ShellLayer, appearance: LayerAppearance) -> Self {
        Self {
            layer_name: layer_storage_key(layer).to_owned(),
            opacity: appearance.frame.opacity,
            corner_radius_px: appearance.frame.corner_radius_px,
            backdrop_blurred: flag_set_when(appearance.backdrop_blur, BackdropBlur::Blurred),
            shadow_cast: flag_set_when(appearance.frame.shadow_casting, ShadowCasting::Cast),
            shadow_softness_px: appearance.frame.shadow_softness_px,
            shadow_opacity: appearance.frame.shadow_opacity,
            outline_drawn: flag_set_when(appearance.frame.outline_tracing, OutlineTracing::Drawn),
            outline_opacity: appearance.frame.outline_opacity,
        }
    }

    fn appearance(&self, defaults: LayerAppearance) -> LayerAppearance {
        LayerAppearance {
            frame: FrameStyle {
                opacity: self.opacity,
                corner_radius_px: self.corner_radius_px,
                shadow_casting: match self.shadow_cast {
                    0 => ShadowCasting::Omitted,
                    _ => ShadowCasting::Cast,
                },
                shadow_softness_px: self.shadow_softness_px,
                shadow_opacity: self.shadow_opacity,
                outline_tracing: match self.outline_drawn {
                    0 => OutlineTracing::Omitted,
                    _ => OutlineTracing::Drawn,
                },
                outline_opacity: self.outline_opacity,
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
        ShellLayer::Notifications => "overlays",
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
                .set(layer_styles::opacity.eq(opacity))
                .execute(connection)?,
            LayerStyleChange::CornerRadius(radius_px) => layer_row
                .set(layer_styles::corner_radius_px.eq(radius_px))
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
                .set(layer_styles::shadow_softness_px.eq(softness_px))
                .execute(connection)?,
            LayerStyleChange::ShadowOpacity(opacity) => layer_row
                .set(layer_styles::shadow_opacity.eq(opacity))
                .execute(connection)?,
            LayerStyleChange::Outline(tracing) => layer_row
                .set(layer_styles::outline_drawn.eq(flag_set_when(tracing, OutlineTracing::Drawn)))
                .execute(connection)?,
            LayerStyleChange::OutlineOpacity(opacity) => layer_row
                .set(layer_styles::outline_opacity.eq(opacity))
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
