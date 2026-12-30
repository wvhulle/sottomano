use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::hover_card_body::{Caption, SectionBody, SectionContent},
    indicator_keys::ci_run_indicators::CiRunnerKind,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    ci_runner_tasks::RunnerAccess,
    podman_container_engine::libpod_running_containers::EngineReadError,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    CiRunMessage, CiRunsGroup,
    ci_runner_watches::{CiRunnerReadings, WatchedCiRunner},
};

const FAILED_RUNNER_LOOK: StatusLook = StatusLook {
    severity: Severity::Critical,
    activity: Activity::Off,
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CiRunnerFailureSection {
    Error,
}

pub struct CiRunnerFailure {
    pub state: ChildState,
    pub runner_kind: CiRunnerKind,
    pub runner_label: String,
    pub status_text: &'static str,
    pub error_text: String,
    pub sections: BTreeMap<CiRunnerFailureSection, SectionNode<CiRunnerFailure>>,
}

impl CiRunnerFailure {
    pub(crate) fn listed_sections() -> BTreeMap<CiRunnerFailureSection, SectionNode<CiRunnerFailure>>
    {
        BTreeMap::from([(
            CiRunnerFailureSection::Error,
            SectionNode::<CiRunnerFailure>::listed("Error", |node, input, _config, _clock| {
                input.runner_section(
                    node.runner_kind,
                    &node.runner_label,
                    "Error",
                    SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph(node.error_text.clone()),
                    },
                )
            }),
        )])
    }
}

impl CiRunnerFailure {
    #[must_use]
    pub fn reported(watched: &WatchedCiRunner<'_>) -> Option<Self> {
        let status_text = match &watched.runner.access {
            RunnerAccess::Complete => return None,
            RunnerAccess::EngineUnreadable(EngineReadError::SocketDenied) => {
                "no access: socket denied"
            }
            RunnerAccess::EngineUnreadable(EngineReadError::SocketMissing) => {
                "engine socket missing"
            }
            RunnerAccess::EngineUnreadable(_) => "engine unreadable",
            RunnerAccess::AgentUnreachable(_) => "agent unreachable",
        };
        let error_text = match &watched.runner.access {
            RunnerAccess::Complete => return None,
            RunnerAccess::EngineUnreadable(failure) => failure.to_string(),
            RunnerAccess::AgentUnreachable(failure) => failure.to_string(),
        };
        Some(Self {
            state: ChildState::default(),
            runner_kind: watched.kind,
            runner_label: watched.runner_label.to_owned(),
            status_text,
            error_text,
            sections: Self::listed_sections(),
        })
    }
}

impl Display for CiRunnerFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.runner_label)
    }
}

impl Index<CiRunnerFailureSection> for CiRunnerFailure {
    type Output = SectionNode<CiRunnerFailure>;

    fn index(&self, section: CiRunnerFailureSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CiRunnerFailure {
    type ChildKey = CiRunnerFailureSection;
    type Child = SectionNode<CiRunnerFailure>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent CiRunnerReadings;
    type Message = CiRunMessage;

    fn child_keys(&self) -> impl Iterator<Item = CiRunnerFailureSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<CiRunsGroup> for CiRunnerFailure {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        self.runner_kind.runner_icon()
    }

    fn icon<'node>(
        &'node self,
        _input: &'node CiRunnerReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, CiRunMessage> {
        status_glyph(
            self.runner_kind.runner_icon(),
            FAILED_RUNNER_LOOK,
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        _input: &'node CiRunnerReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, CiRunMessage> {
        ControlledValue::Uncontrolled(
            panel_text(&config.theme.font, self.status_text)
                .style(FAILED_RUNNER_LOOK.text_style())
                .into(),
        )
    }
}
