use std::rc::Rc;

use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::{MouseGesture, PressAction, hover_card_body::Section},
    indicator_group_identity::NodeName,
    notification_toasts::ongoing_toast::ChangeNotice,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{f64::Ratio, ratio};

use super::{
    ControlMessage, SeverityDirection, SeverityThresholds, SliderActivity, SliderControl,
    SliderGauge, SliderGlyphSource, SliderLabelFormat, SliderLevelAnnouncing, SliderSeverityScale,
    SliderShownIndicator,
};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{
            IdentityOrdinal, IndicatorFace, IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge,
            ReadoutLabel,
        },
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode, Press, ValuePlace, ValueView},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

impl SeverityThresholds {
    fn level(&self, value: f32) -> Severity {
        let hit = |threshold: f32| match self.severity_direction {
            SeverityDirection::HigherWorse => value >= threshold,
            SeverityDirection::LowerWorse => value <= threshold,
        };
        if hit(self.urgent) {
            Severity::Critical
        } else if hit(self.warn) {
            Severity::Warning
        } else {
            Severity::Normal
        }
    }
}

impl SliderControl {
    pub(super) fn severity(&self) -> Severity {
        match &self.severity_scale {
            SliderSeverityScale::Thresholded(thresholds) => {
                thresholds.level(self.expanding_slider.synced_value.shown_value())
            }
            SliderSeverityScale::Unrated => Severity::Normal,
        }
    }

    #[must_use]
    pub fn shown_status_look(&self) -> StatusLook {
        match self.slider_activity {
            SliderActivity::Active => StatusLook {
                severity: self.severity(),
                ..StatusLook::default()
            },
            SliderActivity::Inactive => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    fn shown_label(&self, locale: Locale) -> ReadoutLabel {
        let SliderLabelFormat::Labeled(format) = self.label_format else {
            return ReadoutLabel::Unlabeled;
        };
        match format(self.expanding_slider.synced_value.shown_value(), locale) {
            Some(label) if !label.is_empty() => ReadoutLabel::Labeled(label),
            Some(_) | None => ReadoutLabel::Unlabeled,
        }
    }

    fn shown_gauge(&self) -> ReadoutGauge {
        if self.gauge == SliderGauge::Ungauged {
            return ReadoutGauge::Ungauged;
        }
        let fill = self.range_fill();
        ReadoutGauge::Gauged {
            fill,
            live: fill * Ratio::new::<ratio::ratio>(f64::from(self.live)),
        }
    }

    pub(crate) fn change_notice(&self, locale: Locale) -> ChangeNotice {
        let SliderLevelAnnouncing::Announcing(announcement) = &self.level_announcing else {
            return ChangeNotice::Unannounced;
        };
        match announcement.level(self.range_fill(), &self.readout_text(locale)) {
            Some(change) => ChangeNotice::Announced {
                change,
                glyph: self
                    .effective_icon()
                    .with_weight(self.shown_status_look().activity.weight()),
            },
            None => ChangeNotice::Unannounced,
        }
    }

    #[must_use]
    pub fn alert(&self, locale: Locale) -> IndicatorAlert {
        IndicatorAlert::new(self.name.clone(), self.shown_status_look())
            .with_change_notice(self.change_notice(locale))
    }

    pub fn value_view<'model, Interaction: 'model>(
        &'model self,
        config: &'model Config,
        place: ValuePlace,
        on_control: impl Fn(ControlMessage) -> Interaction + 'model,
    ) -> ValueView<'model, Interaction> {
        match place {
            ValuePlace::PanelItem => ValueView::Whole(
                self.view(
                    config,
                    SliderShownIndicator {
                        face: self.indicator_face(),
                        readout: self.indicator_readout(config.calendar.locale),
                    },
                )
                .map(on_control),
            ),
            ValuePlace::MenuRow => ValueView::Shown(self.menu_view(config).map(on_control)),
            ValuePlace::Handle(_) => ValueView::Empty,
        }
    }

    pub fn scroll_press<'model, Interaction>(
        &self,
        on_control: impl Fn(ControlMessage) -> Interaction + 'model,
    ) -> Press<'model, Interaction> {
        Press::Scrolls {
            does: "",
            on_scroll: Rc::new(move |delta| on_control(ControlMessage::Scroll(delta))),
        }
    }

    pub(crate) fn indicator_face(&self) -> IndicatorFace {
        IndicatorFace {
            name: self.name.clone(),
            icon: NodeIcon::Glyph(self.effective_icon()),
            status_look: self.shown_status_look(),
            ordinal: IdentityOrdinal::Unnumbered,
        }
    }

    pub(crate) fn indicator_readout(&self, locale: Locale) -> IndicatorReadout {
        IndicatorReadout {
            label: self.shown_label(locale),
            gauge: self.shown_gauge(),
            badge: ReadoutBadge::Unbadged,
        }
    }

    pub(crate) fn effective_icon(&self) -> IconGlyph {
        match self.glyph_source {
            SliderGlyphSource::ValueDriven(glyph) => glyph(
                self.expanding_slider.synced_value.shown_value(),
                self.slider_activity,
            )
            .into(),
            SliderGlyphSource::FixedIcon => self.icon,
        }
    }
}

