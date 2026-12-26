mod audible_waveform_strip;
mod browser_page_glyphs;

use corredo::{
    drag_reorder::{HoverReorder, draggable_slot},
    gauges::activity_line,
    orientation::Axis,
    popovers::NestedMenuOpenTrigger,
    theming::{
        background_color, background_strong_color, danger_color, pill_corners, primary_text_color,
        secondary_text_color, text_color, warning_color,
    },
};
use iced::{
    Alignment, Element,
    widget::{Row, Stack, container, progress_bar, right, stack, text, text::Wrapping},
};
use sottomano_app_integration::{
    browser::firefox::tab_details::{TabAttention, TabResidence},
    program_icons::{ProgramIcon, program_icon},
    window_caption::{GroupIconPlacement, WindowCaption},
};
use sottomano_compositor_model::compositor_window_facts::{Urgency, WindowFocus, WindowTiling};
use sottomano_system_readings::{
    desktop_windows_apps::{
        unity_launcher_badges::{LauncherCount, LauncherProgress},
        workspace_window_snapshot,
    },
    media_playback_audio::pipewire_audio::WindowAudio,
};

use super::{
    WindowListInteraction, capped_window_title,
    slot_extras::{Extras, WindowSound, audio_gestures, slot_click_gesture, tab_gestures},
    workspace_row_view::dragged,
};
use crate::{
    desktop_panels::{
        panel_screen_edge::panel_edge,
        panel_slot::PanelSlot,
        panel_slot_drag::{PanelSlotContext, SlotPress},
        pointer_drag::DraggedPanelSlot,
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::view_simple_icon,
    },
    hover_cards::HoverTarget,
    icon_catalog::window_icons::{WindowAssets, window_icon},
    shell_theme::{
        status_look::{Activity, StatusLook},
        themed_text::resolved_font_faces,
    },
    window_list::{
        WindowTitleLength,
        window_row_presentation::{SlotBackdrop, WindowSlotPresentation, WindowTileMarking},
        window_title::WindowTitle,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UrgencyMarking {
    Tile,
    Line,
    Unmarked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowAttention {
    Urgent,
    Calm,
}

pub(super) struct WindowSlot<'snapshot> {
    pub(super) window_entry: &'snapshot workspace_window_snapshot::WinEntry,
    pub(super) item: DraggedPanelSlot,
    pub(super) extras: Extras,
    pub(super) position_in_panel: usize,
    pub(super) opacity: f32,
    pub(super) presentation: WindowSlotPresentation,
    pub(super) title_length: WindowTitleLength,
    pub(super) slot_context: PanelSlotContext<'snapshot>,
}

fn glyph_color(
    look: StatusLook,
    opacity: f32,
    slot_backdrop: SlotBackdrop,
) -> impl Fn(&iced::Theme) -> iced::Color {
    move |theme| match slot_backdrop {
        SlotBackdrop::OpaqueTile => primary_text_color(theme).scale_alpha(opacity),
        SlotBackdrop::Bare => (look.glyph_color())(theme).scale_alpha(opacity),
    }
}

impl WindowSlot<'_> {
    fn attention(&self) -> WindowAttention {
        let tab_attention = self
            .shown_firefox_tab()
            .map_or(TabAttention::Calm, |firefox_tab| firefox_tab.attention);
        if self.window_entry.urgency == Urgency::Urgent
            || self.extras.launcher_urgency == Urgency::Urgent
            || tab_attention == TabAttention::Requested
        {
            WindowAttention::Urgent
        } else {
            WindowAttention::Calm
        }
    }

    pub(super) fn urgency_marking(&self) -> UrgencyMarking {
        match (self.attention(), self.presentation) {
            (WindowAttention::Calm, _) => UrgencyMarking::Unmarked,
            (WindowAttention::Urgent, WindowSlotPresentation::Flat) => UrgencyMarking::Line,
            (
                WindowAttention::Urgent,
                WindowSlotPresentation::InKeyedGroup | WindowSlotPresentation::OutsideKeyedGroups,
            ) => UrgencyMarking::Tile,
        }
    }

    fn title_color(&self) -> fn(&iced::Theme) -> iced::Color {
        match self
            .shown_firefox_tab()
            .map_or(TabResidence::Loaded, |firefox_tab| firefox_tab.residence)
        {
            TabResidence::Loaded => text_color,
            TabResidence::Unloaded => secondary_text_color,
        }
    }

    fn tile_marking(&self) -> WindowTileMarking {
        match (self.window_entry.focus, self.attention()) {
            (WindowFocus::Focused, _) | (WindowFocus::Unfocused, WindowAttention::Urgent) => {
                WindowTileMarking::Marked
            }
            (WindowFocus::Unfocused, WindowAttention::Calm) => WindowTileMarking::Unmarked,
        }
    }

    pub(super) fn view<'view>(
        &self,
        icons: WindowAssets<'view>,
    ) -> Element<'view, WindowListInteraction> {
        let press = SlotPress {
            item: self.item,
            position: self.position_in_panel,
            click: slot_click_gesture(self.window_entry).handler,
        };
        let hover_reorder = if self.window_entry.layout.column().is_some()
            && self.window_entry.layout.tiling == WindowTiling::Tiled
        {
            HoverReorder::ReordersOnHover
        } else {
            HoverReorder::StaysOnHover
        };
        let pressable = draggable_slot(
            self.panel_slot(icons),
            press,
            hover_reorder,
            panel_edge(self.slot_context.edge).running_axis(),
            &self.slot_context.drag,
            dragged,
        );
        let pressable = audio_gestures(self.window_entry, &self.extras)
            .into_iter()
            .fold(pressable, |pressable, gesture| {
                pressable.on_middle_press(gesture.handler)
            });
        tab_gestures(self.window_entry)
            .into_iter()
            .fold(pressable, |pressable, gesture| {
                pressable.on_right_press(gesture.handler)
            })
            .into()
    }

    fn panel_slot<'view>(
        &self,
        icons: WindowAssets<'view>,
    ) -> Element<'view, WindowListInteraction> {
        let config = self.slot_context.config;
        let edge = self.slot_context.edge;
        let window = self.window_entry.id;
        let window_slot = PanelSlot::new(
            self.button_content(icons),
            self.indicator_line(),
            config.theme.line_widths.sliders_progress_and_markers,
        )
        .padded_along_panel(config.theme.spacing.item_gap);
        let window_slot = match self.progress_ticks() {
            Some(ticks) => window_slot.ticks(ticks),
            None => window_slot,
        }
        .hovered(
            edge,
            NestedMenuOpenTrigger::Hover,
            HoverTarget::Window(window),
            WindowListInteraction::HoverCard,
        );
        self.waveform_strip()
            .into_iter()
            .chain(self.recording_strip())
            .fold(stack([window_slot]), Stack::push_under)
            .into()
    }

    fn slot_backdrop(&self) -> SlotBackdrop {
        self.presentation.slot_backdrop(self.tile_marking())
    }

    pub(super) fn button_content<'view>(
        &self,
        icons: WindowAssets<'view>,
    ) -> Element<'view, WindowListInteraction> {
        let config = self.slot_context.config;
        let title_row = Row::new().extend(self.badged_icon(icons));
        let title_row = match &self.window_entry.caption {
            WindowCaption::Untitled => title_row,
            caption => title_row.push(capped_window_title(
                self.presentation.styled_title(
                    WindowTitle::new(caption, config)
                        .opacity(self.opacity)
                        .wrapping(Wrapping::None)
                        .color(self.title_color()),
                    self.tile_marking(),
                ),
                config,
                self.title_length,
            )),
        };
        title_row
            .extend(self.private_window_glyph())
            .extend(self.capture_glyphs())
            .extend(self.audio_glyph())
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into()
    }

    fn audio_glyph<'view>(&self) -> Option<Element<'view, WindowListInteraction>> {
        let (state, icon) = match self.extras.audio {
            WindowSound::Untracked | WindowSound::Tracked(WindowAudio::Silent) => return None,
            WindowSound::Tracked(WindowAudio::Audible) => (
                StatusLook::default(),
                Phosphor::SpeakerHigh(Weight::Regular),
            ),
            WindowSound::Tracked(WindowAudio::Muted) => (
                StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
                Phosphor::SpeakerX(Weight::Regular),
            ),
        };
        Some(
            IconGlyph::from(icon.with_weight(state.activity.weight())).view(
                self.slot_context.config.theme.font.icon_size_px,
                glyph_color(state, self.opacity, self.slot_backdrop()),
            ),
        )
    }

    fn indicator_line<'view>(&self) -> Element<'view, WindowListInteraction> {
        let severity = match self.urgency_marking() {
            UrgencyMarking::Line => 1.0,
            UrgencyMarking::Tile | UrgencyMarking::Unmarked => 0.0,
        };
        activity_line(
            Axis::Horizontal,
            danger_color,
            severity * self.opacity,
            self.slot_context
                .config
                .theme
                .line_widths
                .sliders_progress_and_markers,
        )
    }

    fn progress_ticks<'view>(&self) -> Option<Element<'view, WindowListInteraction>> {
        let LauncherProgress::Shown(fraction) = self.extras.progress else {
            return None;
        };
        let thickness = self
            .slot_context
            .config
            .theme
            .line_widths
            .sliders_progress_and_markers;
        let opacity = self.opacity;
        Some(
            progress_bar(0.0..=1.0, fraction)
                .girth(thickness)
                .style(move |theme| progress_bar::Style {
                    background: background_strong_color(theme).scale_alpha(opacity).into(),
                    bar: warning_color(theme).scale_alpha(opacity).into(),
                    border: pill_corners(thickness),
                })
                .into(),
        )
    }

    fn count_badge<'view>(&self) -> Option<Element<'view, WindowListInteraction>> {
        let config = self.slot_context.config;
        let LauncherCount::Shown(count) = self.extras.count else {
            return None;
        };
        if count <= 0 {
            return None;
        }
        let label = if count > 99 {
            "99+".to_owned()
        } else {
            count.to_string()
        };
        let size = config.theme.font.text_size_px;
        let opacity = self.opacity;
        let badge = container(
            text(label)
                .size(size)
                .font(resolved_font_faces(&config.theme.font).regular)
                .style(move |theme| text::Style {
                    color: Some(background_color(theme).scale_alpha(opacity)),
                }),
        )
        .padding([0.0, config.theme.spacing.item_gap])
        .style(move |theme| {
            container::Style::default()
                .background(danger_color(theme).scale_alpha(opacity))
                .border(pill_corners(size))
        });
        Some(right(badge).into())
    }

    fn badged_icon<'view>(
        &self,
        icons: WindowAssets<'view>,
    ) -> Option<Element<'view, WindowListInteraction>> {
        let badge = self.count_badge();
        if self.group_icon_placement() == Some(GroupIconPlacement::OnHeading) && badge.is_none() {
            return None;
        }
        let icon = self.slot_icon(icons);
        Some(match badge {
            Some(badge) => stack([icon, badge]).into(),
            None => icon,
        })
    }

    fn group_icon_placement(&self) -> Option<GroupIconPlacement> {
        match self.presentation {
            WindowSlotPresentation::InKeyedGroup => {
                self.window_entry.group_key().map(GroupIconPlacement::from)
            }
            WindowSlotPresentation::Flat | WindowSlotPresentation::OutsideKeyedGroups => None,
        }
    }

    pub(super) fn slot_icon<'view>(
        &self,
        icons: WindowAssets<'view>,
    ) -> Element<'view, WindowListInteraction> {
        let Some(ProgramIcon::Brand(brand)) = self
            .window_entry
            .caption
            .program_name()
            .and_then(program_icon)
        else {
            return self.resolved_icon(icons);
        };
        view_simple_icon(
            brand,
            self.slot_context.config.theme.font.icon_size_px,
            glyph_color(StatusLook::default(), self.opacity, self.slot_backdrop()),
        )
    }

    fn resolved_icon<'view>(
        &self,
        icons: WindowAssets<'view>,
    ) -> Element<'view, WindowListInteraction> {
        window_icon(
            icons.favicons,
            &self.window_entry.caption,
            icons.icon_for(self.window_entry),
            self.slot_context.config.theme.font.icon_size_px,
            self.slot_context.config,
        )
    }
}
