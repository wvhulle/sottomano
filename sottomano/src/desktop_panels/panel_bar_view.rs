use corredo::{
    orientation::Axis,
    selection_scroll::ScrollEdgeFade,
    theming::{OutlineTracing, OutlinedSides},
};
use iced::{
    Alignment, Element, Length,
    alignment::Vertical,
    widget::{Row, column, container, mouse_area, row},
};
use sottomano_menus::{
    group_indicators::indicator_group_content::GroupEvent,
    group_menus::group_menu_state::GroupMenuTopic,
    panel_menus::{
        session_power_menu::session_power_group::PowerMenuPresence,
        settings_menu::panel_settings_group::PanelGroupFraming,
    },
};
use sottomano_surfaces::{
    desktop_panels::{
        panel_frame::{PanelGroupFrame, PanelGroupFrames, inward_outlined_sides, panel_frame},
        panel_zone_items::{FocusedGroup, PanelGroupViews, PanelZoneItem},
        region_reporter::{
            PointerInput, RegionRoles, blur_clipping::blur_clipped_to_bounds, region_reporter,
        },
    },
    hover_cards::HoverTarget,
    shell_theme::configured_scroll::configured_scroll,
    workspace_switcher::{inline_strip, switcher_state::WorkspacesPlacement},
};
use sottomano_toml_config::screen_edges::Position;

use crate::{
    desktop_panels::{PanelBarComposition, PanelZone, PanelZoneEntry},
    desktop_shell::DesktopShell,
    shell_message::ShellInteraction,
};

impl DesktopShell {
    pub(crate) fn panel_bar_view<'view>(
        &'view self,
        composition: &PanelBarComposition,
        output: &'view str,
    ) -> Element<'view, ShellInteraction> {
        let position = composition.position;
        let zone_indicator = |zone| {
            self.panel_zone_row(
                position,
                composition
                    .entries_in(zone)
                    .iter()
                    .map(|entry| self.panel_entry_groups(*entry, position, output))
                    .collect(),
            )
        };
        let panel_zone_rows = row![
            zone_indicator(PanelZone::Start),
            container(zone_indicator(PanelZone::Center)).center_x(Length::Fill),
            zone_indicator(PanelZone::End),
        ]
        .spacing(self.config.theme.spacing.group_gap)
        .height(Length::Fill)
        .align_y(Alignment::Center)
        .padding([0.0, self.config.theme.spacing.item_gap]);
        self.panel_band(position, panel_zone_rows)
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
            PanelZoneEntry::Menu(GroupMenuTopic::SessionPower)
                if self
                    .panel_contents
                    .panel_menus
                    .session_power
                    .session_power_group
                    .menu_presence()
                    == PowerMenuPresence::Hidden =>
            {
                Vec::new()
            }
            PanelZoneEntry::Menu(topic) => self
                .topic_group_menu(topic)
                .panel_views(
                    config,
                    position,
                    self.hover_card
                        .menu_expansion(&HoverTarget::GroupMenu(topic), output),
                    self.clock,
                )
                .map(|element| element.map(ShellInteraction::from))
                .collect(),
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
        let panels = self
            .panel_contents
            .panel_menus
            .settings
            .panel_settings_group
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
            .settings
            .panel_settings_group
            .group_framing;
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
                .settings
                .panel_settings_group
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
            .settings
            .panel_settings_group;
        match panel_settings.group_framing {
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
                    marker_thickness_px: self.config.theme.line_widths.gauges_sliders_and_markers,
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
            .output_windows
            .maximum_window_title_width
            .resolve(config.theme.font.text_size_px);
        let scrolled_pills = configured_scroll(pills, Axis::Horizontal, config)
            .edge_fade(ScrollEdgeFade::into_transparency(fade_extent_px));
        let followed_pills = match focused_group {
            FocusedGroup::At(position_in_zone) => scrolled_pills.selected(position_in_zone),
            FocusedGroup::Absent => scrolled_pills,
        };
        container(blur_clipped_to_bounds(followed_pills))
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
                self.workspace_switcher.configured_order.read_order(),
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
                    .media
                    .audio_group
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
                    .media
                    .audio_group
                    .window_sounds(),
                output,
                self.panel_slot_context(position),
            )
            .map(|element| element.map(ShellInteraction::from))
    }
}
