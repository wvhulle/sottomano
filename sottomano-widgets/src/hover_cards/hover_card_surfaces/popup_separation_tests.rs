use iced::time::Instant;
use sottomano_toml_config::screen_edges::Position;

use super::{HIDE_GRACE, HideDue, HoverCardHost};
use crate::{
    background_runtime::{clock::Clock, layer_surfaces::PanelEdge},
    hover_cards::{HoverCardMessage, HoverTarget, PopupKind},
};

fn top_edge() -> PanelEdge {
    PanelEdge {
        output: "DP-1".to_owned(),
        position: Position::Top,
    }
}

fn tooltip_target() -> HoverTarget {
    HoverTarget::Workspace(7)
}

fn menu_target() -> HoverTarget {
    HoverTarget::Workspace(8)
}

fn exit_target(host: &mut HoverCardHost, target: HoverTarget, now: Instant) -> Option<HideDue> {
    host.update(HoverCardMessage::Exit { target }, now)
}

#[test]
fn leaving_a_tooltip_leaves_a_held_open_menu_shown() {
    let now = Clock::real().instant;
    let mut host = HoverCardHost::default();
    host.open(PopupKind::Tooltip, &top_edge(), tooltip_target());
    host.open_menu_until_dismissed(&top_edge(), menu_target());
    let _hide_dues = host.leave_after_grace(now);
    host.tooltip.leave_elapsed(now + HIDE_GRACE, None);
    host.menu.leave_elapsed(now + HIDE_GRACE, None);
    assert_eq!(host.tooltip.target(), None);
    assert_eq!(host.menu.target(), Some(&menu_target()));
}

#[test]
fn leaving_a_target_schedules_the_popup_that_shows_it() {
    let now = Clock::real().instant;
    let mut host = HoverCardHost::default();
    host.open(PopupKind::Tooltip, &top_edge(), tooltip_target());
    host.open(PopupKind::Menu, &top_edge(), menu_target());
    let menu_hide = exit_target(&mut host, menu_target(), now).map(|hide_due| hide_due.kind);
    let tooltip_hide = exit_target(&mut host, tooltip_target(), now).map(|hide_due| hide_due.kind);
    assert_eq!(menu_hide, Some(PopupKind::Menu));
    assert_eq!(tooltip_hide, Some(PopupKind::Tooltip));
}

#[test]
fn pointing_at_the_menu_keeps_only_the_menu() {
    let now = Clock::real().instant;
    let mut host = HoverCardHost::default();
    host.open(PopupKind::Tooltip, &top_edge(), tooltip_target());
    host.open(PopupKind::Menu, &top_edge(), menu_target());
    let _on_menu = host.update(HoverCardMessage::EnterPopup(PopupKind::Menu), now);
    let menu_hide = exit_target(&mut host, menu_target(), now);
    let tooltip_hide = exit_target(&mut host, tooltip_target(), now);
    assert_eq!(menu_hide, None);
    assert_eq!(
        tooltip_hide.map(|hide_due| hide_due.kind),
        Some(PopupKind::Tooltip)
    );
}
