use std::{
    collections::BTreeSet,
    env, error, fmt, fs, io,
    path::{Path, PathBuf},
};

const SPEC_FALLBACK_THEME: &str = "freedesktop";
const SOUND_FILE_EXTENSIONS: [&str; 3] = ["oga", "ogg", "wav"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundThemeSearch {
    data_dirs: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundTheme {
    pub name: String,
    sound_dirs: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundThemeError {
    ThemeMissing {
        theme_name: String,
        searched: Vec<PathBuf>,
    },
    InheritedThemeMissing {
        theme_name: String,
        inherited_name: String,
        searched: Vec<PathBuf>,
    },
    SoundMissing {
        setting: String,
        sound_name: String,
        theme_name: String,
    },
    ChainUnplayable {
        setting: String,
        sound_names: Vec<String>,
        theme_name: String,
    },
    SoundFileMissing {
        setting: String,
        sound_file: PathBuf,
    },
}

struct ThemeIndex {
    inherits: Vec<String>,
    directories: Vec<String>,
}

struct InstalledThemeIndex {
    roots: Vec<PathBuf>,
    index: ThemeIndex,
}

fn readable_text(file: &Path) -> Option<String> {
    match fs::read_to_string(file) {
        Ok(text) => Some(text),
        Err(read_error) if read_error.kind() == io::ErrorKind::NotFound => None,
        Err(read_error) => {
            tracing::warn!(path = %file.display(), error = %read_error, "sound themes: cannot read");
            None
        }
    }
}

fn directory_entries(directory: &Path) -> Vec<fs::DirEntry> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(read_error) if read_error.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(read_error) => {
            tracing::warn!(path = %directory.display(), error = %read_error, "sound themes: cannot list");
            return Vec::new();
        }
    };
    entries
        .filter_map(|entry| match entry {
            Ok(entry) => Some(entry),
            Err(entry_error) => {
                tracing::warn!(path = %directory.display(), error = %entry_error, "sound themes: cannot list entry");
                None
            }
        })
        .collect()
}

fn environment_paths(variable: &str) -> Option<Vec<PathBuf>> {
    let value = env::var_os(variable).filter(|value| !value.is_empty())?;
    Some(env::split_paths(&value).collect())
}

fn parsed_theme_index(index_text: &str) -> ThemeIndex {
    let mut theme_index = ThemeIndex {
        inherits: Vec::new(),
        directories: Vec::new(),
    };
    let mut in_theme_section = false;
    for line in index_text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_theme_section = line == "[Sound Theme]";
            continue;
        }
        if !in_theme_section {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let listed_names = value
            .split(',')
            .map(str::trim)
            .filter(|listed_name| !listed_name.is_empty())
            .map(str::to_owned);
        match key.trim() {
            "Inherits" => theme_index.inherits.extend(listed_names),
            "Directories" => theme_index.directories.extend(listed_names),
            _ => {}
        }
    }
    theme_index
}

impl SoundThemeSearch {
    #[must_use]
    pub fn in_xdg_data_dirs() -> Self {
        let data_home = environment_paths("XDG_DATA_HOME")
            .and_then(|paths| paths.into_iter().next())
            .or_else(|| {
                env::var_os("HOME")
                    .filter(|home| !home.is_empty())
                    .map(|home| PathBuf::from(home).join(".local/share"))
            });
        let data_dirs = environment_paths("XDG_DATA_DIRS").unwrap_or_else(|| {
            vec![
                PathBuf::from("/usr/local/share"),
                PathBuf::from("/usr/share"),
            ]
        });
        Self {
            data_dirs: data_home.into_iter().chain(data_dirs).collect(),
        }
    }

    #[must_use]
    pub fn in_data_dirs(data_dirs: Vec<PathBuf>) -> Self {
        Self { data_dirs }
    }

    #[must_use]
    pub fn searched_dirs(&self) -> Vec<PathBuf> {
        self.data_dirs
            .iter()
            .map(|data_dir| data_dir.join("sounds"))
            .collect()
    }

