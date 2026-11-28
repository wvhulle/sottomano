use std::f32::consts::{FRAC_PI_2, PI, SQRT_2};

use iced::{
    Background, Color, Element, Gradient, Length, Radians, Task,
    gradient::Linear,
    widget::{Space, container},
    window::Id,
};
use iced_exwlshell::reexport::{Anchor, Layer, LayerSize, Margin, NewLayerShellSettings};
use sottomano_compositor_model::compositor_styling_model::{
    EdgeShadowGeometry, EdgeShadowLook, EdgeShadowRendering, EdgeShadowShape, EdgeShadowVisibility,
    StyledSurface,
};
use sottomano_toml_config::screen_edges::Position;
use sottomano_widgets::layer_surfaces::base_settings;

use crate::{desktop_shell::DesktopShell, shell_message::Message};

const FALLOFF_GRADIENT_STOP_COUNT: usize = 12;

fn gaussian_sigma_px(geometry: EdgeShadowGeometry) -> f32 {
    geometry.softness_px / 2.0
}

fn falloff_reach_px(shape: EdgeShadowShape) -> u32 {
    shape.reach_px.round() as u32
}

fn edge_shadow_alpha_at(geometry: EdgeShadowGeometry, distance_from_screen_edge_px: f32) -> f32 {
    let peak_alpha = f32::from(geometry.alpha) / f32::from(u8::MAX);
    let normalized_distance = (distance_from_screen_edge_px - geometry.spread_px)
        / (gaussian_sigma_px(geometry) * SQRT_2);
    peak_alpha * 0.5 * libm::erfcf(normalized_distance)
}

fn falloff_away_from_edge(position: Position) -> Radians {
    match position {
        Position::Top => Radians(PI),
        Position::Bottom => Radians(0.0),
        Position::Left => Radians(FRAC_PI_2),
    }
}

pub(crate) fn panel_edge_anchor(position: Position) -> Anchor {
    match position {
        Position::Top => Anchor::Top | Anchor::Left | Anchor::Right,
        Position::Bottom => Anchor::Bottom | Anchor::Left | Anchor::Right,
        Position::Left => Anchor::Left | Anchor::Top | Anchor::Bottom,
    }
}

pub(crate) fn panel_edge_strip_size(position: Position, thickness: u32) -> LayerSize {
    match position {
        Position::Top | Position::Bottom => LayerSize::fill_width(thickness),
        Position::Left => LayerSize::fill_height(thickness),
    }
}

