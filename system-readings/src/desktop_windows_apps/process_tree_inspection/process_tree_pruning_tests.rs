use std::time::Duration;

use bytesize::ByteSize;
use sottomano_ctl::system_ids::{ProcessId, ProcessParent};
use uom::si::{f64::Ratio, ratio::ratio};

use super::Process;

fn process_named(pid: i32, name: &str, children: Vec<Process>) -> Process {
    Process {
        pid: ProcessId::try_from(pid).unwrap(),
        parent: ProcessParent::Spawned(ProcessId::try_from(1).unwrap()),
        name: name.to_owned(),
        memory: ByteSize::mib(10),
        cpu: Ratio::new::<ratio>(0.0),
        threads: 1,
        uptime: Duration::from_secs(1),
        children,
    }
}

fn child_names(process: &Process) -> Vec<&str> {
    process
        .children
        .iter()
        .map(|child| child.name.as_str())
        .collect()
}

#[test]
fn named_helper_drops_out_with_its_subtree() {
    let browser = process_named(
        10,
        "firefox",
        vec![
            process_named(11, "firefox", Vec::new()),
            process_named(
                12,
                "sottomano-browser-host",
                vec![process_named(13, "helper-child", Vec::new())],
            ),
        ],
    );
    let pruned = browser.without_named("sottomano-browser-host");
    assert_eq!(child_names(&pruned), vec!["firefox"]);
    assert_eq!(pruned.count(), 2);
}
