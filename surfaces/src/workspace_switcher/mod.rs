use corredo::{engagement::Engagement, popovers::NestedMenuOpenTrigger};
use sottomano_compositor_model::compositor_ids::WorkspaceId;
use sottomano_toml_config::severity::Severity;

use crate::{
    shell_theme::engaged_looks::{glyph_looks, label_looks},
    workspace_switcher::switcher_state::ConfiguredWorkspaceOrder,
};
pub mod captured_window_images;
pub mod empty_workspace_folding;
pub mod inline_strip;
pub mod sidebar_column;
pub mod switcher_state;
pub mod workspace_hover_card;
pub mod workspace_preview;
mod workspace_slot;

use corredo::panel_button::panel_button;
use iced::Element;
use sottomano_system_readings::desktop_windows_apps::{
    configured_workspace_order::ConfiguredOrderStatus, workspace_window_snapshot,
};
use sottomano_toml_config::{Config, screen_edges::Position, theme::font::ResolvedFont};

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
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{Gesture, HoverCardMessage, HoverTarget, MouseGesture, PressAction, hoverable},
    shell_theme::status_look::StatusLook,
};

#[derive(Debug, Clone)]
pub enum WorkspacesMessage {
    HoverCard(HoverCardMessage),
    Drag(DragMessage),
    RestoreOrder { output: String },
    ToggleEmptyWorkspaces,
    Focus(WorkspaceId),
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
    let quiet_look = StatusLook {
        severity: Severity::Quiet,
        ..StatusLook::default()
    };
    let caret_looks = glyph_looks(
        Phosphor::CaretUp(Weight::Regular).into(),
        quiet_look,
        font.icon_size_px,
    );
    let superscript_sized_font = ResolvedFont {
        text_size_px: font.small_text_size_px,
        ..font.clone()
    };
    let count_looks = label_looks(
        format!("+{unused_count}"),
        &superscript_sized_font,
        quiet_look,
    );
    let reveal = folding.reveal;
    Some(glyph_slot(
        move |engagement| match reveal {
            EmptyWorkspaceReveal::TemporarilyRevealed => caret_looks(engagement),
            EmptyWorkspaceReveal::Hidden => count_looks(engagement),
        },
        folding.toggle_gesture().handler,
        HoverTarget::WorkspaceFolding,
        edge,
    ))
}

fn glyph_slot<'view>(
    looks: impl Fn(Engagement) -> Element<'view, WorkspacesMessage>,
    press: WorkspacesMessage,
    target: HoverTarget,
    edge: Position,
) -> Element<'view, WorkspacesMessage> {
    hoverable(
        NestedMenuOpenTrigger::Hover,
        panel_button(looks, panel_edge(edge)).on_press(press).into(),
        target,
        WorkspacesMessage::HoverCard,
    )
}

#[must_use]
pub fn drag_ghost<'view>(
    compositor: &workspace_window_snapshot::Snapshot,
    output: &str,
    workspace_id: WorkspaceId,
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
            config.theme.line_widths.outlines_and_dividers,
        )
        .into(),
    )
}

fn dragged(event: SlotDragEvent) -> WorkspacesMessage {
    WorkspacesMessage::Drag(DragMessage::Pointer(event))
}

fn restore_order_on(output: String) -> WorkspacesMessage {
    WorkspacesMessage::RestoreOrder { output }
}

fn workspace_order_gesture() -> Gesture<fn(String) -> WorkspacesMessage> {
    Gesture::new(
        MouseGesture::LeftClick,
        "restore the order from the compositor's config",
        restore_order_on,
    )
}

#[must_use]
pub fn workspace_order_press_actions() -> Vec<PressAction> {
    vec![PressAction::from(&workspace_order_gesture())]
}

fn order_restore<'view>(
    configured_order: &ConfiguredWorkspaceOrder,
    workspaces: &[workspace_window_snapshot::WorkspaceIndicator],
    output: &str,
    config: &Config,
    edge: Position,
) -> Option<Element<'view, WorkspacesMessage>> {
    let ConfiguredWorkspaceOrder::Read(configured) = configured_order else {
        return None;
    };
    if configured.order_status_on(workspaces) != ConfiguredOrderStatus::Diverged {
        return None;
    }
    Some(glyph_slot(
        glyph_looks(
            Phosphor::ArrowCounterClockwise(Weight::Regular).into(),
            StatusLook {
                severity: Severity::Quiet,
                ..StatusLook::default()
            },
            config.theme.font.icon_size_px,
        ),
        (workspace_order_gesture().handler)(output.to_owned()),
        HoverTarget::WorkspaceOrder,
        edge,
    ))
}
