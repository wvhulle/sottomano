use corredo::theming::{OutlineTracing, ShadowCasting};
use diesel::{
    AsChangeset, ExpressionMethods, Insertable, QueryDsl, Queryable, RunQueryDsl, Selectable,
    SelectableHelper, SqliteConnection,
};
use sottomano_compositor_model::compositor_styling_model::EdgeShadowVisibility;
use sottomano_system_readings::sqlite_state_store::{
    StoreError, UnknownStoredName, in_state_store,
    table_schema::{layer_overrides, theme_selection},
    with_state_store,
};

use crate::{
    layer_appearance::{BackdropBlur, ShellLayer},
    shell_appearance::PanelGroupFraming,
    shell_themes::ShellTheme,
    theme_overrides::{
        EdgeShadowOverrides, LayerOverrides, PanelFramingOverrides, ShellOverrides, ThemeSetting,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StoredTheme {
    pub theme: ShellTheme,
    pub overrides: ShellOverrides,
}

#[derive(Queryable, Selectable, Insertable)]
#[diesel(table_name = layer_overrides)]
struct LayerOverrideColumns {
    layer_name: ShellLayer,
    opacity: Option<f32>,
    corner_radius_px: Option<f32>,
    backdrop_blur: Option<String>,
    shadow_casting: Option<String>,
    shadow_softness_px: Option<f32>,
    shadow_opacity: Option<f32>,
    outline_tracing: Option<String>,
    outline_opacity: Option<f32>,
}

#[derive(Queryable, Selectable)]
#[diesel(table_name = theme_selection)]
struct ThemeSelectionColumns {
    shell_theme: ShellTheme,
    #[diesel(embed)]
    panel_framing: PanelFramingColumns,
    #[diesel(embed)]
    edge_shadow: EdgeShadowColumns,
}

#[derive(Queryable, Selectable, AsChangeset)]
#[diesel(table_name = theme_selection, treat_none_as_null = true)]
struct PanelFramingColumns {
    group_framing: Option<String>,
    float_offset_px: Option<f32>,
}

#[derive(Queryable, Selectable, AsChangeset)]
#[diesel(table_name = theme_selection, treat_none_as_null = true)]
struct EdgeShadowColumns {
    #[diesel(column_name = edge_shadow_visibility)]
    visibility: Option<String>,
    #[diesel(column_name = edge_shadow_opacity)]
    opacity: Option<f32>,
    #[diesel(column_name = edge_shadow_reach_px)]
    reach_px: Option<f32>,
}

fn stored_number(setting: ThemeSetting<f32>) -> Option<f32> {
    match setting {
        ThemeSetting::FromTheme => None,
        ThemeSetting::Overridden(number) => Some(number),
    }
}

fn stored_switch<Switch>(
    setting: ThemeSetting<Switch>,
    stored_name: fn(Switch) -> &'static str,
) -> Option<String> {
    match setting {
        ThemeSetting::FromTheme => None,
        ThemeSetting::Overridden(switch) => Some(stored_name(switch).to_owned()),
    }
}

const fn backdrop_blur_name(backdrop_blur: BackdropBlur) -> &'static str {
    match backdrop_blur {
        BackdropBlur::Blurred => "blurred",
        BackdropBlur::Clear => "clear",
    }
}

fn named_backdrop_blur(stored: String) -> Result<BackdropBlur, UnknownStoredName> {
    match stored.as_str() {
        "blurred" => Ok(BackdropBlur::Blurred),
        "clear" => Ok(BackdropBlur::Clear),
        _ => Err(UnknownStoredName {
            column: "backdrop blur",
            stored,
        }),
    }
}

const fn shadow_casting_name(shadow_casting: ShadowCasting) -> &'static str {
    match shadow_casting {
        ShadowCasting::Cast => "cast",
        ShadowCasting::Omitted => "omitted",
    }
}

fn named_shadow_casting(stored: String) -> Result<ShadowCasting, UnknownStoredName> {
    match stored.as_str() {
        "cast" => Ok(ShadowCasting::Cast),
        "omitted" => Ok(ShadowCasting::Omitted),
        _ => Err(UnknownStoredName {
            column: "shadow casting",
            stored,
        }),
    }
}

const fn outline_tracing_name(outline_tracing: OutlineTracing) -> &'static str {
    match outline_tracing {
        OutlineTracing::Drawn => "drawn",
        OutlineTracing::Omitted => "omitted",
    }
}

fn named_outline_tracing(stored: String) -> Result<OutlineTracing, UnknownStoredName> {
    match stored.as_str() {
        "drawn" => Ok(OutlineTracing::Drawn),
        "omitted" => Ok(OutlineTracing::Omitted),
        _ => Err(UnknownStoredName {
            column: "outline tracing",
            stored,
        }),
    }
}

