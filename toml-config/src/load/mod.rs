use std::{
    env, error, fmt, fs, io, mem,
    path::{Path, PathBuf},
};

use chrono::Locale;
use serde::{Deserialize, Serialize};
use toml::{de, ser};
use toml_edit::{DocumentMut, Item, Table};

use crate::{
    app_launcher::AppLauncherConfig,
    browser_windows::BrowserWindowsConfig,
    calendar::{self, Calendar, CalendarChoice},
    clipboard_sharing::ClipboardSharing,
    desktop_panels::DesktopPanelsConfig,
    event_sounds::EventSound,
    hover_cards::HoverCardsConfig,
    launched_programs::LaunchedPrograms,
    menus::MenusConfig,
    notification_toasts::NotificationToastsConfig,
    panel_menus::PanelMenusConfig,
    scrolling::ScrollingConfig,
    secrets::SecretsConfig,
    shell_integration::ShellIntegrationConfig,
    sliders::SlidersConfig,
    sound_themes::{SoundThemeError, SoundThemeSearch},
    spacing::Spacing,
    theme::{
        Theme, ThemeChoice,
        base16_scheme::Base16SchemeError,
        font::{self, FontError, FontRole},
    },
    toast_sound_palette::{ToastSoundPalette, resolve_event_sound},
    window_list::WindowListConfig,
    workspace_switcher::WorkspaceSwitcherConfig,
};

#[derive(Debug, Clone)]
pub struct Config {
    pub theme: Theme,
    pub desktop_panels: DesktopPanelsConfig,
    pub menus: MenusConfig,
    pub app_launcher: AppLauncherConfig,
    pub sliders: SlidersConfig,
    pub scrolling: ScrollingConfig,
    pub hover_cards: HoverCardsConfig,
    pub panel_menus: PanelMenusConfig,
    pub window_list: WindowListConfig,
    pub workspace_switcher: WorkspaceSwitcherConfig,
    pub notification_toasts: NotificationToastsConfig,
    pub toast_sounds: ToastSoundPalette,
    pub calendar: Calendar,
    pub launched_programs: LaunchedPrograms,
    pub clipboard: ClipboardSharing,
    pub shell_integration: ShellIntegrationConfig,
    pub browser_windows: BrowserWindowsConfig,
    pub secrets: SecretsConfig,
}

impl Default for Config {
    fn default() -> Self {
        UserConfig::default()
            .resolve()
            .expect("the default configuration resolves")
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct UserConfig {
    theme: ThemeChoice,
    desktop_panels: DesktopPanelsConfig<Spacing>,
    menus: MenusConfig,
    app_launcher: AppLauncherConfig,
    sliders: SlidersConfig,
    scrolling: ScrollingConfig,
    hover_cards: HoverCardsConfig,
    panel_menus: PanelMenusConfig,
    window_list: WindowListConfig,
    workspace_switcher: WorkspaceSwitcherConfig,
    notification_toasts: NotificationToastsConfig,
    calendar: CalendarChoice,
    launched_programs: LaunchedPrograms,
    clipboard: ClipboardSharing,
    shell_integration: ShellIntegrationConfig,
    browser_windows: BrowserWindowsConfig,
    secrets: SecretsConfig,
}

struct ConfiguredEventSound<'config> {
    setting: String,
    sound: &'config EventSound,
}

impl UserConfig {
    fn configured_event_sounds(&self) -> Vec<ConfiguredEventSound<'_>> {
        let menus = &self.panel_menus;
        let sound_groups = [
            (
                "panel_menus.network.bluetooth.sounds",
                menus.network.bluetooth.sounds.named_sounds().to_vec(),
            ),
            (
                "panel_menus.storage.drive.sounds",
                menus.storage.drive.sounds.named_sounds().to_vec(),
            ),
            (
                "panel_menus.storage.portable_device.sounds",
                menus.storage.portable_device.sounds.named_sounds().to_vec(),
            ),
            (
                "panel_menus.hardware.power.sounds",
                menus.hardware.power.sounds.named_sounds().to_vec(),
            ),
        ];
        sound_groups
            .into_iter()
            .flat_map(|(group_setting, named_sounds)| {
                named_sounds
                    .into_iter()
                    .map(move |named_sound| ConfiguredEventSound {
                        setting: format!("{group_setting}.{}", named_sound.key),
                        sound: named_sound.sound,
                    })
            })
            .collect()
    }

    fn resolve_toast_sounds(&self) -> Result<ToastSoundPalette, SoundThemeError> {
        let toast_sounds = ToastSoundPalette::resolve(
            &self.notification_toasts.sound_theme,
            &self.notification_toasts.category_sounds,
            &SoundThemeSearch::in_xdg_data_dirs(),
        )?;
        self.configured_event_sounds()
            .into_iter()
            .try_for_each(|configured_sound| {
                resolve_event_sound(
                    &toast_sounds.theme,
                    &configured_sound.setting,
                    configured_sound.sound,
                )
                .map(drop)
            })?;
        Ok(toast_sounds)
    }

