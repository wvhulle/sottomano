use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use futures::Stream;

use crate::{
    PolledSource, ReadCadence, Source,
    blocking_background_work::blocking_poll,
    source_loops::poll_loop,
    system_protocol_clients::{
        sysfs_attribute_reads::FileReadError,
        sysfs_cgroup_memory::{CgroupMemorySample, cgroup2_root, read_cgroup_memory},
    },
};

const LIMITED_CGROUPS_POLLING: Duration = Duration::from_secs(2);

const CGROUP_SEARCH_DEPTH: usize = 3;
const ALWAYS_SHOWN_CGROUPS: [&str; 1] = ["machine.slice"];

#[derive(Debug, Clone, PartialEq)]
pub struct LimitedCgroup {
    pub unit_name: String,
    pub cgroup_path: String,
    pub memory: CgroupMemorySample,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LimitedCgroups {
    pub cgroups: Vec<LimitedCgroup>,
}

#[derive(Debug, Clone, Hash)]
pub struct LimitedCgroupsSource;

impl Source for LimitedCgroupsSource {
    type Value = LimitedCgroups;
    type SourceError = FileReadError;

    const NAME: &'static str = "Memory limits";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for LimitedCgroupsSource {
    const POLL_PERIOD: Duration = LIMITED_CGROUPS_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<LimitedCgroups, Self::SourceError> {
        blocking_poll(|| {
            let cgroup_root = cgroup2_root().ok_or(FileReadError::NoCgroup2Mount)?;
            Ok(limited_cgroups_under(&cgroup_root))
        })
        .await
    }
}

fn child_directories(cgroup_directory: &Path) -> Vec<PathBuf> {
    fs::read_dir(cgroup_directory)
        .into_iter()
        .flatten()
        .filter_map(|listed_entry| {
            listed_entry
                .inspect_err(|list_failure| {
                    tracing::debug!(cgroup_directory = %cgroup_directory.display(), error = %list_failure, "memory limits: listing failed");
                })
                .ok()
        })
        .filter(|entry| entry.file_type().is_ok_and(|file_type| file_type.is_dir()))
        .map(|entry| entry.path())
        .collect()
}

fn collect_limited_cgroups(
    cgroup_root: &Path,
    cgroup_directory: &Path,
    remaining_depth: usize,
    limited_cgroups: &mut Vec<LimitedCgroup>,
) {
    if remaining_depth == 0 {
        return;
    }
    for child_directory in child_directories(cgroup_directory) {
        let Ok(relative_path) = child_directory.strip_prefix(cgroup_root) else {
            continue;
        };
        let cgroup_path = format!("/{}", relative_path.display());
        if let Some(memory) = read_cgroup_memory(&child_directory) {
            let always_shown = ALWAYS_SHOWN_CGROUPS
                .iter()
                .any(|shown_path| relative_path == Path::new(shown_path));
            if memory.is_limited() || always_shown {
                limited_cgroups.push(LimitedCgroup {
                    unit_name: child_directory.file_name().map_or_else(
                        || cgroup_path.clone(),
                        |unit_name| unit_name.display().to_string(),
                    ),
                    cgroup_path,
                    memory,
                });
            }
        }
        collect_limited_cgroups(
            cgroup_root,
            &child_directory,
            remaining_depth - 1,
            limited_cgroups,
        );
    }
}

fn limited_cgroups_under(cgroup_root: &Path) -> LimitedCgroups {
    let mut cgroups = Vec::new();
    collect_limited_cgroups(cgroup_root, cgroup_root, CGROUP_SEARCH_DEPTH, &mut cgroups);
    cgroups.sort_by(|first, second| {
        second
            .memory
            .current
            .cmp(&first.memory.current)
            .then_with(|| first.cgroup_path.cmp(&second.cgroup_path))
    });
    LimitedCgroups { cgroups }
}