fn offscreen_margin(position: Position, offscreen_depth: u32) -> Margin {
    let pulled_out = -offscreen_depth.cast_signed();
    match position {
        Position::Top => Margin {
            top: pulled_out,
            ..Margin::default()
        },
        Position::Bottom => Margin {
            bottom: pulled_out,
            ..Margin::default()
        },
        Position::Left => Margin {
            left: pulled_out,
            ..Margin::default()
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BackdropStrip {
    thickness: u32,
    offscreen_depth: u32,
}

fn backdrop_strip(rendering: EdgeShadowRendering, shape: EdgeShadowShape) -> BackdropStrip {
    let reach_px = falloff_reach_px(shape);
    BackdropStrip {
        thickness: reach_px,
        offscreen_depth: match rendering {
            EdgeShadowRendering::CompositorShadow => reach_px,
            EdgeShadowRendering::SelfDrawnFalloff => 0,
        },
    }
}

pub(crate) fn backdrop_view<'view, Interaction: 'view>(
    rendering: EdgeShadowRendering,
    position: Position,
    edge_shadow_look: EdgeShadowLook,
) -> Element<'view, Interaction> {
    let blank = || Space::new().width(Length::Fill).height(Length::Fill);
    match (rendering, edge_shadow_look.visibility) {
        (EdgeShadowRendering::CompositorShadow, _) => container(blank())
            .style(|_| container::background(Color::BLACK))
            .into(),
        (EdgeShadowRendering::SelfDrawnFalloff, EdgeShadowVisibility::Hidden) => blank().into(),
        (EdgeShadowRendering::SelfDrawnFalloff, EdgeShadowVisibility::Shown) => {
            self_drawn_shadow_view(position, edge_shadow_look)
        }
    }
}

fn self_drawn_shadow_view<'view, Interaction: 'view>(
    position: Position,
    edge_shadow_look: EdgeShadowLook,
) -> Element<'view, Interaction> {
    let geometry = edge_shadow_look.shape.geometry();
    let tint = edge_shadow_look.tint;
    let shadow_color = Color::from_rgb8(tint.red, tint.green, tint.blue);
    let reach_px = falloff_reach_px(edge_shadow_look.shape) as f32;
    let last_stop_index = (FALLOFF_GRADIENT_STOP_COUNT - 1) as f32;
    let falloff_gradient = (0..FALLOFF_GRADIENT_STOP_COUNT).fold(
        Linear::new(falloff_away_from_edge(position)),
        |gradient, stop_index| {
            let stop_offset = stop_index as f32 / last_stop_index;
            gradient.add_stop(
                stop_offset,
                Color {
                    a: edge_shadow_alpha_at(geometry, stop_offset * reach_px),
                    ..shadow_color
                },
            )
        },
    );
    container(Space::new().width(Length::Fill).height(Length::Fill))
        .style(move |_| {
            container::background(Background::Gradient(Gradient::Linear(falloff_gradient)))
        })
        .into()
}

impl DesktopShell {
    pub(crate) fn edge_shadow_look(&self) -> EdgeShadowLook {
        self.indicator_groups
            .panel_menus
            .settings
            .screen_edge_group
            .edge_shadow_look(&self.config.theme.palette)
    }

    pub(crate) fn open_backdrop(&mut self, output: &str, position: Position) -> Task<Message> {
        let rendering = self.edge_shadow_rendering;
        let strip = backdrop_strip(rendering, self.edge_shadow_look().shape);
        let id = Id::unique();
        self.backdrops.insert(id, position);
        Task::done(Message::NewLayerShell {
            settings: NewLayerShellSettings {
                size: panel_edge_strip_size(position, strip.thickness),
                exclusive_zone: Some(-1),
                anchor: panel_edge_anchor(position),
                layer: match rendering {
                    EdgeShadowRendering::CompositorShadow => Layer::Background,
                    EdgeShadowRendering::SelfDrawnFalloff => Layer::Bottom,
                },
                margin: Some(offscreen_margin(position, strip.offscreen_depth)),
                events_transparent: true,
                ..base_settings(Some(output), StyledSurface::Backdrop(position).namespace())
            },
            id,
        })
    }

    pub fn resize_backdrops(&self) -> Task<Message> {
        let strip = backdrop_strip(self.edge_shadow_rendering, self.edge_shadow_look().shape);
        Task::batch(self.backdrops.iter().flat_map(move |(&id, &position)| {
            [
                Task::done(Message::LayoutChange {
                    id,
                    anchor: panel_edge_anchor(position),
                    size: panel_edge_strip_size(position, strip.thickness),
                }),
                Task::done(Message::MarginChange {
                    id,
                    margin: offscreen_margin(position, strip.offscreen_depth),
                }),
            ]
        }))
    }
}

#[cfg(test)]
mod tests {
    use sottomano_compositor_model::compositor_styling_model::{
        EdgeShadowGeometry, EdgeShadowShape,
    };

    use super::{edge_shadow_alpha_at, falloff_reach_px};

    fn default_geometry() -> EdgeShadowGeometry {
        EdgeShadowShape::default().geometry()
    }

    fn peak_alpha() -> f32 {
        f32::from(default_geometry().alpha) / f32::from(u8::MAX)
    }

    #[test]
    fn the_falloff_reaches_half_strength_where_niri_spreads_the_caster() {
        let geometry = default_geometry();
        let half_strength = edge_shadow_alpha_at(geometry, geometry.spread_px);
        assert!((half_strength - peak_alpha() / 2.0).abs() < 1e-4);
    }

    #[test]
    fn the_falloff_is_darkest_at_the_edge_and_vanishes_at_its_reach() {
        let geometry = default_geometry();
        let reach_px = falloff_reach_px(EdgeShadowShape::default()) as f32;
        assert!(edge_shadow_alpha_at(geometry, 0.0) > 0.5 * peak_alpha());
        assert!(edge_shadow_alpha_at(geometry, reach_px) < 0.002 * peak_alpha());
    }

    #[test]
    fn the_falloff_decreases_steadily_without_a_flat_band() {
        let geometry = default_geometry();
        let reach_px = falloff_reach_px(EdgeShadowShape::default());
        let alphas: Vec<f32> = (0..=reach_px)
            .map(|distance_px| edge_shadow_alpha_at(geometry, distance_px as f32))
            .collect();
        assert!(
            alphas
                .windows(2)
                .all(|neighbours| neighbours[1] < neighbours[0])
        );
    }
}
