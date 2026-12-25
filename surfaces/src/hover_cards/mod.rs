use sottomano_compositor_model::compositor_ids::{WindowId, WorkspaceId};

use crate::hover_cards::hover_card_body::shown_hover_card::AlertWatch;
pub mod anchored_popup;
pub mod core_grid;
pub mod hardware_identity_sections;
pub mod hover_area;
pub mod hover_card_body;
pub mod hover_card_content;
pub mod hover_card_surfaces;
pub mod hover_card_transition;
pub mod hover_source_value;
pub mod input_report_sections;
pub mod keyed_record_table;
pub mod laid_out_anchors;
pub mod latest_source_value;
pub mod menu_key_hints;
pub mod value_cells;
pub mod vendor_logo;
use std::borrow::Cow;

use iced::{Rectangle, window::Id};
use sottomano_system_commands::desktop_notifications::alert_sound_policy::SoundChoice;
use sottomano_toml_config::screen_edges::Position;

pub use crate::hover_cards::{
    hover_area::hoverable,
    hover_card_surfaces::HoverCardHost,
    laid_out_anchors::{AnchorVisibility, WidgetAnchor},
};
use crate::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
    menu_handles::{
        menu_pins::{GroupMenuPin, PanelPin},
        node_key::NodeKey,
    },
    window_list::OutputWindowsInteraction,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IndicatorKey {
    pub group: IndicatorGroupIdentity,
    pub name: Cow<'static, str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum HoverTarget {
    Node(NodeKey),
    PinnedOnPanel(Box<PanelPin>),
    Window(WindowId),
    Workspace(WorkspaceId),
    WorkspaceOrder,
    WorkspaceFolding,
}

impl From<IndicatorKey> for HoverTarget {
    fn from(indicator_key: IndicatorKey) -> Self {
        HoverTarget::Node(NodeKey::Row(indicator_key))
    }
}

impl From<NodeKey> for HoverTarget {
    fn from(node: NodeKey) -> Self {
        HoverTarget::Node(node)
    }
}

impl HoverTarget {
    #[must_use]
    pub fn node_key(&self) -> Option<NodeKey> {
        match self {
            HoverTarget::Node(node) => Some(node.clone()),
            HoverTarget::PinnedOnPanel(panel_pin) => Some(match &panel_pin.entry {
                GroupMenuPin::Item(indicator_key) => NodeKey::Row(indicator_key.clone()),
                GroupMenuPin::Group(group_identity) => NodeKey::Group(group_identity.clone()),
            }),
            HoverTarget::Window(_)
            | HoverTarget::Workspace(_)
            | HoverTarget::WorkspaceOrder
            | HoverTarget::WorkspaceFolding => None,
        }
    }

    #[must_use]
    pub fn indicator_key(&self) -> Option<&IndicatorKey> {
        match self {
            HoverTarget::Node(node) => match node {
                NodeKey::Row(indicator_key) => Some(indicator_key),
                NodeKey::Menu(_)
                | NodeKey::Group(_)
                | NodeKey::Section { .. }
                | NodeKey::MenuItem(_)
                | NodeKey::LauncherSubmenu(_) => None,
            },
            HoverTarget::PinnedOnPanel(panel_pin) => match &panel_pin.entry {
                GroupMenuPin::Item(indicator_key) => Some(indicator_key),
                GroupMenuPin::Group(_) => None,
            },
            HoverTarget::Window(_)
            | HoverTarget::Workspace(_)
            | HoverTarget::WorkspaceOrder
            | HoverTarget::WorkspaceFolding => None,
        }
    }

    #[must_use]
    pub fn headline_group(&self) -> Option<&IndicatorGroupIdentity> {
        match self {
            HoverTarget::Node(node) => match node {
                NodeKey::Group(group_identity) => Some(group_identity),
                NodeKey::Menu(_)
                | NodeKey::Row(_)
                | NodeKey::Section { .. }
                | NodeKey::MenuItem(_)
                | NodeKey::LauncherSubmenu(_) => None,
            },
            HoverTarget::PinnedOnPanel(panel_pin) => match &panel_pin.entry {
                GroupMenuPin::Group(group_identity) => Some(group_identity),
                GroupMenuPin::Item(_) => None,
            },
            HoverTarget::Window(_)
            | HoverTarget::Workspace(_)
            | HoverTarget::WorkspaceOrder
            | HoverTarget::WorkspaceFolding => None,
        }
    }
}

pub use corredo::press_actions::{Gesture, MouseGesture, PressAction};

impl From<MouseGesture> for IconGlyph {
    fn from(gesture: MouseGesture) -> Self {
        IconGlyph::Phosphor(match gesture {
            MouseGesture::LeftClick => Phosphor::MouseLeftClick(Weight::Regular),
            MouseGesture::MiddleClick => Phosphor::MouseMiddleClick(Weight::Regular),
            MouseGesture::RightClick => Phosphor::MouseRightClick(Weight::Regular),
            MouseGesture::Scroll => Phosphor::MouseScroll(Weight::Regular),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PinnedBreadcrumb {
    pub group_title: NodeName,
    pub pin: Box<PanelPin>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum PanelPinOrigin {
    #[default]
    Unpinned,
    Pinned(Box<PanelPin>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PointerPresence {
    PointedAt,
    #[default]
    NotPointedAt,
}

#[derive(Debug, Clone)]
pub enum AnchorEvent {
    LaidOut(WidgetAnchor),
    Entered {
        target: HoverTarget,
    },
    HandlePointed {
        target: HoverTarget,
        pointing: PointerPresence,
    },
    HandlePressed {
        target: HoverTarget,
    },
}

#[derive(Debug, Clone)]
pub enum HoverCardMessage {
    Anchor(AnchorEvent),
    OnSurface {
        surface: Id,
        position: Position,
        event: Box<AnchorEvent>,
    },
    ToastCardsLaidOut {
        output: String,
        toast_cards: Vec<Rectangle>,
    },
    Exit {
        target: HoverTarget,
    },
    EnterPopup(PopupKind),
    ExitPopup(PopupKind),
    DismissHeldOpen,
    SwitchIntentElapsed(PopupKind),
    MorphSettled(PopupKind),
    ShownWidgetDropped(PopupKind),
    ConfirmShownWidgetDropped(PopupKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupKind {
    Tooltip,
    Menu,
}

#[derive(Debug, Clone)]
pub enum PopupMessage {
    HoverCard(HoverCardMessage),
    CopyText(String),
    OpenUrl(String),
    FocusWindow(WindowId),
    RefreshHoveredIndicator,
    OutputWindows(OutputWindowsInteraction),
    ReleaseFromPanel(PanelPin),
    ToggleAlertWatch {
        indicator: IndicatorKey,
        current: AlertWatch,
    },
    TogglePanelPin(IndicatorKey),
    PreviewSound(SoundChoice),
}
