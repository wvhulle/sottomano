use std::path::Path;

use clap::Subcommand;
use sottomano_toml_config::{
    ConfigFile, LoadError,
    notification_categories::NotificationCategory,
    sound_themes::{SoundThemeError, SoundThemeSearch},
    toast_sound_palette::ResolvedSound,
};

#[derive(Debug, thiserror::Error)]
pub enum SoundListingFailure {
    #[error("configuration: {0}")]
    Config(#[from] LoadError),
    #[error("{0}")]
    Theme(#[from] SoundThemeError),
}

#[derive(Debug, Subcommand)]
pub enum SoundListing {
    #[command(about = "List the sound themes installed on the sound search path.")]
    Themes,
    #[command(
        about = "List the sound names a theme provides, including those it inherits; defaults to \
                 the configured notification_toasts.sound_theme."
    )]
    Names { theme: Option<String> },
    #[command(
        about = "List each notification category and the sound file it plays with the current \
                 configuration."
    )]
    Categories,
}

impl SoundListing {
    pub fn print(&self, config_home: &Path) -> Result<(), SoundListingFailure> {
        let search = SoundThemeSearch::in_xdg_data_dirs();
        match self {
            SoundListing::Themes => {
                for theme_name in search.installed_theme_names() {
                    println!("{theme_name}");
                }
            }
            SoundListing::Names { theme } => {
                let theme_name = match theme {
                    Some(theme_name) => theme_name.clone(),
                    None => {
                        ConfigFile::in_config_home(config_home)
                            .load()?
                            .notification_toasts
                            .sound_theme
                    }
                };
                for sound_name in search.theme(&theme_name)?.sound_names() {
                    println!("{sound_name}");
                }
            }
            SoundListing::Categories => {
                let config = ConfigFile::in_config_home(config_home).load()?;
                for category in NotificationCategory::all_named() {
                    match config.toast_sounds.category_sounds.get(&category) {
                        Some(ResolvedSound::File(sound_file)) => {
                            println!("{category}\t{}", sound_file.display());
                        }
                        Some(ResolvedSound::Silent) => println!("{category}\tsilent"),
                        None => println!("{category}\tby urgency"),
                    }
                }
            }
        }
        Ok(())
    }
}
