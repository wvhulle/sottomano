use std::{collections::HashSet, io};

use sottomano_app_integration::terminal::{
    ListedTitle, TerminalAgent, TerminalWindow, TerminalWindowHandle, TerminalWindowKey,
    kitty::KittyWindowId,
};
use sottomano_compositor_model::{
    compositor_ids::WindowId,
    compositor_test_windows::unplaced_compositor_window,
    compositor_window_facts::{WindowAppId, WindowPid, WindowTitle},
    compositor_window_state::{CompositorWindow, CompositorWindowState},
};
use sottomano_system_ids::ProcessId;
use sottomano_toml_config::output_windows::WindowAgentsConfig;

use super::{TerminalAgentAccess, TerminalPairing, window_pairing::Pairing};

const GHOSTTY: ProcessId = ProcessId::known(700);

struct ListedShell {
    kitty_window: KittyWindowId,
    shell: ProcessId,
}

const LISTED_3: ListedShell = ListedShell {
    kitty_window: KittyWindowId::known(3),
    shell: ProcessId::known(1003),
};
const LISTED_4: ListedShell = ListedShell {
    kitty_window: KittyWindowId::known(4),
    shell: ProcessId::known(1004),
};
const LISTED_5: ListedShell = ListedShell {
    kitty_window: KittyWindowId::known(5),
    shell: ProcessId::known(1005),
};

const WINDOW_1: WindowId = WindowId::known(1);
const WINDOW_2: WindowId = WindowId::known(2);
const WINDOW_6: WindowId = WindowId::known(6);
const WINDOW_9: WindowId = WindowId::known(9);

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

fn terminal_window(listed: &ListedShell, listed_title: ListedTitle) -> TerminalWindow {
    TerminalWindow {
        key: TerminalWindowKey {
            process: GHOSTTY,
            terminal_window: TerminalWindowHandle::Kitty(listed.kitty_window),
        },
        listed_title,
        shown_pid: listed.shell,
        pids: vec![listed.shell],
    }
}

fn titled(listed: &ListedShell, title: &str) -> TerminalWindow {
    terminal_window(listed, ListedTitle::Known(title.to_owned()))
}

fn untitled(listed: &ListedShell) -> TerminalWindow {
    terminal_window(listed, ListedTitle::Unknown)
}

fn ghostty_window(window: WindowId, title: &str) -> CompositorWindow {
    CompositorWindow {
        pid: WindowPid::Reported(GHOSTTY),
        app_id: WindowAppId::Reported("com.mitchellh.ghostty".to_owned()),
        title: WindowTitle::Titled(title.to_owned()),
        ..unplaced_compositor_window(window)
    }
}

fn ghostty_windows<const WINDOW_COUNT: usize>(
    windows: [CompositorWindow; WINDOW_COUNT],
) -> CompositorWindowState {
    CompositorWindowState::indexed_by_id([], windows)
}

fn pairing() -> Pairing {
    Pairing::new(WindowAgentsConfig::default())
}

#[test]
fn a_new_window_next_to_paired_windows_pairs_at_once() {
    let mut pairing = pairing();
    let mut listing = ScriptedListing::Listed(vec![untitled(&LISTED_3)]);
    let first = pairing.refresh(
        &ghostty_windows([ghostty_window(WINDOW_1, "~/a")]),
        &mut listing,
    );
    assert_eq!(first.shown_in(WINDOW_1), Some(LISTED_3.shell));
    let mut listing = ScriptedListing::Listed(vec![untitled(&LISTED_3), untitled(&LISTED_4)]);
    let second = pairing.refresh(
        &ghostty_windows([
            ghostty_window(WINDOW_1, "~/a"),
            ghostty_window(WINDOW_2, "~/a"),
        ]),
        &mut listing,
    );
    assert_eq!(second.shown_in(WINDOW_1), Some(LISTED_3.shell));
    assert_eq!(second.shown_in(WINDOW_2), Some(LISTED_4.shell));
    assert!(second.unpairable_windows.is_empty());
}

#[test]
fn unique_titles_pair_windows_at_startup() {
    let mut listing = ScriptedListing::Listed(vec![
        titled(&LISTED_3, "~/a"),
        titled(&LISTED_4, "~/b"),
        titled(&LISTED_5, "~/c"),
    ]);
    let processes = pairing().refresh(
        &ghostty_windows([
            ghostty_window(WINDOW_1, "~/c"),
            ghostty_window(WINDOW_2, "~/a"),
            ghostty_window(WINDOW_6, "~/b"),
        ]),
        &mut listing,
    );
    assert_eq!(processes.shown_in(WINDOW_1), Some(LISTED_5.shell));
    assert_eq!(processes.shown_in(WINDOW_2), Some(LISTED_3.shell));
    assert_eq!(processes.shown_in(WINDOW_6), Some(LISTED_4.shell));
}

#[test]
fn a_title_match_leaving_one_window_per_side_pairs_the_rest() {
    let mut listing = ScriptedListing::Listed(vec![titled(&LISTED_3, "~/a"), untitled(&LISTED_4)]);
    let processes = pairing().refresh(
        &ghostty_windows([
            ghostty_window(WINDOW_1, "~/b"),
            ghostty_window(WINDOW_2, "~/a"),
        ]),
        &mut listing,
    );
    assert_eq!(processes.shown_in(WINDOW_2), Some(LISTED_3.shell));
    assert_eq!(processes.shown_in(WINDOW_1), Some(LISTED_4.shell));
}

#[test]
fn identical_titles_stay_unpairable_until_a_title_changes() {
    let mut pairing = pairing();
    let mut listing =
        ScriptedListing::Listed(vec![titled(&LISTED_3, "~/a"), titled(&LISTED_4, "~/a")]);
    let tied = pairing.refresh(
        &ghostty_windows([
            ghostty_window(WINDOW_1, "~/a"),
            ghostty_window(WINDOW_2, "~/a"),
        ]),
        &mut listing,
    );
    assert_eq!(tied.shown_in(WINDOW_1), None);
    assert_eq!(tied.unpairable_windows, HashSet::from([WINDOW_1, WINDOW_2]));
    let mut listing = ScriptedListing::Listed(vec![
        titled(&LISTED_3, "~/a"),
        titled(&LISTED_4, "~/a> cargo"),
    ]);
    let untied = pairing.refresh(
        &ghostty_windows([
            ghostty_window(WINDOW_1, "~/a"),
            ghostty_window(WINDOW_2, "~/a> cargo"),
        ]),
        &mut listing,
    );
    assert_eq!(untied.shown_in(WINDOW_1), Some(LISTED_3.shell));
    assert_eq!(untied.shown_in(WINDOW_2), Some(LISTED_4.shell));
}

#[test]
fn an_unreachable_terminal_reports_every_window_unpairable() {
    let compositor = ghostty_windows([
        ghostty_window(WINDOW_1, "~/a"),
        ghostty_window(WINDOW_2, "~/b"),
    ]);
    let processes = pairing().refresh(&compositor, &mut ScriptedListing::Unreachable);
    assert_eq!(
        processes.unpairable_windows,
        HashSet::from([WINDOW_1, WINDOW_2])
    );
    let agents = WindowAgentsConfig::default();
    assert_eq!(
        processes.terminal_pairing(&ghostty_window(WINDOW_1, "~/a"), &agents),
        TerminalPairing::Settled
    );
    assert_eq!(
        processes.terminal_pairing(&ghostty_window(WINDOW_9, "~/a"), &agents),
        TerminalPairing::Awaiting
    );
}
