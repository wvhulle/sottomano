use procfs::process::{Process as Proc, Stat};
use sottomano_ctl::system_ids::{ProcessId, ProcessParent};
use tokio::task::spawn_blocking;

use crate::{
    desktop_windows_apps::{
        desktop_entries::DesktopEntries,
        process_tree_inspection::{CgroupScope, binary_name, launch},
    },
    non_empty_text::non_empty,
};

pub struct InhibitorAppNames {
    desktop_entries: DesktopEntries,
}

impl InhibitorAppNames {
    pub async fn load() -> Self {
        Self {
            desktop_entries: spawn_blocking(DesktopEntries::load).await.unwrap_or_else(
                |load_failure| {
                    tracing::warn!(
                        "inhibitor app names: desktop entries failed to load: {load_failure}"
                    );
                    DesktopEntries::default()
                },
            ),
        }
    }

    #[must_use]
    pub fn process_app_name(&self, pid: ProcessId) -> Option<String> {
        let process = readable_process(pid)?;
        self.scope_app_name(ProcessId::from(&process), &process)
            .or_else(|| own_process_name(&process))
    }

    #[must_use]
    pub fn lock_holder_app_name(&self, stated_name: &str, pid: ProcessId) -> String {
        match stated_name_kind(stated_name, pid) {
            StatedNameKind::RuntimeOnly => self
                .process_app_name(pid)
                .unwrap_or_else(|| stated_name.to_owned()),
            StatedNameKind::AppName => stated_name.to_owned(),
        }
    }

    fn scope_app_name(&self, process_id: ProcessId, process: &Proc) -> Option<String> {
        let CgroupScope::Unit(own_scope) = launch(process_id)?.scope else {
            return None;
        };
        if let ProcessParent::Spawned(parent_id) =
            ProcessParent::from(&logged_process_stat(process)?)
            && launch(parent_id)
                .is_some_and(|parent| parent.scope == CgroupScope::Unit(own_scope.clone()))
        {
            return None;
        }
        let app_id = app_id_of_cgroup_leaf(&own_scope)?;
        Some(self.display_name(&app_id))
    }

    fn display_name(&self, app_id: &str) -> String {
        let without_launcher = app_id.split_once('-').map(|(_, rest)| rest);
        [Some(app_id), without_launcher]
            .into_iter()
            .flatten()
            .find_map(|candidate| self.desktop_entries.launchable_app(candidate))
            .map_or_else(|| app_id.to_owned(), |app| app.name)
    }
}

fn own_process_name(process: &Proc) -> Option<String> {
    binary_name(process).or_else(|| non_empty(logged_process_stat(process)?.comm))
}

fn readable_process(pid: ProcessId) -> Option<Proc> {
    Proc::try_from(pid)
        .inspect_err(|proc_failure| {
            tracing::debug!("inhibitor app names: process {pid} unreadable: {proc_failure}");
        })
        .ok()
}

fn logged_process_stat(process: &Proc) -> Option<Stat> {
    process
        .stat()
        .inspect_err(|stat_failure| {
            tracing::debug!(
                "inhibitor app names: process {} stat unreadable: {stat_failure}",
                process.pid
            );
        })
        .ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatedNameKind {
    RuntimeOnly,
    AppName,
}

fn stated_name_kind(stated_name: &str, pid: ProcessId) -> StatedNameKind {
    let runtime_only = stated_name.is_empty()
        || readable_process(pid).is_some_and(|process| {
            let comm = logged_process_stat(&process).map(|stat| stat.comm);
            [binary_name(&process), comm]
                .into_iter()
                .flatten()
                .any(|process_name| process_name.eq_ignore_ascii_case(stated_name))
        });
    if runtime_only {
        StatedNameKind::RuntimeOnly
    } else {
        StatedNameKind::AppName
    }
}

fn app_id_of_cgroup_leaf(leaf: &str) -> Option<String> {
    let unescaped = |name: &str| non_empty(name.replace("\\x2d", "-"));
    if let Some(scope_name) = leaf.strip_suffix(".scope") {
        let app_scope = scope_name.strip_prefix("app-")?;
        return unescaped(without_trailing_number(app_scope));
    }
    let service_name = leaf.strip_suffix(".service")?;
    let without_instance = service_name
        .split_once('@')
        .map_or(service_name, |(name, _)| name);
    unescaped(
        without_instance
            .strip_prefix("app-")
            .unwrap_or(without_instance),
    )
}

fn without_trailing_number(name: &str) -> &str {
    match name.rsplit_once('-') {
        Some((before, number)) if number.bytes().all(|byte| byte.is_ascii_digit()) => before,
        _ => name,
    }
}
