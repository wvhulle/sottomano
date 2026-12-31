use iced::Task;
use sottomano_compositor_model::compositor_styling_model::{EdgeShadowLook, EdgeShadowTint};
use sottomano_panel_nodes::edge_layer_behaviour::EdgeLayerBehaviours;
use sottomano_shell_themes::shell_appearance::ScreenEdgeShadow;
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
    pub fn edge_shadow_look(&self, palette: &Palette) -> EdgeShadowLook {
        let darker_color =
            if palette.text.relative_luminance() < palette.background.relative_luminance() {
                palette.text
            } else {
                palette.background
            };
        let shadow_color = darker_color.to_rgba8();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edge_shadow_takes_the_darker_of_text_and_background() {
        let dark_palette = Palette::default();
        let light_palette = Palette {
            background: dark_palette.text,
            text: dark_palette.background,
            ..dark_palette.clone()
        };
        let darkest_color = dark_palette.background.to_rgba8();
        let expected_tint = EdgeShadowTint {
            red: darkest_color.r,
            green: darkest_color.g,
            blue: darkest_color.b,
        };
        let screen_edge = ScreenEdgeSettings::default();
        assert_eq!(
            screen_edge.edge_shadow_look(&dark_palette).tint,
            expected_tint
        );
        assert_eq!(
            screen_edge.edge_shadow_look(&light_palette).tint,
            expected_tint
        );
    }
}
