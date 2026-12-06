use std::borrow::Cow;

use corredo::changing_text::{LabelShape, steady_width_text};
use iced::{
    Alignment, Element,
    widget::{Row, Space, row, text},
};
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    icon_catalog::icon_handle::IconHandle,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::{panel_text, resolved_font_faces},
    },
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::f64::Ratio;

use crate::group_indicators::{gauge::Gauge, panel_node::IconPlace};

#[derive(Debug, Clone, PartialEq)]
pub enum NodeIcon {
    Glyph(IconGlyph),
    Image(IconHandle),
    Absent,
}

impl NodeIcon {
    pub fn placed_view<'view, Message: 'view>(
        &self,
        config: &Config,
        look: StatusLook,
        place: IconPlace,
    ) -> Element<'view, Message> {
        let placed_look = match place {
            IconPlace::PanelItem => look,
            IconPlace::MenuRow(engagement) | IconPlace::Handle(engagement) => {
                look.engaged_as(engagement)
            }
        };
        let Some(icon) = self.view(config, placed_look) else {
            return match place {
                IconPlace::MenuRow(_) => Space::new().into(),
                IconPlace::PanelItem | IconPlace::Handle(_) => Row::new().into(),
            };
        };
        icon
    }

    pub(crate) fn view<'view, Message: 'view>(
        &self,
        config: &Config,
        look: StatusLook,
    ) -> Option<Element<'view, Message>> {
        match self {
            NodeIcon::Glyph(glyph) => {
                Some(status_glyph(*glyph, look, config.theme.font.icon_size_px))
            }
            NodeIcon::Image(handle) => Some(handle.view(
                config.theme.font.icon_size_px,
                look.activity.image_opacity(),
            )),
            NodeIcon::Absent => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityOrdinal {
    Unnumbered,
    Numbered(u8),
}

#[derive(Debug, Clone, PartialEq)]
pub struct IndicatorFace {
    pub name: Cow<'static, str>,
    pub icon: NodeIcon,
    pub status_look: StatusLook,
    pub ordinal: IdentityOrdinal,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ReadoutLabel {
    Unlabeled,
    Labeled(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReadoutGauge {
    Ungauged,
    Gauged { fill: Ratio, live: Ratio },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadoutBadge {
    Unbadged,
    Counted(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct IndicatorReadout {
    pub label: ReadoutLabel,
    pub gauge: ReadoutGauge,
    pub badge: ReadoutBadge,
}

impl Default for IndicatorReadout {
    fn default() -> Self {
        Self {
            label: ReadoutLabel::Unlabeled,
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReadoutPreference {
    GaugeFirst,
    LabelOnly,
}

pub fn indicator_drawing<'view, Message: 'view>(
    config: &Config,
    face: &IndicatorFace,
    readout: &IndicatorReadout,
) -> Element<'view, Message> {
    composed_indicator(config, face, readout, ReadoutPreference::GaugeFirst)
}

pub fn labeled_indicator<'view, Message: 'view>(
    config: &Config,
    face: &IndicatorFace,
    readout: &IndicatorReadout,
) -> Element<'view, Message> {
    composed_indicator(config, face, readout, ReadoutPreference::LabelOnly)
}

fn composed_indicator<'view, Message: 'view>(
    config: &Config,
    face: &IndicatorFace,
    readout: &IndicatorReadout,
    preference: ReadoutPreference,
) -> Element<'view, Message> {
    let icon = face_icon(config, face).unwrap_or_else(|| Row::new().into());
    let sample = match preferred_value(config, face, readout, preference) {
        Some(value) => row![icon, value]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
        None => icon,
    };
    if let StatusLook {
        activity: Activity::Off,
        severity: Severity::Critical,
    } = face.status_look
    {
        return sample;
    }
    badged(config, sample, readout.badge, face.status_look)
}

pub fn face_icon<'view, Message: 'view>(
    config: &Config,
    face: &IndicatorFace,
) -> Option<Element<'view, Message>> {
    let icon = face.icon.view(config, face.status_look)?;
    Some(match face.ordinal {
        IdentityOrdinal::Numbered(ordinal) => superscripted(
            config,
            icon,
            ordinal.to_string(),
            StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        ),
        IdentityOrdinal::Unnumbered => icon,
    })
}

#[must_use]
pub fn readout_view<'view, Message: 'view>(
    config: &Config,
    face: &IndicatorFace,
    readout: &IndicatorReadout,
) -> Option<Element<'view, Message>> {
    preferred_value(config, face, readout, ReadoutPreference::GaugeFirst)
}

fn preferred_value<'view, Message: 'view>(
    config: &Config,
    face: &IndicatorFace,
    readout: &IndicatorReadout,
    preference: ReadoutPreference,
) -> Option<Element<'view, Message>> {
    let look = face.status_look;
    if let StatusLook {
        activity: Activity::Off,
        severity: Severity::Critical,
    } = look
    {
        return Some(failure_marker(config, look));
    }
    match preference {
        ReadoutPreference::GaugeFirst => match readout.gauge {
            ReadoutGauge::Gauged { fill, live } => Some(
                Gauge::new(
                    fill,
                    look,
                    config.theme.font.icon_size_px,
                    config.theme.line_widths.fill_gauges,
                )
                .live(live)
                .into(),
            ),
            ReadoutGauge::Ungauged => label_text(config, face, &readout.label),
        },
        ReadoutPreference::LabelOnly => label_text(config, face, &readout.label),
    }
}

fn label_text<'view, Message: 'view>(
    config: &Config,
    face: &IndicatorFace,
    label: &ReadoutLabel,
) -> Option<Element<'view, Message>> {
    let ReadoutLabel::Labeled(label) = label else {
        return None;
    };
    let shape = LabelShape {
        widget_name: face.name.clone(),
        character_count: label.chars().count(),
    };
    Some(
        steady_width_text(
            shape,
            panel_text(&config.theme.font, label.clone()).style(face.status_look.text_style()),
        )
        .into(),
    )
}

fn failure_marker<'view, Message: 'view>(
    config: &Config,
    look: StatusLook,
) -> Element<'view, Message> {
    IconGlyph::from(Phosphor::Warning(Weight::Thin))
        .view(config.theme.font.icon_size_px, look.glyph_color())
}

pub(crate) fn badged<'view, Message: 'view>(
    config: &Config,
    sample: Element<'view, Message>,
    badge: ReadoutBadge,
    look: StatusLook,
) -> Element<'view, Message> {
    match badge {
        ReadoutBadge::Counted(count) => superscripted(config, sample, count.to_string(), look),
        ReadoutBadge::Unbadged => sample,
    }
}

fn superscripted<'view, Message: 'view>(
    config: &Config,
    marked: Element<'view, Message>,
    digits: String,
    look: StatusLook,
) -> Element<'view, Message> {
    let superscript = text(digits)
        .size(config.theme.font.small_text_size_px)
        .font(resolved_font_faces(&config.theme.font).regular)
        .style(look.text_style());
    Row::with_children([marked, superscript.into()])
        .align_y(Alignment::Start)
        .into()
}
