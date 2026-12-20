use corredo::popovers::{CascadeOrientation, IconColumn, MenuRowLayout, PopupEdgeClearance};
use iced::{
    Element, Length, Padding, Task,
    alignment::Vertical,
    widget::{Column, Row, container},
};
use sottomano_app_integration::terminal::WindowProcesses;
use sottomano_compositor_model::compositor_window_state::CompositorWindowState;
use sottomano_panel_menus::{
    group_events::GroupEvent,
    group_menu_cascade::{MenuContents, SideCard, topic_menu_surfaces},
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::app_launcher_menu_entries::app_launcher_entries,
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::MenuFocus,
    group_menus::{
        cascading_layout::popup_growth::growth_away_from,
        group_menu_state::{GroupMenuMessage, GroupMenuTopic},
        group_menu_view::{InspectionCard, TopicAlerts, TopicMenuNode},
        menu_rows::menu_row::{MenuAppearance, configured_nested_menu},
    },
};
use sottomano_surfaces::{
    background_runtime::{clock::Clock, layer_surfaces::PanelEdge},
    desktop_panels::panel_frame::{inward_outlined_sides, panel_frame},
    hover_cards::{
        HoverTarget, PopupKind,
        hover_card_body::{
            Section,
            shown_hover_card::{HoverCard, ShownHoverCard},
        },
        hover_card_surfaces::{CascadingMenu, HoverCardSurfaceStyle},
    },
    icon_catalog::window_icons::WindowAssets,
    menu_handles::node_key::NodeKey,
    notification_toasts::{
        ToastSurfaceStyle,
        toast_messages::{NotificationMessage, ToastLifecycleMessage},
        typing_under_cards::CardBackgroundFade,
    },
    shell_theme::shell_layer_appearance::ShellLayer,
};
use sottomano_system_readings::desktop_windows_apps::window_edge_placement::Placement;
use sottomano_toml_config::{screen_edges::Position, severity::Severity};

use super::{SHOWCASE_FLOAT_OFFSET_PX, ShowcaseState, configured_theme};
use crate::{
    fixtures::sample,
    scenes::GroupShown,
    showcase_message::{ShowcaseInteraction, ShowcaseMessage},
    showcased_group::{SHOWCASE_OUTPUT, ShowcasedGroup},
};

