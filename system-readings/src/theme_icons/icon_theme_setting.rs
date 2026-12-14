use std::future::ready;

use futures::{Stream, StreamExt, stream};
use zbus::{
    proxy,
    proxy::CacheProperties,
    zvariant::{OwnedValue, Value},
};

const INTERFACE_SETTINGS_NAMESPACE: &str = "org.gnome.desktop.interface";
const ICON_THEME_KEY: &str = "icon-theme";

#[proxy(
    interface = "org.freedesktop.portal.Settings",
    default_service = "org.freedesktop.portal.Desktop",
    default_path = "/org/freedesktop/portal/desktop"
)]
trait PortalSettings {
    fn read_one(&self, namespace: &str, key: &str) -> zbus::Result<OwnedValue>;

    #[zbus(signal)]
    fn setting_changed(&self, namespace: &str, key: &str, value: Value<'_>) -> zbus::Result<()>;
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum IconThemeSettingError {
    #[error("cannot follow the icon theme in the settings portal: {0}")]
    PortalUnavailable(zbus::Error),
    #[error("the icon theme setting changed, but the change cannot be read: {0}")]
    UnreadableChange(zbus::Error),
    #[error(
        "the desktop names no icon theme ({INTERFACE_SETTINGS_NAMESPACE} {ICON_THEME_KEY} is \
         empty)"
    )]
    Unnamed,
}

pub fn icon_theme_changes(
    session_bus: &zbus::Connection,
) -> impl Stream<Item = Result<String, IconThemeSettingError>> + Send + use<> {
    let session_bus = session_bus.clone();
    stream::once(async move { followed_icon_themes(session_bus).await }).flat_map(
        |followed_themes| match followed_themes {
            Ok(icon_themes) => icon_themes.boxed(),
            Err(portal_failure) => stream::iter([Err(IconThemeSettingError::PortalUnavailable(
                portal_failure,
            ))])
            .boxed(),
        },
    )
}

async fn followed_icon_themes(
    session_bus: zbus::Connection,
) -> zbus::Result<impl Stream<Item = Result<String, IconThemeSettingError>> + Send> {
    let portal_settings = PortalSettingsProxy::builder(&session_bus)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let setting_changes = portal_settings.receive_setting_changed().await?;
    let current_theme = portal_settings
        .read_one(INTERFACE_SETTINGS_NAMESPACE, ICON_THEME_KEY)
        .await?;
    let changed_themes = setting_changes.filter_map(|setting_change| {
        ready(match setting_change.args() {
            Err(signal_failure) => {
                Some(Err(IconThemeSettingError::UnreadableChange(signal_failure)))
            }
            Ok(changed)
                if changed.namespace == INTERFACE_SETTINGS_NAMESPACE
                    && changed.key == ICON_THEME_KEY =>
            {
                Some(named_icon_theme(&changed.value))
            }
            Ok(_) => None,
        })
    });
    Ok(stream::iter([named_icon_theme(&current_theme)]).chain(changed_themes))
}

fn named_icon_theme(setting_value: &Value<'_>) -> Result<String, IconThemeSettingError> {
    match setting_value {
        Value::Str(theme_name) if !theme_name.is_empty() => Ok(theme_name.to_string()),
        Value::Value(boxed_value) => named_icon_theme(boxed_value),
        _ => Err(IconThemeSettingError::Unnamed),
    }
}
