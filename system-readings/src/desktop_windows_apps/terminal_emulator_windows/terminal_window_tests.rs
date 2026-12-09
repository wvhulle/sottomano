use std::{collections::HashSet, io, path::PathBuf};

use sottomano_compositor_model::{
    compositor_test_windows::unplaced_compositor_window,
    compositor_window_facts::{WindowAppId, WindowPid, WindowTitle},
    compositor_window_state::{CompositorWindow, CompositorWindowState},
};
use sottomano_toml_config::output_windows::WindowAgentsConfig;

use super::{
    ListedTitle, TerminalAgent, TerminalAgentAccess, TerminalLabelSource, TerminalPairing,
    TerminalWindow, TerminalWindowKey, terminal_window_pairing::Pairing,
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
        _process: i32,
        _compositor_window_count: usize,
    ) -> io::Result<Vec<TerminalWindow>> {
        match self {
            ScriptedListing::Listed(terminal_windows) => Ok(terminal_windows.clone()),
            ScriptedListing::Unreachable => Err(io::ErrorKind::ConnectionRefused.into()),
        }
    }
}

fn terminal_window(number: u64, listed_title: ListedTitle) -> TerminalWindow {
    let shell_pid = i32::try_from(number).unwrap() + 1000;
    TerminalWindow {
        key: TerminalWindowKey {
            process: GHOSTTY_PID,
            terminal_window: number,
        },
        listed_title,
        shown_pid: shell_pid,
        pids: vec![shell_pid],
        label_source: TerminalLabelSource::Unlabelled,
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
        pid: WindowPid::Reported(GHOSTTY_PID),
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
    Pairing::new(PathBuf::from("/home/user"), WindowAgentsConfig::default())
}

#[test]
fn a_new_window_next_to_paired_windows_pairs_at_once() {
    let mut pairing = pairing();
    let mut listing = ScriptedListing::Listed(vec![untitled(3)]);
    let first = pairing.refresh(&ghostty_windows(&[(1, "~/a")]), &mut listing);
    assert_eq!(first.shown_in(1), Some(1003));
    let mut listing = ScriptedListing::Listed(vec![untitled(3), untitled(4)]);
    let second = pairing.refresh(&ghostty_windows(&[(1, "~/a"), (2, "~/a")]), &mut listing);
    assert_eq!(second.shown_in(1), Some(1003));
    assert_eq!(second.shown_in(2), Some(1004));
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
    assert_eq!(processes.shown_in(1), Some(1005));
    assert_eq!(processes.shown_in(2), Some(1003));
    assert_eq!(processes.shown_in(6), Some(1004));
}

#[test]
fn a_title_match_leaving_one_window_per_side_pairs_the_rest() {
    let mut listing = ScriptedListing::Listed(vec![titled(3, "~/a"), untitled(4)]);
    let processes = pairing().refresh(&ghostty_windows(&[(1, "~/b"), (2, "~/a")]), &mut listing);
    assert_eq!(processes.shown_in(2), Some(1003));
    assert_eq!(processes.shown_in(1), Some(1004));
}

#[test]
fn identical_titles_stay_unpairable_until_a_title_changes() {
    let mut pairing = pairing();
    let mut listing = ScriptedListing::Listed(vec![titled(3, "~/a"), titled(4, "~/a")]);
    let tied = pairing.refresh(&ghostty_windows(&[(1, "~/a"), (2, "~/a")]), &mut listing);
    assert_eq!(tied.shown_in(1), None);
    assert_eq!(tied.unpairable_windows, HashSet::from([1, 2]));
    let mut listing = ScriptedListing::Listed(vec![titled(3, "~/a"), titled(4, "~/a> cargo")]);
    let untied = pairing.refresh(
        &ghostty_windows(&[(1, "~/a"), (2, "~/a> cargo")]),
        &mut listing,
    );
    assert_eq!(untied.shown_in(1), Some(1003));
    assert_eq!(untied.shown_in(2), Some(1004));
}

#[test]
fn an_unreachable_terminal_reports_every_window_unpairable() {
    let compositor = ghostty_windows(&[(1, "~/a"), (2, "~/b")]);
    let processes = pairing().refresh(&compositor, &mut ScriptedListing::Unreachable);
    assert_eq!(processes.unpairable_windows, HashSet::from([1, 2]));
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
