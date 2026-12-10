use std::collections::BTreeSet;

use sottomano_compositor_model::{
    compositor_test_windows::unplaced_compositor_window,
    compositor_window_facts::WindowTitle,
    compositor_window_state::{CompositorWindow, CompositorWindowState},
};

use super::ShownWindowTitles;

fn terminal_showing(title: &str) -> CompositorWindowState {
    let terminal_window = CompositorWindow {
        title: WindowTitle::Titled(title.to_owned()),
        ..unplaced_compositor_window(4)
    };
    CompositorWindowState {
        windows: [(terminal_window.id, terminal_window)]
            .into_iter()
            .collect(),
        ..CompositorWindowState::default()
    }
}

#[test]
fn a_window_keeps_every_title_it_has_shown_without_status_prefixes() {
    let mut shown_titles = ShownWindowTitles::default();
    shown_titles.observe(&terminal_showing("drop-gtk-use-portal"));
    shown_titles.observe(&terminal_showing("⠂ Claude Code"));
    shown_titles.observe(&terminal_showing("✳ Claude Code"));
    assert_eq!(
        shown_titles.titles_by_window[&4],
        BTreeSet::from(["Claude Code".to_owned(), "drop-gtk-use-portal".to_owned()])
    );
}

#[test]
fn a_closed_window_forgets_its_titles() {
    let mut shown_titles = ShownWindowTitles::default();
    shown_titles.observe(&terminal_showing("drop-gtk-use-portal"));
    shown_titles.observe(&CompositorWindowState::default());
    assert!(shown_titles.titles_by_window.is_empty());
}
