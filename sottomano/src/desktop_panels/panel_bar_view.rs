use corredo::{
    orientation::Axis,
    selection_scroll::ScrollEdgeFade,
    theming::{OutlineTracing, OutlinedSides, text_color},
    width_layout::center_pinned_row,
};
use iced::{
    Alignment, Element, Length,
    alignment::Vertical,
    widget::{Row, column, container, mouse_area, themer},
};
use sottomano_bottom_end_zone::BottomEndFromParent;
use sottomano_bottom_start_zone::BottomStartFromParent;
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_menus::{
    group_events::GroupEvent, indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{DrawPlacement, PanelNode},
    group_menus::{group_menu_state::GroupMenuTopic, group_menu_view::TopicMenuNode},
    panel_zones::ZoneHandles,
};
use sottomano_shell_themes::{
    palette_theme::inverted_palette_theme,
    shell_appearance::{PanelContrast, PanelGroupFraming},
};
use sottomano_surfaces::{
    desktop_panels::{
        panel_frame::{PanelGroupFrame, PanelGroupFrames, inward_outlined_sides, panel_frame},
        panel_zone_items::{FocusedGroup, PanelGroupViews, PanelZoneItem},
        region_reporter::{PointerInput, RegionRoles, region_reporter},
    },
    hover_cards::HoverTarget,
    menu_handles::node_key::NodeKey,
    shell_theme::configured_scroll::configured_scroll,
    workspace_switcher::{inline_strip, switcher_state::WorkspacesPlacement},
};
use sottomano_toml_config::screen_edges::Position;
use sottomano_top_center_zone::TopCenterFromParent;
use sottomano_top_end_zone::TopEndFromParent;
use sottomano_top_start_zone::TopStartFromParent;

use crate::{
    desktop_panels::{PanelBarComposition, PanelZone, PanelZoneEntry},
    desktop_shell::DesktopShell,
    shell_message::ShellInteraction,
};