    fn theme_roots(&self, theme_name: &str) -> Vec<PathBuf> {
        self.searched_dirs()
            .into_iter()
            .map(|sounds_dir| sounds_dir.join(theme_name))
            .filter(|theme_root| theme_root.is_dir())
            .collect()
    }

    fn theme_index(&self, theme_name: &str) -> Option<InstalledThemeIndex> {
        let roots = self.theme_roots(theme_name);
        let index_text = roots
            .iter()
            .find_map(|theme_root| readable_text(&theme_root.join("index.theme")))?;
        Some(InstalledThemeIndex {
            roots,
            index: parsed_theme_index(&index_text),
        })
    }

    #[must_use]
    pub fn installed_theme_names(&self) -> BTreeSet<String> {
        self.searched_dirs()
            .iter()
            .flat_map(|sounds_dir| directory_entries(sounds_dir))
            .filter(|theme_entry| theme_entry.path().join("index.theme").is_file())
            .filter_map(|theme_entry| theme_entry.file_name().to_str().map(str::to_owned))
            .collect()
    }

    pub fn theme(&self, theme_name: &str) -> Result<SoundTheme, SoundThemeError> {
        let mut sound_dirs = Vec::new();
        let mut visited = BTreeSet::new();
        self.collect_sound_dirs(theme_name, theme_name, &mut visited, &mut sound_dirs)?;
        if !visited.contains(SPEC_FALLBACK_THEME)
            && let Some(fallback_theme) = self.theme_index(SPEC_FALLBACK_THEME)
        {
            sound_dirs.extend(theme_sound_dirs(
                &fallback_theme.roots,
                &fallback_theme.index,
            ));
        }
        Ok(SoundTheme {
            name: theme_name.to_owned(),
            sound_dirs,
        })
    }

    fn collect_sound_dirs(
        &self,
        configured_name: &str,
        theme_name: &str,
        visited: &mut BTreeSet<String>,
        sound_dirs: &mut Vec<PathBuf>,
    ) -> Result<(), SoundThemeError> {
        if !visited.insert(theme_name.to_owned()) {
            return Ok(());
        }
        let Some(installed_theme) = self.theme_index(theme_name) else {
            return Err(if theme_name == configured_name {
                SoundThemeError::ThemeMissing {
                    theme_name: theme_name.to_owned(),
                    searched: self.searched_dirs(),
                }
            } else {
                SoundThemeError::InheritedThemeMissing {
                    theme_name: configured_name.to_owned(),
                    inherited_name: theme_name.to_owned(),
                    searched: self.searched_dirs(),
                }
            });
        };
        sound_dirs.extend(theme_sound_dirs(
            &installed_theme.roots,
            &installed_theme.index,
        ));
        for inherited_name in &installed_theme.index.inherits {
            self.collect_sound_dirs(configured_name, inherited_name, visited, sound_dirs)?;
        }
        Ok(())
    }
}

fn theme_sound_dirs(theme_roots: &[PathBuf], theme_index: &ThemeIndex) -> Vec<PathBuf> {
    theme_roots
        .iter()
        .flat_map(|theme_root| {
            theme_index
                .directories
                .iter()
                .map(|directory| theme_root.join(directory))
                .chain([theme_root.clone()])
        })
        .filter(|sound_dir| sound_dir.is_dir())
        .collect()
}

fn sound_stem(sound_path: &Path) -> Option<String> {
    let extension = sound_path.extension()?.to_str()?;
    if !SOUND_FILE_EXTENSIONS.contains(&extension) {
        return None;
    }
    sound_path.file_stem()?.to_str().map(str::to_owned)
}

impl SoundTheme {
    #[must_use]
    pub fn sound_file(&self, sound_name: &str) -> Option<PathBuf> {
        self.sound_dirs.iter().find_map(|sound_dir| {
            SOUND_FILE_EXTENSIONS
                .iter()
                .map(|extension| sound_dir.join(format!("{sound_name}.{extension}")))
                .find(|sound_file| sound_file.is_file())
        })
    }

    #[must_use]
    pub fn sound_names(&self) -> BTreeSet<String> {
        self.sound_dirs
            .iter()
            .flat_map(|sound_dir| directory_entries(sound_dir))
            .filter_map(|sound_entry| sound_stem(&sound_entry.path()))
            .collect()
    }

