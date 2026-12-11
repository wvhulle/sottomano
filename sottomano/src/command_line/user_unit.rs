use std::path::Path;

use crate::MIGRATION_FAILED_EXIT_CODE;

pub fn print(executable: &Path, wanted_by: &str) {
    print!(
        "[Unit]
Description=sottomano bar
PartOf=graphical-session.target
After=graphical-session.target
StartLimitIntervalSec=60
StartLimitBurst=5

[Service]
ExecStart={}
Restart=on-failure
RestartSec=2
RestartPreventExitStatus={MIGRATION_FAILED_EXIT_CODE}
Slice=session.slice
CPUWeight=500
MemoryMin=300M

[Install]
WantedBy={wanted_by}
",
        executable.display()
    );
}