pub struct SliderIndicator<'model, OnControl, Describe> {
    pub slider: &'model SliderControl,
    pub on_control: OnControl,
    pub describe: Describe,
}

impl<'model, Interaction, OnControl, Describe> PanelNode<'model>
    for SliderIndicator<'model, OnControl, Describe>
where
    Interaction: Into<IndicatorGroupInteraction> + 'model,
    OnControl: Fn(ControlMessage) -> Interaction + Clone + 'model,
    Describe: Fn(&'model SliderControl) -> Vec<Section> + 'model,
{
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(self.slider.name.clone())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(self.slider.effective_icon())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        (self.describe)(self.slider)
    }
}

impl<'model, Interaction, OnControl, Describe> Indicator<'model>
    for SliderIndicator<'model, OnControl, Describe>
where
    Interaction: Into<IndicatorGroupInteraction> + 'model,
    OnControl: Fn(ControlMessage) -> Interaction + Clone + 'model,
    Describe: Fn(&'model SliderControl) -> Vec<Section> + 'model,
{
    type Reading = SliderControl;

    fn reading(&self) -> Held<'model, SliderControl> {
        Held::Current(self.slider)
    }

    fn readout(
        &self,
        slider: &'model SliderControl,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        slider.indicator_readout(config.calendar.locale)
    }

    fn alert(
        &self,
        slider: &'model SliderControl,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        slider.alert(config.calendar.locale)
    }

    fn pressed(
        &self,
        slider: &'model SliderControl,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, IndicatorGroupInteraction> {
        match gesture {
            MouseGesture::Scroll => {
                let on_control = self.on_control.clone();
                slider.scroll_press(move |control| on_control(control).into())
            }
            MouseGesture::LeftClick | MouseGesture::MiddleClick | MouseGesture::RightClick => {
                Press::Inert
            }
        }
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.slider.press_actions()
    }

    fn value_view(
        &self,
        slider: &'model SliderControl,
        _face: &IndicatorFace,
        config: &'model Config,
        place: ValuePlace,
        _clock: Clock,
    ) -> ValueView<'model, IndicatorGroupInteraction> {
        let on_control = self.on_control.clone();
        slider.value_view(config, place, move |control| on_control(control).into())
    }
}

pub struct SliderReadout<'model> {
    pub slider: &'model SliderControl,
}

impl<'model> PanelNode<'model> for SliderReadout<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(self.slider.name.clone())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(self.slider.effective_icon())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.slider.readout_hover_card()
    }
}

impl<'model> Indicator<'model> for SliderReadout<'model> {
    type Reading = SliderControl;

    fn reading(&self) -> Held<'model, SliderControl> {
        Held::Current(self.slider)
    }

    fn readout(
        &self,
        slider: &'model SliderControl,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        slider.indicator_readout(config.calendar.locale)
    }

    fn alert(
        &self,
        slider: &'model SliderControl,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        slider.alert(config.calendar.locale)
    }
}
