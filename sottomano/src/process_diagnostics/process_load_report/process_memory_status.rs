use procfs::process::Status;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ProcessMemoryStatus {
    resident_kb: u64,
    resident_anonymous_kb: u64,
    resident_file_kb: u64,
    swapped_kb: u64,
    peak_resident_kb: u64,
    thread_count: u64,
}

impl From<&Status> for ProcessMemoryStatus {
    fn from(status: &Status) -> Self {
        ProcessMemoryStatus {
            resident_kb: status.vmrss.expect("a user process reports VmRSS"),
            resident_anonymous_kb: status.rssanon.expect("a user process reports RssAnon"),
            resident_file_kb: status.rssfile.expect("a user process reports RssFile"),
            swapped_kb: status.vmswap.expect("a user process reports VmSwap"),
            peak_resident_kb: status.vmhwm.expect("a user process reports VmHWM"),
            thread_count: status.threads,
        }
    }
}

impl ProcessMemoryStatus {
    pub(super) fn report(&self) {
        tracing::debug!(
            resident_kb = self.resident_kb,
            resident_anonymous_kb = self.resident_anonymous_kb,
            resident_file_kb = self.resident_file_kb,
            swapped_kb = self.swapped_kb,
            peak_resident_kb = self.peak_resident_kb,
            thread_count = self.thread_count,
            "process memory"
        );
    }
}