const fn group_framing_name(group_framing: PanelGroupFraming) -> &'static str {
    match group_framing {
        PanelGroupFraming::Joined => "joined",
        PanelGroupFraming::Disconnected => "disconnected",
    }
}

fn named_group_framing(stored: String) -> Result<PanelGroupFraming, UnknownStoredName> {
    match stored.as_str() {
        "joined" => Ok(PanelGroupFraming::Joined),
        "disconnected" => Ok(PanelGroupFraming::Disconnected),
        _ => Err(UnknownStoredName {
            column: "group framing",
            stored,
        }),
    }
}

const fn edge_shadow_visibility_name(visibility: EdgeShadowVisibility) -> &'static str {
    match visibility {
        EdgeShadowVisibility::Shown => "shown",
        EdgeShadowVisibility::Hidden => "hidden",
    }
}

fn named_edge_shadow_visibility(stored: String) -> Result<EdgeShadowVisibility, UnknownStoredName> {
    match stored.as_str() {
        "shown" => Ok(EdgeShadowVisibility::Shown),
        "hidden" => Ok(EdgeShadowVisibility::Hidden),
        _ => Err(UnknownStoredName {
            column: "edge shadow visibility",
            stored,
        }),
    }
}

impl TryFrom<LayerOverrideColumns> for LayerOverrides {
    type Error = UnknownStoredName;

    fn try_from(columns: LayerOverrideColumns) -> Result<Self, Self::Error> {
        Ok(Self {
            opacity: columns
                .opacity
                .map_or(ThemeSetting::FromTheme, ThemeSetting::Overridden),
            corner_radius_px: columns
                .corner_radius_px
                .map_or(ThemeSetting::FromTheme, ThemeSetting::Overridden),
            backdrop_blur: columns
                .backdrop_blur
                .map(named_backdrop_blur)
                .transpose()?
                .map_or(ThemeSetting::FromTheme, ThemeSetting::Overridden),
            shadow_casting: columns
                .shadow_casting
                .map(named_shadow_casting)
                .transpose()?
                .map_or(ThemeSetting::FromTheme, ThemeSetting::Overridden),
            shadow_softness_px: columns
                .shadow_softness_px
                .map_or(ThemeSetting::FromTheme, ThemeSetting::Overridden),
            shadow_opacity: columns
                .shadow_opacity
                .map_or(ThemeSetting::FromTheme, ThemeSetting::Overridden),
            outline_tracing: columns
                .outline_tracing
                .map(named_outline_tracing)
                .transpose()?
                .map_or(ThemeSetting::FromTheme, ThemeSetting::Overridden),
            outline_opacity: columns
                .outline_opacity
                .map_or(ThemeSetting::FromTheme, ThemeSetting::Overridden),
        })
    }
}

impl TryFrom<PanelFramingColumns> for PanelFramingOverrides {
    type Error = UnknownStoredName;

    fn try_from(columns: PanelFramingColumns) -> Result<Self, Self::Error> {
        Ok(Self {
            group_framing: columns
                .group_framing
                .map(named_group_framing)
                .transpose()?
                .map_or(ThemeSetting::FromTheme, ThemeSetting::Overridden),
            float_offset_px: columns
                .float_offset_px
                .map_or(ThemeSetting::FromTheme, ThemeSetting::Overridden),
        })
    }
}

impl From<PanelFramingOverrides> for PanelFramingColumns {
    fn from(overrides: PanelFramingOverrides) -> Self {
        Self {
            group_framing: stored_switch(overrides.group_framing, group_framing_name),
            float_offset_px: stored_number(overrides.float_offset_px),
        }
    }
}

impl TryFrom<EdgeShadowColumns> for EdgeShadowOverrides {
    type Error = UnknownStoredName;

    fn try_from(columns: EdgeShadowColumns) -> Result<Self, Self::Error> {
        Ok(Self {
            visibility: columns
                .visibility
                .map(named_edge_shadow_visibility)
                .transpose()?
                .map_or(ThemeSetting::FromTheme, ThemeSetting::Overridden),
            opacity: columns
                .opacity
                .map_or(ThemeSetting::FromTheme, ThemeSetting::Overridden),
            reach_px: columns
                .reach_px
                .map_or(ThemeSetting::FromTheme, ThemeSetting::Overridden),
        })
    }
}

impl From<EdgeShadowOverrides> for EdgeShadowColumns {
    fn from(overrides: EdgeShadowOverrides) -> Self {
        Self {
            visibility: stored_switch(overrides.visibility, edge_shadow_visibility_name),
            opacity: stored_number(overrides.opacity),
            reach_px: stored_number(overrides.reach_px),
        }
    }
}

