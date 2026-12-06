use std::borrow::Cow;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::hover_card_body::Section,
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::ci_runner_tasks::RunnerAccess;
use sottomano_toml_config::{Config, severity::Severity};

use super::{CiRunsInteraction, CiRunsMessage, WatchedCiRunner};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode},
};

pub(super) struct CiRunnerFailureIndicator<'view> {
    pub watched: WatchedCiRunner<'view>,
}

impl<'view> CiRunnerFailureIndicator<'view> {
    pub(super) fn hover_card(&self) -> Vec<Section> {
        self.watched
            .failure_section()
            .into_iter()
            .collect::<Vec<_>>()
    }

    pub(super) fn failing_runner(watched: WatchedCiRunner<'view>) -> Option<Self> {
        match watched.runner.access {
            RunnerAccess::Complete => None,
            RunnerAccess::EngineUnreadable(_) | RunnerAccess::AgentUnreachable(_) => {
                Some(Self { watched })
            }
        }
    }
}

impl<'model> PanelNode<'model> for CiRunnerFailureIndicator<'model> {
    type Message = CiRunsMessage;
    type Interaction = CiRunsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from(self.watched.runner_label.to_owned()))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = self.watched.kind.runner_icon();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        StatusLook {
            severity: Severity::Critical,
            activity: Activity::Off,
        }
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for CiRunnerFailureIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(self.watched.status_text()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}
