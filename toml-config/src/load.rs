use std::{
    env, error, fmt, fs, io,
    path::{Path, PathBuf},
};

use chrono::Locale;
use serde::{Deserialize, Serialize};
use toml::{de, ser};

use super::{
    calendar::{self, Calendar, CalendarChoice},
    desktop_panels::DesktopPanelsConfig,
    event_sounds::EventSound,
    group_indicators::GroupIndicatorsConfig,
    group_menus::GroupMenusConfig,
    hover_cards::HoverCardsConfig,
    indicator_group_layout::IndicatorGroupLayoutConfig,
    launched_programs::LaunchedPrograms,
    notification_toasts::NotificationToastsConfig,
    output_windows::OutputWindowsConfig,
    overlay_surfaces::OverlaySurfacesConfig,
    panel_menus::PanelMenusConfig,
    scrolling::ScrollingConfig,
    secrets::SecretsConfig,
    shell_integration::ShellIntegrationConfig,
    sound_themes::{SoundThemeError, SoundThemeSearch},
    spacing::Spacing,
    theme::{
        Theme, ThemeChoice,
        font::{self, FontError, FontRole},
    },
    toast_sound_palette::{ToastSoundPalette, resolve_event_sound},
    workspace_switcher::WorkspaceSwitcherConfig,
};

#[derive(Debug, Clone)]
pub struct Config {
    pub theme: Theme,
    pub desktop_panels: DesktopPanelsConfig,
    pub group_menus: GroupMenusConfig,
    pub indicator_group_layout: IndicatorGroupLayoutConfig,
    pub group_items: GroupIndicatorsConfig,
    pub scrolling: ScrollingConfig,
    pub hover_cards: HoverCardsConfig,
    pub overlay_surfaces: OverlaySurfacesConfig,
    pub panel_menus: PanelMenusConfig,
    pub output_windows: OutputWindowsConfig,
    pub workspace_switcher: WorkspaceSwitcherConfig,
    pub notification_toasts: NotificationToastsConfig,
    pub toast_sounds: ToastSoundPalette,
    pub calendar: Calendar,
    pub launched_programs: LaunchedPrograms,
    pub shell_integration: ShellIntegrationConfig,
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
    group_menus: GroupMenusConfig,
    indicator_group_layout: IndicatorGroupLayoutConfig,
    group_items: GroupIndicatorsConfig,
    scrolling: ScrollingConfig,
    hover_cards: HoverCardsConfig,
    overlay_surfaces: OverlaySurfacesConfig,
    panel_menus: PanelMenusConfig,
    output_windows: OutputWindowsConfig,
    workspace_switcher: WorkspaceSwitcherConfig,
    notification_toasts: NotificationToastsConfig,
    calendar: CalendarChoice,
    launched_programs: LaunchedPrograms,
    shell_integration: ShellIntegrationConfig,
    secrets: SecretsConfig,
}