    pub fn chain_file(
        &self,
        setting: &str,
        sound_names: &[String],
    ) -> Result<PathBuf, SoundThemeError> {
        sound_names
            .iter()
            .find_map(|sound_name| self.sound_file(sound_name))
            .ok_or_else(|| SoundThemeError::ChainUnplayable {
                setting: setting.to_owned(),
                sound_names: sound_names.to_vec(),
                theme_name: self.name.clone(),
            })
    }
}

fn joined_paths(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

impl fmt::Display for SoundThemeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ThemeMissing {
                theme_name,
                searched,
            } => write!(
                formatter,
                "sound theme {theme_name:?} has no index.theme in any of: {}",
                joined_paths(searched)
            ),
            Self::InheritedThemeMissing {
                theme_name,
                inherited_name,
                searched,
            } => write!(
                formatter,
                "sound theme {theme_name:?} inherits {inherited_name:?}, which has no index.theme \
                 in any of: {}",
                joined_paths(searched)
            ),
            Self::SoundMissing {
                setting,
                sound_name,
                theme_name,
            } => write!(
                formatter,
                "{setting}: sound {sound_name:?} is not in sound theme {theme_name:?} or the \
                 themes it inherits"
            ),
            Self::ChainUnplayable {
                setting,
                sound_names,
                theme_name,
            } => write!(
                formatter,
                "{setting}: none of the sounds {sound_names:?} is in sound theme {theme_name:?} \
                 or the themes it inherits"
            ),
            Self::SoundFileMissing {
                setting,
                sound_file,
            } => write!(
                formatter,
                "{setting}: sound file {} does not exist",
                sound_file.display()
            ),
        }
    }
}

impl error::Error for SoundThemeError {}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf};

    use sottomano_ctl::system_ids::ProcessId;

    use super::{SoundThemeError, SoundThemeSearch};

    fn theme_tree(test_name: &str) -> PathBuf {
        let data_dir = env::temp_dir().join(format!(
            "sottomano-sounds-{test_name}-{}",
            ProcessId::current()
        ));
        let _ = fs::remove_dir_all(&data_dir);
        let themes = [
            (
                "ocean",
                "Inherits=freedesktop\nDirectories=stereo\n",
                "ocean-only",
            ),
            ("freedesktop", "Directories=stereo\n", "bell"),
            (
                "orphan",
                "Inherits=missing-parent\nDirectories=stereo\n",
                "orphan-only",
            ),
        ];
        for (theme_name, index_body, sound_name) in themes {
            let stereo_dir = data_dir.join("sounds").join(theme_name).join("stereo");
            fs::create_dir_all(&stereo_dir).unwrap();
            fs::write(
                data_dir.join("sounds").join(theme_name).join("index.theme"),
                format!("[Sound Theme]\nName={theme_name}\n{index_body}"),
            )
            .unwrap();
            fs::write(stereo_dir.join(format!("{sound_name}.oga")), b"").unwrap();
        }
        data_dir
    }

    #[test]
    fn a_theme_finds_its_own_and_inherited_sounds() {
        let search = SoundThemeSearch::in_data_dirs(vec![theme_tree("inherits")]);
        let ocean = search.theme("ocean").unwrap();
        assert!(ocean.sound_file("ocean-only").is_some());
        assert!(ocean.sound_file("bell").is_some());
        assert!(ocean.sound_file("absent").is_none());
        assert!(ocean.sound_names().contains("bell"));
        assert_eq!(
            search
                .installed_theme_names()
                .into_iter()
                .collect::<Vec<_>>(),
            ["freedesktop", "ocean", "orphan"]
        );
    }

    #[test]
    fn a_missing_theme_or_parent_is_an_error() {
        let search = SoundThemeSearch::in_data_dirs(vec![theme_tree("missing")]);
        assert!(matches!(
            search.theme("nonexistent"),
            Err(SoundThemeError::ThemeMissing { .. })
        ));
        assert!(matches!(
            search.theme("orphan"),
            Err(SoundThemeError::InheritedThemeMissing { .. })
        ));
    }
}
