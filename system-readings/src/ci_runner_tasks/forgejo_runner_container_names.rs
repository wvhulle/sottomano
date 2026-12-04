const TASK_PREFIX: &str = "FORGEJO-ACTIONS-TASK-";
const JOB_PREFIX: &str = "JOB-";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ForgejoJobName {
    Named(String),
    NotInContainerName,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ForgejoContainerName {
    pub task_id: u64,
    pub job_name: ForgejoJobName,
}

pub(crate) fn parse_forgejo_container_name(container_name: &str) -> Option<ForgejoContainerName> {
    let mut parts = container_name.strip_prefix(TASK_PREFIX)?.split('_');
    let task_id_text = parts.next()?;
    let task_id = task_id_text
        .parse()
        .inspect_err(|parse_failure| {
            tracing::debug!(
                "forgejo runner: container {container_name} has no numeric task id: \
                 {parse_failure}"
            );
        })
        .ok()?;
    let job_name = parts
        .find_map(|part| part.strip_prefix(JOB_PREFIX))
        .map_or(ForgejoJobName::NotInContainerName, |job_name| {
            ForgejoJobName::Named(job_name.to_owned())
        });
    Some(ForgejoContainerName { task_id, job_name })
}
