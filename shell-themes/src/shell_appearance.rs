use sottomano_compositor_model::compositor_styling_model::{EdgeShadowShape, EdgeShadowVisibility};

use crate::layer_appearance::{LayerAppearance, ShellLayer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelGroupFraming {
    Joined,
    Disconnected,
}

impl PanelGroupFraming {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            PanelGroupFraming::Joined => PanelGroupFraming::Disconnected,
            PanelGroupFraming::Disconnected => PanelGroupFraming::Joined,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelFraming {
    pub group_framing: PanelGroupFraming,
    pub float_offset_px: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PanelContrast {
    #[default]
    Regular,
    Inverted,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelsAppearance {
    pub look: LayerAppearance,
    pub framing: PanelFraming,
    pub contrast: PanelContrast,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScreenEdgeShadow {
    pub visibility: EdgeShadowVisibility,
    pub shape: EdgeShadowShape,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShellAppearance {
    pub panels: PanelsAppearance,
    pub sidebar: LayerAppearance,
    pub notifications: LayerAppearance,
    pub tooltips: LayerAppearance,
    pub menus: LayerAppearance,
    pub screen_edge_shadow: ScreenEdgeShadow,
}

impl ShellAppearance {
    #[must_use]
    pub fn layer(&self, shell_layer: ShellLayer) -> LayerAppearance {
        match shell_layer {
            ShellLayer::Panels => self.panels.look,
            ShellLayer::Sidebar => self.sidebar,
            ShellLayer::Notifications => self.notifications,
            ShellLayer::Tooltips => self.tooltips,
            ShellLayer::Menus => self.menus,
        }
    }
}
