use std::{any::Any, iter};

use corredo::{
    popovers::{
        AnchoredPopup, OutsidePress, OutsidePressCapture, PopupEdgeClearance, PopupPointerInput,
        PopupRegions, PopupRendering, PublishedRegions,
    },
    transitions::{eased_animation, transition},
};
use iced::{Animation, Element, Point, Rectangle, Size, border::Radius, time::Duration};
use sottomano_shell_themes::layer_appearance::{BackdropBlur, LayerAppearance};
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::{
    desktop_panels::{
        panel_screen_edge::panel_edge,
        region_reporter::{PointerInput, RegionRoles, input_across_except},
    },
    hover_cards::hover_card_transition::ShownTarget,
};

#[derive(Debug, Clone, Copy)]
pub struct PopupSurface {
    pub appearance: LayerAppearance,
    pub edge_clearance: PopupEdgeClearance,
}

#[derive(Clone)]
pub struct PressCatcher<Message> {
    pub outside_press: OutsidePress<Message>,
    pub catch_area_holes: Vec<Rectangle>,
}

impl<Message> PressCatcher<Message> {
    #[must_use]
    pub fn without_holes(outside_press: OutsidePress<Message>) -> Self {
        Self {
            outside_press,
            catch_area_holes: Vec::new(),
        }
    }
}

pub struct PopupMorph<Message> {
    pub duration: Duration,
    pub shown: ShownTarget,
    pub settled: Message,
}

fn shell_regions(
    regions: &PopupRegions,
    backdrop_blur: BackdropBlur,
    catch_area_holes: &[Rectangle],
) -> PublishedRegions {
    let roles = RegionRoles {
        pointer_input: match regions.pointer_input {
            PopupPointerInput::Accepted => PointerInput::Accepted,
            PopupPointerInput::PassedThrough => PointerInput::PassedThrough,
        },
        backdrop_blur,
        corner_radius: Radius::default(),
    };
    let surface_rows = roles.published(&regions.surface_rows);
    match regions.outside_press_capture {
        OutsidePressCapture::Captured => {
            let bounds = regions.bounds;
            let catch_area = Rectangle::new(
                Point::ORIGIN,
                Size::new(
                    2.0f32.mul_add(bounds.x, bounds.width),
                    2.0f32.mul_add(bounds.y, bounds.height),
                ),
            );
            let press_catcher: Box<dyn Any> =
                Box::new(input_across_except(catch_area, catch_area_holes));
            iter::once(press_catcher).chain(surface_rows).collect()
        }
        OutsidePressCapture::PassedThrough => surface_rows,
    }
}

#[must_use]
pub fn anchored_popup<'view, Message: Clone + 'view>(
    renderings: impl Fn() -> Vec<PopupRendering<'view, Message>> + 'view,
    anchor: Rectangle,
    position: Position,
    morph: PopupMorph<Message>,
    press_catcher: PressCatcher<Message>,
    config: &'view Config,
    surface: PopupSurface,
) -> Element<'view, Message> {
    let PopupMorph {
        duration,
        shown,
        settled,
    } = morph;
    let PopupSurface {
        appearance,
        edge_clearance,
    } = surface;
    let morph_key = shown.clone();
    transition(
        true,
        move || eased_animation(false, duration),
        move |animation: &Animation<bool>, now| -> Element<'view, Message> {
            let PressCatcher {
                outside_press,
                catch_area_holes,
            } = press_catcher.clone();
            AnchoredPopup::with_renderings(renderings(), anchor)
                .side(panel_edge(position).opposite())
                .gap(config.theme.spacing.item_gap)
                .edge_clearance(edge_clearance)
                .leading_alignment(
                    config.theme.spacing.surface_inset + config.theme.font.icon_size_px / 2.0,
                )
                .morph_progress(animation.interpolate(0.0, 1.0, now))
                .frame_over(
                    move |_| appearance.frame,
                    config.theme.line_widths.outlines_and_dividers,
                )
                .outside_press(outside_press)
                .identified_by(shown.clone())
                .publishes_regions(move |regions: &PopupRegions| {
                    shell_regions(regions, appearance.backdrop_blur, &catch_area_holes)
                })
                .into()
        },
    )
    .key(morph_key)
    .on_finish(settled)
    .into()
}
