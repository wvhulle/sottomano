use std::{
    env,
    error::Error,
    fmt,
    path::{Path, PathBuf},
};

use crate::compositor_requests::CompositorRequestFailure;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchDirectory {
    CompositorDefault,
    At(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramLaunch {
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub working_directory: LaunchDirectory,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandPresence {
    Installed(PathBuf),
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmptyCommandLine;

impl fmt::Display for EmptyCommandLine {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the command line names no program")
    }
}

impl Error for EmptyCommandLine {}

impl TryFrom<Vec<String>> for ProgramLaunch {
    type Error = EmptyCommandLine;

    fn try_from(command_line: Vec<String>) -> Result<Self, Self::Error> {
        let mut words = command_line.into_iter();
        let program = words.next().ok_or(EmptyCommandLine)?;
        Ok(ProgramLaunch::new(program, words))
    }
}

impl ProgramLaunch {
    pub fn new(program: impl Into<PathBuf>, arguments: impl IntoIterator<Item = String>) -> Self {
        Self {
            program: program.into(),
            arguments: arguments.into_iter().collect(),
            working_directory: LaunchDirectory::CompositorDefault,
        }
    }

    pub fn resolved(&self) -> Result<Self, CompositorRequestFailure> {
        let CommandPresence::Installed(program) = command_presence(&self.program) else {
            return Err(CompositorRequestFailure::ProgramMissing {
                program: self.program.display().to_string(),
            });
        };
        if let LaunchDirectory::At(directory) = &self.working_directory
            && !directory.is_dir()
        {
            return Err(CompositorRequestFailure::DirectoryMissing {
                directory: directory.display().to_string(),
            });
        }
        Ok(Self {
            program,
            ..self.clone()
        })
    }

    pub fn command_line(&self) -> impl Iterator<Item = String> {
        [self.program.display().to_string()]
            .into_iter()
            .chain(self.arguments.iter().cloned())
    }
}

#[must_use]
pub fn command_presence(command: &Path) -> CommandPresence {
    let Some(search_path) = env::var_os("PATH") else {
        return CommandPresence::Missing;
    };
    env::split_paths(&search_path)
        .map(|directory| directory.join(command))
        .find(|candidate| candidate.is_file())
        .map_or(CommandPresence::Missing, CommandPresence::Installed)
}

#[cfg(test)]
mod tests {
    use std::{
        env,
        path::{Path, PathBuf},
    };

    use super::{
        CommandPresence, EmptyCommandLine, LaunchDirectory, ProgramLaunch, command_presence,
    };
    use crate::compositor_requests::CompositorRequestFailure;

    fn test_program_launch(working_directory: LaunchDirectory) -> ProgramLaunch {
        ProgramLaunch {
            working_directory,
            ..ProgramLaunch::new(env::current_exe().unwrap(), [])
        }
    }

    #[test]
    fn a_command_given_by_its_full_path_is_found_there() {
        let test_program = env::current_exe().unwrap();
        assert_eq!(
            command_presence(&test_program),
            CommandPresence::Installed(test_program)
        );
    }

    #[test]
    fn an_uninstalled_command_is_missing() {
        assert_eq!(
            command_presence(Path::new("sottomano-uninstalled-program")),
            CommandPresence::Missing
        );
    }

    #[test]
    fn launching_an_uninstalled_program_names_it() {
        let failure = ProgramLaunch::new("sottomano-uninstalled-program", [])
            .resolved()
            .unwrap_err();
        assert!(matches!(
            failure,
            CompositorRequestFailure::ProgramMissing { program }
                if program == "sottomano-uninstalled-program"
        ));
    }

    #[test]
    fn launching_in_a_removed_directory_names_it() {
        let removed_directory = PathBuf::from("/sottomano-removed-directory");
        let failure = test_program_launch(LaunchDirectory::At(removed_directory))
            .resolved()
            .unwrap_err();
        assert!(matches!(
            failure,
            CompositorRequestFailure::DirectoryMissing { directory }
                if directory == "/sottomano-removed-directory"
        ));
    }

    #[test]
    fn an_installed_program_in_an_existing_directory_resolves() {
        let launch = test_program_launch(LaunchDirectory::At(env::temp_dir()));
        assert_eq!(launch.resolved().unwrap(), launch);
    }

    #[test]
    fn an_empty_command_line_launches_nothing() {
        assert_eq!(ProgramLaunch::try_from(Vec::new()), Err(EmptyCommandLine));
    }
}