impl UserConfig {
    fn configured_event_sounds(&self) -> Vec<(String, &EventSound)> {
        let menus = &self.panel_menus;
        let sound_groups = [
            (
                "panel_menus.network.bluetooth.sounds",
                menus.network.bluetooth.sounds.named_sounds().to_vec(),
            ),
            (
                "panel_menus.storage.physical_drive.sounds",
                menus.storage.physical_drive.sounds.named_sounds().to_vec(),
            ),
            (
                "panel_menus.storage.mtp_device.sounds",
                menus.storage.mtp_device.sounds.named_sounds().to_vec(),
            ),
            (
                "panel_menus.media.voice_dictation.sounds",
                menus.media.voice_dictation.sounds.named_sounds().to_vec(),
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
                    .map(move |(sound_key, event_sound)| {
                        (format!("{group_setting}.{sound_key}"), event_sound)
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
        for (setting, event_sound) in self.configured_event_sounds() {
            resolve_event_sound(&toast_sounds.theme, &setting, event_sound)?;
        }
        Ok(toast_sounds)
    }

    fn resolve(self) -> Result<Config, LoadError> {
        let toast_sounds = self.resolve_toast_sounds().map_err(LoadError::SoundTheme)?;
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
                font,
                monospace_font: font::resolve(&self.theme.font, FontRole::Monospace)
                    .map_err(LoadError::Font)?,
                palette: self.theme.palette,
                spacing: self.theme.spacing.resolve(em_px),
                line_widths: self.theme.line_widths.resolve(em_px),
            },
            desktop_panels: self.desktop_panels.resolve(em_px),
            group_menus: self.group_menus,
            indicator_group_layout: self.indicator_group_layout,
            group_items: self.group_items,
            scrolling: self.scrolling,
            hover_cards: self.hover_cards,
            overlay_surfaces: self.overlay_surfaces,
            panel_menus: self.panel_menus,
            output_windows: self.output_windows,
            workspace_switcher: self.workspace_switcher,
            notification_toasts: self.notification_toasts,
            toast_sounds,
            calendar: Calendar {
                locale,
                other_time_zones: self.calendar.other_time_zones,
            },
            launched_programs: self.launched_programs,
            shell_integration: self.shell_integration,
            secrets: self.secrets,
        })
    }
}

#[derive(Debug)]
pub enum LoadError {
    Unreadable(io::Error),
    Invalid { error: de::Error, text: String },
    UnknownLocale(String),
    Font(FontError),
    SoundTheme(SoundThemeError),
}

pub struct OffendingLine<'source> {
    pub number: usize,
    pub before: &'source str,
    pub offending: &'source str,
    pub after: &'source str,
}

impl LoadError {
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::Invalid { error, .. } => error.message().to_owned(),
            _ => self.to_string(),
        }
    }

    #[must_use]
    pub fn offending_line(&self) -> Option<OffendingLine<'_>> {
        let Self::Invalid { error, text } = self else {
            return None;
        };
        let span = error.span()?;
        let preceding = text.get(..span.start)?;
        let line_start = preceding.rfind('\n').map_or(0, |newline| newline + 1);
        let line_end = text
            .get(span.start..)?
            .find('\n')
            .map_or(text.len(), |newline| span.start + newline);
        let offending_end = span.end.clamp(span.start, line_end);
        Some(OffendingLine {
            number: preceding.matches('\n').count() + 1,
            before: text.get(line_start..span.start)?,
            offending: text.get(span.start..offending_end)?,
            after: text.get(offending_end..line_end)?,
        })
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(read_error) => write!(formatter, "cannot be read: {read_error}"),
            Self::Invalid { error, .. } => write!(formatter, "{error}"),
            Self::UnknownLocale(locale) => write!(formatter, "unknown locale {locale:?}"),
            Self::Font(font_error) => write!(formatter, "{font_error}"),
            Self::SoundTheme(sound_error) => write!(formatter, "{sound_error}"),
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
            Ok(text) => toml::from_str(&text).map_err(|error| LoadError::Invalid { error, text }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(UserConfig::default()),
            Err(e) => Err(LoadError::Unreadable(e)),
        }
    }
}

