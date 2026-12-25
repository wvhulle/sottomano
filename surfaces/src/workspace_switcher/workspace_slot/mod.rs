use corredo::{
    drag_reorder::{HoverReorder, draggable_slot},
    gauges::activity_line,
    orientation::Axis,
    popovers::NestedMenuOpenTrigger,
    theming::{
        background_strong_color, danger_color, pill_corners, primary_color, primary_weak_color,
        secondary_text_color, text_color,
    },
    transitions::{eased_animation, reveal, transition},
};
use iced::{
    Alignment, Animation, Border, Color, Element, Length, Theme,
    animation::Easing,
    border::Radius,
    widget::{Space, Text, column, container, progress_bar, row, text},
};
use sottomano_compositor_model::compositor_window_facts::{
    Urgency, WorkspaceActivity, WorkspaceName,
};
use sottomano_system_readings::desktop_windows_apps::workspace_window_snapshot;
use sottomano_toml_config::screen_edges::Position;

use super::{WorkspacesMessage, dragged, sidebar_column::SidebarForm};
mod window_markers;

use window_markers::window_marker_track;

use crate::{
    desktop_panels::{
        panel_screen_edge::panel_edge,
        panel_slot::PanelSlot,
        panel_slot_drag::{
            PanelSlotContext, SlotClick, SlotPress, WindowArrival, window_arrival_on,
        },
        pointer_drag::{DragActivity, DraggedPanelSlot},
    },
    hover_cards::{HoverTarget, hoverable},
    shell_theme::themed_text::panel_text,
};

#[derive(Debug, Clone, Copy)]
enum SlotTone {
    Regular,
    Dragged,
}

impl SlotTone {
    fn tint(self, regular: fn(&Theme) -> Color) -> fn(&Theme) -> Color {
        match self {
            SlotTone::Regular => regular,
            SlotTone::Dragged => background_strong_color,
        }
    }
}

fn tinted_text(color: impl Fn(&Theme) -> Color + Copy + 'static) -> impl Fn(&Theme) -> text::Style {
    move |theme| text::Style {
        color: Some(color(theme)),
    }
}

pub(super) fn workspace_slot_key(
    workspace: &workspace_window_snapshot::WorkspaceIndicator,
) -> DraggedPanelSlot {
    DraggedPanelSlot::Workspace(workspace.id)
}

pub(super) fn active_workspace_key(
    order: &[&workspace_window_snapshot::WorkspaceIndicator],
) -> Option<DraggedPanelSlot> {
    order
        .iter()
        .find(|workspace| workspace.activity != WorkspaceActivity::Inactive)
        .map(|workspace| workspace_slot_key(workspace))
}

pub(super) fn active_highlight_color(
    order: &[&workspace_window_snapshot::WorkspaceIndicator],
) -> fn(&Theme) -> Color {
    if order.iter().any(|workspace| {
        workspace.activity != WorkspaceActivity::Inactive && workspace.urgency == Urgency::Urgent
    }) {
        danger_color
    } else {
        primary_color
    }
}

pub(super) struct WorkspaceSlot<'snapshot> {
    workspace: &'snapshot workspace_window_snapshot::WorkspaceIndicator,
    compositor: &'snapshot workspace_window_snapshot::Snapshot,
    tone: SlotTone,
    position_in_panel: usize,
    slot_context: PanelSlotContext<'snapshot>,
}

impl<'snapshot> WorkspaceSlot<'snapshot> {
    pub(super) fn new(
        workspace: &'snapshot workspace_window_snapshot::WorkspaceIndicator,
        compositor: &'snapshot workspace_window_snapshot::Snapshot,
        position_in_panel: usize,
        slot_context: PanelSlotContext<'snapshot>,
    ) -> Self {
        let slot_key = workspace_slot_key(workspace);
        let tone = match slot_context.drag.drag {
            DragActivity::Dragging(active_drag) if active_drag.item == slot_key => {
                SlotTone::Dragged
            }
            DragActivity::Dragging(_) | DragActivity::Idle => SlotTone::Regular,
        };
        Self {
            workspace,
            compositor,
            tone,
            position_in_panel,
            slot_context,
        }
    }