    fn resolve(self) -> Result<Config, LoadError> {
        let toast_sounds = self.resolve_toast_sounds().map_err(LoadError::SoundTheme)?;
        let dark_palette = self
            .theme
            .base16
            .dark_palette(&self.theme.palette)
            .map_err(LoadError::Base16Scheme)?;
        let light_palette = self
            .theme
            .base16
            .light_palette(&self.theme.palette)
            .map_err(LoadError::Base16Scheme)?;
        let locale = match self.calendar.locale {
            None => calendar::locale_from_environment(),
            Some(configured) => configured
                .parse::<Locale>()
                .map_err(|_| LoadError::UnknownLocale(configured))?,
        };
        let font = font::resolve(&self.theme.font, FontRole::Text).map_err(LoadError::Font)?;
        let em_px = font.text_size_px;
        Ok(Config {
            theme: Theme {
                transition_duration: self.theme.transition_duration,
                font,
                monospace_font: font::resolve(&self.theme.font, FontRole::Monospace)
                    .map_err(LoadError::Font)?,
                palette: dark_palette.clone(),
                dark_palette,
                light_palette,
                spacing: self.theme.spacing.resolve(em_px),
                line_widths: self.theme.line_widths.resolve(em_px),
            },
            desktop_panels: self.desktop_panels.resolve(em_px),
            menus: self.menus,
            app_launcher: self.app_launcher,
            sliders: self.sliders,
            scrolling: self.scrolling,
            hover_cards: self.hover_cards,
            panel_menus: self.panel_menus,
            window_list: self.window_list,
            workspace_switcher: self.workspace_switcher,
            notification_toasts: self.notification_toasts,
            toast_sounds,
            calendar: Calendar {
                locale,
                other_time_zones: self.calendar.other_time_zones,
            },
            launched_programs: self.launched_programs,
            clipboard: self.clipboard,
            shell_integration: self.shell_integration,
            browser_windows: self.browser_windows,
            secrets: self.secrets,
        })
    }
}

#[derive(Debug)]
pub enum LoadError {
    Unreadable(io::Error),
    Invalid(de::Error),
    UnknownLocale(String),
    Font(FontError),
    SoundTheme(SoundThemeError),
    Base16Scheme(Base16SchemeError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(read_error) => write!(formatter, "cannot be read: {read_error}"),
            Self::Invalid(parse_error) => write!(formatter, "{parse_error}"),
            Self::UnknownLocale(locale) => write!(formatter, "unknown locale {locale:?}"),
            Self::Font(font_error) => write!(formatter, "{font_error}"),
            Self::SoundTheme(sound_error) => write!(formatter, "{sound_error}"),
            Self::Base16Scheme(scheme_error) => write!(formatter, "{scheme_error}"),
        }
    }
}

impl error::Error for LoadError {}

#[derive(Debug, Clone, Hash)]
pub struct ConfigFile {
    pub path: PathBuf,
}

impl ConfigFile {
    #[must_use]
    pub fn in_config_home(config_home: &Path) -> Self {
        Self {
            path: config_home.join("sottomano.toml"),
        }
    }

    pub fn load(&self) -> Result<Config, LoadError> {
        self.read()?.resolve()
    }

    fn read(&self) -> Result<UserConfig, LoadError> {
        match fs::read_to_string(&self.path) {
            Ok(text) => toml::from_str(&text).map_err(LoadError::Invalid),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(UserConfig::default()),
            Err(e) => Err(LoadError::Unreadable(e)),
        }
    }
}

pub fn default_config_toml() -> Result<String, ser::Error> {
    config_toml(&UserConfig::default())
}

fn config_toml(config: &UserConfig) -> Result<String, ser::Error> {
    toml::to_string(config).map(|expanded_tables| {
        let mut document: DocumentMut = expanded_tables
            .parse()
            .expect("the serializer writes valid TOML");
        inline_severity_limits(document.as_table_mut());
        document.to_string()
    })
}

fn inline_severity_limits(table: &mut Table) {
    for (mut key, entry) in table.iter_mut() {
        let Item::Table(nested) = entry else {
            continue;
        };
        if nested.contains_key("warning") && nested.contains_key("critical") {
            let mut limits = mem::take(nested).into_inline_table();
            limits.fmt();
            key.fmt();
            *entry = Item::Value(limits.into());
        } else {
            inline_severity_limits(nested);
        }
    }
}

pub fn config_home() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".config"))
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod config_loading_tests;
