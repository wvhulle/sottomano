use super::*;

fn launched_with(arguments: &[&str]) -> QemuLaunchArguments {
    let command_line: Vec<String> = ["qemu-system-x86_64"]
        .iter()
        .chain(arguments)
        .map(|argument| (*argument).to_owned())
        .collect();
    QemuLaunchArguments::parsed(&command_line)
}

#[test]
fn a_topology_without_a_count_multiplies_out() {
    assert_eq!(launched_with(&["-smp", "sockets=2,cores=3"]).guest_cores, 6);
}
