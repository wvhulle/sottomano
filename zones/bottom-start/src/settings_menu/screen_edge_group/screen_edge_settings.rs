use iced::Task;
use sottomano_compositor_model::compositor_styling_model::{EdgeShadowLook, EdgeShadowTint};
use sottomano_panel_nodes::edge_layer_behaviour::EdgeLayerBehaviours;
use sottomano_shell_themes::shell_appearance::{PanelContrast, ScreenEdgeShadow};
use sottomano_toml_config::theme::palette::Palette;

use super::{ScreenEdgeMessage, edge_shadow_controls::EdgeShadowControls, sqlite_edge_layers};

#[derive(Default)]
pub struct ScreenEdgeSettings {
    pub shadow_controls: EdgeShadowControls,
    pub edge_layers: EdgeLayerBehaviours,
}

impl ScreenEdgeSettings {
    pub fn load() -> Task<ScreenEdgeMessage> {
        Task::perform(
            sqlite_edge_layers::load(),
            ScreenEdgeMessage::EdgeLayersLoaded,
        )
    }

    #[must_use]
    pub fn edge_shadow_look(&self, palette: &Palette, contrast: PanelContrast) -> EdgeShadowLook {
        let shadow_color = match contrast {
            PanelContrast::Regular => palette.background,
            PanelContrast::Inverted => palette.text,
        }
        .to_rgba8();
        EdgeShadowLook {
            visibility: self.shadow_controls.visibility(),
            shape: self.shadow_controls.shape(),
            tint: EdgeShadowTint {
                red: shadow_color.r,
                green: shadow_color.g,
                blue: shadow_color.b,
            },
        }
    }

    #[must_use]
    pub fn screen_edge_shadow(&self) -> ScreenEdgeShadow {
        ScreenEdgeShadow {
            visibility: self.shadow_controls.visibility(),
            shape: self.shadow_controls.shape(),
        }
    }

    pub fn close_sliders(&mut self) {
        self.shadow_controls.opacity.close();
        self.shadow_controls.reach_px.close();
    }
}
