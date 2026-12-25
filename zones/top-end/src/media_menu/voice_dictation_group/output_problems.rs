use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use notulist_dictation_proxy::OutputProblem;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    system_protocol_clients::dbus_desktop_buses::SessionBus,
    voice_dictation_input::notulist_dbus_output_problems::{
        NotulistOutputProblems, NotulistOutputProblemsSource,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

const OUTPUT_PROBLEMS_GLYPH: Phosphor = Phosphor::Keyboard(Weight::Regular);

fn problems_look(output: &NotulistOutputProblems) -> StatusLook {
    if output.problems.is_empty() {
        StatusLook::default()
    } else if output.problems.iter().any(OutputProblem::blocks_typing) {
        StatusLook {
            activity: Activity::Off,
            severity: Severity::Critical,
        }
    } else {
        StatusLook {
            severity: Severity::Warning,
            ..StatusLook::default()
        }
    }
}

#[must_use]
pub fn notulist_output_problems_section(output: &NotulistOutputProblems) -> SectionBody {
    if output.problems.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no typing problems".into()),
        };
    }
    SectionBody::from(dictionary_table(output.problems.iter().map(|problem| {
        LabeledValue::new(output_problem_label(problem), problem.to_string())
    })))
}

const fn output_problem_label(problem: &OutputProblem) -> &'static str {
    match problem {
        OutputProblem::TextFieldTypingUnavailable(_) => "No input method",
        OutputProblem::AnotherInputMethodOwnsSeat => "Seat taken",
        OutputProblem::VirtualKeyboardTypingUnavailable(_) => "Virtual keyboard failed",
        OutputProblem::TranscriptDiscardedWithoutTarget => "Transcript discarded",
    }
}

pub struct OutputProblems {
    pub problems: LatestSourceValue<NotulistOutputProblemsSource>,
    pub state: IndicatorState,
    pub session_bus: BusLink<SessionBus>,
}

#[derive(Debug, Clone)]
pub enum OutputProblemsMessage {
    Problems(Result<NotulistOutputProblems, <NotulistOutputProblemsSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for OutputProblemsMessage {
    fn from(message: NodeStateMessage) -> Self {
        OutputProblemsMessage::State(message)
    }
}

impl OutputProblems {
    #[must_use]
    pub fn presence(&self) -> Presence {
        match NodeValue::from(&self.problems) {
            NodeValue::Fresh(output) | NodeValue::Stale(output) if output.problems.is_empty() => {
                Presence::Unlisted
            }
            NodeValue::Fresh(_) | NodeValue::Stale(_) => Presence::Listed,
            NodeValue::Missing(cause) => cause.presence(),
        }
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        clock: Clock,
    ) -> Element<'node, OutputProblemsMessage> {
        let size = config.theme.font.icon_size_px;
        let glyph = IconGlyph::from(OUTPUT_PROBLEMS_GLYPH);
        let Some(output) = self.problems.get() else {
            return glyph.view(size, text_color);
        };
        let look = self.state.recovery.shown_look(problems_look(output), clock);
        let badge = match output.problems.len() {
            0 | 1 => ReadoutBadge::Unbadged,
            count => ReadoutBadge::Counted(count),
        };
        badged(config, status_glyph(glyph, look, size), badge, look)
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, OutputProblemsMessage> {
        NodeValue::from(&self.problems).view(config, |_| Space::new().into())
    }
}

impl PanelNode for OutputProblems {
    type Message = OutputProblemsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, OutputProblemsMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, clock))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, clock))
                .value(self.value_view(config))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: OutputProblemsMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<OutputProblemsMessage> {
        match message {
            OutputProblemsMessage::Problems(delivery) => {
                self.problems.receive(delivery, clock);
                let Some(output) = self.problems.get() else {
                    return NodeAction::None;
                };
                self.state.raised(
                    &NodeAlert::from(problems_look(output)),
                    &self.name(),
                    config,
                    clock,
                    parent_state,
                )
            }
            OutputProblemsMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<OutputProblemsMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .session_bus
                .subscription(|session_bus| {
                    source_subscription(NotulistOutputProblemsSource { session_bus })
                })
                .map(OutputProblemsMessage::Problems),
        }
    }
}

impl CardedNode for OutputProblems {
    fn name(&self) -> NodeName {
        NodeName::fixed(NotulistOutputProblemsSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = { self.problems.section(notulist_output_problems_section) };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
