use corredo::popovers::NestedMenuOpenTrigger;
pub mod empty_workspace_folding;
pub mod inline_strip;
pub mod sidebar_column;
pub mod switcher_state;
pub mod workspace_hover_card;
pub mod workspace_preview;
mod workspace_slot;

use corredo::{panel_button::panel_button, theming::secondary_text_color};
use iced::{Element, widget::text};
use sottomano_system_readings::desktop_windows_apps::{
    configured_workspace_order::{ConfiguredOrderStatus, ConfiguredWorkspaces},
    workspace_window_snapshot,
};
use sottomano_toml_config::{Config, screen_edges::Position};

use self::{
    empty_workspace_folding::{
        EmptyWorkspaceFolding, EmptyWorkspaceReveal, EmptyWorkspaces, WorkspaceUsage,
        workspace_usage,
    },
    workspace_slot::WorkspaceSlot,
};
use crate::{
    desktop_panels::{
        panel_frame::panel_frame,
        panel_screen_edge::panel_edge,
        panel_slot::dragged_slot_content,
        panel_slot_drag::{DragMessage, PanelSlotContext, SlotDragEvent},
        pointer_drag::DraggedPanelSlot,
    },
    glyph_icons::{icon_glyph::IconGlyph, phosphor::Phosphor},
    hover_cards::{HoverCardMessage, HoverTarget, MouseGesture, PressAction, hoverable},
    shell_theme::{
        indicator_state::Activity,
        themed_text::{panel_text, resolved_font_faces},
    },
};

#[derive(Debug, Clone)]
pub enum WorkspacesMessage {
    HoverCard(HoverCardMessage),
    Drag(DragMessage),
    RestoreOrder { output: String },
    ToggleEmptyWorkspaces,
    Focus(u64),
}

fn focused_by_wheel(slot: DraggedPanelSlot) -> WorkspacesMessage {
    match slot {
        DraggedPanelSlot::Workspace(workspace_id)
        | DraggedPanelSlot::Window {
            workspace: workspace_id,
            ..
        } => WorkspacesMessage::Focus(workspace_id),
    }
}

fn empty_workspaces_toggle<'view>(
    compositor: &workspace_window_snapshot::Snapshot,
    output: &str,
    folding: &EmptyWorkspaceFolding,
    config: &Config,
    edge: Position,
) -> Option<Element<'view, WorkspacesMessage>> {
    if folding.mode == EmptyWorkspaces::Shown {
        return None;
    }
    let unused_count = compositor
        .workspaces_for_output(output)
        .iter()
        .filter(|workspace| workspace_usage(compositor, workspace) == WorkspaceUsage::Unused)
        .count();
    if unused_count == 0 {
        return None;
    }
    let font = &config.theme.font;
    let bold_face = resolved_font_faces(font).bold;
    let face = |activity: Activity| -> Element<'view, WorkspacesMessage> {
        match folding.reveal {
            EmptyWorkspaceReveal::TemporarilyRevealed => {
                IconGlyph::from(Phosphor::CaretUp(activity.weight()))
                    .view(font.icon_size_px, secondary_text_color)
            }
            EmptyWorkspaceReveal::Hidden => {
                let count_label =
                    panel_text(font, format!("+{unused_count}")).style(|theme| text::Style {
                        color: Some(secondary_text_color(theme)),
                    });
                match activity {
                    Activity::Engaged => count_label.font(bold_face).into(),
                    Activity::Off | Activity::Pending | Activity::On => count_label.into(),
                }
            }
        }
    };
    Some(glyph_slot(
        face(Activity::On),
        face(Activity::Engaged),
        WorkspacesMessage::ToggleEmptyWorkspaces,
        HoverTarget::WorkspaceFolding,
        edge,
    ))
}

fn glyph_slot<'view>(
    at_rest: Element<'view, WorkspacesMessage>,
    engaged: Element<'view, WorkspacesMessage>,
    press: WorkspacesMessage,
    target: HoverTarget,
    edge: Position,
) -> Element<'view, WorkspacesMessage> {
    hoverable(
        NestedMenuOpenTrigger::Hover,
        panel_button(at_rest, engaged, panel_edge(edge))
            .on_press(press)
            .into(),
        target,
        WorkspacesMessage::HoverCard,
    )
}

#[must_use]
pub fn drag_ghost<'view>(
    compositor: &workspace_window_snapshot::Snapshot,
    output: &str,
    workspace_id: u64,
    slot_context: PanelSlotContext<'_>,
) -> Option<Element<'view, WorkspacesMessage>> {
    let PanelSlotContext { config, drag, .. } = slot_context;
    let workspace = compositor
        .workspaces_for_output(output)
        .iter()
        .find(|workspace| workspace.id == workspace_id)?;
    Some(
        panel_frame(
            dragged_slot_content(
                WorkspaceSlot::ghost(workspace, compositor, slot_context).label(),
                config,
            ),
            drag.ghost_frame,
        )
        .into(),
    )
}

fn dragged(event: SlotDragEvent) -> WorkspacesMessage {
    WorkspacesMessage::Drag(DragMessage::Pointer(event))
}

#[must_use]
pub fn workspace_order_press_actions() -> Vec<PressAction> {
    vec![PressAction::new(
        MouseGesture::LeftClick,
        "restore the order from the compositor's config",
    )]
}

fn order_restore<'view>(
    configured: Option<&ConfiguredWorkspaces>,
    workspaces: &[workspace_window_snapshot::WorkspaceIndicator],
    output: &str,
    config: &Config,
    edge: Position,
) -> Option<Element<'view, WorkspacesMessage>> {
    configured.filter(|configured| {
        configured.order_status_on(workspaces) == ConfiguredOrderStatus::Diverged
    })?;
    let restore_glyph = |activity: Activity| -> Element<'view, WorkspacesMessage> {
        IconGlyph::from(Phosphor::ArrowCounterClockwise(activity.weight()))
            .view(config.theme.font.icon_size_px, secondary_text_color)
    };
    Some(glyph_slot(
        restore_glyph(Activity::On),
        restore_glyph(Activity::Engaged),
        WorkspacesMessage::RestoreOrder {
            output: output.to_owned(),
        },
        HoverTarget::WorkspaceOrder,
        edge,
    ))
}