pub async fn load() -> StoredTheme {
    with_state_store("shell theme: load failed", read_stored_theme)
        .await
        .unwrap_or_default()
}

pub async fn select_theme(theme: ShellTheme) -> Result<(), StoreError> {
    in_state_store(move |connection| write_selected_theme(connection, theme)).await
}

pub async fn save_layer_overrides(
    layer: ShellLayer,
    overrides: LayerOverrides,
) -> Result<(), StoreError> {
    in_state_store(move |connection| write_layer_overrides(connection, layer, overrides)).await
}

pub async fn save_panel_framing_overrides(
    overrides: PanelFramingOverrides,
) -> Result<(), StoreError> {
    in_state_store(move |connection| write_panel_framing_overrides(connection, overrides)).await
}

pub async fn save_edge_shadow_overrides(overrides: EdgeShadowOverrides) -> Result<(), StoreError> {
    in_state_store(move |connection| write_edge_shadow_overrides(connection, overrides)).await
}

fn read_stored_theme(connection: &mut SqliteConnection) -> Result<StoredTheme, StoreError> {
    let selection = theme_selection::table
        .select(ThemeSelectionColumns::as_select())
        .first(connection)?;
    let selection_overrides = ShellOverrides {
        panel_framing: PanelFramingOverrides::try_from(selection.panel_framing)?,
        screen_edge_shadow: EdgeShadowOverrides::try_from(selection.edge_shadow)?,
        ..ShellOverrides::default()
    };
    let overrides = layer_overrides::table
        .select(LayerOverrideColumns::as_select())
        .load(connection)?
        .into_iter()
        .try_fold(
            selection_overrides,
            |overrides, columns| -> Result<ShellOverrides, UnknownStoredName> {
                let layer = columns.layer_name;
                let layer_overrides = LayerOverrides::try_from(columns)?;
                Ok(match layer {
                    ShellLayer::Panels => ShellOverrides {
                        panels: layer_overrides,
                        ..overrides
                    },
                    ShellLayer::Sidebar => ShellOverrides {
                        sidebar: layer_overrides,
                        ..overrides
                    },
                    ShellLayer::Notifications => ShellOverrides {
                        notifications: layer_overrides,
                        ..overrides
                    },
                    ShellLayer::Tooltips => ShellOverrides {
                        tooltips: layer_overrides,
                        ..overrides
                    },
                    ShellLayer::Menus => ShellOverrides {
                        menus: layer_overrides,
                        ..overrides
                    },
                })
            },
        )?;
    Ok(StoredTheme {
        theme: selection.shell_theme,
        overrides,
    })
}

fn write_selected_theme(
    connection: &mut SqliteConnection,
    theme: ShellTheme,
) -> Result<(), StoreError> {
    connection.immediate_transaction(|connection| {
        diesel::update(theme_selection::table)
            .set((
                theme_selection::shell_theme.eq(theme),
                PanelFramingColumns::from(PanelFramingOverrides::default()),
                EdgeShadowColumns::from(EdgeShadowOverrides::default()),
            ))
            .execute(connection)?;
        diesel::delete(layer_overrides::table).execute(connection)?;
        Ok(())
    })
}

fn write_layer_overrides(
    connection: &mut SqliteConnection,
    layer: ShellLayer,
    overrides: LayerOverrides,
) -> Result<(), StoreError> {
    diesel::replace_into(layer_overrides::table)
        .values(LayerOverrideColumns {
            layer_name: layer,
            opacity: stored_number(overrides.opacity),
            corner_radius_px: stored_number(overrides.corner_radius_px),
            backdrop_blur: stored_switch(overrides.backdrop_blur, backdrop_blur_name),
            shadow_casting: stored_switch(overrides.shadow_casting, shadow_casting_name),
            shadow_softness_px: stored_number(overrides.shadow_softness_px),
            shadow_opacity: stored_number(overrides.shadow_opacity),
            outline_tracing: stored_switch(overrides.outline_tracing, outline_tracing_name),
            outline_opacity: stored_number(overrides.outline_opacity),
        })
        .execute(connection)?;
    Ok(())
}

fn write_panel_framing_overrides(
    connection: &mut SqliteConnection,
    overrides: PanelFramingOverrides,
) -> Result<(), StoreError> {
    diesel::update(theme_selection::table)
        .set(PanelFramingColumns::from(overrides))
        .execute(connection)?;
    Ok(())
}

fn write_edge_shadow_overrides(
    connection: &mut SqliteConnection,
    overrides: EdgeShadowOverrides,
) -> Result<(), StoreError> {
    diesel::update(theme_selection::table)
        .set(EdgeShadowColumns::from(overrides))
        .execute(connection)?;
    Ok(())
}

#[cfg(test)]
mod tests;