impl ShowcaseState {
    pub(super) fn group_menu(&self, kind: GroupMenuTopic) -> TopicMenuNode<'_> {
        TopicMenuNode {
            topic: kind,
            group_menus: &self.group_menus,
            config: &self.config,
            assets: self.window_assets(),
            handle_badge: self.group.menu_handle_badge(),
            alerts: TopicAlerts {
                severity: Severity::Normal,
                lines: Vec::new(),
            },
            handle_expansion: self
                .hover_card
                .menu_expansion(&HoverTarget::Node(NodeKey::Menu(kind)), SHOWCASE_OUTPUT),
            handle_engagement: self
                .hover_card
                .handle_engagement(&HoverTarget::Node(NodeKey::Menu(kind)), SHOWCASE_OUTPUT),
            hint_letters: self.hover_card.menu_hints.letters_on(SHOWCASE_OUTPUT),
        }
    }

    pub(super) fn strip_groups(&self) -> Vec<Element<'_, ShowcaseInteraction>> {
        match self.scene.shown {
            GroupShown::InMenu(kind)
            | GroupShown::InMenuPresented { menu: kind, .. }
            | GroupShown::PinnedFrom { menu: kind, .. } => {
                let pinned_items = match &self.group {
                    ShowcasedGroup::Menus(menus) => {
                        menus.panel_items(&self.config, &self.group_menus, self.clock)
                    }
                    ShowcasedGroup::AppLauncher(_)
                    | ShowcasedGroup::WindowMenuBar(_)
                    | ShowcasedGroup::BottomPanel(_)
                    | ShowcasedGroup::WorkspaceSidebar(_)
                    | ShowcasedGroup::Toasts(_) => Row::new().into(),
                };
                vec![
                    self.group_menu(kind)
                        .panel_view(pinned_items, GroupEvent::from)
                        .map(ShowcaseInteraction::from),
                ]
            }
            GroupShown::OnPanel => self.window_top_menu_handles().unwrap_or_else(|| {
                self.group
                    .panel_groups(&self.config, &self.group_menus, self.clock)
            }),
        }
    }

    pub(super) fn menu_cascade(
        &self,
        kind: GroupMenuTopic,
    ) -> Option<CascadingMenu<'_, ShowcaseInteraction>> {
        let orientation = CascadeOrientation::toward_room(
            self.hover_card.menu_anchor().unwrap_or_default(),
            growth_away_from(self.group.position()),
            self.scene.backdrop.canvas().width,
        );
        let surfaces = if let ShowcasedGroup::AppLauncher(launcher) = &self.group {
            let app_card_view = |sections: Vec<Section>| {
                let hover_card = HoverCard::new(sections, Vec::new(), Vec::new());
                Some(
                    self.inspection_card(&hover_card)
                        .view(&self.config)
                        .map(GroupEvent::Popup),
                )
            };
            configured_nested_menu(
                app_launcher_entries(
                    &launcher.group,
                    &launcher.icon_catalog,
                    &self.config,
                    self.clock,
                    SHOWCASE_OUTPUT,
                    &app_card_view,
                ),
                &self.group_menus.inspection.cascade,
                |action| {
                    GroupEvent::Interaction(IndicatorGroupInteraction::GroupMenus(
                        GroupMenuMessage::Menu {
                            menu: GroupMenuTopic::Applications,
                            action,
                        },
                    ))
                },
                &self.config,
                MenuAppearance {
                    submenus: self.appearance.menus,
                    side_cards: self.appearance.tooltips,
                    presentation: self.group_menus.presentation,
                    orientation,
                },
            )
        } else {
            let groups = match &self.group {
                ShowcasedGroup::Menus(menus) => menus.cascade_groups(
                    &self.config,
                    &self.group_menus,
                    self.clock,
                    MenuRowLayout::in_panel(IconColumn::Reserved),
                ),
                ShowcasedGroup::AppLauncher(_)
                | ShowcasedGroup::WindowMenuBar(_)
                | ShowcasedGroup::BottomPanel(_)
                | ShowcasedGroup::WorkspaceSidebar(_)
                | ShowcasedGroup::Toasts(_) => Vec::new(),
            };
            topic_menu_surfaces(
                &self.group_menu(kind),
                MenuContents::Groups {
                    groups,
                    side_card: self.inspected_side_card(),
                },
                &self.appearance.menus,
                self.appearance.tooltips,
                orientation,
            )
        }?
        .map(ShowcaseInteraction::from);
        Some(CascadingMenu {
            primary: surfaces.primary,
            satellites: surfaces.satellites,
            orientation,
        })
    }

    fn inspected_side_card(&self) -> SideCard<'_> {
        let MenuFocus::Row(key) = self.group_menus.focus() else {
            return SideCard::Absent;
        };
        let ShowcasedGroup::Menus(menus) = &self.group else {
            return SideCard::Absent;
        };
        let Some(hover_card) = menus.card(&key, &self.config, &self.group_menus, self.clock) else {
            return SideCard::Absent;
        };
        SideCard::Shown(
            self.inspection_card(&hover_card)
                .view(&self.config)
                .map(GroupEvent::Popup),
        )
    }

    fn inspection_card<'card>(&self, hover_card: &'card HoverCard) -> InspectionCard<'card, '_> {
        InspectionCard {
            hover_card,
            card_appearance: self.appearance.tooltips,
            assets: self.window_assets(),
            clock: self.clock,
        }
    }

    pub(super) fn window_assets(&self) -> WindowAssets<'_> {
        WindowAssets {
            icon_catalog: &self.icon_catalog,
            desktop_entries: &self.desktop_entries,
            favicons: &self.favicons,
            controller_artwork: &self.controller_artwork,
        }
    }

    pub(super) fn advance_frame(&mut self, frame: Clock) -> Task<ShowcaseMessage> {
        let elapsed = frame
            .instant
            .checked_duration_since(self.booted_at.instant)
            .expect("animation frames start after the showcase booted");
        let clock = self.booted_at.advanced(elapsed);
        self.clock = clock;
        let mut tasks = Vec::new();
        if sample(clock) > self.delivered_sample {
            self.delivered_sample = sample(clock);
            for fixture_message in (self.scene.live)(clock) {
                tasks.push(self.route_message(fixture_message));
            }
        }
        let (due_replies, waiting_replies) = self
            .pending_hover_replies
            .drain(..)
            .partition(|pending| pending.due <= clock.instant);
        self.pending_hover_replies = waiting_replies;
        for pending in due_replies {
            tasks.push(self.route_message(pending.reply));
        }
        let (due_press_replies, waiting_press_replies) = self
            .pending_press_replies
            .drain(..)
            .partition(|pending| pending.due <= clock.instant);
        self.pending_press_replies = waiting_press_replies;
        for pending in due_press_replies {
            tasks.push(self.route_message(pending.reply));
        }
        if self
            .hover_card
            .tooltip
            .hide_schedule
            .elapsed_by(clock.instant)
        {
            tasks.push(
                self.route_message(ShowcaseMessage::HoverCardHideElapsed(PopupKind::Tooltip)),
            );
        }
        if self.hover_card.menu.hide_schedule.elapsed_by(clock.instant) {
            tasks.push(self.route_message(ShowcaseMessage::HoverCardHideElapsed(PopupKind::Menu)));
        }
        if self
            .notifications
            .next_expiry()
            .is_some_and(|due| due <= clock.instant)
        {
            tasks.push(self.route_message(ShowcaseMessage::Notification(
                NotificationMessage::Lifecycle(ToastLifecycleMessage::ExpiryDue),
            )));
        }
        Task::batch(tasks)
    }

    pub(super) fn toast_layer(&self) -> Element<'_, ShowcaseInteraction> {
        Element::from(self.notifications.anchored_toasts(
            SHOWCASE_OUTPUT,
            &self.icon_catalog,
            &self.config,
            *configured_theme(&self.config.theme.palette).extended_palette(),
            ToastSurfaceStyle {
                notification_appearance: self.appearance.notifications,
                panel_appearance: self.appearance.panels,
                panel_clearance: Padding::ZERO,
                background_fade: CardBackgroundFade::Resting,
            },
            self.clock,
        ))
        .map(ShowcaseInteraction::Notification)
    }

    pub(super) fn update_notification(
        &mut self,
        message: NotificationMessage,
    ) -> Task<ShowcaseMessage> {
        let unplaced = CompositorWindowState::default();
        let window_placement = Placement::derive(self.group.compositor().unwrap_or(&unplaced));
        self.notifications
            .update(
                message,
                &window_placement,
                &WindowProcesses::default(),
                &self.config,
                self.clock,
                &|_| None,
            )
            .map(ShowcaseMessage::from)
    }

    pub(super) fn menu_content(
        &self,
        target: &HoverTarget,
    ) -> Option<CascadingMenu<'_, ShowcaseInteraction>> {
        match target {
            HoverTarget::Node(NodeKey::Menu(kind)) => self.menu_cascade(*kind),
            HoverTarget::Node(NodeKey::MenuItem(top_menu_id)) => {
                self.window_top_menu_cascade(*top_menu_id)
            }
            _ => None,
        }
    }

    pub(super) fn tooltip_content(&self, target: &HoverTarget) -> Option<ShownHoverCard> {
        self.group
            .described_hover_card(target, &self.config, &self.group_menus, self.clock)
    }

    pub(super) fn panel_edge(&self) -> PanelEdge {
        PanelEdge {
            output: SHOWCASE_OUTPUT.to_owned(),
            position: self.group.position(),
        }
    }

    pub(super) fn group_strip(&self) -> Element<'_, ShowcaseInteraction> {
        let panel = &self.config.desktop_panels;
        let spacing = &self.config.theme.spacing;
        let position = self.group.position();
        let layer = self.appearance.layer(ShellLayer::from(position));
        let outlined_sides =
            inward_outlined_sides(position).all_when_floating(SHOWCASE_FLOAT_OFFSET_PX);
        let outline_width = self.config.theme.line_widths.outlines_and_dividers;
        let framed = |content| {
            panel_frame(content, layer.frame, outline_width)
                .outlined_sides(outlined_sides)
                .backdrop_blur(layer.backdrop_blur)
        };
        let strip_groups = self.strip_groups();
        match position {
            Position::Left => Column::with_children(
                strip_groups
                    .into_iter()
                    .map(|group| framed(container(group)).into()),
            )
            .spacing(spacing.item_gap)
            .into(),
            Position::Top | Position::Bottom if strip_groups.is_empty() => Row::new().into(),
            Position::Top | Position::Bottom => framed(
                container(Row::with_children(strip_groups).spacing(spacing.group_gap))
                    .width(Length::Fill)
                    .height(Length::Fixed(panel.height))
                    .align_y(Vertical::Center)
                    .padding([0.0, spacing.item_gap + layer.frame_corner_inset()]),
            )
            .into(),
        }
    }

    pub(super) fn hover_card_layer(&self) -> Element<'_, ShowcaseInteraction> {
        self.hover_card.view(
            SHOWCASE_OUTPUT,
            &self.config,
            HoverCardSurfaceStyle {
                tooltip: self.appearance.tooltips,
                menu: self.appearance.menus,
                edge_clearance: PopupEdgeClearance::ShadowInsideSurface,
                float_offset_px: SHOWCASE_FLOAT_OFFSET_PX,
            },
            self.window_assets(),
            |target: &HoverTarget| self.tooltip_content(target),
            |target: &HoverTarget| self.menu_content(target),
            self.clock,
        )
    }
}