    pub(super) fn ghost(
        workspace: &'snapshot workspace_window_snapshot::WorkspaceIndicator,
        compositor: &'snapshot workspace_window_snapshot::Snapshot,
        slot_context: PanelSlotContext<'snapshot>,
    ) -> Self {
        Self {
            tone: SlotTone::Regular,
            ..Self::new(workspace, compositor, 0, slot_context)
        }
    }

    pub(super) fn key(&self) -> DraggedPanelSlot {
        workspace_slot_key(self.workspace)
    }

    fn given_name(&self) -> Option<&str> {
        match &self.workspace.name {
            WorkspaceName::Named(name) if !name.is_empty() => Some(name),
            WorkspaceName::Named(_) | WorkspaceName::Unnamed => None,
        }
    }

    fn display_name(&self) -> String {
        self.given_name()
            .map_or_else(|| self.workspace.idx.to_string(), str::to_string)
    }

    fn superscript<'view>(&self) -> Text<'view> {
        let font = &self.slot_context.config.theme.font;
        panel_text(font, self.workspace.idx.to_string())
            .size(font.small_text_size_px)
            .style(tinted_text(self.tone.tint(secondary_text_color)))
    }

    pub(super) fn label<'view>(&self) -> Element<'view, WorkspacesMessage> {
        let name = panel_text(&self.slot_context.config.theme.font, self.display_name())
            .style(tinted_text(self.tone.tint(text_color)));
        if self.given_name().is_none() {
            return name.into();
        }
        row![self.superscript(), name]
            .align_y(Alignment::Start)
            .into()
    }

