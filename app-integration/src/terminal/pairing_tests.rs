use std::{collections::HashSet, io};

use sottomano_compositor_model::{
    compositor_ids::WindowId,
    compositor_test_windows::unplaced_compositor_window,
    compositor_window_facts::{WindowAppId, WindowPid, WindowTitle},
    compositor_window_state::{CompositorWindow, CompositorWindowState},
};
use sottomano_ctl::system_ids::ProcessId;
use sottomano_toml_config::output_windows::WindowAgentsConfig;

use super::{
    KittyWindowId, ListedTitle, TerminalAgent, TerminalAgentAccess, TerminalPairing,
    TerminalWindow, TerminalWindowHandle, TerminalWindowKey, window_pairing::Pairing,
};

const GHOSTTY_PID: i32 = 700;

enum ScriptedListing {
    Listed(Vec<TerminalWindow>),
    Unreachable,
}

impl TerminalAgentAccess for ScriptedListing {
    fn list_terminal_windows(
        &mut self,
        _agent: TerminalAgent,
        _process: ProcessId,
        _compositor_window_count: usize,
    ) -> io::Result<Vec<TerminalWindow>> {
        match self {
            ScriptedListing::Listed(terminal_windows) => Ok(terminal_windows.clone()),
            ScriptedListing::Unreachable => Err(io::ErrorKind::ConnectionRefused.into()),
        }
    }
}

fn terminal_window(number: u64, listed_title: ListedTitle) -> TerminalWindow {
    let shell_pid = ProcessId::try_from(i32::try_from(number).unwrap() + 1000).unwrap();
    TerminalWindow {
        key: TerminalWindowKey {
            process: ProcessId::try_from(GHOSTTY_PID).unwrap(),
            terminal_window: TerminalWindowHandle::Kitty(KittyWindowId(number)),
        },
        listed_title,
        shown_pid: shell_pid,
        pids: vec![shell_pid],
    }
}

fn titled(number: u64, title: &str) -> TerminalWindow {
    terminal_window(number, ListedTitle::Known(title.to_owned()))
}

fn untitled(number: u64) -> TerminalWindow {
    terminal_window(number, ListedTitle::Unknown)
}

fn ghostty_window(window_id: u64, title: &str) -> CompositorWindow {
    CompositorWindow {
        pid: WindowPid::Reported(ProcessId::try_from(GHOSTTY_PID).unwrap()),
        app_id: WindowAppId::Reported("com.mitchellh.ghostty".to_owned()),
        title: WindowTitle::Titled(title.to_owned()),
        ..unplaced_compositor_window(window_id)
    }
}

fn ghostty_windows(titles: &[(u64, &str)]) -> CompositorWindowState {
    CompositorWindowState::indexed_by_id(
        [],
        titles
            .iter()
            .map(|&(window_id, title)| ghostty_window(window_id, title)),
    )
}

fn pairing() -> Pairing {
    Pairing::new(WindowAgentsConfig::default())
}

#[test]
fn a_new_window_next_to_paired_windows_pairs_at_once() {
    let mut pairing = pairing();
    let mut listing = ScriptedListing::Listed(vec![untitled(3)]);
    let first = pairing.refresh(&ghostty_windows(&[(1, "~/a")]), &mut listing);
    assert_eq!(
        first.shown_in(WindowId::from(1)),
        Some(ProcessId::try_from(1003).unwrap())
    );
    let mut listing = ScriptedListing::Listed(vec![untitled(3), untitled(4)]);
    let second = pairing.refresh(&ghostty_windows(&[(1, "~/a"), (2, "~/a")]), &mut listing);
    assert_eq!(
        second.shown_in(WindowId::from(1)),
        Some(ProcessId::try_from(1003).unwrap())
    );
    assert_eq!(
        second.shown_in(WindowId::from(2)),
        Some(ProcessId::try_from(1004).unwrap())
    );
    assert!(second.unpairable_windows.is_empty());
}

#[test]
fn unique_titles_pair_windows_at_startup() {
    let mut listing =
        ScriptedListing::Listed(vec![titled(3, "~/a"), titled(4, "~/b"), titled(5, "~/c")]);
    let processes = pairing().refresh(
        &ghostty_windows(&[(1, "~/c"), (2, "~/a"), (6, "~/b")]),
        &mut listing,
    );
    assert_eq!(
        processes.shown_in(WindowId::from(1)),
        Some(ProcessId::try_from(1005).unwrap())
    );
    assert_eq!(
        processes.shown_in(WindowId::from(2)),
        Some(ProcessId::try_from(1003).unwrap())
    );
    assert_eq!(
        processes.shown_in(WindowId::from(6)),
        Some(ProcessId::try_from(1004).unwrap())
    );
}

#[test]
fn a_title_match_leaving_one_window_per_side_pairs_the_rest() {
    let mut listing = ScriptedListing::Listed(vec![titled(3, "~/a"), untitled(4)]);
    let processes = pairing().refresh(&ghostty_windows(&[(1, "~/b"), (2, "~/a")]), &mut listing);
    assert_eq!(
        processes.shown_in(WindowId::from(2)),
        Some(ProcessId::try_from(1003).unwrap())
    );
    assert_eq!(
        processes.shown_in(WindowId::from(1)),
        Some(ProcessId::try_from(1004).unwrap())
    );
}

#[test]
fn identical_titles_stay_unpairable_until_a_title_changes() {
    let mut pairing = pairing();
    let mut listing = ScriptedListing::Listed(vec![titled(3, "~/a"), titled(4, "~/a")]);
    let tied = pairing.refresh(&ghostty_windows(&[(1, "~/a"), (2, "~/a")]), &mut listing);
    assert_eq!(tied.shown_in(WindowId::from(1)), None);
    assert_eq!(
        tied.unpairable_windows,
        HashSet::from([1, 2].map(WindowId::from))
    );
    let mut listing = ScriptedListing::Listed(vec![titled(3, "~/a"), titled(4, "~/a> cargo")]);
    let untied = pairing.refresh(
        &ghostty_windows(&[(1, "~/a"), (2, "~/a> cargo")]),
        &mut listing,
    );
    assert_eq!(
        untied.shown_in(WindowId::from(1)),
        Some(ProcessId::try_from(1003).unwrap())
    );
    assert_eq!(
        untied.shown_in(WindowId::from(2)),
        Some(ProcessId::try_from(1004).unwrap())
    );
}

#[test]
fn an_unreachable_terminal_reports_every_window_unpairable() {
    let compositor = ghostty_windows(&[(1, "~/a"), (2, "~/b")]);
    let processes = pairing().refresh(&compositor, &mut ScriptedListing::Unreachable);
    assert_eq!(
        processes.unpairable_windows,
        HashSet::from([1, 2].map(WindowId::from))
    );
    let agents = WindowAgentsConfig::default();
    assert_eq!(
        processes.terminal_pairing(&ghostty_window(1, "~/a"), &agents),
        TerminalPairing::Settled
    );
    assert_eq!(
        processes.terminal_pairing(&ghostty_window(9, "~/a"), &agents),
        TerminalPairing::Awaiting
    );
}