fn zone_owns(entry: PanelZoneEntry) -> bool {
    match entry {
        PanelZoneEntry::Menu(GroupMenuTopic::WindowMenuBar)
        | PanelZoneEntry::InlineWorkspaces
        | PanelZoneEntry::OutputWindows => false,
        PanelZoneEntry::Menu(_) => true,
    }
}

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn panel_bar_view<'view>(
        &'view self,
        composition: &PanelBarComposition,
        output: &'view str,
    ) -> Element<'view, ShellInteraction> {
        let position = composition.position;
        let zone_indicator = |zone| {
            let entries = composition.entries_in(zone);
            let first_zone_menu = entries.iter().position(|entry| zone_owns(*entry));
            self.panel_zone_row(
                position,
                entries
                    .iter()
                    .enumerate()
                    .map(|(entry_position, entry)| {
                        if !zone_owns(*entry) {
                            self.panel_entry_groups(*entry, position, output)
                        } else if first_zone_menu == Some(entry_position) {
                            self.zone_menus(position, zone, output)
                        } else {
                            PanelGroupViews::from(Vec::new())
                        }
                    })
                    .collect(),
            )
        };
        let panel_zone_rows = container(
            center_pinned_row(
                zone_indicator(PanelZone::Start),
                zone_indicator(PanelZone::Center),
                zone_indicator(PanelZone::End),
            )
            .spacing(self.config.theme.spacing.group_gap),
        )
        .padding([0.0, self.config.theme.spacing.item_gap]);
        self.panel_band(position, panel_zone_rows)
    }

    fn zone_handles<'view>(
        &'view self,
        position: Position,
        output: &'view str,
    ) -> ZoneHandles<'view> {
        ZoneHandles {
            group_menus: &self.panel_contents.group_menus,
            assets: self.window_assets(),
            alert_lines: &self.panel_alerts.row_lines,
            hover_card: &self.hover_card,
            output,
            position,
            frames: self.panel_group_frames(position),
        }
    }

    fn zone_menus<'view>(
        &'view self,
        position: Position,
        zone: PanelZone,
        output: &'view str,
    ) -> PanelGroupViews<'view, ShellInteraction> {
        let menus = &self.panel_contents.panel_menus;
        let config = &self.config;
        let clock = self.clock;
        let handles = self.zone_handles(position, output);
        let zone_strip: Element<'view, PanelMenusMessage> = match (position, zone) {
            (Position::Top, PanelZone::Start) => menus
                .top_start
                .view(
                    config,
                    clock,
                    DrawPlacement::PanelItem,
                    TopStartFromParent {
                        handles,
                        connected_controllers: &menus
                            .top_end
                            .gaming
                            .gamepad_group
                            .gamepad_state
                            .controllers,
                    },
                    (),
                )
                .map(PanelMenusMessage::TopStart),
            (Position::Top, PanelZone::Center) => menus
                .top_center
                .view(
                    config,
                    clock,
                    DrawPlacement::PanelItem,
                    TopCenterFromParent {
                        handles,
                        status: self.notification_status(),
                        alert_sound: self.notifications.settings.alert_sound,
                    },
                    &menus.location,
                )
                .map(PanelMenusMessage::TopCenter),
            (Position::Top, PanelZone::End) => menus
                .top_end
                .view(
                    config,
                    clock,
                    DrawPlacement::PanelItem,
                    TopEndFromParent {
                        handles,
                        outputs: &self.outputs,
                        desktop_entries: &self.desktop_entries,
                        idle_chain: menus
                            .bottom_end
                            .session
                            .idle_pause_groups
                            .chain_state
                            .idle_chain(),
                    },
                    (),
                )
                .map(PanelMenusMessage::TopEnd),
            (Position::Bottom, PanelZone::Start) => menus
                .bottom_start
                .view(
                    config,
                    clock,
                    DrawPlacement::PanelItem,
                    BottomStartFromParent {
                        handles,
                        settings: self.settings_input(),
                        icon_catalog: &self.icon_catalog,
                    },
                    (),
                )
                .map(PanelMenusMessage::BottomStart),
            (Position::Bottom, PanelZone::End) => menus
                .bottom_end
                .view(
                    config,
                    clock,
                    DrawPlacement::PanelItem,
                    BottomEndFromParent {
                        handles,
                        window_placement: &self.window_placement,
                    },
                    (),
                )
                .map(PanelMenusMessage::BottomEnd),
            (Position::Bottom, PanelZone::Center) | (Position::Left, _) => {
                return PanelGroupViews::from(Vec::new());
            }
        };
        PanelGroupViews {
            groups: vec![PanelZoneItem::FramedZone(zone_strip.map(|message| {
                ShellInteraction::from(IndicatorGroupInteraction::PanelMenus(message))
            }))],
            focused_group: FocusedGroup::Absent,
        }
    }

    fn panel_entry_groups<'view>(
        &'view self,
        entry: PanelZoneEntry,
        position: Position,
        output: &'view str,
    ) -> PanelGroupViews<'view, ShellInteraction> {
        match (entry, self.panel_group_frames(position)) {
            (PanelZoneEntry::OutputWindows, PanelGroupFrames::SeparatePills(_)) => {
                self.output_window_pills(position, output)
            }
            (_, PanelGroupFrames::SeparatePills(_) | PanelGroupFrames::SharedStrip) => {
                self.panel_entry_views(entry, position, output).into()
            }
        }
    }

    fn panel_entry_views<'view>(
        &'view self,
        entry: PanelZoneEntry,
        position: Position,
        output: &'view str,
    ) -> Vec<Element<'view, ShellInteraction>> {
        let config = &self.config;
        match entry {
            PanelZoneEntry::Menu(GroupMenuTopic::WindowMenuBar)
                if !self.panel_contents.window_menu_bar.shows_top_menus() =>
            {
                Vec::new()
            }
            PanelZoneEntry::Menu(GroupMenuTopic::WindowMenuBar)
                if self.panel_contents.window_menu_bar.shows_inline_top_menus() =>
            {
                self.panel_contents
                    .window_menu_bar
                    .inline_handle_views(
                        config,
                        position,
                        self.panel_contents.group_menus.presentation.open_trigger,
                        |target| self.hover_card.menu_expansion(target, output),
                    )
                    .into_iter()
                    .map(|element| element.map(ShellInteraction::from))
                    .collect()
            }
            PanelZoneEntry::Menu(topic) => {
                let topic_menu = TopicMenuNode {
                    handle_expansion: self
                        .hover_card
                        .menu_expansion(&HoverTarget::Node(NodeKey::Menu(topic)), output),
                    hint_letters: self.hover_card.menu_hints.letters_on(output),
                    ..self.topic_menu(topic)
                };
                vec![
                    topic_menu
                        .panel_view(Row::new().into(), GroupEvent::from)
                        .map(ShellInteraction::from),
                ]
            }
            PanelZoneEntry::InlineWorkspaces => self
                .inline_workspaces(position, output)
                .into_iter()
                .collect(),
            PanelZoneEntry::OutputWindows => self
                .output_windows_view(position, output)
                .into_iter()
                .collect(),
        }
    }

    fn panel_band<'view>(
        &'view self,
        position: Position,
        content: impl Into<Element<'view, ShellInteraction>>,
    ) -> Element<'view, ShellInteraction> {
        let content: Element<'view, ShellInteraction> = match self
            .panel_contents
            .panel_menus
            .bottom_start
            .settings
            .panels_group
            .theme_contrast
        {
            PanelContrast::Regular => content.into(),
            PanelContrast::Inverted => themer(
                Some(inverted_palette_theme(&self.config.theme.palette)),
                content,
            )
            .text_color(text_color)
            .into(),
        };
        let panels = self
            .panel_contents
            .panel_menus
            .bottom_start
            .settings
            .panels_group
            .layer
            .appearance();
        let band = mouse_area(
            container(content)
                .width(Length::Fill)
                .height(Length::Fixed(self.config.desktop_panels.height))
                .align_y(Vertical::Center),
        )
        .on_press(ShellInteraction::DismissPressed);
        let group_framing = self
            .panel_contents
            .panel_menus
            .bottom_start
            .settings
            .panels_group
            .group_framing();
        if group_framing == PanelGroupFraming::Disconnected {
            let roles = RegionRoles {
                pointer_input: PointerInput::Accepted,
                ..RegionRoles::default()
            };
            return region_reporter(column![band], roles).into();
        }
        let outlined_sides = OutlinedSides {
            left: OutlineTracing::Omitted,
            right: OutlineTracing::Omitted,
            ..inward_outlined_sides(position)
        }
        .all_when_floating(
            self.panel_contents
                .panel_menus
                .bottom_start
                .settings
                .panels_group
                .float_offset_px(),
        );
        let strip = panel_frame(
            band,
            panels.frame,
            self.config.theme.line_widths.outlines_and_dividers,
        )
        .outlined_sides(outlined_sides)
        .backdrop_blur(panels.backdrop_blur);
        let roles = RegionRoles {
            pointer_input: PointerInput::Accepted,
            ..RegionRoles::default()
        };
        region_reporter(column![strip], roles).into()
    }

    pub(crate) fn panel_group_frames(&self, position: Position) -> PanelGroupFrames {
        let panel_settings = &self
            .panel_contents
            .panel_menus
            .bottom_start
            .settings
            .panels_group;
        match panel_settings.group_framing() {
            PanelGroupFraming::Joined => PanelGroupFrames::SharedStrip,
            PanelGroupFraming::Disconnected => {
                let panels = panel_settings.layer.appearance();
                PanelGroupFrames::SeparatePills(PanelGroupFrame {
                    frame: panels.frame,
                    outlined_sides: inward_outlined_sides(position)
                        .all_when_floating(panel_settings.float_offset_px()),
                    backdrop_blur: panels.backdrop_blur,
                    height_px: self.config.desktop_panels.height,
                    horizontal_padding_px: self.config.theme.spacing.item_gap
                        + panels.frame_corner_inset(),
                    outline_width_px: self.config.theme.line_widths.outlines_and_dividers,
                    marker_thickness_px: self.config.theme.line_widths.sliders_progress_and_markers,
                })
            }
        }
    }

    fn panel_zone_row<'view>(
        &'view self,
        position: Position,
        group_views: PanelGroupViews<'view, ShellInteraction>,
    ) -> Element<'view, ShellInteraction> {
        let config = &self.config;
        let PanelGroupViews {
            groups,
            focused_group,
        } = group_views;
        let PanelGroupFrames::SeparatePills(group_frame) = self.panel_group_frames(position) else {
            return Row::with_children(groups.into_iter().map(PanelZoneItem::unframed))
                .spacing(config.theme.spacing.group_gap)
                .height(Length::Fill)
                .align_y(Alignment::Center)
                .into();
        };
        let pills = Row::with_children(groups.into_iter().map(|group| group.framed(&group_frame)))
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center);
        let fade_extent_px = config
            .window_list
            .maximum_window_title_width
            .resolve(config.theme.font.text_size_px);
        let scrolled_pills = configured_scroll(pills, Axis::Horizontal, config)
            .edge_fade(ScrollEdgeFade::into_transparency(fade_extent_px));
        let followed_pills = match focused_group {
            FocusedGroup::At(position_in_zone) => scrolled_pills.selected(position_in_zone),
            FocusedGroup::Absent => scrolled_pills,
        };
        container(followed_pills)
            .height(Length::Fill)
            .align_y(Vertical::Center)
            .into()
    }

    fn inline_workspaces<'view>(
        &'view self,
        position: Position,
        output: &'view str,
    ) -> Option<Element<'view, ShellInteraction>> {
        match self.workspace_switcher.placement {
            WorkspacesPlacement::Sidebar => None,
            WorkspacesPlacement::BottomPanel => inline_strip::inline_view(
                &self.window_snapshot,
                output,
                &self.workspace_switcher.configured_order,
                &self.workspace_switcher.empty_workspace_folding,
                self.panel_slot_context(position),
            )
            .map(|workspaces| workspaces.map(ShellInteraction::from)),
        }
    }

    fn output_window_pills<'view>(
        &'view self,
        position: Position,
        output: &'view str,
    ) -> PanelGroupViews<'view, ShellInteraction> {
        self.panel_contents
            .output_windows
            .pill_views::<GroupEvent>(
                &self.window_snapshot,
                self.window_assets(),
                self.panel_contents
                    .panel_menus
                    .top_end
                    .media
                    .window_sounds(),
                output,
                self.panel_slot_context(position),
            )
            .map(ShellInteraction::from)
    }

    fn output_windows_view<'view>(
        &'view self,
        position: Position,
        output: &'view str,
    ) -> Option<Element<'view, ShellInteraction>> {
        self.panel_contents
            .output_windows
            .view::<GroupEvent>(
                &self.window_snapshot,
                self.window_assets(),
                self.panel_contents
                    .panel_menus
                    .top_end
                    .media
                    .window_sounds(),
                output,
                self.panel_slot_context(position),
            )
            .map(|element| element.map(ShellInteraction::from))
    }
}