    fn revealing_label_over_markers<'view>(
        &self,
        sidebar_form: SidebarForm,
    ) -> Element<'view, WorkspacesMessage> {
        let config = self.slot_context.config;
        let font = config.theme.font.clone();
        let marker_spans = self.window_marker_spans();
        let marker_thickness = config.theme.line_widths.sliders_progress_and_markers;
        let tone = self.tone;
        let index = self.workspace.idx.to_string();
        let given_name = self.given_name().map(str::to_owned);
        let named = sidebar_form == SidebarForm::Named;
        let morph_duration = config.theme.transition_duration;
        transition(
            named,
            move || eased_animation(named, morph_duration).easing(Easing::EaseInOutCubic),
            move |animation: &Animation<bool>, now| -> Element<'view, WorkspacesMessage> {
                let fraction = animation.interpolate(0.0, 1.0, now);
                let markers = window_marker_track(
                    &marker_spans,
                    marker_thickness,
                    fraction,
                    Axis::Horizontal,
                )
                .view();
                let label_over_markers = |label: Element<'view, WorkspacesMessage>| {
                    column![label, markers]
                        .width(Length::Shrink)
                        .align_x(Alignment::End)
                        .into()
                };
                let index_text = panel_text(&font, index.clone());
                let Some(name) = &given_name else {
                    return label_over_markers(
                        index_text.style(tinted_text(tone.tint(text_color))).into(),
                    );
                };
                let index_tone = if fraction > 0.0 {
                    secondary_text_color
                } else {
                    text_color
                };
                let index_part = index_text
                    .size(
                        font.text_size_px
                            + (font.small_text_size_px - font.text_size_px) * fraction,
                    )
                    .style(tinted_text(tone.tint(index_tone)));
                let name_text =
                    panel_text(&font, name.clone()).style(tinted_text(tone.tint(text_color)));
                label_over_markers(
                    row![index_part]
                        .push(reveal(name_text, fraction, Axis::Horizontal))
                        .align_y(Alignment::Start)
                        .into(),
                )
            },
        )
        .into()
    }

    fn drop_tint(&self, highlight_radius: Radius) -> impl Fn(&Theme) -> container::Style + 'static {
        let window_arrival = window_arrival_on(&self.slot_context.drag, self.workspace.id);
        move |theme| match window_arrival {
            WindowArrival::Awaited { .. } => container::background(primary_weak_color(theme))
                .border(Border {
                    radius: highlight_radius,
                    ..Border::default()
                }),
            WindowArrival::NotAwaited => container::Style::default(),
        }
    }

    fn edge_line<'view>(&self) -> Element<'view, WorkspacesMessage> {
        let PanelSlotContext {
            config,
            edge,
            drag,
            clock,
            ..
        } = self.slot_context;
        let Some(charge) = drag.hover_charge(
            self.key(),
            config.desktop_panels.slot_drag.spring_load_delay,
            clock.instant,
        ) else {
            return self.urgency_line();
        };
        let thickness = config.theme.line_widths.sliders_progress_and_markers;
        let charge_bar = progress_bar(0.0..=1.0, charge)
            .girth(thickness)
            .style(move |theme| progress_bar::Style {
                background: primary_weak_color(theme).into(),
                bar: primary_color(theme).into(),
                border: pill_corners(thickness),
            });
        if edge == Position::Left {
            charge_bar.vertical().into()
        } else {
            charge_bar.into()
        }
    }

    fn urgency_line<'view>(&self) -> Element<'view, WorkspacesMessage> {
        let opacity = match self.workspace.urgency {
            Urgency::Urgent => 1.0,
            Urgency::NotUrgent => 0.0,
        };
        activity_line(
            panel_edge(self.slot_context.edge).running_axis(),
            self.tone.tint(danger_color),
            opacity,
            self.slot_context
                .config
                .theme
                .line_widths
                .sliders_progress_and_markers,
        )
    }

    fn hit_area<'view>(
        &self,
        content: Element<'view, WorkspacesMessage>,
    ) -> Element<'view, WorkspacesMessage> {
        let press = SlotPress {
            item: self.key(),
            position: self.position_in_panel,
            click: SlotClick::Workspace {
                id: self.workspace.id,
                activity: self.workspace.activity,
            },
        };
        draggable_slot(
            content,
            press,
            HoverReorder::ReordersOnHover,
            panel_edge(self.slot_context.edge).running_axis(),
            &self.slot_context.drag,
            dragged,
        )
        .into()
    }

    pub(super) fn inline_view<'view>(&self) -> Element<'view, WorkspacesMessage> {
        let PanelSlotContext { config, edge, .. } = self.slot_context;
        let panel_slot = PanelSlot::new(
            self.label(),
            self.edge_line(),
            config.theme.line_widths.sliders_progress_and_markers,
        )
        .ticks(self.window_markers(edge).view())
        .padded_along_panel(config.theme.spacing.item_gap)
        .hovered(
            edge,
            NestedMenuOpenTrigger::Hover,
            HoverTarget::Workspace(self.workspace.id),
            WorkspacesMessage::HoverCard,
        );
        self.hit_area(
            container(panel_slot)
                .style(self.drop_tint(Radius::default()))
                .into(),
        )
    }

    pub(super) fn sidebar_view<'view>(
        &self,
        highlight_radius: Radius,
        sidebar_form: SidebarForm,
    ) -> Element<'view, WorkspacesMessage> {
        let config = self.slot_context.config;
        let label_over_markers = self.revealing_label_over_markers(sidebar_form);
        let label_with_edge = row![
            Space::new().width(config.theme.line_widths.sliders_progress_and_markers),
            label_over_markers,
            self.edge_line(),
        ]
        .spacing(config.theme.spacing.item_gap)
        .height(config.desktop_panels.height)
        .align_y(Alignment::Center);
        self.hit_area(
            self.hovered(
                container(label_with_edge)
                    .align_right(Length::Fill)
                    .style(self.drop_tint(highlight_radius))
                    .into(),
            ),
        )
    }

    fn hovered<'view>(
        &self,
        content: Element<'view, WorkspacesMessage>,
    ) -> Element<'view, WorkspacesMessage> {
        hoverable(
            NestedMenuOpenTrigger::Hover,
            content,
            HoverTarget::Workspace(self.workspace.id),
            WorkspacesMessage::HoverCard,
        )
    }
}