pub fn default_config_toml() -> Result<String, ser::Error> {
    toml::to_string(&UserConfig::default())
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
mod tests {
    use std::{env, fs, process};

    use super::{ConfigFile, LoadError, UserConfig, default_config_toml};

    fn file_containing(test: &str, toml: &str) -> ConfigFile {
        let directory = env::temp_dir().join(format!("sottomano-{test}-{}", process::id()));
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("sottomano.toml"), toml).unwrap();
        ConfigFile::in_config_home(&directory)
    }

    #[test]
    fn keys_from_before_the_rename_are_rejected() {
        let removed_tables = [
            ("chrome", "[chrome]\nouter_height_px = 28.0\n"),
            ("panel_bar", "[panel_bar]\nslider_width = \"60px\"\n"),
            ("tooltips", "[tooltips]\nvalue_width = \"620px\"\n"),
            ("layout", "[layout.panel]\nheight = \"24px\"\n"),
            (
                "window_list",
                "[indicator_groups.window_list]\nprogress = true\n",
            ),
            (
                "indicator_groups",
                "[indicator_groups.compute.temperature_sensors]\n",
            ),
            (
                "content_inset",
                "[overlay_surfaces]\ncontent_inset = \"10px\"\n",
            ),
            ("row_gap", "[overlay_surfaces]\nrow_gap = \"4px\"\n"),
            ("column_gap", "[overlay_surfaces]\ncolumn_gap = \"14px\"\n"),
            (
                "section_gap",
                "[overlay_surfaces]\nsection_gap = \"16px\"\n",
            ),
            (
                "satellite_gap",
                "[overlay_surfaces]\nsatellite_gap = \"14px\"\n",
            ),
            ("item_gap", "[group_items]\nitem_gap = \"4px\"\n"),
            ("slider_width", "[group_items]\nslider_width = \"60px\"\n"),
            (
                "slider_stroke_width",
                "[group_items]\nslider_stroke_width = \"2px\"\n",
            ),
            (
                "frame_outline_width",
                "[desktop_panels]\nframe_outline_width = \"1px\"\n",
            ),
            (
                "group_edge_padding",
                "[desktop_panels]\ngroup_edge_padding = \"5px\"\n",
            ),
            (
                "joined_group_gap",
                "[desktop_panels]\njoined_group_gap = \"11px\"\n",
            ),
            (
                "framed_group_gap",
                "[desktop_panels]\nframed_group_gap = \"4px\"\n",
            ),
            (
                "start_distance",
                "[desktop_panels.slot_drag]\nstart_distance = \"6px\"\n",
            ),
            (
                "edge_indicator_thickness",
                "[indicator_group_layout]\nedge_indicator_thickness = \"2.4px\"\n",
            ),
            (
                "value_column_width",
                "[hover_cards]\nvalue_column_width = \"620px\"\n",
            ),
            (
                "edge_gap",
                "[notification_toasts.placement]\nedge_gap = \"24px\"\n",
            ),
            (
                "window_right_offset",
                "[notification_toasts.placement]\nwindow_right_offset = \"12px\"\n",
            ),
            (
                "window_top_offset",
                "[notification_toasts.placement]\nwindow_top_offset = \"48px\"\n",
            ),
            ("width", "[notification_toasts.card]\nwidth = \"440px\"\n"),
            (
                "icon_size",
                "[notification_toasts.card]\nicon_size = \"44px\"\n",
            ),
            (
                "app_badge_size",
                "[notification_toasts.card]\napp_badge_size = \"20px\"\n",
            ),
            (
                "image_preview_max_height",
                "[notification_toasts.card]\nimage_preview_max_height = \"180px\"\n",
            ),
            (
                "small_text_size",
                "[theme.font]\nsmall_text_size = \"12px\"\n",
            ),
            ("icon_size", "[theme.font]\nicon_size = \"15.5px\"\n"),
        ];
        for (table_name, toml) in removed_tables {
            let file = file_containing("old-keys", toml);
            let error = file.load().unwrap_err();
            fs::remove_dir_all(file.path.parent().unwrap()).unwrap();
            assert!(matches!(error, LoadError::Invalid { .. }));
            assert!(error.to_string().contains(table_name));
        }
    }

    #[test]
    fn an_unknown_locale_is_rejected_with_its_name() {
        let file = file_containing("locale", "[calendar]\nlocale = \"xx_nowhere\"\n");
        let error = file.load().unwrap_err();
        fs::remove_dir_all(file.path.parent().unwrap()).unwrap();
        assert!(matches!(error, LoadError::UnknownLocale(ref name) if name == "xx_nowhere"));
    }

    #[test]
    fn the_printed_default_config_reads_back_unchanged() {
        let printed = default_config_toml().unwrap();
        let read_back: UserConfig = toml::from_str(&printed).unwrap();
        assert_eq!(toml::to_string(&read_back).unwrap(), printed);
    }
}
