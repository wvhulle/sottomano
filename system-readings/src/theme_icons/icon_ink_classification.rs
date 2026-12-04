use std::{path::Path, sync::Arc};

use image::RgbaImage;

use crate::theme_icons::icon_file_matching::SYMBOLIC_ICON_SUFFIX;

#[derive(Debug, Clone, PartialEq)]
pub enum IconDrawing {
    Raster(Arc<RgbaImage>),
    ColouredSvg(Arc<[u8]>),
    MonochromeSvg(Arc<[u8]>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvgInk {
    Monochrome,
    Coloured,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum NodePaint {
    Solid(usvg::Color),
    Shaded,
}

#[must_use]
pub fn classified_svg(
    icon_path: &Path,
    svg_tree: &usvg::Tree,
    svg_bytes: Arc<[u8]>,
) -> IconDrawing {
    match svg_ink(icon_path, svg_tree) {
        SvgInk::Monochrome => IconDrawing::MonochromeSvg(svg_bytes),
        SvgInk::Coloured => IconDrawing::ColouredSvg(svg_bytes),
    }
}

#[must_use]
pub fn svg_ink(icon_path: &Path, svg_tree: &usvg::Tree) -> SvgInk {
    let symbolic_file_name = icon_path
        .file_stem()
        .and_then(|file_stem| file_stem.to_str())
        .is_some_and(|file_stem| file_stem.ends_with(SYMBOLIC_ICON_SUFFIX));
    if symbolic_file_name {
        return SvgInk::Monochrome;
    }
    let paints = group_paints(svg_tree.root());
    match paints.split_first() {
        Some((NodePaint::Solid(first_colour), other_paints))
            if other_paints
                .iter()
                .all(|other_paint| *other_paint == NodePaint::Solid(*first_colour)) =>
        {
            SvgInk::Monochrome
        }
        Some(_) | None => SvgInk::Coloured,
    }
}

fn group_paints(group: &usvg::Group) -> Vec<NodePaint> {
    group
        .children()
        .iter()
        .flat_map(|node| match node {
            usvg::Node::Group(child_group) => group_paints(child_group),
            usvg::Node::Text(text) => group_paints(text.flattened()),
            usvg::Node::Image(_) => vec![NodePaint::Shaded],
            usvg::Node::Path(path) => [
                path.fill().map(usvg::Fill::paint),
                path.stroke().map(usvg::Stroke::paint),
            ]
            .into_iter()
            .flatten()
            .map(node_paint)
            .collect(),
        })
        .collect()
}

fn node_paint(paint: &usvg::Paint) -> NodePaint {
    match paint {
        usvg::Paint::Color(colour) => NodePaint::Solid(*colour),
        usvg::Paint::LinearGradient(_)
        | usvg::Paint::RadialGradient(_)
        | usvg::Paint::Pattern(_) => NodePaint::Shaded,
    }
}
