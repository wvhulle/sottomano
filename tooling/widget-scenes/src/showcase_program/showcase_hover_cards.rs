use iced::Task;
use sottomano_panel_nodes::group_menus::group_menu_state::{
    GroupMenuMessage, GroupMenuOpening, OpenGroupMenu,
};
use sottomano_surfaces::{
    hover_cards::{
        AnchorEvent, HoverCardMessage, HoverTarget, PointerPresence, PopupKind,
        hover_card_surfaces::HoverEffect, hover_card_transition::CardRetention,
        laid_out_anchors::WidgetLiveness,
    },
    menu_handles::node_key::NodeKey,
};

use super::{HOVER_FETCH_LATENCY, PendingFixtureReply, ShowcaseState};
use crate::{
    showcase_message::{ShowcaseInteraction, ShowcaseMessage},
    showcased_group::SHOWCASE_OUTPUT,
};

impl ShowcaseState {
    pub(super) fn update_hover_card(
        &mut self,
        hover_card: HoverCardMessage,
    ) -> Task<ShowcaseMessage> {
        match hover_card {
            HoverCardMessage::Anchor(AnchorEvent::LaidOut(widget_anchor)) => {
                let _hide_due = self.hover_card.remember_anchor(
                    &self.panel_edge(),
                    widget_anchor,
                    self.clock.instant,
                    self.config.hover_cards.pointer_delay,
                );
                Task::none()
            }
            HoverCardMessage::Anchor(AnchorEvent::Entered { target }) => {
                if self.hover_card.menu.transition.shown_retention()
                    != CardRetention::UntilDismissed
                {
                    self.open_popup(target);
                }
                Task::none()
            }
            HoverCardMessage::Anchor(AnchorEvent::HandlePointed { target, pointing }) => {
                if pointing == PointerPresence::PointedAt
                    && (self.hover_card.hover_effect(&target, SHOWCASE_OUTPUT)
                        == HoverEffect::SwitchesMenu)
                {
                    self.open_menu_until_dismissed(target);
                }
                Task::none()
            }
            HoverCardMessage::Anchor(AnchorEvent::HandlePressed { target }) => {
                if self.hover_card.menu.target() == Some(&target) {
                    self.close_held_open_menu();
                } else {
                    self.open_menu_until_dismissed(target);
                }
                Task::none()
            }
            HoverCardMessage::ShownWidgetDropped(kind) => Task::done(ShowcaseMessage::from(
                ShowcaseInteraction::from(HoverCardMessage::ConfirmShownWidgetDropped(kind)),
            )),
            HoverCardMessage::ConfirmShownWidgetDropped(kind) => {
                if self.hover_card.shown_widget_liveness(kind) == WidgetLiveness::Dropped {
                    match kind {
                        PopupKind::Tooltip => self.dismiss_tooltip(),
                        PopupKind::Menu => self.dismiss_menu(),
                    }
                }
                Task::none()
            }
            HoverCardMessage::DismissHeldOpen => {
                if self.hover_card.menu.transition.shown_retention()
                    == CardRetention::UntilDismissed
                {
                    self.close_held_open_menu();
                }
                Task::none()
            }
            message => {
                let _hide_due = self.hover_card.update(
                    message,
                    self.clock.instant,
                    self.config.hover_cards.pointer_delay,
                );
                Task::none()
            }
        }
    }

    pub(super) fn open_popup(&mut self, target: HoverTarget) {
        let panel_edge = self.panel_edge();
        if self.menu_content(&target).is_some() {
            self.prepare_menu(&target);
            self.hover_card.open(PopupKind::Menu, &panel_edge, target);
            return;
        }
        self.dismiss_menu();
        self.schedule_hover_replies(&target);
        self.hover_card
            .open(PopupKind::Tooltip, &panel_edge, target);
    }

    pub(super) fn open_menu_until_dismissed(&mut self, target: HoverTarget) {
        self.prepare_menu(&target);
        let panel_edge = self.panel_edge();
        self.hover_card
            .open_menu_until_dismissed(&panel_edge, target);
    }

    fn prepare_menu(&mut self, target: &HoverTarget) {
        if self.hover_card.menu.target() != Some(target) {
            let _closed_menu =
                self.group_menus
                    .update(GroupMenuMessage::Closed, &self.config, self.clock);
        }
        self.dismiss_tooltip();
        self.schedule_hover_replies(target);
    }

    pub(super) fn track_open_menu(&mut self) {
        let opening = match self.hover_card.menu.target() {
            Some(HoverTarget::Node(NodeKey::Menu(topic))) => {
                GroupMenuOpening::Open(OpenGroupMenu {
                    topic: *topic,
                    families: self.group.shown_families(),
                })
            }
            _ => GroupMenuOpening::Closed,
        };
        let now = self.clock.instant;
        self.group_menus.track_open_menu(opening, now);
    }

    pub(super) fn close_held_open_menu(&mut self) {
        let _closed_menu =
            self.group_menus
                .update(GroupMenuMessage::Closed, &self.config, self.clock);
        self.dismiss_menu();
    }

    pub(super) fn dismiss_tooltip(&mut self) {
        let departing = self
            .hover_card
            .tooltip
            .departure(|target| self.tooltip_content(target));
        self.hover_card
            .dismiss_tooltip(departing, self.clock.instant);
    }

    pub(super) fn dismiss_menu(&mut self) {
        let departing = self
            .hover_card
            .menu
            .departure(|target| self.menu_content(target).map(|_| ()));
        self.hover_card.dismiss_menu(departing, self.clock.instant);
    }

    pub(super) fn leave_popup_after_grace(&mut self, kind: PopupKind) {
        let now = self.clock.instant;
        match kind {
            PopupKind::Tooltip => {
                let departing = self
                    .hover_card
                    .tooltip
                    .departure(|target| self.tooltip_content(target));
                self.hover_card.tooltip.leave_elapsed(now, departing);
            }
            PopupKind::Menu => {
                let departing = self
                    .hover_card
                    .menu
                    .departure(|target| self.menu_content(target).map(|_| ()));
                self.hover_card.menu.leave_elapsed(now, departing);
            }
        }
    }

    pub(super) fn schedule_hover_replies(&mut self, target: &HoverTarget) {
        let due = self.clock.instant + HOVER_FETCH_LATENCY;
        self.pending_hover_replies = self
            .group
            .start_hovered_fetch(target, &self.config, self.clock)
            .into_iter()
            .map(|reply| PendingFixtureReply { due, reply })
            .collect();
    }
}
